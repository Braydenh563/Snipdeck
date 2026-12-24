//! The item editor's half of the [`Controller`]: opening it on a new or an existing item, the
//! checks on Save, the write (with the encryption key made silently on the first sensitive
//! item), the draft kept every two seconds, and the files chosen for Image and File items.
//!
//! Slint-free like the rest of the controller. [`editor_binding`](crate::editor_binding) copies
//! an [`ItemEditorView`] into the window and calls these methods from its callbacks; the window
//! keeps the typed text and hands it over as an [`EditorInput`] on Save and for the draft.
//!
//! Only one item editor is open at a time. Asking for another while one is up brings the open
//! one to the front: what is typed in it is not thrown away to make room (and it is in the
//! draft folder within two seconds anyway).
//!
//! Nothing here logs or traces item text, a path or a title.

use std::{collections::BTreeSet, path::PathBuf, rc::Rc, sync::Arc};

use crate::item_editor;

use crate::usecase;
use snipdeck_core::{
    CaseMode, Format, Formats, Item, ItemId, ItemKind, ListId, Tag, TagId, Timestamp, Trigger,
    TriggerEnd, TriggerOptions,
};
use snipdeck_platform::file_dialog::FilePicker;
use snipdeck_store::{
    BlobStore, Trashable,
    crypto::{CryptoError, KeyProvider},
};

use super::{Controller, Library, Toast, ToastKind, ToastMessage};
use crate::{
    drafts::{Draft, DraftBase, DraftKey, DraftTrigger, Drafts},
    duplicate::Duplicate,
    host::ClipboardText,
    item_editor::{
        AttachmentView, EditorInput, EditorProblem, ItemEditorView, Origin, SaveFailure, Source,
    },
    item_preview::{self, CardPreview, PreviewLook, PreviewWords},
};

use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};
use zeroize::Zeroizing;

mod open;
mod save;

/// What the item editor needs from the machine, set by the host.
#[derive(Default)]
pub(super) struct EditorEnv {
    /// Where drafts go (none in the demo, which has no data folder).
    drafts: Option<Drafts>,
    /// Wraps the library key (DPAPI on Windows).
    pub(super) keys: Option<Arc<dyn KeyProvider>>,
    /// The file dialog. Shared so the window can ask it without holding the controller: the
    /// dialog runs its own message loop, and the controller must be free meanwhile.
    picker: Option<Rc<dyn FilePicker>>,
    /// Reads what the editor window shows right now, so the lock does not depend on the last
    /// two-second tick. Must not touch the controller.
    text_source: Option<Rc<dyn Fn() -> Option<EditorInput>>>,
    /// Empties the quick-add box of the Main window and of the Panel for the lock.
    quick_boxes: [Option<QuickTake>; 2],
    /// Opens a Link item's address (the system's handler; a recorder in tests).
    pub(super) link_opener: Option<LinkOpener>,
}

/// Opens an address for "Open in browser": it is only called with addresses that passed
/// [`link_open::allowed_target`](crate::link_open::allowed_target).
pub type LinkOpener = Rc<dyn Fn(&str) -> Result<(), String>>;

/// What a quick-add box with Sensitive on held when a lock emptied it.
#[derive(Clone, PartialEq, Eq)]
pub struct QuickText {
    /// The text.
    pub text: String,
    /// The title (empty: from the first line).
    pub title: String,
    /// The kind the box showed.
    pub kind: ItemKind,
}

/// Empties a window's quick-add box and gives what it held, when its Sensitive switch is on and
/// something is typed; any other box stays as it is. Must not touch the controller.
pub type QuickTake = Rc<dyn Fn() -> Option<QuickText>>;

/// What the editor edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ItemTarget {
    New,
    Item(ItemId),
}

/// A tag the editor can tick.
#[derive(Debug, Clone)]
struct TagEntry {
    id: TagId,
    name: String,
    checked: bool,
    /// Typed in the editor: made when the item is saved.
    pending: bool,
}

#[derive(Debug, Clone, Default)]
struct Problems {
    title: Option<EditorProblem>,
    content: Option<EditorProblem>,
    source: Option<EditorProblem>,
    privacy: Option<EditorProblem>,
    trigger: Option<EditorProblem>,
    banner: Option<EditorProblem>,
    /// The new item's text is already saved: Save waits for "Open it" or "Save anyway".
    duplicate: Option<Duplicate>,
}

