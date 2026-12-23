//! Opening the item editor on a new or an existing item.

use std::collections::BTreeSet;

use snipdeck_core::{Format, ItemId, ItemKind, ListId, Name, TagId, TriggerOptions};
use snipdeck_store::name_key;

use super::super::{Controller, Library, Toast, ToastKind, ToastMessage};
use super::{ItemEditorSlot, ItemTarget, Problems, TagEntry, open_failed};
use crate::{
    capture,
    drafts::{Draft, DraftBase, DraftKey, text_digest},
    host::ClipboardText,
    item_editor::{self, AttachmentView, EditorInput, EditorProblem, Origin},
    usecase,
};
use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    // ---- Opening -------------------------------------------------------------------------------

    /// Whether an item editor is open.
    #[must_use]
    pub fn item_editor_open(&self) -> bool {
        self.item_editor.is_some()
    }

    /// Opens the editor on a new item in the list `origin` is showing. With no list at all a
    /// toast says to add one.
    pub fn open_new_item(&mut self, origin: Origin) {
        if self.editor_in_the_way(Some(ItemTarget::New)) {
            return;
        }
        self.main_fresh();
        let Some(list) = self.new_item_list(origin) else {
            self.show_toast(Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::NoListToSave,
            });
            return;
        };
        match self.new_slot(list) {
            Ok(mut slot) => {
                slot.insert_after = self.cursor_anchor(origin);
                self.install_item_editor(slot);
            }
            Err(e) => self.show_toast(open_failed(&e)),
        }
    }

    /// The item a new item opened from `origin` goes after: the row at the cursor, when the list
    /// shown is in manual order (any other order puts a new item where the order says).
    fn cursor_anchor(&self, origin: Origin) -> Option<ItemId> {
        match origin {
            Origin::Main => self
                .main
                .reorderable()
                .then(|| self.main.keys().get(self.main.cursor()).copied())
                .flatten()
                .and_then(|k| match k {
                    crate::main_window::Key::Item(id) => Some(id),
                    _ => None,
                }),
            Origin::Panel => self
                .model
                .reorderable()
                .then(|| self.model.selected())
                .flatten(),
        }
    }

    /// Ctrl+Shift+Enter or More options in the quick-add field: the full editor on a new item whose content is `text`
    /// (a lone web address makes it a Link), titled `title` (empty: it comes from the first line).
    /// `kind` and `sensitive` are what the quick box had chosen; with no kind, the text decides.
    pub fn open_new_item_with(
        &mut self,
        origin: Origin,
        text: &str,
        title: &str,
        kind: Option<ItemKind>,
        sensitive: bool,
    ) {
        if self.editor_in_the_way(None) {
            return;
        }
        self.main_fresh();
        let Some(list) = self.new_item_list(origin) else {
            self.show_toast(Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::NoListToSave,
            });
            return;
        };
        self.open_text_in(
            list,
            self.cursor_anchor(origin),
            text,
            title,
            kind,
            sensitive,
        );
    }

    /// The template worked out from the selected items, in the editor on a new item of `list`.
    pub(in crate::controller) fn open_learned_template(
        &mut self,
        list: ListId,
        made: snipdeck_core::template::learn::Learned,
        sensitive: bool,
    ) {
        if self.raise_item_editor() {
            return;
        }
        let after = self.cursor_anchor(Origin::Main);
        // A title is never encrypted: a sensitive one is left for the user to give.
        let title = if sensitive { "" } else { &made.title };
        self.open_text_in(
            list,
            after,
            &made.text,
            title,
            Some(ItemKind::Template),
            sensitive,
        );
        if let Some(slot) = &mut self.item_editor {
            slot.learned = true;
            slot.questions = made.questions;
        }
    }

    /// Opens the editor on a new item in `list`, after `after`, that holds what the caller gives.
    fn open_text_in(
        &mut self,
        list: ListId,
        after: Option<ItemId>,
        text: &str,
        title: &str,
        kind: Option<ItemKind>,
        sensitive: bool,
    ) {
        match self.new_slot(list) {
            Ok(mut slot) => {
                slot.insert_after = after;
                if !text.trim().is_empty() {
                    slot.fields.kind =
                        kind.unwrap_or_else(|| crate::paste_create::kind_of_text(text));
                    text.trim_end().clone_into(&mut slot.fields.content);
                }
                title.trim().clone_into(&mut slot.fields.title);
                slot.fields.sensitive = sensitive;
                if slot.fields.kind == ItemKind::Template
                    && let Err(p) = item_editor::check_template(
                        &slot.fields.content,
                        &usecase::StoreSnippets::new(&self.store),
                    )
                {
                    slot.problems.content = Some(p);
                }
                // Text the caller supplied is the point of this editor: an old draft of a New
                // item neither replaces it nor is cleared by it.
                let empty = text.trim().is_empty() && slot.fields.title.is_empty();
                if empty && !sensitive {
                    self.install_item_editor(slot);
                } else {
                    self.item_editor_seq += 1;
                    slot.seq = self.item_editor_seq;
                    // The kept draft of a half-typed new item stays as it is: this editor neither saves over it nor clears it
                    // (library 3), and keeps its own beside it.
                    self.take_new_key(&mut slot);
                    let fields = slot.fields.clone();
                    self.item_editor = Some(slot);
                    // The box the text came from is empty now: from here on this is the only copy.
                    self.item_editor_autosave(&fields);
                }
            }
            Err(e) => self.show_toast(open_failed(&e)),
        }
    }

    /// [`Self::open_new_item_with`], answering whether the editor now holds the text: false when an
    /// editor was already open (it is raised, the text is not taken) or none could be opened.
    pub fn open_new_item_with_taken(
        &mut self,
        origin: Origin,
        text: &str,
        title: &str,
        kind: Option<ItemKind>,
        sensitive: bool,
    ) -> bool {
        let was_open = self.item_editor.is_some();
        self.open_new_item_with(origin, text, title, kind, sensitive);
        !was_open && self.item_editor.is_some()
    }

    /// Ctrl+V with a secret on the clipboard: the editor on a new item in `list` holding `text`,
    /// Sensitive on, and a toast that says why nothing was saved. The editor starts clean (no
    /// draft is read) and leaves any draft of a half-typed new item alone. An editor that is
    /// already open is kept as it is and the toast says the paste was not added.
    pub(in crate::controller) fn open_new_item_secret(&mut self, list: ListId, text: &str) {
        if self.raise_item_editor() {
            self.show_toast(Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::PasteNotAddedEditorOpen,
            });
            return;
        }
        match self.new_slot(list) {
            Ok(mut slot) => {
                slot.fields.kind = crate::paste_create::kind_of_text(text);
                text.clone_into(&mut slot.fields.content);
                slot.fields.sensitive = true;
                slot.no_draft = true;
                self.item_editor_seq += 1;
                slot.seq = self.item_editor_seq;
                self.item_editor = Some(slot);
                self.show_toast(Toast {
                    kind: ToastKind::Neutral,
                    message: ToastMessage::LooksSecret,
                });
            }
            Err(e) => self.show_toast(open_failed(&e)),
        }
    }

    /// "Sensitive" in an item's menu: the item with the flag flipped, saved through the editor's own
    /// path (the content is encrypted or decrypted there). A refusal leaves the editor open with its
    /// reason. So does an item with unsaved changes from an earlier editor: they are shown with the
    /// flag flipped, for the person to save or discard.
    pub fn toggle_item_sensitive(&mut self, id: ItemId) {
        if self.editor_in_the_way(Some(ItemTarget::Item(id))) {
            return;
        }
        match self.existing_slot(id) {
            Ok(slot) => {
                let mut input = slot.fields.clone();
                input.sensitive = !input.sensitive;
                self.install_item_editor(slot);
                match self.item_editor.as_mut().filter(|s| s.restored) {
                    Some(slot) => {
                        slot.fields.sensitive = input.sensitive;
                        slot.live_sensitive = input.sensitive;
                        slot.keep_draft = true;
                    }
                    None => self.item_editor_save(&input),
                }
            }
            Err(e) => self.show_toast(open_failed(&e)),
        }
    }

    /// Opens the editor on item `id` (Ctrl+E, a double-click, Edit in a menu). A sensitive item
    /// needs the library key: it is opened first, and a key that cannot be opened is a toast.
    pub fn open_item_editor(&mut self, id: ItemId) {
        if self.editor_in_the_way(Some(ItemTarget::Item(id))) {
            return;
        }
        match self.existing_slot(id) {
            Ok(slot) => self.install_item_editor(slot),
            Err(e) => self.show_toast(open_failed(&e)),
        }
    }

    /// Opens the item editor with "More options" open and the keyboard in "New tag" (the Tags
    /// choice's "New tag…"). An editor already open for the item is raised and given the same.
    pub fn open_item_editor_on_new_tag(&mut self, id: ItemId) {
        self.open_item_editor(id);
        if let Some(slot) = self.item_editor.as_mut()
            && slot.target == ItemTarget::Item(id)
        {
            slot.focus_tag = true;
        }
    }

    /// Opens the item editor with "More options" open and the keyboard in "Title" ("Rename").
    /// An editor already open for the item is raised and given the same.
    pub fn open_item_editor_on_title(&mut self, id: ItemId) {
        self.open_item_editor(id);
        if let Some(slot) = self.item_editor.as_mut()
            && slot.target == ItemTarget::Item(id)
        {
            slot.focus_title = true;
        }
    }

    /// Ctrl+E in the Picker on result row `index`: closes the Picker and edits that item.
    pub fn picker_edit(&mut self, index: usize) {
        let Some(id) = self.picker.as_ref().and_then(|p| p.item_at(index)) else {
            return;
        };
        self.picker = None;
        self.open_item_editor(id);
    }

    /// Brings an open editor to the front, as [`raise_item_editor`](Self::raise_item_editor) does. One that
    /// holds something other than `asked` (`None`: a new item with a text of its own) also says so, with both
    /// names: only one item is edited at a time.
    fn editor_in_the_way(&mut self, asked: Option<ItemTarget>) -> bool {
        if !self.raise_item_editor() {
            return false;
        }
        let name = |target: Option<ItemTarget>| match target {
            None | Some(ItemTarget::New) => String::new(),
            Some(ItemTarget::Item(id)) => self
                .store
                .item(id)
                .map(|i| crate::toast::item_name(&i.title, &i.preview))
                .unwrap_or_default(),
        };
        let line = self
            .item_editor
            .as_ref()
            .filter(|slot| Some(slot.target) != asked)
            .map(|slot| EditorProblem::AnotherOpen {
                open: name(Some(slot.target)),
                asked: name(asked),
            });
        if let Some(slot) = self.item_editor.as_mut()
            && matches!(
                slot.problems.banner,
                None | Some(EditorProblem::AnotherOpen { .. })
            )
        {
            // A failure that is shown stays: it matters more.
            slot.problems.banner = line;
        }
        true
    }

    /// Brings an open editor to the front. True when there was one.
    pub(in crate::controller) fn raise_item_editor(&mut self) -> bool {
        match self.item_editor.as_mut() {
            Some(slot) => {
                slot.raise += 1;
                // A plain raise asks for no field: "New tag…" sets it again after this.
                slot.focus_tag = false;
                slot.focus_title = false;
                true
            }
            None => false,
        }
    }

    pub(in crate::controller) fn new_item_list(&self, origin: Origin) -> Option<ListId> {
        let shown = match origin {
            Origin::Main => self
                .main
                .open_list()
                .or_else(|| self.main.lists().first())
                .map(|l| l.id),
            Origin::Panel => self.model.list().map(|l| l.id),
        };
        shown.or_else(|| {
            capture::default_list(&self.store, None)
                .ok()
                .flatten()
                .map(|d| d.id)
        })
    }

    /// The lists of `list`'s board, and the position of `list` among them.
    pub(super) fn list_choices(
        &self,
        list: ListId,
    ) -> snipdeck_store::Result<(Vec<(ListId, String)>, usize)> {
        let board = self.store.list(list)?.board_id;
        let lists: Vec<(ListId, String)> = self
            .store
            .lists(board)?
            .into_iter()
            .map(|l| (l.id, l.name.as_str().to_owned()))
            .collect();
        let at = lists.iter().position(|(id, _)| *id == list).unwrap_or(0);
        Ok((lists, at))
    }

    pub(super) fn tag_entries(
        &self,
        ticked: &BTreeSet<TagId>,
    ) -> snipdeck_store::Result<Vec<TagEntry>> {
        Ok(self
            .store
            .tags()?
            .into_iter()
            .map(|t| TagEntry {
                checked: ticked.contains(&t.id),
                id: t.id,
                name: t.name.as_str().to_owned(),
                pending: false,
            })
            .collect())
    }

    pub(super) fn new_slot(&self, list: ListId) -> snipdeck_store::Result<ItemEditorSlot> {
        let (lists, list_index) = self.list_choices(list)?;
        let fields = EditorInput {
            kind: ItemKind::Text,
            title: String::new(),
            content: String::new(),
            sensitive: false,
            always_plain: false,
            list_index,
            source_path: String::new(),
            label: None,
        };
        let mut slot = ItemEditorSlot {
            seq: 0,
            raise: 0,
            awaiting: None,
            focus_tag: false,
            focus_title: false,
            target: ItemTarget::New,
            fields: fields.clone(),
            lists,
            tags: self.tag_entries(&BTreeSet::new())?,
            problems: Problems::default(),
            original_kind: ItemKind::Text,
            original_sensitive: false,
            trigger: String::new(),
            trigger_options: TriggerOptions::default(),
            allow_duplicate: false,
            original_trigger: String::new(),
            original_options: TriggerOptions::default(),
            original_text: None,
            formatted: false,
            drop_formats: false,
            opened: None,
            insert_after: None,
            learned: false,
            questions: Vec::new(),
            made: None,
            stamp: None,
            draft_base: None,
            attachment: None,
            restored: false,
            baseline: Draft::new(
                None,
                ItemKind::Text,
                String::new(),
                String::new(),
                String::new(),
                Vec::new(),
                Vec::new(),
                String::new(),
            ),
            last_draft: None,
            new_key: DraftKey::New,
            draft_cleared: false,
            no_draft: false,
            keep_draft: false,
            draft_failed_told: false,
            live_sensitive: false,
            unreadable: None,
            latest: None,
        };
        slot.baseline = slot.draft_of(&fields);
        Ok(slot)
    }

    /// The whole text of a text item: the window shows it a part at a time.
    fn whole_text(&self, id: ItemId) -> snipdeck_store::Result<String> {
        let text = usecase::item_text(&self.store, id).map_err(|e| match e {
            usecase::UseError::Store(e) => e,
            _ => snipdeck_store::Error::Invalid("the item's text is not text".to_owned()),
        })?;
        Ok(text.unwrap_or_default())
    }

    pub(super) fn existing_slot(&mut self, id: ItemId) -> snipdeck_store::Result<ItemEditorSlot> {
        let item = self.store.item(id)?;
        if item.sensitive {
            // Opening decrypts the text: the key first.
            self.ensure_key(false)?;
            self.note_activity();
        }
        let (lists, list_index) = self.list_choices(item.list_id)?;
        let mut fields = EditorInput {
            kind: item.kind,
            title: item.title.clone(),
            content: String::new(),
            sensitive: item.sensitive,
            always_plain: item.always_plain,
            list_index,
            source_path: String::new(),
            label: item.label,
        };
        let (mut original_text, mut attachment) = (None, None);
        if item_editor::is_text_kind(item.kind) {
            let text = self.whole_text(id)?;
            fields.content.clone_from(&text);
            original_text = Some(text);
        } else {
            attachment = Some(self.attachment_of(item.kind, id)?);
        }
        let tags = self.tag_entries(&item.tags)?;
        // A secret keeps no formatting (and its content is not read here for a flag).
        let formatted = !item.sensitive
            && item_editor::is_text_kind(item.kind)
            && self
                .store
                .formats(id)?
                .iter()
                .any(|f| matches!(f, Format::Html(_) | Format::Rtf(_)));
        let held = if item.sensitive {
            None
        } else {
            self.store.trigger_of(id)?
        };
        let trigger = held
            .as_ref()
            .map(|t| t.as_str().to_owned())
            .unwrap_or_default();
        let options = held.map(|t| t.options()).unwrap_or_default();
        let mut slot = ItemEditorSlot {
            seq: 0,
            raise: 0,
            awaiting: None,
            focus_tag: false,
            focus_title: false,
            target: ItemTarget::Item(id),
            fields: fields.clone(),
            lists,
            tags,
            problems: Problems::default(),
            original_kind: item.kind,
            original_sensitive: item.sensitive,
            trigger: trigger.clone(),
            trigger_options: options,
            allow_duplicate: false,
            original_trigger: trigger,
            original_options: options,
            original_text,
            formatted,
            drop_formats: false,
            opened: Some(item.clone()),
            insert_after: None,
            learned: false,
            questions: Vec::new(),
            made: None,
            stamp: Some(item.updated_at.to_string()),
            draft_base: None,
            attachment,
            restored: false,
            baseline: Draft::new(
                None,
                item.kind,
                String::new(),
                String::new(),
                String::new(),
                Vec::new(),
                Vec::new(),
                String::new(),
            ),
            last_draft: None,
            new_key: DraftKey::New,
            draft_cleared: false,
            no_draft: false,
            keep_draft: false,
            draft_failed_told: false,
            live_sensitive: false,
            unreadable: None,
            latest: None,
        };
        if !item.sensitive {
            slot.draft_base = Some(slot.draft_of(&fields).as_base());
        }
        slot.baseline = slot.draft_of(&fields);
        Ok(slot)
    }

    /// What an existing Image or File item holds.
    pub(super) fn attachment_of(
        &self,
        kind: ItemKind,
        id: ItemId,
    ) -> snipdeck_store::Result<AttachmentView> {
        let formats = self.store.formats(id)?;
        let mut view = AttachmentView {
            kind,
            name: String::new(),
            files: 0,
            bytes: 0,
            dimensions: None,
            preview: None,
        };
        for format in &formats {
            match format {
                Format::Png(content) if kind == ItemKind::Image => {
                    view.files = 1;
                    view.bytes = content.len();
                    let bytes = self.store.read(content)?;
                    view.dimensions = item_editor::png_size(&bytes);
                    view.preview = item_editor::decode_preview(&bytes);
                }
                Format::Files(entries) if kind == ItemKind::File => {
                    view.files = entries.len();
                    view.name = entries
                        .first()
                        .map(|e| e.name().to_owned())
                        .unwrap_or_default();
                    view.bytes = entries.iter().map(|e| e.content().len()).sum();
                }
                _ => {}
            }
        }
        Ok(view)
    }

    /// Gives the slot its number, restores a draft into it, and makes it the open editor.
    pub(super) fn install_item_editor(&mut self, mut slot: ItemEditorSlot) {
        self.item_editor_seq += 1;
        slot.seq = self.item_editor_seq;
        self.restore_draft(&mut slot);
        self.item_editor = Some(slot);
    }

    /// Puts the draft of this editor, if there is a usable one, into the fields. Over an item that
    /// changed since, only what was typed is put back: a field left alone follows the item. A draft
    /// that does not say what it left alone (an older version wrote it) is stale then, and is
    /// removed. A sensitive item has no draft (see [`crate::drafts`]): one left from before it
    /// became sensitive is put back and leaves the disk.
    pub(super) fn restore_draft(&self, slot: &mut ItemEditorSlot) {
        let Some(drafts) = self.editor_env.drafts.as_ref() else {
            return;
        };
        // The half-typed new item first; once that one is saved or discarded, the one kept beside it.
        if slot.is_new() {
            match DraftKey::new_items().find(|key| self.has_draft(*key)) {
                Some(key) => slot.new_key = key,
                None => self.take_new_key(slot),
            }
        }
        let key = slot.draft_key();
        let Some(draft) = drafts.load(key) else {
            return;
        };
        let fresh = match slot.target {
            ItemTarget::New => true,
            ItemTarget::Item(_) => draft.opened.is_some() || draft.base == slot.stamp,
        };
        if (!fresh || slot.original_sensitive)
            && let Err(e) = drafts.clear(key)
        {
            crate::trace!("stale draft not removed: {e}");
        }
        if !fresh {
            return;
        }
        // Whether a field was changed in the editor that left the draft.
        let base = draft.opened.as_ref();
        let typed = |field: fn(&DraftBase) -> &str, now: &str| base.is_none_or(|b| field(b) != now);
        let existing_text = !slot.is_new() && item_editor::is_text_kind(slot.original_kind);
        if let Some(kind) = draft.item_kind()
            && typed(|b| &b.kind, &draft.kind)
        {
            let allowed = match slot.target {
                ItemTarget::New => true,
                ItemTarget::Item(_) => existing_text && item_editor::is_text_kind(kind),
            };
            if allowed {
                slot.fields.kind = kind;
            }
        }
        if typed(|b| &b.title, &draft.title) {
            slot.fields.title.clone_from(&draft.title);
        }
        if base.is_none_or(|b| b.label != draft.label) {
            slot.fields.label = draft.item_label();
        }
        if item_editor::is_text_kind(slot.fields.kind)
            && typed(|b| &b.content, &text_digest(&draft.content))
        {
            slot.fields.content.clone_from(&draft.content);
        }
        if let Some(at) = slot
            .lists
            .iter()
            .position(|(id, _)| id.to_string() == draft.list)
            && typed(|b| &b.list, &draft.list)
        {
            slot.fields.list_index = at;
        }
        if let Some(trigger) = &draft.trigger
            && base.is_none_or(|b| b.trigger != draft.trigger)
        {
            slot.trigger.clone_from(&trigger.text);
            slot.trigger_options = trigger.options();
        }
        if let Some(always_plain) = draft.always_plain
            && base.is_none_or(|b| b.always_plain != draft.always_plain)
        {
            slot.fields.always_plain = always_plain;
        }
        // The file of a new item, or the one chosen to replace what an item holds.
        if slot.is_new() || !item_editor::is_text_kind(slot.original_kind) {
            slot.fields.source_path.clone_from(&draft.source_path);
        }
        for tag in &mut slot.tags {
            let id = tag.id.to_string();
            let ticked = draft.tags.contains(&id);
            if base.is_none_or(|b| b.tags.contains(&id) != ticked) {
                tag.checked = ticked;
            }
        }
        for name in &draft.new_tags {
            // A name that is refused now (it was fine when typed) is simply not restored.
            let _ = Self::add_pending_tag(&mut slot.tags, name);
        }
        slot.restored = true;
        if !slot.original_sensitive {
            // It is on the disk: emptying the editor removes it there too.
            slot.last_draft = Some(draft);
        }
    }

    /// Gives a new item's editor a draft of its own, beside those that are there (also one that
    /// cannot be read).
    pub(super) fn take_new_key(&self, slot: &mut ItemEditorSlot) {
        let drafts = self.editor_env.drafts.as_ref();
        match DraftKey::new_items().find(|key| drafts.is_none_or(|d| d.is_free(*key))) {
            Some(key) => slot.new_key = key,
            None => slot.no_draft = true,
        }
    }

    /// Ticks the tag called `name`, making a pending one if none has that name. Returns the
    /// refusal of the name, if any.
    pub(super) fn add_pending_tag(
        tags: &mut Vec<TagEntry>,
        name: &str,
    ) -> Result<(), EditorProblem> {
        let name = Name::new(name).map_err(|e| {
            EditorProblem::Tag(
                crate::main_window::NameError::of(&e)
                    .unwrap_or(crate::main_window::NameError::Empty),
            )
        })?;
        let key = name_key(name.as_str());
        if let Some(tag) = tags.iter_mut().find(|t| name_key(&t.name) == key) {
            tag.checked = true;
        } else {
            tags.push(TagEntry {
                id: TagId::generate(),
                name: name.as_str().to_owned(),
                checked: true,
                pending: true,
            });
        }
        Ok(())
    }
}
