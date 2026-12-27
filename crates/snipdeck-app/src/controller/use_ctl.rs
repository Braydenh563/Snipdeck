//! Using an item: the Picker, the template fill form, quick capture, stacks and paste next, and the sensitive clipboard clear.

use std::{cell::Cell, collections::BTreeMap, time::Duration};

use jiff::Timestamp;
use snipdeck_core::{
    ItemId, UseMode, UseOutcome,
    template::{FormatProblem, Lang, Template, transform::Transform},
};
use snipdeck_platform::{
    edit_box::TextMark,
    keys::Erase,
    payload::Payload,
    pipeline::{self, Clipboard, Env, Go, Keyboard, Timing},
    route::{CopyReason, Front, Route, Target},
};

use super::{
    CLIPBOARD_CLEAR_ATTEMPTS, CLIPBOARD_CLEAR_RETRY, ClipboardDigest, Controller, FRONT_LOOK,
    FRONT_WAIT, FillSubmission, Library, PendingClear, REFOCUS_WAIT, StackView, UseResult, failed,
    neutral,
    views::{FillErase, PICKER_DETAIL_CHARS, PickerDetail, PickerView},
};
use crate::{
    capture::{self, Captured},
    fill::FillModel,
    host::{ClipboardText, TargetSource},
    hotkey_health::HotkeyHealth,
    moment_format::{self, MomentChoice, MomentFormat, MomentKind},
    paste_next::{self},
    picker::{PickerModel, Scope},
    selection::{self, Grab},
    settings::HotkeyAction,
    toast::{self, Toast, ToastKind, ToastMessage},
    usecase::{self, Retype, UseError, UseRequest},
};

/// A marked item that left the paste stack because it was deleted.
#[derive(Debug, Clone)]
pub(super) struct LostMark {
    item: ItemId,
    /// The marks that stood before it, first to last.
    before: Vec<ItemId>,
    /// The run had pasted it.
    pasted: bool,
}

/// A stack the person cleared, for the toast's Undo.
pub(super) struct ClearedStack {
    items: Vec<ItemId>,
    lost: Vec<LostMark>,
    /// How many of the items had been pasted.
    next: usize,
}

/// A typed trigger to erase with a paste.
pub(super) struct Erasing<'a> {
    /// How many characters to erase.
    pub(super) chars: usize,
    /// What they are.
    pub(super) mark: Option<TextMark>,
    /// The app the trigger was typed into: the paste only goes while it is still in front.
    pub(super) app: Option<String>,
    /// The window of that app (`0` when unknown): another document of the same app gets nothing.
    pub(super) window: usize,
    /// `false` once a key was typed after the trigger (none for a confirmed fill form, whose own
    /// keystrokes the hook also sees).
    pub(super) fresh: Option<&'a dyn Fn() -> bool>,
    /// What the trigger asks of the text that replaces it.
    pub(super) retype: Retype,
}

/// A plain use that came while a paste was still restoring the clipboard; the tick that ends that
/// paste runs it (see [`Controller::paste_tick`]). Or a use that found its item locked; the unlock
/// it asked for runs it.
#[derive(Debug)]
pub(super) struct QueuedUse {
    item: ItemId,
    mode: UseMode,
    transform: Option<Transform>,
    /// The Target when the user asked for it: the use goes there or nowhere.
    target: Option<Target>,
}

impl QueuedUse {
    /// Whether it was to go into another app.
    pub(super) fn pastes(&self) -> bool {
        self.mode != UseMode::Copy && self.target.is_some()
    }
}

/// The decrypted files of one use of a sensitive Files item.
pub(super) struct SecretFiles {
    /// The number of their folder ([`crate::host::ClipboardText::pasted_files_made`]).
    made: u64,
    /// When they are deleted (the clipboard clear's timer).
    due: Timestamp,
}

/// A paste whose key is out and that waits for its target (see [`Controller::paste_tick`]).
pub(super) struct PendingPaste<C: Clipboard> {
    pending: usecase::Pending<C>,
    route: Route,
    pasted_into: Option<String>,
    /// The Target the paste went to (see [`Controller::aim`]): a template's `{cursor}` keys only
    /// go while it is still in front.
    aimed: Option<Target>,
    /// The "Pasted" toast went up when the keys went out (blind test 3 H1), so the end of the
    /// paste does not show it a second time.
    toasted: bool,
}

/// `payload` as it goes out: a paste into a terminal loses its final line breaks.
fn fit_for(payload: Payload, mode: UseMode, route: &Route, app: Option<&str>) -> Payload {
    if mode != UseMode::Copy && into_terminal(route, app) {
        payload.without_final_breaks(0)
    } else {
        payload
    }
}