/// An open item editor.
#[derive(Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent flags of one open editor, not a state"
)]
pub(super) struct ItemEditorSlot {
    seq: u64,
    raise: u64,
    /// The picture read of the latest Save, while nothing has been edited since it.
    awaiting: Option<u64>,
    /// Opened by "New tag…": More options is open and the keyboard goes to the New tag field.
    focus_tag: bool,
    /// Opened by "Rename": More options is open and the keyboard goes to the Title field.
    focus_title: bool,
    target: ItemTarget,
    /// The values to start the window from (the item's, or the draft's).
    fields: EditorInput,
    lists: Vec<(ListId, String)>,
    tags: Vec<TagEntry>,
    problems: Problems,
    original_kind: ItemKind,
    original_sensitive: bool,
    /// The Trigger field as typed (empty: none); the window sends it with
    /// [`item_editor_set_trigger`](Controller::item_editor_set_trigger).
    trigger: String,
    /// When the trigger fires and how it reads case, as chosen.
    trigger_options: TriggerOptions,
    /// "Save anyway" was chosen for a text that is already saved.
    allow_duplicate: bool,
    /// The item's trigger when the editor opened (empty: none).
    original_trigger: String,
    /// The options of that trigger.
    original_options: TriggerOptions,
    /// The saved text of a text item up to the editing cap: what "changed" is measured against.
    /// A sensitive item's text is held here while its editor is open and no longer.
    original_text: Option<String>,
    /// The item keeps HTML or RTF next to its text: saving changed text drops them, and
    /// "Remove formatting" drops them alone.
    formatted: bool,
    /// "Remove formatting" was pressed: Save drops the HTML and RTF, Cancel keeps them.
    drop_formats: bool,
    /// The item as it was when the editor opened: Save writes only the fields the person changed
    /// since, so a colour, tag or move made elsewhere meanwhile is not overwritten.
    opened: Option<snipdeck_core::Item>,
    /// A new item goes after this one (the row the cursor was on) and joins its group, when the
    /// list is in manual order and the item is saved to that same list.
    insert_after: Option<ItemId>,
    /// "Make a template from these…" wrote the text: the editor says so, and the Main window goes
    /// to the new template once it is saved.
    learned: bool,
    /// Its questions with what the items have there; gone once the library locks.
    questions: Vec<snipdeck_core::template::learn::Question>,
    /// The new item this editor saved.
    made: Option<ItemId>,
    /// `updated_at` of the item when it was opened, as text.
    stamp: Option<String>,
    /// What an existing item was when it was opened, for its draft (none for a sensitive item,
    /// which has no draft).
    draft_base: Option<DraftBase>,
    attachment: Option<AttachmentView>,
    restored: bool,
    /// What the editor starts as: a draft equal to it is no draft.
    baseline: Draft,
    last_draft: Option<Draft>,
    /// Where the draft of a new item goes: beside the one that is there, never over it.
    new_key: DraftKey,
    draft_cleared: bool,
    /// This editor neither reads nor writes a draft, and leaves the draft of the same key alone
    /// (a pasted secret opens beside a half-typed new item's draft).
    no_draft: bool,
    /// The item was marked Sensitive over a draft: the draft stays until the save or the discard.
    keep_draft: bool,
    draft_failed_told: bool,
    /// The Sensitive switch as the window last reported it (the two-second tick): an editor of a
    /// plain item becomes sensitive when the user turns it on.
    live_sensitive: bool,
    /// The editor came back after an unlock and what its item held cannot be read: the length of
    /// the text that came back. The window says so until the save.
    unreadable: Option<usize>,
    /// The fields of a sensitive editor as the last tick saw them, so a lock can keep them.
    /// Always `None` for an editor with nothing sensitive in it.
    latest: Option<EditorInput>,
}

/// What became of the sensitive editors that wait for an unlock.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Unparked {
    /// One is open again with what was typed.
    pub(super) back: bool,
    /// Another editor is open: the one that waits comes back when that one closes.
    pub(super) waits: bool,
    /// The sealed text of one does not open any more: it is gone.
    pub(super) lost: bool,
}

/// What the lock did to a sensitive editor that was open.
pub(super) enum Parked {
    /// Kept sealed in memory; it comes back after the unlock.
    Kept,
    /// Closed, its text dropped (the library could not be read to make an editor for it).
    Dropped,
}

/// The title and text of a parked editor, in memory only.
enum Held {
    /// Sealed under the data key. The id is the one the envelope is bound to.
    Sealed(ItemId, Vec<u8>),
    /// Typed while the library was locked, so there was no key to seal it with. Wiped when it is
    /// dropped, and sealed by the next lock that has a key.
    Plain(Zeroizing<Vec<u8>>),
}

/// Never prints what it holds.
impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Sealed(..) => "Sealed(..)",
            Self::Plain(_) => "Plain(..)",
        })
    }
}

/// A sensitive editor the lock took off the screen: its window fields, and the title and text
/// held apart. Given back after the unlock.
#[derive(Debug)]
pub(super) struct ParkedEditor {
    /// The editor with its title and text blanked and the saved text forgotten.
    slot: ItemEditorSlot,
    /// Title and text.
    held: Held,
}

/// The place of a window's quick-add box in [`EditorEnv::quick_boxes`].
const fn quick_box(origin: Origin) -> usize {
    match origin {
        Origin::Main => 0,
        Origin::Panel => 1,
    }
}

#[cfg(test)]
impl ParkedEditor {
    /// Makes the held text one that does not open any more.
    pub(super) fn spoil(&mut self) {
        self.held = Held::Sealed(ItemId::generate(), Vec::new());
    }

    /// Whether the text is sealed and `marker` is readable nowhere in what is held.
    pub(super) fn sealed_without(&self, marker: &str) -> bool {
        matches!(&self.held, Held::Sealed(_, bytes)
            if !bytes.windows(marker.len()).any(|w| w == marker.as_bytes()))
            && !format!("{:?}", self.slot).contains(marker)
    }
}

