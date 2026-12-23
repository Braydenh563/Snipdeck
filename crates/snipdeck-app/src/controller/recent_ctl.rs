//! The Recent inbox's half of the [`Controller`] (SPEC 5.6): what a clipboard change does, the
//! entries the Panel and the Main window list, deleting, clearing and promoting to a list.
//!
//! Slint-free like the rest of the controller. The policy is [`crate::recent`]; this file adds
//! the clock, the settings and the toasts. Nothing here logs or traces clipboard text.

use snipdeck_core::{ItemId, ListId, UseMode};
use snipdeck_platform::{
    payload::{Data, FilePayload, Payload},
    pipeline::{Clipboard, Keyboard, Timing},
};
use snipdeck_store::{RecentEntry, RecentKind, RecentPayload};

use super::{Controller, Library, Toast, ToastKind, ToastMessage, UseResult, success};
use crate::{
    capture::{self, Captured},
    drop_read::ReadFile,
    host::ClipboardText,
    off_ui::Job,
    recent::{
        self, ClipboardObservation, RecentCapture, RecentRowView, RecentSettings, RecentView,
        SaveTarget, row_view,
    },
    toast,
};

/// What the tray menu is told: (clipboard history is on, collecting is paused).
pub(super) type HistorySink = Box<dyn Fn(bool, bool)>;