/// Whether a paste on `route` into `app` goes to a terminal
/// ([`snipdeck_platform::keys::is_terminal`]).
fn into_terminal(route: &Route, app: Option<&str>) -> bool {
    match (route, app) {
        (Route::Paste { key }, Some(app)) => snipdeck_platform::keys::is_terminal(app, *key),
        _ => false,
    }
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    // ---- Using an item -----------------------------------------------------------------------

    /// Uses `item`: pastes or copies it as `mode` and the Target allow, counts the use and
    /// raises a toast.
    pub fn use_item(&mut self, item: ItemId, mode: UseMode) -> UseResult {
        self.run_use(item, mode, BTreeMap::new(), None)
    }

    /// "Paste as...": pastes `item` as `transform` says, as plain text with the caret at the end.
    /// A template with questions opens its fill form first, as for a plain use.
    pub fn use_item_as(&mut self, item: ItemId, transform: Transform) -> UseResult {
        self.run_use(item, UseMode::Paste, BTreeMap::new(), Some(transform))
    }

    // ---- The Picker --------------------------------------------------------------------------

    /// Opens the Picker over the whole library. The Target is read first, while it still has
    /// the focus: the Picker takes the foreground to type into, and the paste goes back to
    /// the window it came from.
    pub fn open_picker(&mut self) {
        self.picker_revealed = None;
        self.picker_undo_floor = self.history.peek_undo(None).map(|step| step.id);
        self.remember_fill();
        if self.fill.take().is_some() {
            // The Picker replaces an open form; say so rather than drop it silently.
            self.show_toast(neutral(ToastMessage::FormClosed));
        }
        self.fill_erase = None;
        self.on_target_changed();
        match PickerModel::load_cached(&self.store, self.model.board(), &self.index_cache) {
            Ok(picker) => {
                let mut picker = picker
                    .with_list(self.model.list().map(|l| l.id))
                    .with_used_here(&self.used_here());
                // Start where the user left off; "This list" only when the Panel shows one.
                let scope = match self.picker_scope {
                    Scope::List if !picker.has_list() => Scope::All,
                    Scope::Board if self.model.board().is_none() => Scope::All,
                    Scope::Tag if !picker.has_tags() => Scope::All,
                    scope => scope,
                };
                picker.set_tag(self.picker_tag);
                picker.set_scope(scope);
                self.picker = Some(picker);
            }
            Err(_) => self.show_toast(failed()),
        }
    }

    /// What was used in the program the Picker opened over, while that setting is on.
    fn used_here(&self) -> Vec<ItemId> {
        self.model
            .target()
            .filter(|_| self.settings.picker_app_first)
            .map(|t| crate::app_uses::items_for(&self.settings.picker_app_uses, &t.app))
            .unwrap_or_default()
    }

    /// Remembers that `item` was used in the program `app`, for the next Picker opened there.
    /// The settings alone change: nothing else has to be applied again.
    pub(super) fn note_app_use(&mut self, app: &str, item: ItemId) {
        if !self.settings.picker_app_first {
            return;
        }
        crate::app_uses::note(&mut self.settings.picker_app_uses, app, item);
        let now = self.clock.now();
        if let Some(saver) = &mut self.saver {
            saver.changed(&self.settings, now);
        }
    }

    /// Reads the library again for an open Picker after one of its own item keys changed something,
    /// keeping its query, scope and selected row.
    fn refresh_picker(&mut self) {
        let Some(old) = self.picker.take() else {
            return;
        };
        let (query, scope, at) = (old.query().to_owned(), old.scope(), old.selected());
        let (list, tag) = (old.list(), old.tag());
        drop(old);
        let loaded = PickerModel::load_cached(&self.store, self.model.board(), &self.index_cache);
        if let Ok(picker) = loaded {
            let mut picker = picker.with_list(list).with_used_here(&self.used_here());
            picker.set_tag(tag);
            picker.set_scope(scope);
            picker.set_query(&self.store, &query).ok();
            picker.move_selection(isize::try_from(at).unwrap_or(0));
            self.picker = Some(picker);
        }
    }

    /// Ctrl+P in the Picker on result row `index`: pins the item, or unpins it when it is pinned.
    pub fn picker_pin(&mut self, index: usize) {
        let Some(id) = self.picker.as_ref().and_then(|p| p.item_at(index)) else {
            return;
        };
        let pinned = self.store.item(id).is_ok_and(|i| i.pinned);
        self.set_item_pinned(id, !pinned);
        self.refresh_picker();
    }

    /// Ctrl+D in the Picker on result row `index`: a copy of the item right after it.
    pub fn picker_duplicate(&mut self, index: usize) {
        let Some(id) = self.picker.as_ref().and_then(|p| p.item_at(index)) else {
            return;
        };
        self.duplicate(&[id]);
        self.refresh_picker();
    }

    /// Delete in the Picker (with an empty search) on result row `index`: the item goes to the Trash
    /// with an Undo toast.
    pub fn picker_trash(&mut self, index: usize) {
        let Some(id) = self.picker.as_ref().and_then(|p| p.item_at(index)) else {
            return;
        };
        self.trash_items(&[id]);
        self.refresh_picker();
    }

    /// Ctrl+Z in the Picker (with an empty search): takes back the last step made since it opened (a delete, a pin, a
    /// duplicate) and shows the results again (audit round 6, row 50). An older step was made in another window, where
    /// the Picker could not show what changed: it is left alone.
    pub fn picker_undo(&mut self) {
        let here = self
            .history
            .peek_undo(None)
            .is_some_and(|step| Some(step.id) > self.picker_undo_floor);
        if here {
            self.undo();
            self.refresh_picker();
        }
    }

    /// Closes the Picker without using anything (Esc, the hotkey again) and hands the focus
    /// back to the Target.
    pub fn close_picker(&mut self) {
        if self.picker.take().is_some() {
            self.target.refocus();
        }
    }

    /// Closes the Picker because the user clicked another window: that window has the focus
    /// now, so the Target is not refocused (it would take the focus back from where they
    /// clicked).
    pub fn dismiss_picker(&mut self) {
        self.picker = None;
    }

    /// The Picker's empty state "Open Snipdeck": the Picker closes and the Panel shows.
    pub fn picker_open_panel(&mut self) {
        self.picker = None;
        let effects = self.show();
        self.pending.extend(effects);
    }

    /// The Picker, while it is open.
    #[must_use]
    pub fn picker(&self) -> Option<&PickerModel> {
        self.picker.as_ref()
    }

    /// The Picker's search text changed.
    pub fn picker_query(&mut self, query: &str) {
        let Some(picker) = &mut self.picker else {
            return;
        };
        if picker.set_query(&self.store, query).is_err() {
            self.show_toast(failed());
        }
    }

    /// The suggestions for the word at `caret` in the Picker's search `query` (none without a Picker).
    #[must_use]
    pub fn picker_suggestions(
        &self,
        query: &str,
        caret: usize,
    ) -> Vec<crate::search_suggest::Suggestion> {
        self.picker.as_ref().map_or_else(Vec::new, |picker| {
            crate::search_suggest::suggest(query, caret, &picker.suggest_index())
        })
    }

    /// The Picker's scope changed.
    pub fn picker_scope(&mut self, scope: Scope) {
        if let Some(picker) = &mut self.picker {
            picker.set_scope(scope);
            self.picker_scope = scope;
            self.picker_tag = picker.tag();
        }
    }

    /// Holding Space on sensitive result row `index` reveals its text in the Picker; letting go
    /// hides it again. The same rule as the Panel's [`reveal_row`](Self::reveal_row): only a
    /// sensitive row reveals, and only while nothing locks the library.
    pub fn picker_reveal(&mut self, index: usize, on: bool) {
        let id = on
            .then(|| {
                self.picker
                    .as_ref()
                    .and_then(|p| p.rows().into_iter().nth(index))
                    .filter(|r| r.sensitive)
                    .map(|r| r.id)
            })
            .flatten();
        self.picker_revealed = id.filter(|_| self.reveal_allowed());
    }

    /// Ctrl+Tab (`dir` 1) or Ctrl+Shift+Tab (-1) in the Picker's tag scope: the next or previous tag.
    pub fn picker_step_tag(&mut self, dir: isize) {
        if let Some(picker) = &mut self.picker {
            if picker.scope() != Scope::Tag {
                return;
            }
            picker.next_tag(dir);
            self.picker_tag = picker.tag();
        }
    }

    /// F3 in the Picker: opens or closes the preview pane.
    pub fn picker_toggle_detail(&mut self) {
        self.picker_detail = !self.picker_detail;
    }

    /// What the Picker shows now. A sensitive item keeps no preview, so the revealed row gets the
    /// decrypted text, as the Panel's does.
    pub(super) fn picker_view(&self, p: &PickerModel) -> PickerView {
        let mut rows = p.rows();
        let revealed = self
            .picker_revealed
            .and_then(|id| rows.iter().position(|r| r.id == id));
        if let Some(at) = revealed
            && let Ok(Some(text)) = usecase::item_text(&self.store, rows[at].id)
        {
            rows[at].preview = snipdeck_core::Item::preview_of(&text, false);
        }
        PickerView {
            rows,
            revealed,
            scope: p.scope(),
            more: p.more(),
            tag: p.tag_name().to_owned(),
            query: p.query().to_owned(),
            selected: p.selected(),
            footer: self.model.footer(),
            detail: self.picker_detail_view(p),
        }
    }

    /// The preview pane for the selected row: the whole text (cut at `PICKER_DETAIL_CHARS`),
    /// or a mask for a sensitive item. `None` only while the pane is closed: with no row selected
    /// (a search that found nothing) the pane stays, empty, so the window keeps its height.
    pub(super) fn picker_detail_view(&self, picker: &PickerModel) -> Option<PickerDetail> {
        if !self.picker_detail {
            return None;
        }
        let empty = PickerDetail {
            text: String::new(),
            hidden: false,
        };
        let Some(id) = picker.item_at(picker.selected()) else {
            return Some(empty);
        };
        let Ok(item) = self.store.item(id) else {
            return Some(empty);
        };
        if item.sensitive {
            return Some(PickerDetail {
                text: String::new(),
                hidden: true,
            });
        }
        let text = crate::usecase::item_text(&self.store, id)
            .ok()
            .flatten()
            .unwrap_or_default();
        let mut shown: String = text.chars().take(PICKER_DETAIL_CHARS).collect();
        if text.chars().nth(PICKER_DETAIL_CHARS).is_some() {
            shown.push('…');
        }
        Some(PickerDetail {
            text: shown,
            hidden: false,
        })
    }

    /// The Picker's keyboard selection moved by `delta` rows.
    pub fn picker_move(&mut self, delta: isize) {
        if let Some(picker) = &mut self.picker {
            picker.move_selection(delta);
        }
    }

    /// Closes the Picker on result row `index` and returns its item, to be used with
    /// [`use_item`](Self::use_item). The host hides the window between the two calls, so the
    /// paste goes into the Target and not into the Picker.
    pub fn picker_take(&mut self, index: usize) -> Option<ItemId> {
        let item = self.picker.as_ref()?.item_at(index);
        // A row that is not there leaves the Picker open.
        if item.is_some() {
            self.begin_use();
            self.picker = None;
            self.target_held = true;
        }
        item
    }

    /// Where the Target's text caret is on the screen, if it has one. Read it before a window
    /// of ours takes the foreground.
    #[must_use]
    pub fn target_caret(&self) -> Option<snipdeck_platform::route::ScreenRect> {
        self.target.caret()
    }

    /// [`picker_take`](Self::picker_take) for quick-use number `n`.
    pub fn picker_take_number(&mut self, n: u8) -> Option<ItemId> {
        let item = self.picker.as_ref()?.quick_use(n)?;
        self.begin_use();
        self.picker = None;
        self.target_held = true;
        Some(item)
    }

    // ---- The template fill form --------------------------------------------------------------

    /// Opens the fill form for template `item`, to be used with `mode` once it is submitted.
    pub(super) fn open_fill(
        &mut self,
        item: ItemId,
        mode: UseMode,
        transform: Option<Transform>,
        selection: Option<String>,
    ) -> Result<(), UseError> {
        let (title, source) =
            usecase::template_source(&self.store, item)?.ok_or(UseError::NotText)?;
        let template = usecase::parse_template(&self.store, &source)?;
        let locale = usecase::template_locale(&self.settings.language);
        // The form this one takes the place of.
        self.remember_fill();
        self.fill_erase = None;
        self.fill_seq += 1;
        self.prune_answers();
        self.fill = Some(
            FillModel::new(item, mode, title, template, locale)
                .with_formats(usecase::template_formats(&self.settings))
                .with_transform(transform)
                .with_selection(selection)
                .with_last(&self.last_answers),
        );
        Ok(())
    }

    /// What a bare `{date}`, `{time}` or `{datetime}` (by `kind`) writes right now when `format`
    /// is its setting: the live preview Settings > Typing shows beside each choice.
    #[must_use]
    pub fn moment_preview(&self, kind: MomentKind, format: &MomentFormat) -> String {
        moment_format::preview(
            kind,
            format,
            moment_format::sample(&self.tz),
            &self.tz,
            usecase::template_locale(&self.settings.language),
        )
    }

    /// The user picked `choice` for the bare placeholder `kind` (Settings > Typing).
    pub fn set_moment_choice(&mut self, kind: MomentKind, choice: MomentChoice) {
        let lang = Lang::of_tag(&crate::language::effective(&self.settings.language));
        let next = self.settings.moment_format(kind).choose(kind, choice, lang);
        self.update_settings(|s| *s.moment_format_mut(kind) = next);
    }

    /// The user typed `text` as the pattern of the bare placeholder `kind`: saved and chosen
    /// when it is valid.
    ///
    /// # Errors
    ///
    /// What is wrong with `text`; the setting is then left as it was.
    pub fn set_moment_custom(&mut self, kind: MomentKind, text: &str) -> Result<(), FormatProblem> {
        let next = self.settings.moment_format(kind).with_custom(text)?;
        self.update_settings(|s| *s.moment_format_mut(kind) = next);
        Ok(())
    }

    /// The fill form's model, while it is open.
    #[must_use]
    pub fn fill(&self) -> Option<&FillModel> {
        self.fill.as_ref()
    }

    /// The user typed or chose `value` in field `index` of the fill form.
    pub fn fill_changed(&mut self, index: usize, value: &str) {
        if let Some(fill) = &mut self.fill {
            fill.set_value(index, value);
            // Typing the answers is use: the idle lock must not close the form under the user.
            self.note_activity();
        }
    }

    /// The form showed what stops it: a suggestion the user deleted may now be sent empty.
    pub fn fill_marked(&mut self) {
        if let Some(fill) = &mut self.fill {
            fill.mark_emptied();
        }
    }

    /// "Use last answers": the fields not answered yet take the answers their questions were given last.
    /// Returns what changed, by field.
    pub fn use_last_answers(&mut self) -> Vec<(usize, String)> {
        let open = self
            .fill
            .as_ref()
            .is_some_and(|fill| !self.offered_answers(fill).is_empty());
        let answers = match &mut self.fill {
            Some(fill) if open => fill.use_last_answers(),
            _ => Vec::new(),
        };
        self.note_activity();
        answers
    }

    /// A day was picked in the month grid of date field `index`: the field takes it in the
    /// user's date order. Returns the text the field now holds.
    pub fn fill_date_picked(
        &mut self,
        index: usize,
        year: i32,
        month: i32,
        day: i32,
    ) -> Option<String> {
        let text = self.fill.as_mut()?.pick_date(index, year, month, day)?;
        self.note_activity();
        Some(text)
    }

    /// Closes the fill form if it belongs to a sensitive template, as the lock does: the form
    /// holds the decrypted template. Returns whether one was open.
    pub(super) fn close_sensitive_fill(&mut self) -> bool {
        let sensitive = self
            .fill
            .as_ref()
            .is_some_and(|f| self.store.item(f.item()).map_or(true, |i| i.sensitive));
        if sensitive {
            self.fill = None;
            self.fill_erase = None;
        }
        sensitive
    }

    /// Closes the fill form without using the template (Esc, the close button) and hands the
    /// focus back to the Target.
    pub fn cancel_fill(&mut self) {
        self.fill_erase = None;
        if let Some(fill) = self.fill.take() {
            self.queue.withdraw(fill.item());
            self.target.refocus();
        }
    }

    /// The form was submitted with `values`, one per field in order. A required field left
    /// empty keeps the form open and returns `None`; otherwise the form closes and the
    /// result is to be run with [`run_fill`](Self::run_fill) (the host hides the window
    /// first).
    pub fn take_fill(&mut self, values: &[String]) -> Option<FillSubmission> {
        let fill = self.fill.as_mut()?;
        fill.set_values(values);
        if fill.first_missing().is_some() {
            return None;
        }
        self.begin_use();
        let fill = self.fill.as_mut()?;
        let submission = FillSubmission {
            item: fill.item(),
            mode: fill.mode(),
            answers: fill.answers(),
            transform: fill.transform(),
            selection: fill.selection().map(str::to_owned),
            erase: self.fill_erase.take(),
        };
        self.remember_fill();
        self.fill = None;
        Some(submission)
    }

    /// What `fill` offers now: nothing once the template the answers were given to is deleted or made
    /// sensitive, also while the form is open.
    pub(super) fn offered_answers(&self, fill: &FillModel) -> Vec<(usize, String)> {
        if fill
            .offered_from()
            .iter()
            .all(|item| self.store.item(*item).is_ok_and(|i| !i.sensitive))
        {
            fill.last_answers()
        } else {
            Vec::new()
        }
    }

    /// Forgets the answers given to a template that was deleted or made sensitive.
    pub(super) fn prune_answers(&mut self) {
        let store = &self.store;
        self.last_answers
            .retain(|item| store.item(item).is_ok_and(|i| !i.sensitive));
    }

    /// Keeps the open form's answers for "Use last answers", never those of a sensitive template (an item that
    /// cannot be read counts as one).
    pub(super) fn remember_fill(&mut self) {
        if let Some(fill) = &self.fill
            && self.store.item(fill.item()).is_ok_and(|i| !i.sensitive)
        {
            self.last_answers.remember(fill);
            self.prune_answers();
        }
    }

    /// Re-runs the use that stopped for answers, now with them.
    pub fn run_fill(&mut self, submission: FillSubmission) -> UseResult {
        self.selection_for_use = submission.selection;
        let erase = submission.erase.map(|e| Erasing {
            chars: e.chars,
            mark: e.mark,
            app: e.app,
            window: e.window,
            fresh: None,
            retype: e.retype,
        });
        self.target_held = true;
        self.run_use_erasing(
            submission.item,
            submission.mode,
            submission.answers,
            submission.transform,
            erase,
        )
    }

    /// [`take_fill`](Self::take_fill) and [`run_fill`](Self::run_fill) in one. The windows call the two
    /// halves (the second off the UI thread); this is for tests.
    #[cfg(test)]
    pub fn submit_fill(&mut self, values: &[String]) -> UseResult {
        match self.take_fill(values) {
            Some(submission) => self.run_fill(submission),
            None => UseResult::NeedsAnswers,
        }
    }

    // ---- Quick capture and paste next --------------------------------------------------------

    /// The Main window's Save from clipboard: saves the clipboard text at the top of the list the
    /// window has open (the first list of its board, or a new list there when the board has none),
    /// never a list the Panel shows. The item is selected and a toast says so, with Show.
    pub fn quick_capture_main(&mut self) {
        // A paste that is still putting the user's clipboard back would be read as the copy.
        self.drain_paste();
        let clip = self.services.clipboard.read_rich();
        if clip.excluded {
            self.show_toast(neutral(ToastMessage::NothingToSave));
            return;
        }
        let Some(text) = clip.text.as_deref().filter(|t| !t.trim().is_empty()) else {
            self.show_toast(neutral(ToastMessage::NothingToSave));
            return;
        };
        let Some(sensitive) = self.sealed_as_secret(text) else {
            return;
        };
        self.main_fresh();
        let open = self.main.open_list().map(|l| l.id);
        let board = self.main.board();
        let chosen = capture::board_list(
            &mut self.store,
            open,
            board,
            &self.starter.list.clone(),
            self.clock.now(),
        );
        let (destination, made) = match chosen {
            Ok(Some(chosen)) => chosen,
            Ok(None) => {
                self.show_toast(neutral(ToastMessage::NoListToSave));
                return;
            }
            Err(_) => {
                self.show_toast(failed());
                return;
            }
        };
        let kind = crate::paste_create::kind_of_text(text);
        let saved = capture::capture_with(
            &mut self.store,
            &destination,
            Some(text),
            if sensitive {
                (None, None)
            } else {
                (clip.html.as_deref(), clip.rtf.as_deref())
            },
            capture::Shape {
                sensitive,
                ..capture::Shape::plain(kind)
            },
            snipdeck_core::Placement::First,
            self.clock.now(),
        );
        match saved {
            Ok(Captured::Saved { item, list }) => {
                let step = self.record_add(&[item], made.then_some(destination.id));
                if !self.library_changed() {
                    return;
                }
                self.main_reveal_item(item);
                self.show_saved_toast(
                    Toast {
                        kind: ToastKind::Success,
                        message: ToastMessage::SavedFromClipboard { list },
                    },
                    item,
                    step,
                );
            }
            not_saved => {
                if made {
                    // The list made for this save would stay empty with no step to undo it.
                    let now = self.clock.now();
                    let list = snipdeck_store::Trashable::List(destination.id);
                    let _ = self
                        .store
                        .atomically(|b| super::history_ctl::erase(b, list, now));
                    self.refresh_logged("a list made for a save that failed");
                }
                self.show_toast(match not_saved {
                    Ok(Captured::TooLarge) => neutral(ToastMessage::TooLargeToSave),
                    Ok(_) => neutral(ToastMessage::NothingToSave),
                    Err(_) => failed(),
                });
            }
        }
    }

    /// Text dropped on the Panel: saved like a capture, at the top of the list the Panel shows.
    pub fn panel_drop_text(&mut self, text: &str) {
        if let Some(sensitive) = self.sealed_as_secret(text) {
            self.save_shaped(Some(text), None, None, sensitive);
        }
    }

    /// [`Self::quick_add`], answering whether the box may let go of its text: the item was added,
    /// or the editor opened on the text. Not when the save failed or an editor was already open
    /// (it only came to the front: the text is still in the box).
    pub fn quick_add_taken(
        &mut self,
        text: &str,
        title: &str,
        kind: Option<snipdeck_core::ItemKind>,
        sensitive: bool,
        origin: crate::item_editor::Origin,
    ) -> bool {
        let editor_was_open = self.item_editor.is_some();
        let added = self.quick_add(text, title, kind, sensitive, origin);
        added || text.trim().is_empty() || (!editor_was_open && self.item_editor.is_some())
    }

    /// The quick-add box's Create (Enter): saves `text` at the end of the list the Panel shows (or
    /// of the Main window's open list when `main`), named `title` (empty: from its first line), as
    /// `kind` (`None` picks it from the text), and turns Sensitive on when asked. A title the
    /// editor would refuse opens the editor on the draft, with the reason. The new item is selected and a toast says where it went, with
    /// Undo and Edit. Blank text does nothing. Returns whether an item was added.
    pub fn quick_add(
        &mut self,
        text: &str,
        title: &str,
        kind: Option<snipdeck_core::ItemKind>,
        sensitive: bool,
        origin: crate::item_editor::Origin,
    ) -> bool {
        if text.trim().is_empty() {
            return false;
        }
        let Ok(title) = crate::item_editor::check_title(title) else {
            self.open_new_item_with(origin, text, title, kind, sensitive);
            return false;
        };
        let shown = match origin {
            crate::item_editor::Origin::Panel => self.model.list().map(|l| l.id),
            crate::item_editor::Origin::Main => self.main.open_list().map(|l| l.id),
        };
        let destination = match capture::default_list(&self.store, shown) {
            Ok(Some(d)) => d,
            Ok(None) => {
                self.show_toast(neutral(ToastMessage::NoListToSave));
                return false;
            }
            Err(_) => {
                self.show_toast(failed());
                return false;
            }
        };
        // A Sensitive item is sealed as it is stored, never saved plain first. When the library key
        // cannot be opened (a master password is set and the library is locked, or the machine has
        // no key protection) nothing is stored: the editor opens on the text with Sensitive on and
        // says why.
        if sensitive && self.ensure_key(true).is_err() {
            self.open_new_item_with(origin, text, &title, kind, true);
            return false;
        }
        let kind = kind.unwrap_or_else(|| capture::detect_kind(text));
        // A template that cannot be read is not stored: the editor opens on it with the reason (H7).
        if kind == snipdeck_core::ItemKind::Template
            && crate::item_editor::check_template(text, &usecase::StoreSnippets::new(&self.store))
                .is_err()
        {
            self.open_new_item_with(origin, text, &title, Some(kind), sensitive);
            return false;
        }
        let saved = capture::capture_as(
            &mut self.store,
            &destination,
            Some(text),
            &title,
            kind,
            sensitive,
            snipdeck_core::Placement::Last,
            self.clock.now(),
        );
        match saved {
            Ok(Captured::Saved { item, list }) => {
                let step = self.record_add(&[item], None);
                if !self.library_changed() {
                    return true;
                }
                match origin {
                    crate::item_editor::Origin::Panel => self.model.select_item(item),
                    crate::item_editor::Origin::Main => {
                        self.main_fresh();
                        if let Some(at) = self
                            .main
                            .keys()
                            .iter()
                            .position(|k| *k == crate::main_window::Key::Item(item))
                        {
                            self.main.set_cursor(at);
                        }
                    }
                }
                self.show_saved_toast(
                    Toast {
                        kind: ToastKind::Success,
                        message: ToastMessage::Saved { list },
                    },
                    item,
                    step,
                );
                true
            }
            Ok(Captured::Empty) => false,
            Ok(Captured::TooLarge) => {
                self.show_toast(neutral(ToastMessage::TooLargeToSave));
                false
            }
            Err(_) => {
                self.show_toast(failed());
                false
            }
        }
    }

    /// Saves `text` with the HTML and RTF flavours that came with it, as a capture. A Sensitive
    /// item is stored sealed, with no preview and none of the formatted flavours.
    pub(super) fn save_shaped(
        &mut self,
        text: Option<&str>,
        html: Option<&str>,
        rtf: Option<&[u8]>,
        sensitive: bool,
    ) {
        let current = self.model.list().map(|l| l.id);
        // The hotkey pressed in another app never saves into a palette; the Panel's own button
        // saves into the list in front of the user.
        let list = if self.outside {
            capture::outside_list(&self.store, current)
        } else {
            capture::default_list(&self.store, current)
        };
        let toast = match list {
            Ok(Some(list)) => {
                let kind = text.map_or(
                    snipdeck_core::ItemKind::Text,
                    crate::paste_create::kind_of_text,
                );
                // Looked up before the save, so the new copy does not find itself.
                let twin = text
                    .filter(|_| !sensitive)
                    .and_then(|t| crate::duplicate::find_text(&self.store, t));
                let saved = capture::capture_with(
                    &mut self.store,
                    &list,
                    text,
                    if sensitive { (None, None) } else { (html, rtf) },
                    capture::Shape {
                        sensitive,
                        ..capture::Shape::plain(kind)
                    },
                    snipdeck_core::Placement::First,
                    self.clock.now(),
                );
                match saved {
                    Ok(Captured::Saved { item, list }) => {
                        let step = self.record_add(&[item], None);
                        // Saved is saved: a refresh that fails is only logged.
                        self.refresh_logged("a quick save");
                        let toast = Toast {
                            kind: ToastKind::Success,
                            message: match twin {
                                Some(twin) => ToastMessage::SavedAgain {
                                    list,
                                    was_in: twin.list_name,
                                },
                                None => ToastMessage::Saved { list },
                            },
                        };
                        self.show_saved_toast(toast, item, step);
                        return;
                    }
                    Ok(Captured::Empty) => neutral(ToastMessage::NothingToSave),
                    Ok(Captured::TooLarge) => neutral(ToastMessage::TooLargeToSave),
                    Err(_) => failed(),
                }
            }
            Ok(None) => neutral(ToastMessage::NoListToSave),
            Err(_) => failed(),
        };
        self.show_toast(toast);
    }

    /// No stack, or every item of it has been pasted.
    pub(super) fn stack_walk_over(&self) -> bool {
        self.stack.is_empty()
            || self.queue.position_in(paste_next::Source::Stack) >= self.stack.len()
    }

    pub(super) fn stack_view(&self) -> Option<StackView> {
        if self.stack.is_empty() {
            return None;
        }
        let position = self.queue.position_in(paste_next::Source::Stack);
        let next_title = self
            .stack
            .get(position)
            .and_then(|id| self.store.item(*id).ok())
            .map(|i| {
                // The title the list shows: an untitled item is named by its first line (audit 5).
                if i.title.trim().is_empty() {
                    crate::panel::untitled_name(
                        i.kind,
                        i.preview.lines().next().unwrap_or_default(),
                    )
                } else {
                    i.title
                }
            })
            .unwrap_or_default();
        Some(StackView {
            count: self.stack.len(),
            running: position > 0,
            position,
            next_title,
            items: self.stack.clone(),
            chord: self.settings.hotkeys.paste_next.trim().to_owned(),
            back_chord: self.settings.hotkeys.paste_back.trim().to_owned(),
            restart_chord: self.settings.hotkeys.paste_restart.trim().to_owned(),
            chord_failed: matches!(
                self.hotkey_health(HotkeyAction::PasteNext),
                HotkeyHealth::Failed(_)
            ),
        })
    }

    /// Marks `item` for the paste stack, or unmarks it: the marked items are the stack, and Paste
    /// next walks them in marking order. Ignored once the first one has been pasted. The first
    /// mark of a session says which key pastes it.
    pub fn toggle_stack_mark(&mut self, item: ItemId) {
        if self.queue.position_in(paste_next::Source::Stack) > 0 {
            self.show_toast(neutral(ToastMessage::StackRunning));
            return;
        }
        if let Some(at) = self.stack.iter().position(|id| *id == item) {
            self.stack.remove(at);
            if self.stack.is_empty() {
                self.stack_lost.clear();
            }
        } else {
            self.begin_stack();
            self.stack.push(item);
            if !std::mem::replace(&mut self.session.stack_hint_shown, true) {
                self.show_stack_marked();
            }
        }
        // The walk is rebuilt from the marks the next press finds.
        self.queue.reset();
    }

    /// Before a mark: the first one starts a new stack, which takes nothing back from the last.
    fn begin_stack(&mut self) {
        if self.stack.is_empty() {
            self.stack_lost.clear();
        }
    }

    /// Whether items are marked for the paste stack (the palette offers its commands then).
    #[must_use]
    pub fn stack_marked(&self) -> bool {
        !self.stack.is_empty()
    }

    /// "Marked for the paste stack", naming the key that pastes the next item.
    fn show_stack_marked(&mut self) {
        let chord = self.settings.hotkeys.paste_next.trim();
        let chord = (!chord.is_empty()).then(|| chord.to_owned());
        self.show_toast(neutral(ToastMessage::StackMarked { chord }));
    }

    /// Marks `items` for the paste stack (the menu row "Add to paste stack" of the Main window and
    /// the Ctrl+K command): an item already marked stays marked. Refused once the stack walks.
    /// Says what happened every time, because those places show no mark.
    pub fn add_to_stack(&mut self, items: &[ItemId]) {
        if self.queue.position_in(paste_next::Source::Stack) > 0 {
            self.show_toast(neutral(ToastMessage::StackRunning));
            return;
        }
        self.begin_stack();
        for item in items {
            if !self.stack.contains(item) {
                self.stack.push(*item);
            }
        }
        self.session.stack_hint_shown = true;
        self.queue.reset();
        self.show_stack_marked();
    }

    /// Drops the marks and ends the stack, saying nothing (the last paste, a new library). An Undo
    /// of an earlier delete then puts nothing back into it. A person's Clear is [`clear_stack`](Self::clear_stack).
    pub fn end_stack(&mut self) {
        self.stack.clear();
        self.stack_lost.clear();
        self.queue.reset();
    }

    /// The Clear / End stack / Esc of a person: ends the stack like [`end_stack`](Self::end_stack),
    /// then says "Paste stack cleared" with an Undo that brings back the marks and the place in the
    /// walk. Nothing happens when no stack exists.
    pub fn clear_stack(&mut self) {
        if self.stack.is_empty() {
            return;
        }
        let kept = ClearedStack {
            items: self.stack.clone(),
            lost: self.stack_lost.clone(),
            next: self.queue.position_in(paste_next::Source::Stack),
        };
        self.end_stack();
        // At once, not behind an error's guard: a parked toast would drop the Undo it offers.
        self.show_toast_now(neutral(ToastMessage::StackCleared));
        // After the toast: showing a toast drops an older stack's undo.
        self.stack_undo = Some(kept);
    }

    /// The Undo of [`clear_stack`](Self::clear_stack); only while its own toast is on screen.
    pub(super) fn undo_clear_stack(&mut self) {
        let on_screen = self
            .toast
            .as_ref()
            .is_some_and(|t| t.toast.message == ToastMessage::StackCleared);
        let Some(ClearedStack { items, lost, next }) = self.stack_undo.take().filter(|_| on_screen)
        else {
            return;
        };
        // Whatever was marked in the meantime is replaced: the Undo restores one stack.
        self.stack.clone_from(&items);
        self.stack_lost = lost;
        self.queue.resume(paste_next::Source::Stack, items, next);
        // An item trashed since drops out, and the place moves with it.
        self.prune_stack();
        self.clear_toast();
    }

    /// Whether `item` is gone from the library or the Trash holds it (a read that fails for any
    /// other reason leaves it standing: the next press finds out).
    fn item_is_gone(&self, item: ItemId) -> bool {
        matches!(
            self.store.item(item),
            Err(snipdeck_store::Error::NotFound { .. })
        )
    }

    /// Drops the marked items that were deleted, trashed or erased from the stack (and from the
    /// run that walks it), so a gone item cannot be offered again and again. The run keeps its
    /// place; a stack with nothing left ends. What was dropped is remembered for the Undo of the
    /// delete ([`restore_marks`](Self::restore_marks)) until it is back in the library.
    pub(super) fn prune_stack(&mut self) {
        if !self.stack_lost.is_empty() {
            let mut lost = std::mem::take(&mut self.stack_lost);
            lost.retain(|mark| self.item_is_gone(mark.item));
            self.stack_lost = lost;
        }
        if self.stack.is_empty() {
            return;
        }
        let gone: Vec<ItemId> = self
            .stack
            .iter()
            .copied()
            .filter(|id| self.item_is_gone(*id))
            .collect();
        if gone.is_empty() {
            return;
        }
        let next = self.queue.position_in(paste_next::Source::Stack);
        for (at, item) in self.stack.iter().enumerate() {
            if gone.contains(item) {
                self.stack_lost.push(LostMark {
                    item: *item,
                    before: self.stack[..at].to_vec(),
                    pasted: at < next,
                });
            }
        }
        self.stack.retain(|id| !gone.contains(id));
        self.queue.forget(&gone);
        if self.stack.is_empty() {
            self.queue.reset();
        }
    }

    /// The items that left the stack when they were deleted and are still gone: what an Undo or
    /// Redo about to run may bring back.
    pub(super) fn lost_marks(&self) -> Vec<ItemId> {
        self.stack_lost
            .iter()
            .map(|mark| mark.item)
            .filter(|item| self.item_is_gone(*item))
            .collect()
    }

    /// Puts those of `lost` ([`lost_marks`](Self::lost_marks), read before the step ran) that are
    /// in the library again back into the stack, each after the mark it stood after. An item the
    /// run had pasted is not pasted again, and one it had not comes next when the run has passed
    /// its place since: no item is skipped. An item already offered to a paste that is still to
    /// start (a fill form is open) stays the next one.
    pub(super) fn restore_marks(&mut self, lost: &[ItemId]) {
        let (back, still): (Vec<_>, Vec<_>) = std::mem::take(&mut self.stack_lost)
            .into_iter()
            .partition(|mark| lost.contains(&mark.item) && !self.item_is_gone(mark.item));
        self.stack_lost = still;
        let source = paste_next::Source::Stack;
        let mut next = self.queue.position_in(source);
        let offered = usize::from(self.queue.offers(source));
        let mut changed = false;
        for mark in back {
            if self.stack.contains(&mark.item) {
                continue;
            }
            let after = mark
                .before
                .iter()
                .rev()
                .find_map(|id| self.stack.iter().position(|marked| marked == id));
            let mut at = after.map_or(0, |at| at + 1);
            if !mark.pasted {
                at = at.max(next + offered);
            } else if at <= next {
                next += 1;
            }
            self.stack.insert(at, mark.item);
            changed = true;
        }
        if changed {
            self.queue.reorder(source, self.stack.clone(), next);
        }
    }

    /// Paste previous (the stack bar's Back, or its shortcut): the next Paste next pastes again
    /// the item pasted last. At the first item it says so.
    pub fn paste_back(&mut self) {
        self.finish_waiting_use();
        let went = self.queue.back();
        crate::trace!(
            "paste back: {}",
            if went {
                "stepped back"
            } else {
                "at the first item"
            }
        );
        if !went {
            self.show_toast(neutral(ToastMessage::PasteNextAtStart));
        }
    }

    /// Paste from the first (the stack bar's Restart, or its shortcut): the run starts over, and
    /// a stack that was running can be marked again. At the first item it says so.
    pub fn paste_restart(&mut self) {
        self.finish_waiting_use();
        let at_start = self.queue.position() == 0;
        crate::trace!(
            "paste restart: {}",
            if at_start {
                "at the first item"
            } else {
                "restarted"
            }
        );
        if at_start {
            self.show_toast(neutral(ToastMessage::PasteNextAtStart));
        } else {
            self.queue.reset();
            // An item that an Undo brings back into the new run is pasted in it like the others.
            for mark in &mut self.stack_lost {
                mark.pasted = false;
            }
        }
    }

    /// The paste-next hotkey: pastes the next item of the pinned strip (when the board has
    /// pinned items) or of the list the Panel shows. See [`paste_next`].
    ///
    /// An open fill form comes to the front instead, with what was typed in it: another item now
    /// would close it, and the item the form belongs to is not pasted yet.
    pub fn paste_next(&mut self) -> Option<UseResult> {
        if self.fill.is_some() {
            self.fill_raised += 1;
            return None;
        }
        self.finish_waiting_use();
        self.on_target_changed();
        // An item purged since the last refresh must not hold the run's end back.
        self.prune_stack();
        let pinned = self.model.pinned();
        let (source, ids) = match (self.model.board(), self.model.list()) {
            _ if !self.stack.is_empty() => (paste_next::Source::Stack, self.stack.clone()),
            (Some(board), _) if !pinned.is_empty() => (
                paste_next::Source::Pinned(board),
                pinned.iter().map(|r| r.id).collect::<Vec<_>>(),
            ),
            (_, Some(list)) => (
                paste_next::Source::List(list.id),
                self.model.list_item_ids(),
            ),
            _ => {
                self.show_toast(neutral(ToastMessage::NothingToPasteNext));
                return None;
            }
        };
        crate::trace!(
            "paste next: {} item(s) in the {}, run at {}, target {}",
            ids.len(),
            match source {
                paste_next::Source::Stack => "stack",
                paste_next::Source::Pinned(_) => "pinned strip",
                paste_next::Source::List(_) => "list",
            },
            self.queue.position_in(source),
            if self.model.target().is_some() {
                "set"
            } else {
                "none"
            },
        );
        let mut next = self.queue.peek(source, || ids);
        // A walk of a list or the pinned strip copied its order when it began: an item deleted
        // since is passed over, not offered again at every press.
        while let paste_next::Next::Item(item) = next
            && self.item_is_gone(item)
        {
            self.queue.forget(&[item]);
            next = self.queue.peek(source, Vec::new);
        }
        match next {
            paste_next::Next::Item(item) => {
                // The run walks on when the paste starts (`start_waiting_paste`), not before.
                let used = self.use_item(item, UseMode::Paste);
                crate::trace!("paste next: {item:?} -> {used:?}");
                Some(used)
            }
            paste_next::Next::Empty => {
                self.show_toast(neutral(ToastMessage::NothingToPasteNext));
                None
            }
            paste_next::Next::Finished => {
                self.end_stack();
                self.show_toast(neutral(ToastMessage::PasteNextFinished));
                None
            }
        }
    }

    /// Aims a use that would paste: brings the Target the model holds to the front and returns it.
    /// Every key sent for the use then asks [`in_front`] about it first. When it cannot be
    /// brought there, `route` becomes a copy, reported as [`CopyReason::TargetGone`]: keys sent
    /// blindly would land in whatever window is in front.
    ///
    /// `erase` is a typed code to erase: it stands in the window it was typed into, so a user who
    /// has been in another one since gets a copy and no Backspaces.
    fn aim(
        &mut self,
        mode: UseMode,
        route: &mut Route,
        erase: Option<&Erasing<'_>>,
    ) -> Option<Target> {
        if mode == UseMode::Copy || !matches!(route, Route::Paste { .. }) {
            return None;
        }
        let same_place = erase.is_none_or(|e| {
            self.target
                .current()
                .is_some_and(|t| Some(t.app) == e.app && t.window == e.window)
        });
        let aimed = self
            .model
            .target()
            .cloned()
            .filter(|t| same_place && self.bring_to_front(t));
        if aimed.is_none() {
            *route = Route::Copy(CopyReason::TargetGone);
        }
        aimed
    }

    /// Makes `target` the window in front and says whether it is. A switch waits for the focused
    /// control to come back ([`REFOCUS_WAIT`]); a Target already in front needs no wait. Windows
    /// answers a switch before it has happened, so a Target not there yet is given up to
    /// [`FRONT_WAIT`] to arrive.
    fn bring_to_front(&mut self, target: &Target) -> bool {
        let brought = self.target.refocus_to(target);
        if brought.must_wait() {
            self.services.timing.sleep(REFOCUS_WAIT);
        }
        let mut waited = Duration::ZERO;
        loop {
            match self.target.front(target) {
                Front::Aimed => break,
                // Refused, and another window is there to stay.
                Front::Own | Front::Other if !brought.ok() => return false,
                _ if waited >= FRONT_WAIT => return false,
                _ => {}
            }
            self.services.timing.sleep(FRONT_LOOK);
            waited += FRONT_LOOK;
        }
        if !waited.is_zero() {
            // It has only just arrived.
            self.services.timing.sleep(REFOCUS_WAIT);
        }
        true
    }

    /// Pastes (or copies) `payload`, which belongs to no item: a symbol, a colour, a recent copy.
    /// Returns the outcome with the route it took and the app it was meant for, for the toast.
    pub(super) fn use_loose(
        &mut self,
        payload: &Payload,
        mode: UseMode,
    ) -> (Result<UseOutcome, pipeline::Error>, Route, Option<String>) {
        // A paste still putting the user's clipboard back would be snapshotted as theirs.
        self.begin_use();
        self.target_for_use(mode, false);
        let (mut route, pasted_into) = self.route_now();
        let aimed = self.aim(mode, &mut route, None);
        // Only once the window is aimed at: a copy instead keeps the text as it is.
        let payload = fit_for(payload.clone(), mode, &route, pasted_into.as_deref());
        let target = &self.target;
        let proceed = || {
            if in_front(target.as_ref(), aimed.as_ref()) {
                Go::Send
            } else {
                Go::CopyInstead
            }
        };
        let mut env = Env {
            clipboard: &mut self.services.clipboard,
            keyboard: &mut self.services.keyboard,
            timing: &mut self.services.timing,
        };
        let used = pipeline::use_item_erasing(&mut env, &payload, mode, &route, 0, &proceed);
        (used, route, pasted_into)
    }

    /// Whether a paste is still waiting for its target (the host runs
    /// [`paste_tick`](Self::paste_tick) every [`PASTE_TICK`](super::PASTE_TICK) while so).
    #[must_use]
    pub fn paste_pending(&self) -> bool {
        self.paste.is_some() || self.grab_pending()
    }

    /// Sets what runs when a paste starts waiting for its target. The host arms the polling
    /// timer there; it must not borrow the controller before the call returns.
    pub fn set_on_paste_waiting(&mut self, wake: std::rc::Rc<dyn Fn()>) {
        self.on_paste_waiting = Some(wake);
    }

    /// Whether the caller should start the timer chain that polls the waiting paste: true once
    /// per paste, until [`paste_timer_next`](Self::paste_timer_next) ends the chain.
    pub fn claim_paste_timer(&mut self) -> bool {
        if !self.paste_pending() || self.paste_timer {
            return false;
        }
        self.paste_timer = true;
        true
    }

    /// One tick of the chain: looks at the paste and says whether to tick again.
    pub fn paste_timer_next(&mut self) -> bool {
        self.paste_tick();
        self.grab_tick();
        self.paste_timer = self.paste_pending();
        self.paste_timer
    }

    /// Whether a tick since the last call finished a paste or a grab: the windows are redrawn then, though the
    /// chain may go on (a grab that found nothing selected holds the chain for its grace).
    pub fn take_tick_changed(&mut self) -> bool {
        std::mem::take(&mut self.tick_changed)
    }

    /// One look at the waiting paste, without sleeping: when it is over, the toast, the
    /// clipboard bookkeeping and the refresh happen now.
    pub fn paste_tick(&mut self) {
        let Some(mut waiting) = self.paste.take() else {
            return;
        };
        let target = &self.target;
        let aimed = waiting.aimed.as_ref();
        let polled = waiting.pending.poll_watched(
            &mut self.store,
            &mut self.services.clipboard,
            &mut self.services.keyboard,
            &mut self.services.timing,
            &|| in_front(target.as_ref(), aimed),
        );
        match polled {
            Some(used) => {
                self.tick_changed = true;
                self.finish_use(
                    waiting.pending.item(),
                    &waiting.route,
                    waiting.pasted_into.as_deref(),
                    &used,
                    waiting.toasted,
                );
                self.start_queued_use();
            }
            None => self.paste = Some(waiting),
        }
    }

    /// Lets a use that waits for the paste before it go first. The run ("Paste next", Back,
    /// Restart) moves from where that use leaves it.
    fn finish_waiting_use(&mut self) {
        if self.next_use.is_some() {
            self.drain_paste();
        }
    }

    /// Runs the use that waited for the paste that just ended.
    fn start_queued_use(&mut self) {
        if let Some(queued) = self.next_use.take() {
            self.run_queued(queued);
        }
    }

    /// Whether `queued` would put what is on the clipboard now into its text.
    pub(super) fn reads_clipboard(&self, queued: &QueuedUse) -> bool {
        self.template_of(queued.item)
            .is_some_and(|t| t.uses_clipboard())
    }

    /// `item` as a template with its snippets put in, or `None` when it is not one that can be
    /// read.
    fn template_of(&self, item: ItemId) -> Option<Template> {
        let (_, src) = usecase::template_source(&self.store, item).ok()??;
        usecase::parse_template(&self.store, &src).ok()
    }

    /// Gives another window in front of `target` up to [`FRONT_WAIT`] to go: the Windows Hello
    /// prompt that unlocked the library is one, and closes a moment after its answer.
    fn other_window_stays(&mut self, target: &Target) -> bool {
        let mut waited = Duration::ZERO;
        while self.target.front(target) == Front::Other {
            if waited >= FRONT_WAIT {
                return true;
            }
            self.services.timing.sleep(FRONT_LOOK);
            waited += FRONT_LOOK;
        }
        false
    }

    /// Runs a use that had to wait, into the Target it was asked for over. When another window has
    /// come to the front since, the user is told and nothing else happens: they have moved on, and
    /// neither window may be typed into or taken away from them.
    pub(super) fn run_queued(&mut self, queued: QueuedUse) {
        // Deleted, or from a library since left, while it waited: nothing to paste.
        if self.item_is_gone(queued.item) {
            return;
        }
        if queued.mode == UseMode::Copy {
            self.run_use(queued.item, queued.mode, BTreeMap::new(), queued.transform);
            return;
        }
        let now = self.model.target().cloned();
        self.model.set_target(queued.target.clone());
        if matches!(self.model.route(), Route::Paste { .. })
            && queued.target.is_some_and(|t| self.other_window_stays(&t))
        {
            crate::trace!(
                "queued use of {:?}: another window is in front",
                queued.item
            );
            self.show_toast(neutral(ToastMessage::NotPastedWindowChanged));
        } else {
            self.target_held = true;
            let result = self.run_use(queued.item, queued.mode, BTreeMap::new(), queued.transform);
            crate::trace!("queued use of {:?} -> {result:?}", queued.item);
            if result == UseResult::NeedsAnswers {
                // The form pastes into the Target held now.
                return;
            }
        }
        // The Picker may have opened meanwhile, over another Target.
        self.model.set_target(now);
    }

    /// Holds a use of `item` until the paste in flight ends (see [`Self::can_queue_use`]).
    fn queue_use(
        &mut self,
        item: ItemId,
        mode: UseMode,
        transform: Option<Transform>,
    ) -> UseResult {
        self.target_for_use(mode, false);
        self.next_use = Some(QueuedUse {
            item,
            mode,
            transform,
            target: self.model.target().cloned(),
        });
        UseResult::Queued(mode)
    }

    /// Whether a use of `item` may wait for the paste in progress instead of waiting for it here:
    /// nothing else waits, the slot is free, and the item is plain (a template may need answers,
    /// which open a window, not on a tick).
    fn can_queue_use(&self, item: ItemId) -> bool {
        self.paste.is_some()
            && self.grab.is_none()
            && self.next_use.is_none()
            && matches!(usecase::template_source(&self.store, item), Ok(None))
    }

    /// Starts a use: a waiting paste is run to its end first (two pastes would share one
    /// clipboard). That ends at most [`RESTORE_DELAY`](snipdeck_platform::pipeline::RESTORE_DELAY)
    /// after its key, so a quick second click waits briefly and is never turned away. A use that
    /// starts forgets the last one's length.
    pub(super) fn begin_use(&mut self) {
        self.drain_paste();
        self.last_inserted = None;
    }

    /// Runs a waiting paste to its end now (a new use must not start over it: two pastes would
    /// share one clipboard).
    pub fn drain_paste(&mut self) {
        while self.paste.is_some() || self.grab.is_some() {
            self.paste_tick();
            self.grab_tick();
            if self.paste.is_some() || self.grab.is_some() {
                self.services.timing.sleep(super::PASTE_TICK);
            }
        }
    }

    /// The key is out and the rest waits for the Target: the toast goes up now, not when the Target
    /// has taken the data (a slow Target left it for the next paste to show; blind test 3 H1).
    fn start_waiting_paste(
        &mut self,
        item: ItemId,
        pending: usecase::Pending<C>,
        route: Route,
        pasted_into: Option<String>,
        aimed: Option<Target>,
    ) -> UseResult {
        // "Paste next" walks on as soon as the key is out, not when the tail ends.
        self.queue.used(item);
        self.last_inserted = pending.inserted();
        let shown = self.paste_toast(item, UseOutcome::Pasted, &route, pasted_into.as_deref());
        self.show_toast(shown);
        self.paste = Some(PendingPaste {
            pending,
            route,
            pasted_into,
            aimed,
            toasted: true,
        });
        if let Some(wake) = &self.on_paste_waiting {
            wake();
        }
        UseResult::Done(UseOutcome::Pasted)
    }

    /// The toast for a use that ended `outcome`. Blind test 2 M14: it says what went in, not only
    /// where.
    fn paste_toast(
        &self,
        item: ItemId,
        outcome: UseOutcome,
        route: &Route,
        pasted_into: Option<&str>,
    ) -> Toast {
        let mut shown = toast::after_use(outcome, route, pasted_into);
        if let toast::ToastMessage::Pasted { item: name, .. } = &mut shown.message
            && let Ok(used) = self.store.item(item)
        {
            *name = toast::item_name(&used.title, &used.preview);
        }
        shown
    }

    /// The use is over: counts it, schedules the clipboard clear, toasts and refreshes.
    fn finish_use(
        &mut self,
        item: ItemId,
        route: &Route,
        pasted_into: Option<&str>,
        used: &usecase::Used,
        toasted: bool,
    ) {
        if let Some(line) = used.count_failed_line() {
            crate::trace!("{line}");
        }
        self.note_activity();
        self.index_cache.note_use(item);
        // A copy asked for goes nowhere yet; a paste that fell back to a copy was meant for here.
        if used.outcome != UseOutcome::Copied
            && let Some(app) = pasted_into
        {
            self.note_app_use(app, item);
        }
        self.schedule_clipboard_clear(item, used.outcome);
        if !(toasted && used.outcome == UseOutcome::Pasted) {
            let shown = self.paste_toast(item, used.outcome, route, pasted_into);
            self.show_toast(shown);
        }
        // The paste worked: a refresh that fails must not turn that into "failed".
        self.refresh_logged("a paste");
    }

    pub(super) fn run_use(
        &mut self,
        item: ItemId,
        mode: UseMode,
        answers: BTreeMap<String, String>,
        transform: Option<Transform>,
    ) -> UseResult {
        self.run_use_erasing(item, mode, answers, transform, None)
    }

    /// What a template reads from outside before it is rendered: the selection (read first, while
    /// the Target still has the focus, since the fill form takes it, and before the clipboard is
    /// read, since the copy puts the user's clipboard back), the clipboard text (only a template
    /// that says `{clipboard}` reads what the user copied, A22) and the clipboard history (only
    /// one that names a position beyond the first).
    fn read_use_inputs(
        &mut self,
        template: Option<&Template>,
        mode: UseMode,
        route: &Route,
        pasted_into: Option<&str>,
        aimed: Option<&Target>,
        first_pass: bool,
    ) -> (Option<String>, Option<String>, Vec<String>) {
        let mut selection = self.selection_for_use.take();
        if selection.is_none()
            && first_pass
            && mode != UseMode::Copy
            && template.is_some_and(Template::uses_selection)
            && selection::copy_is_safe(route, pasted_into)
        {
            let mut env = Env {
                clipboard: &mut self.services.clipboard,
                keyboard: &mut self.services.keyboard,
                timing: &mut self.services.timing,
            };
            // The copy of the selection is the app's own: the Recent listener must not store it.
            if let Some(gate) = &self.recent_gate {
                gate.set(false);
            }
            let target = &self.target;
            let grab = selection::capture(&mut env, &|| in_front(target.as_ref(), aimed));
            self.sync_recent_gate();
            selection = match grab {
                Grab::Selection(clip) => clip.text.filter(|t| !t.is_empty()),
                Grab::NotPutBack => {
                    self.clipboard_lost = true;
                    None
                }
                Grab::Excluded | Grab::NoAnswer | Grab::Unavailable => None,
            };
        }
        let clipboard_text = if template.is_some_and(Template::uses_clipboard) {
            self.services.clipboard.read_text()
        } else {
            None
        };
        let clipboard_history = if template.is_some_and(|t| t.max_clipboard_position() > 1) {
            self.services.clipboard.read_history()
        } else {
            Vec::new()
        };
        (selection, clipboard_text, clipboard_history)
    }

    /// Reads the Target for a use that starts now (a click, a hotkey). A copy goes nowhere, so it
    /// leaves the Target as it was: after the eyedropper's overlay the window in front is not
    /// where the user was. Neither does a use from the Picker or a fill form (`target_held`):
    /// those took the foreground, and the paste goes back to the window they opened over.
    /// Nor a typed trigger (`typed`), which read the Target when it matched.
    pub(super) fn target_for_use(&mut self, mode: UseMode, typed: bool) {
        let held = std::mem::take(&mut self.target_held);
        if !held && !typed && mode != UseMode::Copy {
            self.on_target_changed();
        }
    }

    /// Where a use goes, and the app it would paste into, from the Target the model holds.
    ///
    /// Callers that act on a click read the Target first
    /// ([`on_target_changed`](Self::on_target_changed)): the model is only told when the
    /// foreground *window* changes, and the focus inside that window (a click into its text, an
    /// app that sets its focus a moment after it comes to the front) changes without one.
    pub(super) fn route_now(&self) -> (Route, Option<String>) {
        (
            self.model.route(),
            self.model.target().map(|t| t.app.clone()),
        )
    }

    /// [`run_use`](Self::run_use) that also erases a typed trigger: with the paste key, in one
    /// injection, and only if the user has not typed on or changed window by then. A template
    /// that needs answers erases nothing yet: the erase waits for the confirmed form.
    pub(super) fn run_use_erasing(
        &mut self,
        item: ItemId,
        mode: UseMode,
        answers: BTreeMap<String, String>,
        transform: Option<Transform>,
        erase: Option<Erasing<'_>>,
    ) -> UseResult {
        let result = self.run_use_now(item, mode, answers, transform, erase);
        if std::mem::take(&mut self.clipboard_lost) {
            self.queue_toast(neutral(ToastMessage::ClipboardNotPutBack));
        }
        result
    }

    fn run_use_now(
        &mut self,
        item: ItemId,
        mode: UseMode,
        answers: BTreeMap<String, String>,
        transform: Option<Transform>,
        erase: Option<Erasing<'_>>,
    ) -> UseResult {
        // A use inside the restore window of the last paste waits for its tick, not on this thread.
        if erase.is_none() && answers.is_empty() && self.can_queue_use(item) {
            return self.queue_use(item, mode, transform);
        }
        self.begin_use();
        let trigger = erase.as_ref().map_or_else(Erase::default, |e| {
            Erase::in_app(e.chars, e.mark, e.app.as_deref())
        });
        // A typed trigger read the Target when it matched; the keys it erases go to that one.
        self.target_for_use(mode, erase.is_some());
        let (mut route, pasted_into) = self.route_now();
        let aimed = self.aim(mode, &mut route, erase.as_ref());
        // Nobody asked for a copy by typing a code: it stays as typed.
        let typed = erase.as_ref().is_some_and(|e| e.fresh.is_some());
        if typed && route == Route::Copy(CopyReason::TargetGone) {
            return UseResult::Cancelled;
        }
        let template = self.template_of(item);
        let (selection, clipboard_text, clipboard_history) = self.read_use_inputs(
            template.as_ref(),
            mode,
            &route,
            pasted_into.as_deref(),
            aimed.as_ref(),
            answers.is_empty(),
        );
        let request = UseRequest {
            item,
            mode,
            route: route.clone(),
            terminal: into_terminal(&route, pasted_into.as_deref()),
            now: self.clock.now(),
            answers,
            transform,
            uuids: None,
            erase: trigger,
            retype: erase.as_ref().map_or_else(Retype::default, |e| e.retype),
            clipboard_text,
            clipboard_history,
            selection: selection.clone(),
            tz: self.tz.clone(),
            locale: usecase::template_locale(&self.settings.language),
            formats: usecase::template_formats(&self.settings),
        };
        let sequence_before = self.services.clipboard.written_sequence();
        let mut env = Env {
            clipboard: &mut self.services.clipboard,
            keyboard: &mut self.services.keyboard,
            timing: &mut self.services.timing,
        };
        // Asked right before every send (audit A2-14): the Target in front, and for the first keys
        // of a typed trigger no key typed since.
        let target = &self.target;
        let in_front = || in_front(target.as_ref(), aimed.as_ref());
        let fresh = erase.as_ref().and_then(|e| e.fresh);
        let proceed = || match fresh {
            Some(fresh) => Go::for_typed(fresh, in_front),
            None if in_front() => Go::Send,
            None => Go::CopyInstead,
        };
        // `in_front` is asked only once the first keys are out: part of the item is in the Target.
        let part_sent = Cell::new(false);
        let later = || {
            part_sent.set(true);
            in_front()
        };
        let watch = usecase::Watch {
            proceed: &proceed,
            in_front: &later,
        };
        match usecase::begin_use_watched(&mut self.store, &mut env, &request, watch) {
            Ok(usecase::Started::Done(used)) => {
                // A template stopped part-way is not offered again: its first pieces would be
                // sent twice, and the toast says the rest is on the clipboard.
                if part_sent.get() || walk_moves_on(used.outcome, &route) {
                    self.queue.used(item);
                }
                self.last_inserted = used.inserted;
                self.finish_use(item, &route, pasted_into.as_deref(), &used, false);
                UseResult::Done(used.outcome)
            }
            // The key is out: the rest is polled by `paste_tick`. The caller sees the paste as
            // done (it was sent); the toast waits for the real end.
            Ok(usecase::Started::Waiting(pending)) => {
                self.start_waiting_paste(item, pending, route, pasted_into, aimed)
            }
            Err(_) if part_sent.get() => self.use_cut_off(item, sequence_before),
            Err(error) => {
                // A copy that failed part-way may still have left a sensitive text there. When it
                // did not, the plaintext copies of a sensitive Files item still have to go.
                let outcome = if self.left_behind(sequence_before) {
                    UseOutcome::PastedNotRestored
                } else {
                    UseOutcome::Pasted
                };
                self.schedule_clipboard_clear(item, outcome);
                self.use_stopped(&request, selection, erase, error)
            }
        }
    }

    /// Whether what this use wrote is still on the clipboard. `sequence_before` is the number of
    /// the latest write before it.
    fn left_behind(&mut self, sequence_before: Option<u32>) -> bool {
        let written = self.services.clipboard.written_sequence();
        // A number that cannot be read: a clear is safe, it asks for the exact number of our write.
        written != sequence_before
            && self
                .services
                .clipboard
                .sequence_number()
                .is_none_or(|now| Some(now) == written)
    }

    /// The clipboard failed after part of template `item` was sent. It is not offered again (its
    /// start would be sent twice), and a sensitive part left on the clipboard is cleared. Mostly
    /// the user's own clipboard is back by then: a clear that waits for that one stays as it is.
    fn use_cut_off(&mut self, item: ItemId, sequence_before: Option<u32>) -> UseResult {
        self.queue.used(item);
        let outcome = if self.left_behind(sequence_before) {
            UseOutcome::PastedNotRestored
        } else {
            UseOutcome::Pasted
        };
        self.schedule_clipboard_clear(item, outcome);
        self.show_toast(neutral(ToastMessage::PastedPartly));
        UseResult::Failed
    }

    /// The use of `request` ended in `error`: called off, waiting for a form's answers, or failed.
    fn use_stopped(
        &mut self,
        request: &UseRequest,
        selection: Option<String>,
        erase: Option<Erasing<'_>>,
        error: UseError,
    ) -> UseResult {
        let (item, mode, transform) = (request.item, request.mode, request.transform);
        match error {
            UseError::Platform(snipdeck_platform::pipeline::Error::Superseded) => {
                // The clipboard is back as it was, but a sensitive Files item already wrote its
                // plaintext copies: they go on the timer too (`Pasted` arms no clipboard clear).
                self.schedule_clipboard_clear(item, UseOutcome::Pasted);
                UseResult::Cancelled
            }
            // The paste was called off but the item is still on the clipboard: it is cleared
            // like a copy would be.
            UseError::Platform(snipdeck_platform::pipeline::Error::SupersededLeft) => {
                self.schedule_clipboard_clear(item, UseOutcome::PastedNotRestored);
                UseResult::Cancelled
            }
            UseError::NeedsAnswers(_) => {
                match self.open_fill(item, mode, transform, selection) {
                    Ok(()) => {
                        // The typed code goes when the form is confirmed, not before.
                        self.fill_erase = erase.filter(|e| e.chars > 0).map(|e| FillErase {
                            chars: e.chars,
                            mark: e.mark,
                            app: e.app,
                            window: e.window,
                            retype: e.retype,
                        });
                        UseResult::NeedsAnswers
                    }
                    Err(error) => {
                        self.show_toast(toast::after_error(&error));
                        UseResult::Failed
                    }
                }
            }
            error => {
                let toast = toast::after_error(&error);
                let locked = toast.message == ToastMessage::Locked;
                self.show_toast(toast);
                // A typed trigger is not kept: the user has typed on by then. Nor are answers.
                if locked && erase.is_none() && request.answers.is_empty() {
                    self.finish_after_unlock(QueuedUse {
                        item,
                        mode,
                        transform,
                        target: self.model.target().cloned(),
                    });
                }
                UseResult::Failed
            }
        }
    }

    /// After a copy of a sensitive item, remembers its content on the clipboard to be cleared
    /// `clipboard_clear_secs` from now (at least 5 seconds: there is no "never"). A paste that restored the user's own
    /// clipboard leaves nothing to clear; one whose snapshot or restore failed
    /// ([`UseOutcome::PastedNotRestored`]) leaves the item there, so it is cleared like a copy.
    pub(super) fn schedule_clipboard_clear(&mut self, item: ItemId, outcome: UseOutcome) {
        let life = Duration::from_secs(u64::from(self.settings.clipboard_clear_secs));
        // The plaintext copies go on the same timer as the clipboard, with or without a master
        // password; the clipboard's own clear below may not apply (a paste that restored it).
        // Each use has its own time: a later one neither postpones the delete of the files before
        // it nor loses its own, which may be on the clipboard, to their time.
        let made = self.services.clipboard.pasted_files_made();
        if self.secret_files.last().is_none_or(|last| last.made < made)
            && self
                .store
                .item(item)
                // An item deleted while its paste waited may have been one.
                .map_or(true, |i| {
                    i.sensitive && i.kind == snipdeck_core::ItemKind::File
                })
        {
            let now = self.clock.now();
            let due = now.checked_add(life).unwrap_or(now);
            self.secret_files.push(SecretFiles { made, due });
        }
        if matches!(outcome, UseOutcome::Pasted)
            || !self.store.item(item).is_ok_and(|i| i.sensitive)
        {
            return;
        }
        self.arm_clipboard_clear(life);
    }

    /// Remembers what our latest write left on the clipboard, to be cleared `life` from now.
    fn arm_clipboard_clear(&mut self, life: Duration) {
        let Ok(due) = self.clock.now().checked_add(life) else {
            return;
        };
        // The sequence number right after OUR write, not now: anything that changed the
        // clipboard in between must not be mistaken for our content (A7).
        let sequence = self.services.clipboard.written_sequence();
        // The text is hashed only while the clipboard is still as our write left it. After a
        // restore (even a partial one) it holds the user's text, which must never be matched,
        // and so never wiped.
        let now = self.services.clipboard.sequence_number();
        let untouched = sequence.is_some() && now == sequence;
        // Our content is gone and an earlier sensitive copy is back in its place: that one's
        // clear stays.
        if !untouched
            && now.is_some()
            && self
                .clipboard_clears
                .iter()
                .filter_map(|p| p.sequence)
                .any(|earlier| Some(self.services.clipboard.sequence_now_of(earlier)) == now)
        {
            return;
        }
        let digest = if untouched {
            self.services
                .clipboard
                .read_text()
                .map(|text| ClipboardDigest::of(&text))
        } else {
            None
        };
        // An earlier copy is known to be gone, unless the clipboard cannot be read.
        if now.is_some() {
            self.clipboard_clears.clear();
        }
        if digest.is_some() || sequence.is_some() {
            self.clipboard_clears.push(PendingClear {
                due,
                digest,
                sequence,
                attempts: 0,
            });
        }
    }

    /// Copies the selected part of a sensitive field to the clipboard (a field of a sensitive
    /// item or template; the field's own copy would write with no markers and never clear).
    /// `start` and `end` are byte offsets into `text`, in either order. The copy carries the
    /// privacy markers and is cleared like a sensitive item's copy. Returns whether it copied.
    pub fn copy_private_selection(&mut self, text: &str, start: i32, end: i32) -> bool {
        let Some(range) = selection_range(text, start, end) else {
            return false;
        };
        let Some(payload) =
            snipdeck_platform::payload::Payload::new(vec![snipdeck_platform::payload::Data::Text(
                text[range].to_owned(),
            )])
        else {
            return false;
        };
        if self
            .services
            .clipboard
            .write_persistent(&payload.private())
            .is_err()
        {
            self.show_toast(failed());
            return false;
        }
        let life = Duration::from_secs(u64::from(self.settings.clipboard_clear_secs));
        self.arm_clipboard_clear(life);
        true
    }

    /// [`copy_private_selection`](Self::copy_private_selection), then the text without the
    /// selection (what the field shows after a cut). `None` when nothing was cut.
    pub fn cut_private_selection(&mut self, text: &str, start: i32, end: i32) -> Option<String> {
        let range = selection_range(text, start, end)?;
        if !self.copy_private_selection(text, start, end) {
            return None;
        }
        let mut rest = String::with_capacity(text.len() - range.len());
        rest.push_str(&text[..range.start]);
        rest.push_str(&text[range.end..]);
        Some(rest)
    }

    /// How long until the clipboard is to be cleared of a copied sensitive item, if one waits.
    /// The host arms a timer for this and then calls
    /// [`clear_clipboard_if_due`](Self::clear_clipboard_if_due).
    #[must_use]
    pub fn clipboard_clear_wait(&self) -> Option<Duration> {
        let clears = self.clipboard_clears.iter().map(|p| p.due);
        let due = clears
            .chain(self.secret_files.iter().map(|f| f.due))
            .min()?;
        Some(Duration::try_from(due.duration_since(self.clock.now())).unwrap_or_default())
    }

    /// Clears the clipboard if the wait is over and it still holds the copied text.
    pub fn clear_clipboard_if_due(&mut self) {
        self.clear_clipboard(false);
        let now = self.clock.now();
        let due = self.secret_files.iter().filter(|f| now >= f.due);
        if let Some(made) = due.map(|f| f.made).max() {
            self.forget_secret_files(made);
        }
    }

    /// Clears a pending sensitive copy now, whatever its due time (the app is quitting, and the
    /// timer that would have done it dies with the event loop). A clipboard that someone else
    /// has written to since is left alone, as for the timed clear.
    pub fn clear_pending_clipboard_now(&mut self) {
        // A paste still waiting for its target holds the user's clipboard aside (a sensitive item
        // is on it): it ends first, so the restore is not lost with the event loop.
        self.drain_paste();
        self.clear_clipboard(true);
        // One started by the lock may still be running (`secret_files_deleting`): wait for it too.
        let pasted = !std::mem::take(&mut self.secret_files).is_empty();
        if std::mem::take(&mut self.secret_files_deleting) || pasted {
            // The process ends right after: a background deletion would be cut short.
            self.services.clipboard.forget_pasted_files_waiting();
        }
    }

    /// Deletes the decrypted files that sensitive Files items left in the temp folder, up to folder
    /// number `made`. A file the target still holds open stays until the next start. The deletion
    /// runs off the UI thread; the lock and the quit wait for it
    /// ([`clear_pending_clipboard_now`](Self::clear_pending_clipboard_now)).
    fn forget_secret_files(&mut self, made: u64) {
        self.secret_files.retain(|f| f.made > made);
        self.secret_files_deleting = true;
        self.services.clipboard.forget_pasted_files(made);
    }

    /// Whether a paste or a selection grab holds the user's clipboard aside right now.
    fn clipboard_borrowed(&self) -> bool {
        self.paste.is_some() || self.grab.is_some()
    }

    fn clear_clipboard(&mut self, force: bool) {
        for pending in std::mem::take(&mut self.clipboard_clears) {
            let left = if !force && self.clock.now() < pending.due {
                Some(pending)
            } else {
                self.try_clear(pending, force)
            };
            self.clipboard_clears.extend(left);
        }
    }

    /// Clears what `pending` is for, if it is on the clipboard. What is to be tried again later.
    fn try_clear(&mut self, mut pending: PendingClear, force: bool) -> Option<PendingClear> {
        // The clipboard is borrowed: the copy is held aside and comes back when the paste or
        // the grab ends, so looking now would miss it and drop the clear for good.
        if !force && self.clipboard_borrowed() {
            if let Ok(due) = self.clock.now().checked_add(CLIPBOARD_CLEAR_RETRY) {
                pending.due = due;
            }
            return Some(pending);
        }
        let mut ours = false;
        let mut cleared = false;
        if let Some(digest) = &pending.digest
            && let Some(text) = self.services.clipboard.read_text()
            && digest.matches(&text)
        {
            ours = true;
            cleared = self.services.clipboard.clear_if_text(&text);
        } else if let Some(sequence) = pending.sequence {
            // Not text, or the text could not be read: empty it entirely, but only if nothing
            // has touched the clipboard since our write.
            // (a paste or a grab that put it back since gave it another number).
            let sequence = self.services.clipboard.sequence_now_of(sequence);
            let now = self.services.clipboard.sequence_number();
            // One that cannot be read counts as busy: it may be ours.
            ours = now.is_none_or(|now| now == sequence);
            cleared = now == Some(sequence) && self.services.clipboard.clear_if_sequence(sequence);
        }
        // Still ours but not cleared: the clipboard was busy. Try again shortly (A6), also after
        // a lock (at a quit nothing comes of it).
        if ours
            && !cleared
            && pending.attempts + 1 < CLIPBOARD_CLEAR_ATTEMPTS
            && let Ok(due) = self.clock.now().checked_add(CLIPBOARD_CLEAR_RETRY)
        {
            pending.attempts += 1;
            pending.due = due;
            return Some(pending);
        }
        None
    }
}