/// Title and text as one sealed message: the title's length, the title, the text.
fn pack_texts(title: &str, content: &str) -> Zeroizing<Vec<u8>> {
    let mut out = Zeroizing::new(Vec::with_capacity(4 + title.len() + content.len()));
    out.extend_from_slice(&u32::try_from(title.len()).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(title.as_bytes());
    out.extend_from_slice(content.as_bytes());
    out
}

fn unpack_texts(bytes: &[u8]) -> Option<(String, String)> {
    let (len, rest) = bytes.split_at_checked(4)?;
    let len = usize::try_from(u32::from_le_bytes(len.try_into().ok()?)).ok()?;
    let (title, content) = rest.split_at_checked(len)?;
    Some((
        String::from_utf8(title.to_vec()).ok()?,
        String::from_utf8(content.to_vec()).ok()?,
    ))
}

impl ItemEditorSlot {
    /// Whether this editor holds, or is about to hold, the text of a sensitive item.
    fn sensitive(&self) -> bool {
        self.original_sensitive || self.fields.sensitive || self.live_sensitive
    }

    /// The Trigger field as a trigger with the chosen options; `None` when it is blank or not a
    /// valid code.
    fn trigger_code(&self) -> Option<Trigger> {
        Trigger::new(&self.trigger)
            .ok()
            .map(|t| t.with_options(self.trigger_options))
    }

    /// The trigger the item had when the editor opened.
    fn original_code(&self) -> Option<Trigger> {
        Trigger::new(&self.original_trigger)
            .ok()
            .map(|t| t.with_options(self.original_options))
    }

    fn draft_key(&self) -> DraftKey {
        match self.target {
            ItemTarget::New => self.new_key,
            ItemTarget::Item(id) => DraftKey::Item(id),
        }
    }

    fn is_new(&self) -> bool {
        self.target == ItemTarget::New
    }

    /// The kind Save writes for `input`: a new item takes any kind, an existing text item any
    /// text kind, and the rest keep theirs.
    fn kind_for(&self, input: &EditorInput) -> ItemKind {
        if self.is_new()
            || (item_editor::is_text_kind(self.original_kind)
                && item_editor::is_text_kind(input.kind))
        {
            input.kind
        } else {
            self.original_kind
        }
    }

    /// The draft of `input` in this editor.
    fn draft_of(&self, input: &EditorInput) -> Draft {
        let list = self
            .lists
            .get(input.list_index)
            .map(|(id, _)| id.to_string())
            .unwrap_or_default();
        let ticked = |pending: bool| {
            self.tags
                .iter()
                .filter(move |t| t.checked && t.pending == pending)
        };
        Draft::new(
            self.stamp.clone(),
            input.kind,
            input.title.clone(),
            input.content.clone(),
            list,
            ticked(false).map(|t| t.id.to_string()).collect(),
            ticked(true).map(|t| t.name.clone()).collect(),
            input.source_path.clone(),
        )
        .with_label(input.label)
        .with_use(
            DraftTrigger::new(&self.trigger, self.trigger_options),
            input.always_plain,
        )
        .with_opened(self.draft_base.clone())
    }

    /// Takes every copy of what was typed or saved out of a slot that waits for the unlock (the
    /// caller sealed the title and the text).
    fn blank(&mut self, input: EditorInput) {
        self.fields = EditorInput {
            title: String::new(),
            content: String::new(),
            ..input
        };
        self.original_text = None;
        // They quote the sensitive items.
        self.questions = Vec::new();
        self.latest = None;
        self.last_draft = None;
        self.draft_base = None;
        self.problems = Problems::default();
        self.baseline.title.clear();
        self.baseline.content.clear();
        self.baseline.opened = None;
        if let Some(item) = &mut self.opened {
            item.preview.clear();
        }
    }
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    // ---- Setting up ----------------------------------------------------------------------------

    /// Keeps the item editor's drafts in `drafts` from now on.
    pub fn set_drafts(&mut self, drafts: Drafts) {
        self.editor_env.drafts = Some(drafts);
    }

    /// Wraps the library's encryption key with `provider` (DPAPI on Windows).
    pub fn set_key_provider(&mut self, provider: Box<dyn KeyProvider>) {
        self.editor_env.keys = Some(Arc::from(provider));
    }

    /// Lets the lock read the editor window's text at that moment (it must not borrow the
    /// controller). Without it the last autosave tick supplies the text.
    pub fn set_editor_text_source(&mut self, source: Box<dyn Fn() -> Option<EditorInput>>) {
        self.editor_env.text_source = Some(Rc::from(source));
    }

    /// Lets the item editor open a file dialog with `picker`.
    pub fn set_file_picker(&mut self, picker: Box<dyn FilePicker>) {
        self.editor_env.picker = Some(Rc::from(picker));
    }

    /// Lets a Link item's "Open in browser" open addresses with `opener`.
    pub fn set_link_opener(&mut self, opener: LinkOpener) {
        self.editor_env.link_opener = Some(opener);
    }

    /// The file dialog, if the machine has one. Ask it with the controller released, then hand
    /// the answer to [`item_editor_picked`](Self::item_editor_picked).
    #[must_use]
    pub fn file_picker(&self) -> Option<Rc<dyn FilePicker>> {
        self.editor_env.picker.clone()
    }

    /// Opens the library key at start-up when one was made on an earlier run, so sensitive items
    /// can be used and edited. A key that does not open is a toast (the items stay as they are).
    ///
    /// A library from before encryption was free for every plan can hold sensitive items (or
    /// Recent entries, before version 5) as plain text and no key: when the machine can protect
    /// a key, it is made now, which encrypts them. Without key protection they stay as they are, and no toast is shown.
    pub fn unlock_library(&mut self) {
        let migrate = self.editor_env.keys.is_some()
            && !self.store.is_unlocked()
            && !matches!(self.store.key_ring_exists(), Ok(true))
            && (matches!(self.store.has_plain_sensitive(), Ok(true))
                || matches!(self.store.has_plain_recent(), Ok(true)));
        self.refresh_master();
        match self.ensure_key(migrate) {
            // A master password is set: the library waits for it, silently. The unlock window
            // opens when a sensitive item is first needed.
            Ok(()) | Err(snipdeck_store::Error::Crypto(CryptoError::PasswordRequired)) => {}
            Err(e) => self.show_toast(open_failed(&e)),
        }
        // Whether the library is locked has just been settled: the clipboard listener's gate
        // follows it.
        self.sync_recent_gate();
    }

    // ---- Reading -------------------------------------------------------------------------------

    /// What the editor window shows now, if one is open.
    #[must_use]
    pub fn item_editor_view(&self) -> Option<ItemEditorView> {
        let slot = self.item_editor.as_ref()?;
        let look = self.look();
        Some(ItemEditorView {
            seq: slot.seq,
            raise: slot.raise,
            is_new: slot.is_new(),
            dark: look.dark,
            high_contrast: look.high_contrast,
            accent: self.accent(),
            reduced_motion: look.reduce_motion,
            fields: slot.fields.clone(),
            learned: slot.learned,
            questions: slot.questions.clone(),
            list_names: slot.lists.iter().map(|(_, n)| n.clone()).collect(),
            tags: slot
                .tags
                .iter()
                .map(|t| (t.name.clone(), t.checked))
                .collect(),
            title_problem: slot.problems.title.clone(),
            content_problem: slot.problems.content.clone(),
            source_problem: slot.problems.source.clone(),
            privacy_problem: slot.problems.privacy.clone(),
            trigger: slot.trigger.clone(),
            trigger_options: slot.trigger_options,
            trigger_problem: slot
                .problems
                .trigger
                .clone()
                .or_else(|| self.trigger_notes(slot).0),
            trigger_note: self.trigger_notes(slot).1,
            duplicate: slot.problems.duplicate.clone(),
            banner: slot
                .problems
                .banner
                .clone()
                .or_else(|| slot.unreadable.map(|_| EditorProblem::SavedTextUnreadable)),
            formatted: slot.formatted && !slot.drop_formats,
            saved_text: slot
                .original_text
                .as_ref()
                .filter(|t| t.len() <= item_editor::PART_BYTES)
                .cloned()
                .unwrap_or_default(),
            attachment: slot.attachment.clone(),
            can_browse: self.editor_env.picker.is_some(),
            restored: slot.restored,
            more_open: self.settings.editor_more_open || slot.focus_tag || slot.focus_title,
            focus_tag: slot.focus_tag,
            focus_title: slot.focus_title,
        })
    }

    /// The card the open editor's `input` would make, built from the unsaved fields with the
    /// controller's clock, time zone and language. `None` when no editor is open. Reads nothing
    /// from the store and writes nothing.
    #[must_use]
    pub fn item_editor_preview(
        &self,
        input: &EditorInput,
        words: PreviewWords<'_>,
    ) -> Option<CardPreview> {
        self.item_editor.as_ref()?;
        Some(item_preview::card_of(
            input,
            self.clock.now(),
            &self.tz,
            usecase::template_locale(&self.settings.language),
            &usecase::template_formats(&self.settings),
            words,
            &usecase::StoreSnippets::new(&self.store),
        ))
    }

    /// How the user's own Panel and Main list draw a card, for the editor's Preview.
    #[must_use]
    pub fn item_editor_preview_look(&self) -> PreviewLook {
        PreviewLook {
            panel_layout: self.settings.panel_layout,
            main_view: self.main.view_mode(),
            show_numbers: self.settings.show_numbers,
        }
    }

    // ---- Editing -------------------------------------------------------------------------------

    /// The Trigger field now holds `text` (blank: the item has no trigger). Checked on Save.
    pub fn item_editor_set_trigger(&mut self, text: &str) {
        if let Some(slot) = self.item_editor.as_mut() {
            text.trim().clone_into(&mut slot.trigger);
            slot.problems.trigger = None;
        }
    }

    /// The trigger fires `end`. Checked on Save, and noted at once by
    /// [`item_editor_trigger_notes`](Self::item_editor_trigger_notes).
    pub fn item_editor_set_trigger_end(&mut self, end: TriggerEnd) {
        if let Some(slot) = self.item_editor.as_mut() {
            slot.trigger_options.end = end;
            slot.problems.trigger = None;
        }
    }

    /// The trigger reads case as `case` says.
    pub fn item_editor_set_trigger_case(&mut self, case: CaseMode) {
        if let Some(slot) = self.item_editor.as_mut() {
            slot.trigger_options.case = case;
            slot.problems.trigger = None;
        }
    }

    /// What is wrong with the trigger as it stands, before anything is saved: a refusal (the code
    /// would fire inside ordinary words; Save will not take it) and a warning (the code hides
    /// another snippet's, or is hidden by it; Save takes it). `(None, None)` when no editor is open.
    #[must_use]
    pub fn item_editor_trigger_notes(&self) -> (Option<EditorProblem>, Option<EditorProblem>) {
        self.item_editor
            .as_ref()
            .map_or((None, None), |slot| self.trigger_notes(slot))
    }

    fn trigger_notes(
        &self,
        slot: &ItemEditorSlot,
    ) -> (Option<EditorProblem>, Option<EditorProblem>) {
        if slot.sensitive() || slot.trigger.is_empty() {
            return (None, None);
        }
        let Some(code) = slot.trigger_code() else {
            return (None, None);
        };
        if code.fires_in_words() {
            // A code the item already had keeps working and can be saved with the item: it is
            // only warned about until the user changes it.
            return if slot.original_code().as_ref() == Some(&code) {
                (None, Some(EditorProblem::TriggerTooShort))
            } else {
                (Some(EditorProblem::TriggerTooShort), None)
            };
        }
        let own = match slot.target {
            ItemTarget::Item(id) => Some(id),
            ItemTarget::New => None,
        };
        let name = |other: &Trigger, owner| {
            self.store
                .item(owner)
                .ok()
                .map(|i| i.title)
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(|| other.as_str().to_owned())
        };
        for (other, owner) in self.store.triggers().unwrap_or_default() {
            if Some(owner) == own || code.same_code(&other) {
                continue;
            }
            if code.shadows(&other) {
                return (
                    None,
                    Some(EditorProblem::TriggerHides {
                        title: name(&other, owner),
                    }),
                );
            }
            if other.shadows(&code) {
                return (
                    None,
                    Some(EditorProblem::TriggerHidden {
                        title: name(&other, owner),
                    }),
                );
            }
        }
        if code.as_str().chars().count() == 1 {
            return (None, Some(EditorProblem::TriggerOneCharacter));
        }
        (None, None)
    }

    /// Save for a new item whose text is already saved elsewhere ("Already saved in List X"):
    /// saves it anyway.
    pub fn item_editor_save_anyway(&mut self, input: &EditorInput) {
        if let Some(slot) = self.item_editor.as_mut() {
            slot.allow_duplicate = true;
        }
        self.item_editor_save(input);
    }

    /// "Open it" on the "Already saved" notice: drops the unsaved new item and opens the one that
    /// has the text. Returns whether there was one to open.
    pub fn item_editor_open_duplicate(&mut self) -> bool {
        let Some(found) = self
            .item_editor
            .as_ref()
            .and_then(|slot| slot.problems.duplicate.clone())
        else {
            return false;
        };
        if let Some(slot) = self.item_editor.take() {
            self.clear_draft(&slot);
        }
        self.open_item_editor(found.item);
        true
    }

    /// Another choice is on the way (the discard question, Move to Trash, the file dialog): a Save
    /// still waiting for its picture is dropped, and the editor stays with everything in it.
    pub fn item_editor_hold_save(&mut self) {
        if let Some(slot) = self.item_editor.as_mut() {
            slot.awaiting = None;
        }
    }

    /// A field was edited: refusals no longer apply.
    pub fn item_editor_edited(&mut self) {
        let Some(slot) = self.item_editor.as_mut() else {
            return;
        };
        slot.problems = Problems::default();
        slot.allow_duplicate = false;
        slot.awaiting = None;
        // Typing in a sensitive item is use: it must not idle the library out under the
        // user's hands (the lock closes this editor).
        if slot.sensitive() {
            self.note_activity();
        }
    }

    /// The lock takes a sensitive item's editor off the screen: its title and text are sealed under
    /// the data key (so call this before the key is dropped) and kept in memory, and the editor
    /// comes back with them after the unlock. Nothing is written to disk and no draft is kept.
    /// The quick-add boxes with Sensitive on are emptied the same way; what they held comes back
    /// in an editor. With no key to seal with (the library is locked already) the text is held as
    /// it is. Returns what happened: `None` when nothing on screen was sensitive.
    pub(super) fn park_sensitive_texts(&mut self) -> Option<Parked> {
        self.seal_held();
        // The editor goes last, so it is the first one back.
        let mut parked = self.park_quick_boxes();
        if self.park_sensitive_item_editor() && parked.is_none() {
            parked = Some(Parked::Kept);
        }
        parked
    }

    fn park_sensitive_item_editor(&mut self) -> bool {
        self.read_editor_window();
        let Some(mut slot) = self.item_editor.take_if(|slot| slot.sensitive()) else {
            return false;
        };
        let input = slot.latest.take().unwrap_or_else(|| slot.fields.clone());
        // One that still waits from an earlier lock keeps waiting behind this one.
        self.park(slot, input);
        true
    }

    /// Asks the open editor's window for its fields now: the tick may be up to two seconds old, for
    /// the text and for the Sensitive switch.
    fn read_editor_window(&mut self) {
        if let Some(slot) = self.item_editor.as_mut()
            && let Some(live) = self.editor_env.text_source.as_ref().and_then(|read| read())
        {
            slot.live_sensitive = live.sensitive;
            slot.latest = slot.sensitive().then_some(live);
        }
    }

    /// Before the app quits: sensitive text that is on screen and saved nowhere (no draft of it is
    /// kept) is not lost without a question. A quick-add box's text is held, or shown in an editor
    /// when the library is open; an editor with unsaved text comes to the front, where closing it
    /// asks. Whether one did.
    pub(super) fn quit_waits_for_an_editor(&mut self) -> bool {
        self.park_quick_boxes();
        self.parked_editor_next();
        self.read_editor_window();
        let unsaved = self.item_editor.as_ref().is_some_and(|slot| {
            let input = slot.latest.as_ref().unwrap_or(&slot.fields);
            slot.sensitive() && slot.draft_of(input) != slot.baseline
        });
        unsaved && self.raise_item_editor()
    }

    /// Takes `input` out of `slot` and holds both for the unlock. No draft of it stays on disk.
    fn park(&mut self, mut slot: ItemEditorSlot, input: EditorInput) {
        let held = self.hold(pack_texts(&input.title, &input.content));
        slot.blank(input);
        self.clear_draft(&slot);
        self.parked_sensitive.push(ParkedEditor { slot, held });
    }

    /// Empties the quick-add boxes that have Sensitive on: each text waits as a new item's editor.
    fn park_quick_boxes(&mut self) -> Option<Parked> {
        let mut parked = None;
        for origin in [Origin::Panel, Origin::Main] {
            let take = self.editor_env.quick_boxes[quick_box(origin)].clone();
            let Some(typed) = take.and_then(|take| take()) else {
                continue;
            };
            let slot = self
                .new_item_list(origin)
                .and_then(|list| self.new_slot(list).ok());
            let Some(mut slot) = slot else {
                parked = Some(Parked::Dropped);
                continue;
            };
            self.take_new_key(&mut slot);
            slot.fields.sensitive = true;
            slot.fields.kind = typed.kind;
            let input = EditorInput {
                title: typed.title,
                content: typed.text,
                ..slot.fields.clone()
            };
            self.park(slot, input);
            parked = parked.or(Some(Parked::Kept));
        }
        parked
    }

    /// How a window's quick-add box is emptied for the lock.
    pub fn set_quick_box(&mut self, origin: Origin, take: QuickTake) {
        self.editor_env.quick_boxes[quick_box(origin)] = Some(take);
    }

    /// `packed` sealed under the data key, or as it is without one.
    fn hold(&self, packed: Zeroizing<Vec<u8>>) -> Held {
        let id = ItemId::generate();
        let sealed = self
            .store
            .duplicate_data_key()
            .and_then(|key| snipdeck_store::crypto::encrypt_item(&key, &id, &packed).ok());
        match sealed {
            Some(sealed) => Held::Sealed(id, sealed),
            None => Held::Plain(packed),
        }
    }

    /// Seals what was typed while the library was locked and still waits, if there is a key now.
    fn seal_held(&mut self) {
        let mut parked = std::mem::take(&mut self.parked_sensitive);
        for editor in &mut parked {
            if let Held::Plain(texts) = &mut editor.held {
                let texts = std::mem::take(texts);
                editor.held = self.hold(texts);
            }
        }
        self.parked_sensitive = parked;
    }

    /// Whether text a lock took off the screen is held in memory: it goes when the app ends.
    pub(super) const fn holds_sensitive_text(&self) -> bool {
        !self.parked_sensitive.is_empty()
    }

    /// Some of `items` may be sensitive now although an editor or a draft of theirs holds text
    /// typed while they were not (Undo or Redo of the mark, a save over a second editor's draft).
    /// An open editor is a sensitive one from here on: no draft, and the lock closes it. A draft
    /// leaves the disk and comes back as an editor, once the open one, if any, has closed.
    pub(super) fn protect_typed_text(&mut self, items: &[ItemId]) {
        for &id in items {
            if !self.store.item(id).is_ok_and(|item| item.sensitive) {
                continue;
            }
            if let Some(mut slot) = self
                .item_editor
                .take_if(|s| s.target == ItemTarget::Item(id) && !s.original_sensitive)
            {
                slot.original_sensitive = true;
                slot.keep_draft = false;
                slot.last_draft = None;
                slot.draft_base = None;
                self.clear_draft(&slot);
                self.item_editor = Some(slot);
            }
            if !self.has_draft(DraftKey::Item(id)) {
                continue;
            }
            let Ok(mut slot) = self.existing_slot(id) else {
                crate::trace!("the draft of a sensitive item could not be opened");
                continue;
            };
            self.restore_draft(&mut slot);
            let input = slot.fields.clone();
            if slot.restored {
                let held = self.hold(pack_texts(&input.title, &input.content));
                slot.blank(input);
                self.parked_sensitive.push(ParkedEditor { slot, held });
            }
        }
        self.parked_editor_next();
    }

    /// The items of this library that have a draft now, for
    /// [`drop_gone_drafts`](Self::drop_gone_drafts) after something is deleted for good.
    pub(super) fn item_drafts(&self) -> Vec<ItemId> {
        let drafts = self.editor_env.drafts.iter().flat_map(Drafts::items);
        drafts
            .filter(|id| {
                matches!(
                    snipdeck_store::TrashRepo::is_stored(&self.store, Trashable::Item(*id)),
                    Ok(true)
                )
            })
            .collect()
    }

    /// Removes the draft of each of `before` that is no longer in the library: what was typed for
    /// an item goes with it. The open editor keeps its own: what is typed in it can still be saved, as a new item.
    pub(super) fn drop_gone_drafts(&self, before: &[ItemId]) {
        for id in before {
            self.drop_draft_if_gone(*id);
        }
    }

    /// Removes the drafts no item of the library has answered for since before `cutoff`. The
    /// time counts from when that was first seen here, however old the draft: a library that was
    /// lost may come back from a backup, and its drafts with it.
    pub(super) fn drop_stray_drafts(&self, cutoff: Timestamp) {
        let Some(drafts) = self.editor_env.drafts.as_ref() else {
            return;
        };
        let now = self.clock.now().as_second();
        let to_make = self.history.made_by_redo();
        for id in drafts.items() {
            let item = Trashable::Item(id);
            match snipdeck_store::TrashRepo::is_stored(&self.store, item) {
                Ok(false) if !to_make.contains(&item) => {}
                Ok(_) => {
                    drafts.forget_missing(id);
                    continue;
                }
                Err(_) => continue,
            }
            match drafts.missing_since(id) {
                Some(since) if since < cutoff.as_second() => self.drop_draft_if_gone(id),
                Some(since) if since <= now => {}
                // Not noted yet, or before the clock was set back.
                _ => {
                    if let Err(e) = drafts.note_missing(id, now) {
                        crate::trace!("a draft without an item was not noted: {e}");
                    }
                }
            }
        }
    }

    fn drop_draft_if_gone(&self, id: ItemId) {
        let open = self
            .item_editor
            .as_ref()
            .is_some_and(|slot| slot.target == ItemTarget::Item(id));
        // A library that cannot answer removes nothing.
        if open
            || !matches!(
                snipdeck_store::TrashRepo::is_stored(&self.store, Trashable::Item(id)),
                Ok(false)
            )
        {
            return;
        }
        if let Some(drafts) = self.editor_env.drafts.as_ref()
            && let Err(e) = drafts.clear(DraftKey::Item(id))
        {
            crate::trace!("the draft of a deleted item was not removed: {e}");
        }
    }

    pub(super) fn has_draft(&self, key: DraftKey) -> bool {
        self.editor_env
            .drafts
            .as_ref()
            .is_some_and(|d| d.load(key).is_some())
    }

    /// The item of this editor is in the Trash or gone: what was typed is a new item's.
    fn becomes_new(&self, slot: &mut ItemEditorSlot) {
        slot.target = ItemTarget::New;
        slot.opened = None;
        slot.stamp = None;
        slot.draft_base = None;
        slot.unreadable = None;
        slot.original_text = None;
        slot.original_trigger.clear();
        // The drafts of new items that are there now are those of other, half-typed ones.
        self.take_new_key(slot);
    }

    /// After an unlock: opens the editor parked last again with what was typed, marked as unsaved.
    /// While another editor is open it stays parked; [`parked_editor_next`](Self::parked_editor_next)
    /// brings it back when that one closes. An item deleted meanwhile comes back as a new one.
    pub(super) fn restore_parked_editor(&mut self) -> Unparked {
        if self.parked_sensitive.is_empty() {
            return Unparked::default();
        }
        if self.item_editor.is_some() {
            return Unparked {
                waits: true,
                ..Unparked::default()
            };
        }
        // Sealed under the key of the moment it was parked: after a password change from the
        // locked library that is the newest of the older keys.
        let mut keys: Vec<_> = self.store.duplicate_data_key().into_iter().collect();
        let older = self.store.older_data_keys();
        let all_keys = older.is_ok();
        keys.extend(older.unwrap_or_default());
        let (mut back, mut lost, mut kept) = (false, false, Vec::new());
        while let Some(parked) = self.parked_sensitive.pop() {
            let texts = match &parked.held {
                Held::Plain(packed) => unpack_texts(packed),
                Held::Sealed(id, sealed) => keys
                    .iter()
                    .find_map(|key| snipdeck_store::crypto::decrypt_item(key, id, sealed).ok())
                    .and_then(|bytes| unpack_texts(bytes.as_slice())),
            };
            match texts {
                Some(texts) => {
                    self.item_editor = Some(self.unpark(parked.slot, texts));
                    back = true;
                    break;
                }
                // The ones below it may still open.
                None if all_keys => lost = true,
                // Its key may be one that could not be read now: it is tried again later.
                None => {
                    crate::warn!("a waiting editor stays sealed: the older keys were not read");
                    kept.push(parked);
                }
            }
        }
        self.parked_sensitive.extend(kept.into_iter().rev());
        Unparked {
            back,
            waits: false,
            lost,
        }
    }

    /// The editor `slot` with what was typed in it.
    fn unpark(
        &mut self,
        mut slot: ItemEditorSlot,
        (title, content): (String, String),
    ) -> ItemEditorSlot {
        if let ItemTarget::Item(id) = slot.target {
            // What "changed" is measured against comes from the stored item again.
            match self.existing_slot(id) {
                Ok(fresh) => {
                    slot.original_text = fresh.original_text;
                    slot.attachment = fresh.attachment;
                    slot.formatted = fresh.formatted;
                    slot.stamp = fresh.stamp;
                    slot.draft_base = fresh.draft_base;
                    slot.baseline = fresh.baseline;
                    slot.unreadable = None;
                }
                // The item is in the Trash, or gone: what was typed is a new item's.
                Err(snipdeck_store::Error::NotFound { entity: "item", .. }) => {
                    self.becomes_new(&mut slot);
                }
                // The item is there and cannot be read: a file of it is missing, damaged or in
                // use. The editor stays the item's own, and Save writes the whole text.
                Err(e) => {
                    crate::trace!("the item of a waiting editor could not be read: {e}");
                    slot.unreadable = Some(content.len());
                }
            }
        }
        slot.fields.title = title;
        slot.fields.content = content;
        slot.restored = true;
        // Its own draft went when it was parked: one that is there now was left by another editor
        // for the same item, or for another new one.
        slot.keep_draft = false;
        if slot.is_new() {
            self.take_new_key(&mut slot);
        } else {
            slot.no_draft |= self.has_draft(slot.draft_key());
        }
        self.item_editor_seq += 1;
        slot.seq = self.item_editor_seq;
        slot
    }

    /// An editor closed: a sensitive one that waited behind it since an unlock opens again.
    pub(super) fn parked_editor_next(&mut self) {
        // What was held without a key needs none, unless the library is locked.
        let opens = match self.parked_sensitive.last().map(|editor| &editor.held) {
            Some(Held::Plain(_)) => !self.library_locked(),
            Some(Held::Sealed(..)) => self.store.is_unlocked(),
            None => false,
        };
        if opens && self.restore_parked_editor().lost {
            self.show_toast(Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::TypedTextLost { done: None },
            });
        }
        self.quit_question_settled();
    }

    /// Tag `index` of the view was ticked or unticked.
    pub fn item_editor_tag_toggled(&mut self, index: usize) {
        let Some(slot) = self.item_editor.as_mut() else {
            return;
        };
        let Some(tag) = slot.tags.get_mut(index) else {
            return;
        };
        tag.checked = !tag.checked;
        slot.awaiting = None;
        if tag.pending && !tag.checked {
            // A tag that was only typed in and is now unticked is forgotten.
            slot.tags.remove(index);
        }
    }

    /// "Remove formatting": the open item will keep its text and lose its HTML and RTF when it is
    /// saved, like every other field of the editor (Cancel keeps them). Does nothing for an item
    /// without them.
    pub fn item_editor_remove_formatting(&mut self) {
        let Some(slot) = self.item_editor.as_mut() else {
            return;
        };
        if matches!(slot.target, ItemTarget::Item(_)) && slot.formatted {
            slot.drop_formats = true;
            slot.awaiting = None;
        }
    }

    /// A new tag name was entered: the tag with that name (any letter case) is ticked, or a new
    /// one is made when the item is saved. Returns whether the name was taken (a refused name sets
    /// the banner and nothing else).
    pub fn item_editor_tag_added(&mut self, name: &str) -> bool {
        let Some(slot) = self.item_editor.as_mut() else {
            return false;
        };
        slot.problems.banner = Self::add_pending_tag(&mut slot.tags, name).err();
        slot.awaiting = None;
        slot.problems.banner.is_none()
    }

    /// The answer of the file dialog opened by Browse: returns the path to put in the field. A
    /// dialog that could not be shown, or a path that is not text, says so in the editor.
    pub fn item_editor_picked(
        &mut self,
        answer: Result<Option<PathBuf>, snipdeck_platform::error::Error>,
    ) -> Option<String> {
        let slot = self.item_editor.as_mut()?;
        match answer {
            Ok(Some(path)) => {
                if let Some(text) = path.to_str() {
                    slot.awaiting = None;
                    Some(text.to_owned())
                } else {
                    slot.problems.source = Some(EditorProblem::SourceBadName);
                    None
                }
            }
            Ok(None) => None,
            Err(_) => {
                slot.problems.banner = Some(EditorProblem::BrowseFailed);
                None
            }
        }
    }

    // ---- Drafts --------------------------------------------------------------------------------

    /// The two-second tick: writes the draft if the fields differ from what the editor started
    /// with and from the last draft, removes it when they are back to the start. Nothing is
    /// written for a sensitive item (see [`crate::drafts`]), a text over a draft's size, or without a
    /// drafts folder. A failed write is reported once per editor. Returns whether something the
    /// windows show changed (that report).
    pub fn item_editor_autosave(&mut self, input: &EditorInput) -> bool {
        let Some(slot) = self.item_editor.as_mut() else {
            return false;
        };
        slot.live_sensitive = input.sensitive;
        slot.latest = (input.sensitive || slot.original_sensitive).then(|| input.clone());
        if slot.no_draft {
            return false;
        }
        let Some(drafts) = self.editor_env.drafts.as_ref() else {
            return false;
        };
        let key = slot.draft_key();
        if input.sensitive || slot.original_sensitive {
            if !slot.draft_cleared && !slot.keep_draft {
                slot.draft_cleared = true;
                slot.last_draft = None;
                if let Err(e) = drafts.clear(key) {
                    crate::trace!("draft not removed: {e}");
                }
            }
            return false;
        }
        if input.content.len() > item_editor::DRAFT_TEXT_MAX_BYTES {
            return false;
        }
        slot.draft_cleared = false;
        let draft = slot.draft_of(input);
        if draft == slot.baseline {
            if slot.last_draft.take().is_some()
                && let Err(e) = drafts.clear(key)
            {
                crate::trace!("draft not removed: {e}");
            }
            return false;
        }
        if slot.last_draft.as_ref() == Some(&draft) {
            return false;
        }
        match drafts.save(key, &draft) {
            Ok(()) => {
                slot.last_draft = Some(draft);
                false
            }
            // Encoded past the drafts file cap (control characters escape to six bytes): no
            // draft, as for a text over DRAFT_TEXT_MAX_BYTES, and nothing to warn about.
            Err(e) if e.kind() == std::io::ErrorKind::InvalidInput => false,
            Err(e) => {
                crate::trace!("draft not written: {e}");
                if slot.draft_failed_told {
                    return false;
                }
                slot.draft_failed_told = true;
                slot.problems.banner = Some(EditorProblem::DraftNotSaved);
                self.show_toast(Toast {
                    kind: ToastKind::Neutral,
                    message: ToastMessage::DraftNotSaved,
                });
                true
            }
        }
    }

    fn clear_draft(&self, slot: &ItemEditorSlot) {
        if slot.no_draft {
            return;
        }
        if let Some(drafts) = self.editor_env.drafts.as_ref()
            && let Err(e) = drafts.clear(slot.draft_key())
        {
            crate::trace!("draft not removed: {e}");
        }
    }

    // ---- Closing -------------------------------------------------------------------------------

    /// Cancel, after the window asked about unsaved changes: closes the editor and drops its
    /// draft.
    pub fn item_editor_cancel(&mut self) {
        if let Some(slot) = self.item_editor.take() {
            self.clear_draft(&slot);
            self.parked_editor_next();
        }
    }

    /// The window that opened the editor closed: the editor closes without asking and keeps what
    /// was typed as its draft (the same draft the two-second tick writes), so opening the item
    /// again restores it. A sensitive item's text is never kept.
    pub fn item_editor_park(&mut self, input: &EditorInput) {
        self.item_editor_autosave(input);
        if let Some(slot) = self.item_editor.take() {
            if slot.sensitive() && !slot.keep_draft {
                self.clear_draft(&slot);
            }
            self.parked_editor_next();
        }
    }

    /// Delete on an existing item: it moves to the Trash with an Undo toast, and the editor
    /// closes.
    pub fn item_editor_delete(&mut self) {
        let Some(ItemTarget::Item(id)) = self.item_editor.as_ref().map(|s| s.target) else {
            return;
        };
        self.item_editor_cancel();
        self.trash_items(&[id]);
    }
}

