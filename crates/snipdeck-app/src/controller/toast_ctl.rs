//! The toast timeline: showing, Undo, hover, ticks and the reports that end in a toast.

use std::time::Duration;

use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};

use super::{
    ActiveToast, Controller, Effect, Library, TOAST_ERROR_GUARD, TOAST_ERROR_HOLD, TOAST_EXIT,
    TOAST_HISTORY, TOAST_HOLD, TOAST_HOVER_RECHECK, TOAST_HOVER_RECHECKS, TOAST_READ_BASE,
    TOAST_READ_MAX, TOAST_READ_PER_CHAR, TOAST_UNDO_HOLD, ToastPhase, Undo, neutral,
};
use crate::{
    host::ClipboardText,
    toast::{Toast, ToastKind, ToastMessage},
};

/// How long a toast is held: `base`, or longer when its `chars` characters need more time to read.
fn hold_for(base: Duration, chars: usize) -> Duration {
    let chars = u32::try_from(chars).unwrap_or(u32::MAX);
    base.max((TOAST_READ_BASE + TOAST_READ_PER_CHAR.saturating_mul(chars)).min(TOAST_READ_MAX))
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    // ---- Toasts ------------------------------------------------------------------------------

    /// Ctrl+V in a text field: when the clipboard holds a picture and no text, says so with a
    /// toast (the field cannot take a picture) and returns `true` so the paste is swallowed
    /// instead of failing silently. With any text on it the normal paste goes ahead (`false`).
    pub fn refuse_pasted_image(&mut self) -> bool {
        if self.services.clipboard.read_text().is_some() || !self.services.clipboard.has_image() {
            return false;
        }
        self.show_toast(neutral(ToastMessage::ImageNotPasteable));
        true
    }

    /// Shows `toast`, replacing the one on screen: the latest toast wins, whatever action it
    /// belongs to (a retry that works must not hide behind the error of the try before it).
    /// The one exception: a plain message does not replace an error in its first
    /// [`TOAST_ERROR_GUARD`] seconds, it waits and shows after them (the error stays in
    /// [`recent_toasts`](Self::recent_toasts)); a toast with an Undo button always shows at once.
    /// Within one operation the success comes first and a notice about it
    /// (`refresh_or_notice`) last. The host then calls
    /// [`toast_tick`](Self::toast_tick) after [`TOAST_ENTER`](crate::controller::TOAST_ENTER)
    /// and follows the delays it returns.
    pub fn show_toast(&mut self, toast: Toast) {
        let toast = self.name_pause(toast);
        if toast.kind != ToastKind::Danger && self.toast.as_ref().is_some_and(|t| t.guard) {
            self.pending_toast = Some((toast, self.outside));
            return;
        }
        self.show_toast_now(toast);
    }

    /// While an import or a restore is being written the library refuses every change. A change
    /// that failed then says so, in place of the reason it would name otherwise ("in use by
    /// another program"): nothing is wrong, it works again when the write is over.
    fn name_pause(&self, toast: Toast) -> Toast {
        let refused = matches!(
            toast.message,
            ToastMessage::Failed
                | ToastMessage::ChangeFailed(_)
                | ToastMessage::NotSaved
                | ToastMessage::DeleteFailed(_)
                | ToastMessage::TrashPurgeFailed
        );
        if refused && self.store.writes_paused() {
            return Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::ArchiveBusy,
            };
        }
        toast
    }

    /// [`show_toast`](Self::show_toast) without waiting behind an error.
    pub(super) fn show_toast_now(&mut self, toast: Toast) {
        let outside = self.outside;
        self.show_toast_from(toast, outside);
    }

    /// Runs `act` as something started outside Snipdeck's windows: the toasts it shows are
    /// [`ToastView::outside`](crate::controller::ToastView::outside).
    pub(super) fn with_outside<R>(&mut self, outside: bool, act: impl FnOnce(&mut Self) -> R) -> R {
        let before = std::mem::replace(&mut self.outside, outside);
        let out = act(self);
        self.outside = before;
        out
    }

    fn show_toast_from(&mut self, toast: Toast, outside: bool) {
        // A locked sensitive item behind a master password asks for it, as well as saying so.
        if toast.message == ToastMessage::Locked {
            self.request_unlock();
        }
        self.toast_seq += 1;
        self.undo = None;
        self.settings_reset_undo = None;
        self.stack_undo = None;
        self.colour_recents_undo = None;
        self.pending_toast = None;
        if !matches!(toast.message, ToastMessage::ItemPlaced { .. })
            && self.toast_history.back() != Some(&toast)
        {
            if self.toast_history.len() == TOAST_HISTORY {
                self.toast_history.pop_front();
            }
            self.toast_history.push_back(toast.clone());
        }
        self.toast = Some(ActiveToast {
            guard: toast.kind == ToastKind::Danger,
            outside,
            toast,
            phase: ToastPhase::Enter,
            seq: self.toast_seq,
            hovered: false,
            extended: 0,
            chars: 0,
        });
    }

    /// Shows `toast` without taking the Undo of a reset off the screen: then it waits its turn.
    pub fn show_toast_keeping_reset(&mut self, toast: Toast) {
        if self.settings_reset_undo.is_some() && self.toast.is_some() {
            self.queue_toast(toast);
        } else {
            self.show_toast(toast);
        }
    }

    /// Shows `toast` once the one on screen is gone: at once when none shows, else it waits
    /// its turn behind the toasts already waiting. A message identical to the one before it (the
    /// last waiting, or the one on screen when none waits) is not queued again. Used for the
    /// notices that come together at start-up; everything else uses
    /// [`show_toast`](Self::show_toast), where the latest wins.
    pub fn queue_toast(&mut self, toast: Toast) {
        let before = self
            .toast_queue
            .back()
            .or_else(|| self.toast.as_ref().map(|t| &t.toast));
        if before.is_some_and(|b| b.message == toast.message) {
            return;
        }
        if self.toast.is_none() {
            self.show_toast(toast);
        } else {
            self.toast_queue.push_back(toast);
        }
    }

    /// The first time a feature with a global shortcut is used some other way (the tray, a button,
    /// the command palette), says what the shortcut is, so the user learns the chord they have: the
    /// one in the settings, "not set" when there is none, or that another app holds it. Once per
    /// action, remembered in the settings; the hotkey itself never calls this. It waits behind the
    /// toast on screen (the result of what was just done) rather than replacing it.
    pub fn teach_shortcut(&mut self, action: crate::settings::HotkeyAction) {
        let key = action.tip_key();
        if self.settings.shortcut_tips_shown.iter().any(|k| k == key) {
            return;
        }
        let state = self.shortcut_state(action);
        self.update_settings(|s| s.shortcut_tips_shown.push(key.to_owned()));
        self.queue_toast(Toast {
            kind: ToastKind::Neutral,
            message: ToastMessage::ShortcutTip { action, state },
        });
    }

    /// What the settings and the last registration say about the global shortcut `action`: its
    /// chord, none, or a chord that does nothing because another app holds it or it could not be
    /// registered. Read live, so a chord changed in Settings is what shows.
    #[must_use]
    pub fn shortcut_state(
        &self,
        action: crate::settings::HotkeyAction,
    ) -> crate::toast::ShortcutState {
        use crate::{host::HotkeyFailure, toast::ShortcutState};
        let Some(chord) = crate::commands::chord_text(&self.settings.hotkeys, action) else {
            return ShortcutState::NotSet;
        };
        match self.hotkey_problem(action).filter(|p| p.chord == chord) {
            Some(p) if p.failure == HotkeyFailure::InUse => ShortcutState::Taken(chord),
            Some(_) => ShortcutState::NotWorking(chord),
            None => ShortcutState::Set(chord),
        }
    }

    /// The stack bar's Paste next button: the hotkey's paste, and the Panel gets out of the way only
    /// once the walk has come to its end. Hiding after every item would send the user back to the
    /// Panel for each of the rest (the hotkey does not hide it either).
    pub fn stack_next_clicked(&mut self) -> Vec<Effect> {
        let Some(used) = self.paste_next() else {
            return Vec::new();
        };
        if self.stack_walk_over() {
            self.after_use(&used)
        } else {
            Vec::new()
        }
    }

    /// The stack bar's Back button: Paste previous, then the first-use tip for its shortcut.
    pub fn stack_back_clicked(&mut self) {
        self.paste_back();
        self.teach_shortcut(crate::settings::HotkeyAction::PasteBack);
    }

    /// The stack bar's Restart button: Paste from the first, then the first-use tip for its shortcut.
    pub fn stack_restart_clicked(&mut self) {
        self.paste_restart();
        self.teach_shortcut(crate::settings::HotkeyAction::PasteRestart);
    }

    /// The Panel's "add from clipboard" button: the capture hotkey's job on the clipboard text, done with the mouse.
    pub fn quick_capture_clicked(&mut self) {
        // The tip is for someone who just used the feature: an empty clipboard teaches nothing yet.
        if self.capture_clipboard() {
            self.teach_shortcut(crate::settings::HotkeyAction::Capture);
        }
    }

    /// The toast on screen has gone (dismissed or timed out): the next waiting one shows.
    fn show_next_queued(&mut self) {
        if let Some(next) = self.toast_queue.pop_front() {
            self.show_toast(next);
        }
    }

    /// The last messages shown as toasts, newest first (at most [`TOAST_HISTORY`]), for the
    /// Help menu's "Recent messages": a toast that went before it could be read is still there.
    #[must_use]
    pub fn recent_toasts(&self) -> Vec<ToastMessage> {
        self.toast_history
            .iter()
            .rev()
            .map(|t| t.message.clone())
            .collect()
    }

    /// Says where a keyboard or menu move put an item. A live Undo toast is not replaced (it
    /// would lose its button), and a repeat while the same words show only updates them, so a
    /// held key neither restarts the toast nor repeats the announcement.
    pub(crate) fn announce_placed(&mut self, position: usize, total: usize) {
        let message = ToastMessage::ItemPlaced { position, total };
        if self.undo.is_some() {
            return;
        }
        match &mut self.toast {
            Some(active) if matches!(active.toast.message, ToastMessage::ItemPlaced { .. }) => {
                active.toast.message = message;
            }
            _ => self.show_toast(neutral(message)),
        }
    }

    /// Shows `toast` with an Undo button that takes back history step `step`
    /// ([`main_undo`](Self::main_undo)); no step, no button. The toast stays for 5 s; a newer
    /// toast takes the button away (Ctrl+Z still takes the step back).
    pub fn show_undo_toast(&mut self, toast: Toast, step: Option<u64>) {
        self.show_toast_now(toast);
        self.undo = step.map(|step| Undo {
            seq: self.toast_seq,
            step: Some(step),
            adds: None,
            list: None,
        });
    }

    /// Shows `toast` ("Saved to …") for the new item `id`, with an Undo button that moves it to
    /// the Trash and an Edit button that opens it in the editor.
    pub fn show_saved_toast(&mut self, toast: Toast, id: snipdeck_core::ItemId) {
        self.show_saved_toast_made(toast, id, None);
    }

    /// [`show_saved_toast`](Self::show_saved_toast) for a save that also made `list`: Undo
    /// trashes the list with the item.
    pub fn show_saved_toast_made(
        &mut self,
        toast: Toast,
        id: snipdeck_core::ItemId,
        list: Option<snipdeck_core::ListId>,
    ) {
        self.show_toast_now(toast);
        self.undo = Some(Undo {
            seq: self.toast_seq,
            step: None,
            adds: Some(id),
            list,
        });
    }

    /// The toast's ×: the toast goes now, and its Undo with it.
    pub fn toast_dismiss(&mut self) {
        if self.toast.is_some() {
            self.clear_toast();
        }
    }

    /// Takes the toast on screen away with its Undo, then shows the next queued one. Every path
    /// that ends a toast goes through here, so the queue never stalls.
    pub(crate) fn clear_toast(&mut self) {
        self.toast = None;
        self.undo = None;
        self.settings_reset_undo = None;
        self.stack_undo = None;
        self.colour_recents_undo = None;
        // A message that waited behind a guarded error comes before the queued ones.
        if let Some((next, outside)) = self.pending_toast.take() {
            self.show_toast_from(next, outside);
        } else {
            self.show_next_queued();
        }
    }

    /// The toast's Edit button: opens the editor on the item the toast is about and closes the toast.
    pub fn toast_edit(&mut self) -> Vec<Effect> {
        let Some(undo) = self.undo.take() else {
            return Vec::new();
        };
        if self.toast.as_ref().is_none_or(|t| t.seq != undo.seq) {
            return Vec::new();
        }
        let show = matches!(
            self.toast.as_ref().map(|t| &t.toast.message),
            Some(ToastMessage::SavedFromClipboard { .. })
        );
        self.clear_toast();
        match (show, undo.adds) {
            (true, Some(id)) => {
                self.main_reveal_item(id);
                vec![Effect::OpenMainWindow]
            }
            (_, adds) => adds.map(Effect::EditItem).into_iter().collect(),
        }
    }

    /// The toast's button: "Switch" on the sort offer (the list goes to manual order), "Open log" on the crash toast (opens the reports folder and closes
    /// the toast; a folder that cannot be opened says so), "Undo" on any other.
    pub fn toast_action(&mut self) {
        if self
            .toast
            .as_ref()
            .is_some_and(|t| t.toast.message == ToastMessage::CrashedLastTime)
        {
            let opened = self.log_opener.as_ref().is_some_and(|open| open().is_ok());
            if opened {
                self.clear_toast();
            } else {
                self.show_toast(Toast {
                    kind: ToastKind::Danger,
                    message: ToastMessage::CannotOpenLog,
                });
            }
            return;
        }
        if let Some(ToastMessage::SwitchToManual { list }) =
            self.toast.as_ref().map(|t| t.toast.message.clone())
        {
            self.set_list_sort(list, snipdeck_core::Sort::MANUAL);
            return;
        }
        if self
            .toast
            .as_ref()
            .is_some_and(|t| t.toast.message == ToastMessage::SettingsReset)
        {
            // Outside Settings: the host re-applies what the machine needs.
            if let Some((section, _)) = self.undo_settings_reset() {
                self.pending
                    .push(crate::controller::Effect::SettingsRestored(section));
            }
            return;
        }
        if self
            .toast
            .as_ref()
            .is_some_and(|t| t.toast.message == ToastMessage::StackCleared)
        {
            self.undo_clear_stack();
            return;
        }
        if self
            .toast
            .as_ref()
            .is_some_and(|t| t.toast.message == ToastMessage::ColourRecentsCleared)
        {
            self.undo_clear_recent_colours();
            return;
        }
        self.main_undo();
    }

    /// Whether the caller should start the timer chain for toast `seq`: true once per toast,
    /// for whichever window sees it first (the Panel and the Main window share one toast).
    /// `chars` is the length of the words the window shows: a long message is held longer.
    pub fn claim_toast_timer(&mut self, seq: u64, chars: usize) -> bool {
        if self.timer_seq == seq {
            return false;
        }
        self.timer_seq = seq;
        if let Some(active) = self.toast.as_mut().filter(|t| t.seq == seq) {
            active.chars = chars;
        }
        true
    }

    /// Reports the hotkeys that could not be registered: one is worded by why it failed, several
    /// are named together. All of them are kept for the Settings rows ([`Self::hotkey_problem`]);
    /// an empty list (everything registered) forgets the earlier ones.
    pub fn report_hotkey_problems(&mut self, problems: &[crate::host::HotkeyProblem]) {
        self.hotkey_problems = problems.to_vec();
        let message = match problems {
            [] => return,
            [problem] => {
                let chord = problem.chord.clone();
                match problem.failure {
                    crate::host::HotkeyFailure::InUse => ToastMessage::HotkeyInUse { chord },
                    crate::host::HotkeyFailure::OwnAction => {
                        ToastMessage::HotkeyOwnAction { chord }
                    }
                    crate::host::HotkeyFailure::Invalid => ToastMessage::HotkeyInvalid { chord },
                    crate::host::HotkeyFailure::Refused(code) => {
                        ToastMessage::HotkeyRefused { chord, code }
                    }
                    crate::host::HotkeyFailure::Unavailable => {
                        ToastMessage::HotkeyUnavailable { chord }
                    }
                }
            }
            several => ToastMessage::HotkeysFailed {
                chords: several
                    .iter()
                    .map(|p| p.chord.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            },
        };
        self.show_toast(Toast {
            kind: ToastKind::Danger,
            message,
        });
    }

    /// Advances toast `seq` to its next phase. Returns how long to wait before ticking again,
    /// or `None` when the toast is gone or `seq` is not the toast on screen any more.
    pub fn toast_tick(&mut self, seq: u64) -> Option<Duration> {
        let active = self.toast.as_mut().filter(|t| t.seq == seq)?;
        match active.phase {
            ToastPhase::Enter => {
                active.phase = ToastPhase::Hold;
                let chars = active.chars;
                if self.undo.as_ref().is_some_and(|u| u.seq == seq)
                    || matches!(
                        active.toast.message,
                        ToastMessage::SwitchToManual { .. }
                            | ToastMessage::SettingsReset
                            | ToastMessage::StackCleared
                            | ToastMessage::ColourRecentsCleared
                    )
                {
                    Some(hold_for(TOAST_UNDO_HOLD, chars))
                } else if active.toast.kind == ToastKind::Danger {
                    // The first stretch is the guard; the rest of the hold follows it.
                    Some(TOAST_ERROR_GUARD.min(hold_for(TOAST_ERROR_HOLD, chars)))
                } else {
                    Some(hold_for(TOAST_HOLD, chars))
                }
            }
            ToastPhase::Hold if active.guard && !active.hovered => {
                active.guard = false;
                let rest =
                    hold_for(TOAST_ERROR_HOLD, active.chars).saturating_sub(TOAST_ERROR_GUARD);
                if let Some((next, outside)) = self.pending_toast.take() {
                    // The error has had its time: the message that waited takes over.
                    self.show_toast_from(next, outside);
                    return None;
                }
                Some(rest)
            }
            ToastPhase::Hold if active.hovered && active.extended < TOAST_HOVER_RECHECKS => {
                active.extended += 1;
                Some(TOAST_HOVER_RECHECK)
            }
            ToastPhase::Hold
                if !active.hovered && active.extended > 0 && active.extended != u32::MAX =>
            {
                // The pointer left while the hold was extended: a fresh hold, once.
                active.extended = u32::MAX;
                Some(hold_for(
                    if active.toast.kind == ToastKind::Danger {
                        TOAST_ERROR_HOLD
                    } else {
                        TOAST_HOLD
                    },
                    active.chars,
                ))
            }
            ToastPhase::Hold => {
                active.phase = ToastPhase::Exit;
                Some(TOAST_EXIT)
            }
            ToastPhase::Exit => {
                // The next one has its own timer, armed when the windows redraw.
                self.clear_toast();
                None
            }
        }
    }

    /// The pointer entered (`on`) or left the toast, or the Undo button gained or lost focus. A
    /// toast in use stays: its hold is extended while this is on, and runs a fresh hold after.
    pub fn toast_hover(&mut self, on: bool) {
        if let Some(active) = self.toast.as_mut() {
            active.hovered = on;
        }
    }

    /// Logs what a maintenance run did (`SNIPDECK_LOG=1`) and shows its toast when it has one:
    /// a damaged library, or a crash last time. See [`crate::maintenance`].
    pub fn report_maintenance(&mut self, outcome: crate::maintenance::MaintenanceOutcome) {
        crate::trace!("maintenance: {}", outcome.log_line());
        if let Some(toast) = outcome.into_toast() {
            self.show_toast(toast);
        }
    }
}