/// Told the global shortcuts when one changes (the tray menu and its hover text name them).
pub(super) type ChordSink = Box<dyn Fn(&crate::settings::Hotkeys)>;

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    /// The policy's settings now.
    fn recent_settings(&self) -> RecentSettings {
        RecentSettings::from_settings(&self.settings)
    }

    /// The Recent inbox is on in the settings.
    #[must_use]
    pub fn recent_enabled(&self) -> bool {
        self.settings.recent_history
    }

    /// Whether the first-run question "Keep a Recent list of what you copy?" is due: the user has
    /// not answered it (a new install, or a settings file from before the question) and the
    /// welcome tour, which asks it too, is not on screen. Until the answer is Yes nothing is kept.
    #[must_use]
    pub fn recent_question_due(&self) -> bool {
        !self.settings.recent_history_asked && self.session.tour.is_none()
    }

    /// Records the answer to the Recent question (or the Settings switch): `true` starts keeping
    /// what is copied, `false` never does. Either way the question is not asked again. Switching
    /// off also clears what was kept (the default: a later switch-on must not show old copies
    /// again); [`set_recent_history_off_keeping_entries`](Self::set_recent_history_off_keeping_entries)
    /// is the explicit other choice.
    pub fn set_recent_history(&mut self, on: bool) {
        if !on && self.settings.recent_history {
            let _ = self.store.clear_recent();
            self.index_cache.forget_recent();
        }
        self.set_recent_history_flag(on);
    }

    /// Switches the inbox off but keeps the entries stored, hidden, until they age out or are
    /// cleared (the "keep them" answer to the switch-off question).
    pub fn set_recent_history_off_keeping_entries(&mut self) {
        self.set_recent_history_flag(false);
    }

    fn set_recent_history_flag(&mut self, on: bool) {
        self.update_settings(|s| {
            s.recent_history = on;
            s.recent_history_asked = true;
        });
    }

    /// "Pause history" is on (tray). Saved: a restart stays paused until the user resumes.
    #[must_use]
    pub fn recent_paused(&self) -> bool {
        self.settings.recent_paused
    }

    /// Pauses or resumes collecting, and saves the choice.
    pub fn set_recent_paused(&mut self, paused: bool) {
        self.update_settings(|s| s.recent_paused = paused);
    }

    /// The switch of the platform listener. The listener reads nothing while it is closed.
    pub fn set_recent_gate(&mut self, gate: snipdeck_platform::clipboard_watch::WatchGate) {
        self.recent_gate = Some(gate);
        self.sync_recent_gate();
    }

    /// Where the tray menu hears whether "Pause history" is offered and checked. Told at once,
    /// then after every change to either.
    pub fn set_tray_history_sink(&mut self, sink: impl Fn(bool, bool) + 'static) {
        self.tray_history = Some(Box::new(sink));
        self.sync_recent_gate();
    }

    /// Where the tray menu hears whether "Lock now" is offered. Told at once, then after every
    /// change of the lock state.
    pub fn set_tray_lock_sink(&mut self, sink: impl Fn(bool) + 'static) {
        self.tray_lock = Some(Box::new(sink));
        self.sync_recent_gate();
    }

    /// Where the tray hears that a global shortcut changed (its menu and hover text name them).
    pub fn set_tray_chords_sink(&mut self, sink: impl Fn(&crate::settings::Hotkeys) + 'static) {
        self.tray_chords = Some(Box::new(sink));
    }

    /// Opens the gate only for an opted-in, unpaused inbox.
    pub(super) fn sync_recent_gate(&self) {
        if let Some(sink) = &self.tray_history {
            sink(self.settings.recent_history, self.settings.recent_paused);
        }
        if let Some(sink) = &self.tray_lock {
            sink(self.master_password_set() && !self.library_locked());
        }
        if let Some(gate) = &self.recent_gate {
            // Shut while a grab waits for its Target and through the grace after one that got no answer: a
            // setting changed meanwhile must not let the app's own copy in.
            gate.set(
                self.recent_settings().collecting()
                    && !self.library_locked()
                    && !self.grab_pending(),
            );
        }
    }

    /// The clipboard changed (the listener's event). Stores the text when the policy allows;
    /// a failure is dropped silently: the inbox is a convenience and must never interrupt.
    pub fn on_clipboard_change(&mut self, observation: &ClipboardObservation) {
        // Nothing is recorded while the library is locked (the listener's gate is closed too).
        if self.library_locked() {
            return;
        }
        // A master password step is deriving its key elsewhere: making an OS-only key ring now
        // would make that step's own install fail. This copy is dropped.
        if self.master_busy().is_some() {
            return;
        }
        let settings = self.recent_settings();
        // The inbox is sealed with the library key like Sensitive items: it is made on the
        // first copy kept (no password asked), and with no key to seal with nothing is kept.
        if settings.collecting() && self.ensure_key(true).is_err() {
            return;
        }
        let now = self.clock.now();
        let _ = RecentCapture::consider(&mut self.store, observation, &settings, now);
    }

    /// Applies the retention limits (start-up, unlock, and the periodic maintenance).
    pub fn prune_recent(&mut self) {
        let settings = self.recent_settings();
        let now = self.clock.now();
        let _ = RecentCapture::prune(&mut self.store, &settings, now);
    }

    /// The entries, newest first. Empty when the inbox is off, even if old entries remain, so a
    /// switched-off inbox shows nothing.
    #[must_use]
    pub fn recent_entries(&self) -> Vec<RecentEntry> {
        self.recent_shared().to_vec()
    }

    /// [`Controller::recent_entries`] without copying: read from the store only when it was
    /// written since the last call.
    pub(super) fn recent_shared(&self) -> std::rc::Rc<Vec<RecentEntry>> {
        if !self.settings.recent_history || self.library_locked() {
            // Nothing decrypted is kept while the inbox is hidden.
            self.index_cache.forget_recent();
            return std::rc::Rc::default();
        }
        let entries = self.index_cache.recent(&self.store);
        // An entry past its age is not shown even if no prune has run yet (a long sleep, a
        // closed Snipdeck); the prune then removes it.
        let oldest =
            i64::try_from(recent::max_age_of(&self.settings).as_secs()).unwrap_or(i64::MAX);
        let now = self.clock.now().as_second();
        // The same edge as the prune: only an entry older than the age goes.
        let stale = |e: &RecentEntry| now.saturating_sub(e.copied_at.as_second()) > oldest;
        if entries.iter().any(stale) {
            return std::rc::Rc::new(entries.iter().filter(|e| !stale(e)).cloned().collect());
        }
        entries
    }

    /// "Save to…": saves entry `id` into the `target`th list of [`RecentView::targets`].
    pub fn recent_promote_to(&mut self, id: i64, target: usize) {
        if let Some(to) = self.save_targets().get(target) {
            self.recent_promote(id, to.id);
        }
    }

    /// What the Panel shows for the inbox; `None` while it is off.
    pub(super) fn recent_view(&self) -> Option<RecentView> {
        if !self.settings.recent_history {
            self.index_cache.forget_recent();
            return None;
        }
        let now = self.clock.now();
        // The Panel lists the rows and the "Save to…" targets only while the clock tab is
        // open: a closed inbox decrypts nothing and asks the store for no lists.
        let open = self.session.recent_open;
        let (rows, targets) = if open {
            let rows = self
                .recent_shared()
                .iter()
                .filter(|e| matches_query(&e.text, self.model.query()))
                .map(|e| row_view(e, now))
                .collect();
            (rows, self.save_targets())
        } else {
            (Vec::new(), Vec::new())
        };
        Some(RecentView {
            open,
            paused: self.settings.recent_paused,
            locked: self.library_locked(),
            rows,
            targets,
        })
    }

    /// The lists "Save to…" offers: every list, labelled with its board's name when there are
    /// several boards.
    pub(super) fn save_targets(&self) -> Vec<SaveTarget> {
        let Ok(snapshot) = self.index_cache.snapshot(&self.store) else {
            return Vec::new();
        };
        let several = snapshot.boards.len() > 1;
        let mut targets = Vec::new();
        for (board, lists) in &snapshot.boards {
            for list in lists {
                let label = if several {
                    format!("{} \u{203a} {}", board.name.as_str(), list.name.as_str())
                } else {
                    list.name.as_str().to_owned()
                };
                targets.push(SaveTarget {
                    id: list.id,
                    label,
                    accent: list.accent,
                });
            }
        }
        targets
    }

    /// The Main window's Recent section: the entries (newest first) that the window's search
    /// box matches, as of now. Empty while the inbox is off.
    pub(super) fn main_recent_rows(&self) -> Vec<RecentRowView> {
        let now = self.clock.now();
        let query = self.main.query();
        // Borrowed from the cache: nothing is cloned but the rows shown.
        self.recent_shared()
            .iter()
            .filter(|e| matches_query(&e.text, query))
            .map(|e| row_view(e, now))
            .collect()
    }

    /// Whether any item's text is hidden from search, which a search that finds nothing has to say.
    #[must_use]
    pub fn has_sensitive(&self) -> bool {
        self.store.any_sensitive().is_ok_and(|any| any)
    }

    /// Whether the Recent lists are hidden behind the master password.
    #[must_use]
    pub fn recent_locked(&self) -> bool {
        self.settings.recent_history && self.library_locked()
    }

    /// The clock tab was chosen (`true`) or a list tab was (`false`).
    pub fn set_recent_open(&mut self, open: bool) {
        self.session.recent_open = open && self.settings.recent_history;
    }

    /// A click or Enter on an entry in the Panel: pastes its text into the Target (or copies it
    /// when `mode` is [`UseMode::Copy`], Shift+click, or the Target cannot take a paste), and says
    /// so. Pasting is written without the history markers, so it does not re-enter the inbox.
    /// Like an item's use it counts as activity; the caller hands the result to
    /// [`after_use`](Self::after_use), which may close the Panel.
    pub fn recent_use(&mut self, id: i64, mode: UseMode) -> UseResult {
        let Some(entry) = self.recent_entries().into_iter().find(|e| e.id == id) else {
            return UseResult::Failed;
        };
        let (payload, note) = match self.recent_clipboard_payload(&entry) {
            Ok(ready) => ready,
            Err(toast) => {
                self.show_toast(toast);
                return UseResult::Failed;
            }
        };
        let (used, route, pasted_into) = self.use_loose(&payload, mode);
        let (toast, result) = match used {
            Ok(outcome) => {
                self.note_activity();
                (
                    note.unwrap_or_else(|| {
                        toast::after_use(outcome, &route, pasted_into.as_deref())
                    }),
                    UseResult::Done(outcome),
                )
            }
            Err(_) => (
                Toast {
                    kind: ToastKind::Danger,
                    message: ToastMessage::ClipboardBusy,
                },
                UseResult::Failed,
            ),
        };
        self.show_toast(toast);
        result
    }

    /// Puts an entry's text on the clipboard (the Main window's click: it has no Target).
    pub fn recent_copy(&mut self, id: i64) {
        let Some(entry) = self.recent_entries().into_iter().find(|e| e.id == id) else {
            return;
        };
        let (payload, note) = match self.recent_clipboard_payload(&entry) {
            Ok(ready) => ready,
            Err(toast) => {
                self.show_toast(toast);
                return;
            }
        };
        let toast = match self.services.clipboard.write_persistent(&payload) {
            Ok(()) => note.unwrap_or(Toast {
                kind: ToastKind::Success,
                message: ToastMessage::Copied,
            }),
            Err(_) => Toast {
                kind: ToastKind::Danger,
                message: ToastMessage::ClipboardBusy,
            },
        };
        self.show_toast(toast);
    }

    /// What goes on the clipboard for `entry`: the text with its HTML and RTF, the picture, or
    /// the files re-read from where they were copied (they are not stored). The toast to show
    /// when it cannot be made. For files, the second part is a note to show instead of the
    /// usual toast when some of them could not be read.
    fn recent_clipboard_payload(
        &self,
        entry: &RecentEntry,
    ) -> Result<(Payload, Option<Toast>), Toast> {
        let extras = self.store.recent_payload(entry.id).map_err(|_| failed())?;
        let mut note = None;
        let data = match (entry.kind, extras) {
            (RecentKind::Text, extras) => {
                let mut data = vec![Data::Text(entry.text.clone())];
                if let Some(RecentPayload::Text { html, rtf }) = extras {
                    data.extend(html.map(Data::Html));
                    data.extend(rtf.map(Data::Rtf));
                }
                data
            }
            (RecentKind::Image, Some(RecentPayload::Image(png))) => vec![Data::Png(png)],
            (RecentKind::Files, Some(RecentPayload::Files(paths))) => {
                let read = recent::read_files(&paths);
                note = files_note(read.missing, read.capped);
                if read.files.is_empty() {
                    return Err(note.unwrap_or_else(failed));
                }
                vec![Data::Files(
                    read.files
                        .into_iter()
                        .map(|(name, bytes)| FilePayload { name, bytes })
                        .collect(),
                )]
            }
            _ => return Err(failed()),
        };
        Ok((Payload::new(data).ok_or_else(failed)?, note))
    }

    /// Deletes one entry.
    pub fn recent_delete(&mut self, id: i64) {
        match self.store.delete_recent(id) {
            Ok(()) => {
                self.recent_deleted = true;
                self.show_toast(success(ToastMessage::RecentDeleted));
            }
            Err(_) => self.show_toast(failed()),
        }
    }

    /// Deletes every entry ("Clear recent history"); returns how many went.
    pub fn recent_clear(&mut self) -> usize {
        if let Ok(removed) = self.store.clear_recent() {
            self.recent_deleted = true;
            self.show_toast(success(ToastMessage::RecentCleared));
            removed
        } else {
            self.show_toast(failed());
            0
        }
    }

    /// Saves the entry as a new item at the top of `list` ("Save to…"), and says so. The entry
    /// stays in the inbox. Text that looks like a secret is saved readable too: "Save as
    /// Sensitive…" is the row beside this one, so the user chose.
    pub fn recent_promote(&mut self, id: i64, list: ListId) {
        self.promote_entry(id, list, false);
    }

    /// "Save to…" with the Sensitive choice: a text entry is saved as a Sensitive item (sealed,
    /// no preview). A picture or files are saved as they are.
    pub fn recent_promote_sensitive(&mut self, id: i64, list: ListId) {
        self.promote_entry(id, list, true);
    }

    /// [`recent_promote_sensitive`](Self::recent_promote_sensitive) to the `target`th list of
    /// [`RecentView::targets`].
    pub fn recent_promote_sensitive_to(&mut self, id: i64, target: usize) {
        if let Some(to) = self.save_targets().get(target) {
            self.recent_promote_sensitive(id, to.id);
        }
    }

    fn promote_entry(&mut self, id: i64, list: ListId, sensitive: bool) {
        let Some(entry) = self.recent_entries().into_iter().find(|e| e.id == id) else {
            return;
        };
        let Ok(Some(to)) = capture::default_list(&self.store, Some(list)) else {
            self.show_toast(failed());
            return;
        };
        let now = self.clock.now();
        let saved = match entry.kind {
            RecentKind::Text if sensitive => {
                capture::capture_sensitive_text(&mut self.store, &to, &entry.text, now)
            }
            RecentKind::Text => {
                let extras = self.store.recent_payload(entry.id).ok().flatten();
                recent::promote(&mut self.store, &entry, extras.as_ref(), &to, now)
            }
            RecentKind::Image => match self.store.recent_payload(entry.id) {
                Ok(Some(RecentPayload::Image(png))) => {
                    capture::capture_image(&mut self.store, &to, png, &self.pasted_image_title, now)
                }
                Ok(_) => Ok(Captured::Empty),
                Err(e) => Err(e),
            },
            RecentKind::Files => match self.store.recent_payload(entry.id) {
                Ok(Some(RecentPayload::Files(paths))) => {
                    // Pictures among them are decoded, so a worker reads them.
                    self.off_ui(Job::RecentFiles { paths, list });
                    return;
                }
                Ok(_) => Ok(Captured::Empty),
                Err(e) => Err(e),
            },
        };
        self.recent_saved(saved, Vec::new(), None);
    }

    /// The files of a Recent entry have been read ([`Job::RecentFiles`]): save them to `list`.
    pub(super) fn recent_files_read(
        &mut self,
        list: ListId,
        files: Vec<ReadFile>,
        missing: usize,
        capped: bool,
    ) {
        let note = files_note(missing, capped);
        if files.is_empty() {
            self.show_toast(note.unwrap_or_else(failed));
            return;
        }
        let Ok(Some(to)) = capture::default_list(&self.store, Some(list)) else {
            self.show_toast(failed());
            return;
        };
        let now = self.clock.now();
        let mut made = Vec::new();
        let saved = capture::capture_files(&mut self.store, &to, files, now).map(|items| {
            made = items;
            made.first()
                .map_or(Captured::Empty, |item| Captured::Saved {
                    item: *item,
                    list: to.name.clone(),
                })
        });
        self.recent_saved(saved, made, note);
    }

    /// Says how saving a Recent entry went; `note` replaces the plain "Saved". `made` holds the
    /// items of a save that makes several: they are one Undo step.
    fn recent_saved(
        &mut self,
        saved: snipdeck_store::Result<Captured>,
        mut made: Vec<ItemId>,
        note: Option<Toast>,
    ) {
        let toast = match saved {
            Ok(Captured::Saved { item, list }) => {
                if made.is_empty() {
                    made.push(item);
                }
                let step = self.record_add(&made, None);
                // Saved is saved: a refresh that fails is only logged.
                self.refresh_logged("a save from Recent");
                let toast = note.unwrap_or(Toast {
                    kind: ToastKind::Success,
                    message: ToastMessage::Saved { list },
                });
                self.show_saved_toast(toast, item, step);
                return;
            }
            Ok(Captured::Empty) => Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::NothingToSave,
            },
            Ok(Captured::TooLarge) => Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::TooLargeToSave,
            },
            Err(_) => failed(),
        };
        self.show_toast(toast);
    }
}

/// The toast for files that could not all be read, if any could not: some were gone (or not
/// readable), or together they pass the size cap.
fn files_note(missing: usize, capped: bool) -> Option<Toast> {
    let message = if missing > 0 {
        ToastMessage::FileMoved
    } else if capped {
        ToastMessage::FilesTooLarge
    } else {
        return None;
    };
    Some(Toast {
        kind: ToastKind::Neutral,
        message,
    })
}

/// The Panel's search box narrows the Recent list too: every word of `query` must appear in
/// `text`, ignoring case.
fn matches_query(text: &str, query: &str) -> bool {
    if query.trim().is_empty() {
        return true; // no search: skip lowercasing every entry on each sync
    }
    let text = text.to_lowercase();
    query
        .split_whitespace()
        .all(|word| text.contains(&word.to_lowercase()))
}

fn failed() -> Toast {
    Toast {
        kind: ToastKind::Danger,
        message: ToastMessage::NotSaved,
    }
}