/// The tags to write for an item.
#[derive(Default)]
struct ResolvedTags {
    ticked: BTreeSet<TagId>,
    created: Vec<Tag>,
    /// The names of ticked tags that were deleted since the editor opened.
    dead: Vec<String>,
}

/// What a finished save says.
struct Saved {
    /// The name of the list the item is in.
    list: String,
    /// The item whose trigger the new one overlaps.
    overlaps: Option<String>,
    /// The ticked tags left out because they are deleted.
    dead_tags: Vec<String>,
}

fn preview_of(is_text: bool, text: Option<&str>, sensitive: bool) -> String {
    match (is_text, text) {
        (true, Some(t)) => Item::preview_of(t, sensitive),
        _ => String::new(),
    }
}

/// The formats of a new text, Image or File item, with their bytes stored through `b`. A
/// sensitive text goes through `put_sensitive`, which keeps a large one off the disk until it
/// is written encrypted.
fn build_formats(
    b: &mut snipdeck_store::Batch<'_>,
    sensitive: bool,
    text: Option<&str>,
    source: Option<&Source>,
) -> snipdeck_store::Result<Formats> {
    let format = match (text, source) {
        (Some(t), _) => {
            let bytes = t.as_bytes().to_vec();
            let content = if sensitive {
                b.put_sensitive(bytes)?
            } else {
                b.put(bytes)?
            };
            Format::Text(content)
        }
        (None, Some(s)) if s.kind == ItemKind::Image => Format::Png(b.put(s.bytes.clone())?),
        (None, Some(s)) => {
            let content = b.put(s.bytes.clone())?;
            Format::Files(vec![snipdeck_core::FileEntry::new(&s.name, content)?])
        }
        (None, None) => {
            return Err(snipdeck_store::Error::Invalid(
                "an item needs content".to_owned(),
            ));
        }
    };
    Ok(Formats::new(vec![format])?)
}