/// The byte range between two offsets (either order) when it is a non-empty selection on
/// character boundaries of `text`.
fn selection_range(text: &str, a: i32, b: i32) -> Option<std::ops::Range<usize>> {
    let (a, b) = (usize::try_from(a).ok()?, usize::try_from(b).ok()?);
    let range = a.min(b)..a.max(b);
    (!range.is_empty() && text.is_char_boundary(range.start) && text.is_char_boundary(range.end))
        .then_some(range)
}

/// Whether the window in front is the one a use is `aimed` at: the one question asked before any
/// key is sent. A use aimed at nothing has no window to send keys to.
pub(super) fn in_front(target: &dyn TargetSource, aimed: Option<&Target>) -> bool {
    aimed.is_some_and(|t| target.front(t) == Front::Aimed)
}

/// Whether "Paste next" goes on to the next item after a use that ended `outcome`: the paste went
/// out, or a copy is all there was to have (none was asked for, there is no Target, or it takes no
/// paste). Any other copy is a paste that did not happen, and the same item is offered again.
pub(super) fn walk_moves_on(outcome: UseOutcome, route: &Route) -> bool {
    match outcome {
        UseOutcome::Pasted | UseOutcome::PastedNotRestored | UseOutcome::Copied => true,
        UseOutcome::CopiedInstead(_) => {
            matches!(route, Route::Copy(reason) if reason.is_final())
        }
    }
}