/// The toast for an item that could not be written.
fn save_failed_message(failure: SaveFailure) -> ToastMessage {
    match failure {
        SaveFailure::Locked => ToastMessage::Locked,
        SaveFailure::KeyUnavailable => ToastMessage::KeyUnavailable,
        SaveFailure::ItemGone => ToastMessage::ItemGone,
        SaveFailure::FileMissing => ToastMessage::ItemFileMissing,
        SaveFailure::ListGone => ToastMessage::ListGone,
        SaveFailure::Storage => ToastMessage::StorageFailed,
        SaveFailure::Other => ToastMessage::NotSaved,
    }
}

/// The toast for an item that could not be opened.
pub(in crate::controller) fn open_failed(error: &snipdeck_store::Error) -> Toast {
    let message = match SaveFailure::of(error) {
        SaveFailure::Locked => ToastMessage::Locked,
        SaveFailure::KeyUnavailable => ToastMessage::LibraryKeyNotOpened,
        SaveFailure::ItemGone | SaveFailure::ListGone => ToastMessage::ItemGone,
        SaveFailure::FileMissing => ToastMessage::ItemFileMissing,
        SaveFailure::Storage | SaveFailure::Other => ToastMessage::NotOpened,
    };
    Toast {
        kind: ToastKind::Danger,
        message,
    }
}
