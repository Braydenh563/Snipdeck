//! The shared back half of every import: a validated [`Plan`] and the code that writes it.
//!
//! Each source (archive, folder, Ditto, `CopyQ`) first turns its input into a `Plan`, doing all
//! validation on the way. [`apply`] then writes it. Everything that can be checked without
//! touching the library is checked before `apply` starts, so failures after that point are
//! I/O or database errors.
//!
//! # Atomicity
//!
//! `apply` writes the whole plan inside one store transaction
//! ([`Library::atomically`], [`snipdeck_store::Store::transaction`]): the boards, lists, items,
//! tags and blob files it adds all commit together or not at all. On any error, or a panic,
//! the database is as it was and the blob files the import created are deleted; existing
//! records are never modified. A crash in the middle leaves no partial board, only
//! unreferenced blob files that `Store::gc_blobs` removes.

use std::collections::{BTreeSet, HashMap, HashSet};

use snipdeck_core::{
    BlobRef, Board, BoardId, Colour, Content, FileEntry, Format, FormatKind, Formats, Group,
    GroupId, Item, ItemId, ItemKind, List, ListIcon, ListId, ListView, MAX_GROUP_DEPTH, Name,
    Placement, Sort, Tag, TagId, Timestamp, Trigger,
};
use snipdeck_store::crypto::{DataKey, Slot};
use snipdeck_store::{
    Batch, BlobStore, BoardRepo, GroupEnd, GroupRepo, ItemRepo, ListRepo, TagRepo, TrashRepo,
    TriggerRepo, UnreadableWhy, name_key,
};

use crate::error::{Error, Result};
use crate::report::{ImportReport, Note, Warning};

/// Everything this crate needs from storage; [`snipdeck_store::Store`] implements it.
pub trait Library:
    BoardRepo + ListRepo + ItemRepo + GroupRepo + TriggerRepo + TagRepo + TrashRepo + BlobStore
{
    /// The library's data key while it is unlocked, for [`KeySource::Library`](crate::KeySource)
    /// and for callers that pass it to an export. `None` if the library has no key or is locked.
    fn data_key(&self) -> Option<&DataKey>;

    /// The library's stable id (see [`snipdeck_store::Store::library_id`]); `None` when it has
    /// none, as for an in-memory library. Backups carry it.
    fn library_id(&self) -> Option<String> {
        None
    }

    /// The data keys the library was sealed under before the current one, newest first
    /// ([`snipdeck_store::Store::older_keys`]): a backup made before a password change opens
    /// with one of them. Empty while locked.
    fn older_keys(&self) -> Vec<DataKey> {
        Vec::new()
    }

    /// The library's key record and key history as stored, for a backup to carry
    /// ([`snipdeck_store::Store::key_record`], [`snipdeck_store::Store::key_history`]). `None`
    /// without a key ring.
    fn key_material(&self) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
        None
    }

    /// The stored envelopes of an encrypted item, for a backup of a locked library
    /// ([`snipdeck_store::Store::sealed_formats`]). `None` for an item that is not encrypted.
    ///
    /// # Errors
    ///
    /// A storage error.
    fn sealed_formats(&self, _item: ItemId) -> Result<Option<Formats>> {
        Ok(None)
    }

    /// Runs `f` as one atomic unit: everything it writes through the [`Batch`] commits
    /// together when `f` returns `Ok`, and none of it (blob files included) remains if it
    /// returns `Err` or panics. See [`snipdeck_store::Batch`].
    ///
    /// # Errors
    ///
    /// What `f` returns, or a storage error if the transaction cannot start or commit.
    fn atomically<T>(&mut self, f: impl FnOnce(&mut Batch<'_>) -> Result<T>) -> Result<T>;
}

impl Library for snipdeck_store::Store {
    fn data_key(&self) -> Option<&DataKey> {
        snipdeck_store::Store::data_key(self)
    }

    fn library_id(&self) -> Option<String> {
        snipdeck_store::Store::library_id(self)
    }

    fn older_keys(&self) -> Vec<DataKey> {
        snipdeck_store::Store::older_keys(self).unwrap_or_default()
    }

    fn key_material(&self) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
        let record = snipdeck_store::Store::key_record(self).ok()??;
        let history = snipdeck_store::Store::key_history(self).ok().flatten();
        Some((record.as_bytes().to_vec(), history))
    }

    fn sealed_formats(&self, item: ItemId) -> Result<Option<Formats>> {
        Ok(snipdeck_store::Store::sealed_formats(self, item)?)
    }

    fn atomically<T>(&mut self, f: impl FnOnce(&mut Batch<'_>) -> Result<T>) -> Result<T> {
        self.transaction(f)
    }
}

/// Where the bytes of a payload come from.
#[derive(Debug)]
pub(crate) enum Source {
    /// Already in memory.
    Bytes(Vec<u8>),
    /// Fetched on demand, from the archive.
    Asset(AssetRef),
}

/// An archive asset, and the archive item whose id authenticates it if it is encrypted.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AssetRef {
    pub hash: BlobRef,
    /// The archive item and slot that authenticate the payload, when it is encrypted.
    pub encrypted_for: Option<(ItemId, Slot)>,
}

#[derive(Debug)]
pub(crate) struct PlanFile {
    pub name: String,
    pub source: Source,
}

#[derive(Debug)]
pub(crate) enum PlanFormat {
    Single { kind: FormatKind, source: Source },
    Files(Vec<PlanFile>),
}

#[derive(Debug)]
pub(crate) struct PlanItem {
    /// The id the item had in the archive it came from; a restore uses it to recognise an item
    /// the library still has under another title or in another list.
    pub origin: Option<ItemId>,
    pub title: String,
    pub kind: ItemKind,
    pub pinned: bool,
    pub sensitive: bool,
    pub always_plain: bool,
    pub label: Option<Colour>,
    /// Index into [`PlanList::groups`].
    pub group: Option<usize>,
    /// The typed trigger; dropped with a note if another item already has it.
    pub trigger: Option<Trigger>,
    pub use_count: u32,
    pub last_used_at: Option<Timestamp>,
    pub source_app: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    /// Indexes into [`Plan::tags`].
    pub tags: BTreeSet<usize>,
    pub formats: Vec<PlanFormat>,
    /// The source's own preview; when `None` it is derived from the text format.
    pub preview: Option<String>,
    /// See [`ContentHasher`]; compared against the library to skip duplicates.
    pub content_hash: [u8; 32],
}

impl PlanItem {
    /// A plain text item from memory.
    pub(crate) fn text(title: String, text: String, now: Timestamp) -> Self {
        let mut hasher = ContentHasher::new();
        hasher.single(
            FormatKind::Text,
            blake3::hash(text.as_bytes()).as_bytes(),
            text.len() as u64,
        );
        Self {
            origin: None,
            title,
            kind: ItemKind::Text,
            pinned: false,
            sensitive: false,
            always_plain: false,
            label: None,
            group: None,
            trigger: None,
            use_count: 0,
            last_used_at: None,
            source_app: None,
            created_at: now,
            updated_at: now,
            tags: BTreeSet::new(),
            formats: vec![PlanFormat::Single {
                kind: FormatKind::Text,
                source: Source::Bytes(text.into_bytes()),
            }],
            preview: None,
            content_hash: hasher.finish(),
        }
    }
}

/// A group of a list in a plan.
#[derive(Debug)]
pub(crate) struct PlanGroup {
    /// The group's id in the archive it came from (see [`PlanItem::origin`]).
    pub origin: Option<GroupId>,
    pub name: Name,
    pub collapsed: bool,
    pub colour: Option<Colour>,
    /// The group it is nested in, an index into [`PlanList::groups`] (always an earlier one).
    pub parent: Option<usize>,
}

#[derive(Debug)]
pub(crate) struct PlanList {
    /// The list's id in the archive it came from (see [`PlanItem::origin`]).
    pub origin: Option<ListId>,
    pub name: Name,
    pub accent: Option<Colour>,
    pub icon: Option<ListIcon>,
    pub view: ListView,
    pub sort: Sort,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    /// Each group; items point at them by index.
    pub groups: Vec<PlanGroup>,
    pub items: Vec<PlanItem>,
}

impl PlanList {
    pub(crate) fn new(name: Name, now: Timestamp) -> Self {
        Self {
            origin: None,
            name,
            accent: None,
            icon: None,
            view: ListView::Comfortable,
            sort: Sort::MANUAL,
            created_at: now,
            updated_at: now,
            groups: Vec::new(),
            items: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct PlanBoard {
    /// The board's id in the archive it came from (see [`PlanItem::origin`]).
    pub origin: Option<snipdeck_core::BoardId>,
    pub name: Name,
    pub accent: Option<Colour>,
    pub icon: Option<ListIcon>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub lists: Vec<PlanList>,
}

#[derive(Debug, Default)]
pub(crate) struct Plan {
    pub tags: Vec<Name>,
    /// The colour of each tag, by the same index; a tag past the end has none.
    pub tag_colours: Vec<Option<Colour>>,
    /// The tag each tag is nested under, as an index into `tags`; a tag past the end is top-level.
    pub tag_parents: Vec<Option<usize>>,
    pub boards: Vec<PlanBoard>,
    /// A restore: boards and lists the library already has (by name) are reused, not added.
    pub reuse_existing: bool,
    /// The sensitive items taken out of `boards` because no key opened them.
    pub left_out: Vec<SensitiveItem>,
    /// A restore: files of items the library has whose bytes are gone or damaged, written again.
    pub mend: Vec<PlanFormat>,
}

/// A sensitive item, known by what is readable without its key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SensitiveItem {
    /// Its id in the library it comes from, if the source gives one.
    pub origin: Option<ItemId>,
    /// The name of its board.
    pub board: String,
    /// The name of its list.
    pub list: String,
    /// Its title.
    pub title: String,
    /// When it was last changed.
    pub updated_at: Timestamp,
}

/// Those of `items` that are not among `others`, each of which stands for one item. An item is
/// known by its id, in the same version or a newer one, or (a restore gives items new ids) by its
/// place, title and time of change. When in doubt it is reported.
#[must_use]
pub fn sensitive_not_among(
    items: &[SensitiveItem],
    others: &[SensitiveItem],
) -> Vec<SensitiveItem> {
    let mut versions: HashMap<ItemId, Timestamp> = HashMap::new();
    for other in others {
        if let Some(id) = other.origin {
            let newest = versions.entry(id).or_insert(other.updated_at);
            *newest = other.updated_at.max(*newest);
        }
    }
    let ids: HashSet<ItemId> = items.iter().filter_map(|item| item.origin).collect();
    // One that has its own id among `items` does not stand for another.
    let mut twins: HashMap<_, usize> = HashMap::new();
    for other in others {
        if other.origin.is_none_or(|id| !ids.contains(&id)) {
            *twins.entry(other.place()).or_default() += 1;
        }
    }
    items
        .iter()
        .filter(|item| {
            let by_id = item.origin.and_then(|id| versions.get(&id));
            if let Some(version) = by_id {
                return *version < item.updated_at;
            }
            match twins.get_mut(&item.place()) {
                Some(left) if *left > 0 => {
                    *left -= 1;
                    false
                }
                _ => true,
            }
        })
        .cloned()
        .collect()
}

impl SensitiveItem {
    fn place(&self) -> (&str, &str, &str, Timestamp) {
        (&self.board, &self.list, &self.title, self.updated_at)
    }
}

impl Plan {
    #[cfg(test)]
    pub(crate) fn item_count(&self) -> usize {
        self.boards
            .iter()
            .flat_map(|b| &b.lists)
            .map(|l| l.items.len())
            .sum()
    }
}

/// A hash of an item's content (not its title or flags), used to recognise duplicates.
///
/// `BLAKE3(for each format in order: kind key, 0, plaintext hash, plaintext length)`, with the
/// files of a `files` format listed as name, 0, hash, length. The plaintext hash of stored
/// content is the blob's own name for blobs and a fresh hash for inline bytes.
pub(crate) struct ContentHasher(blake3::Hasher);

impl ContentHasher {
    pub(crate) fn new() -> Self {
        Self(blake3::Hasher::new_derive_key("snipdeck content hash v1"))
    }

    pub(crate) fn single(&mut self, kind: FormatKind, hash: &[u8; 32], len: u64) {
        self.0.update(kind.key().as_bytes());
        self.0.update(&[0]);
        self.0.update(hash);
        self.0.update(&len.to_le_bytes());
    }

    pub(crate) fn files(&mut self, files: &[(&str, [u8; 32], u64)]) {
        self.0.update(FormatKind::Files.key().as_bytes());
        self.0.update(&[0]);
        self.0.update(&(files.len() as u64).to_le_bytes());
        for (name, hash, len) in files {
            self.0.update(name.as_bytes());
            self.0.update(&[0]);
            self.0.update(hash);
            self.0.update(&len.to_le_bytes());
        }
    }

    pub(crate) fn finish(self) -> [u8; 32] {
        *self.0.finalize().as_bytes()
    }
}

fn content_parts(content: &Content) -> ([u8; 32], u64) {
    match content {
        Content::Inline(inline) => (
            *blake3::hash(inline.as_bytes()).as_bytes(),
            inline.as_bytes().len() as u64,
        ),
        Content::Blob { blob, len } => (*blob.as_bytes(), *len),
    }
}

/// What [`existing_hashes`] found.
#[derive(Default)]
pub(crate) struct Hashes {
    /// The content hash of every item that is there: `None` for an encrypted item while the
    /// library is locked.
    pub(crate) by_item: HashMap<ItemId, Option<[u8; 32]>>,
    /// Plain items, not marked sensitive, whose rows are whole and a file of which is gone or
    /// damaged, with the content the rows name: the same bytes written again mend them.
    pub(crate) damaged: HashMap<ItemId, [u8; 32]>,
}

/// The content of every live item in `lib`, for skipping duplicates.
///
/// With `check_files` (a restore) every file is read: an item that is lost (damaged, or a file
/// of it is gone, cut short or holds other bytes) is not counted as there, so a backup brings it
/// back, and a failure that may go away by itself (no access, a failed read) is an error: taking
/// its item for lost would leave a second copy for good. Without it (an import) a plain item's
/// files are not looked at, and an item that cannot be read is left out.
///
/// Items stored in plain text are hashed from one pass over the tables
/// ([`ItemRepo::plain_formats`]), and their files are read one at a time. Encrypted items are
/// read one by one, as they need the data key, and so is every item when a bad row stops that
/// pass.
pub(crate) fn existing_hashes<L: ItemRepo + BlobStore>(
    lib: &L,
    check_files: bool,
) -> Result<Hashes> {
    let whole =
        |formats: &Formats| -> Result<bool> { Ok(!check_files || files_are_whole(lib, formats)?) };
    let mut found = Hashes::default();
    let mut seen = HashSet::new();
    let mut broken = HashMap::new();
    let plain = match lib.plain_formats() {
        Ok(plain) => plain,
        Err(e) if e.of_unreadable_item() == Some(UnreadableWhy::Damaged) => Vec::new(),
        Err(e) => return Err(e.into()),
    };
    for (id, formats) in plain {
        seen.insert(id);
        if whole(&formats)? {
            found.by_item.insert(id, Some(hash_formats(&formats)));
        } else {
            broken.insert(id, hash_formats(&formats));
        }
    }
    for item in lib.all_items()? {
        if seen.contains(&item.id) {
            if let Some(hash) = broken.get(&item.id).filter(|_| !item.sensitive) {
                found.damaged.insert(item.id, *hash);
            }
            continue;
        }
        match lib.formats(item.id) {
            Ok(formats) => {
                if whole(&formats)? {
                    found.by_item.insert(item.id, Some(hash_formats(&formats)));
                } else if !item.sensitive {
                    found.damaged.insert(item.id, hash_formats(&formats));
                }
            }
            // Locked: skipping the hash only means a duplicate of it is not recognised;
            // refusing would stop a restore of the public items into a locked library.
            Err(snipdeck_store::Error::EncryptionLocked) => {
                found.by_item.insert(item.id, None);
            }
            Err(e) if is_lost(&e) || (!check_files && e.of_unreadable_item().is_some()) => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(found)
}

/// Whether `e` says that something stored is gone or damaged for good, as against a failure
/// that may go away by itself.
fn is_lost(e: &snipdeck_store::Error) -> bool {
    use snipdeck_store::Error as E;
    matches!(e, E::NotFound { .. } | E::BlobCorrupt { .. })
        || e.of_unreadable_item() == Some(UnreadableWhy::Damaged)
}

/// Whether every file of `formats` can be read back as it was stored.
fn files_are_whole<L: BlobStore>(lib: &L, formats: &Formats) -> snipdeck_store::Result<bool> {
    for format in formats {
        let contents: Vec<&Content> = match format {
            Format::Text(c) | Format::Html(c) | Format::Rtf(c) | Format::Png(c) => vec![c],
            Format::Files(files) => files.iter().map(FileEntry::content).collect(),
        };
        for content in contents {
            match lib.read(content) {
                Ok(_) => {}
                Err(e) if is_lost(&e) => return Ok(false),
                Err(e) => return Err(e),
            }
        }
    }
    Ok(true)
}

pub(crate) fn hash_formats(formats: &Formats) -> [u8; 32] {
    let mut hasher = ContentHasher::new();
    for format in formats {
        match format {
            Format::Text(c) | Format::Html(c) | Format::Rtf(c) | Format::Png(c) => {
                let (hash, len) = content_parts(c);
                hasher.single(format.kind(), &hash, len);
            }
            Format::Files(files) => {
                let parts: Vec<_> = files
                    .iter()
                    .map(|f| {
                        let (hash, len) = content_parts(f.content());
                        (f.name(), hash, len)
                    })
                    .collect();
                hasher.files(&parts);
            }
        }
    }
    hasher.finish()
}

/// The first part of `bytes` as text, for building a preview without decoding megabytes.
fn preview_text(bytes: &[u8]) -> &str {
    const WINDOW: usize = 4096;
    let head = &bytes[..bytes.len().min(WINDOW)];
    match std::str::from_utf8(head) {
        Ok(text) => text,
        Err(e) => std::str::from_utf8(&head[..e.valid_up_to()]).unwrap_or(""),
    }
}

/// Writes `plan` into `lib` in one transaction (see the module docs). On any error nothing is
/// added and the error is returned; on success the report counts what was added.
///
/// The payloads held in memory are moved out of `plan` as they are written (each is used once),
/// so the plan cannot be applied a second time.
pub(crate) fn apply<L: Library>(
    lib: &mut L,
    plan: &mut Plan,
    fetch: &mut dyn FnMut(&AssetRef) -> Result<Vec<u8>>,
    mut report: ImportReport,
) -> Result<ImportReport> {
    lib.atomically(|batch| write(batch, plan, fetch, &mut report))?;
    Ok(report)
}

/// The tags a write creates or finds: those a kept item uses and the tags above them, with each
/// parent before its children (fewer ancestors first).
fn tags_in_use(plan: &Plan) -> Vec<usize> {
    // A restore (`reuse_existing`) keeps every tag; an import only those a kept item uses.
    let mut used: HashSet<usize> = if plan.reuse_existing {
        (0..plan.tags.len()).collect()
    } else {
        plan.boards
            .iter()
            .flat_map(|b| &b.lists)
            .flat_map(|l| &l.items)
            .flat_map(|i| i.tags.iter().copied())
            .collect()
    };
    let parent_of = |index: usize| plan.tag_parents.get(index).copied().flatten();
    for start in used.clone() {
        let mut at = parent_of(start);
        while let Some(index) = at {
            if !used.insert(index) {
                break;
            }
            at = parent_of(index);
        }
    }
    let mut order: Vec<usize> = used.iter().copied().collect();
    let depth = |index: usize| {
        let mut n = 0;
        let mut at = parent_of(index);
        while let Some(p) = at {
            n += 1;
            if n > 64 {
                break;
            }
            at = parent_of(p);
        }
        n
    };
    order.sort_by_key(|i| (depth(*i), *i));
    order
}

/// Creates the tags the plan needs (existing ones are reused by name and keep their place; the
/// rest are created parent first); the plan's tag index to the library's id.
fn write_tags(
    lib: &mut Batch<'_>,
    plan: &Plan,
    report: &mut ImportReport,
) -> Result<HashMap<usize, TagId>> {
    let parent_of = |index: usize| plan.tag_parents.get(index).copied().flatten();
    let order = tags_in_use(plan);
    let mut by_key: HashMap<String, TagId> = lib
        .tags()?
        .into_iter()
        .map(|t| (name_key(t.name.as_str()), t.id))
        .collect();
    let mut tag_ids: HashMap<usize, TagId> = HashMap::new();
    for index in order {
        let name = &plan.tags[index];
        let key = name_key(name.as_str());
        let id = if let Some(id) = by_key.get(&key) {
            *id
        } else {
            let mut tag = Tag::new(name.clone());
            tag.colour = plan.tag_colours.get(index).copied().flatten();
            tag.parent = parent_of(index).and_then(|p| tag_ids.get(&p).copied());
            lib.insert_tag(&tag)?;
            by_key.insert(key, tag.id);
            report.tags_added += 1;
            tag.id
        };
        tag_ids.insert(index, id);
    }
    Ok(tag_ids)
}

/// `created`, or `nth + 1` nanoseconds after `home` when it is not later than the oldest live
/// board. `nth` counts the boards moved so far, so their order among themselves is kept.
fn after_home(created: Timestamp, home: Option<Timestamp>, nth: i64) -> Timestamp {
    match home {
        Some(home) if created <= home => home
            .checked_add(jiff::SignedDuration::from_nanos(nth.saturating_add(1)))
            .unwrap_or(created),
        _ => created,
    }
}

/// The live boards and lists a restore may reuse, by id and by name.
#[derive(Default)]
struct Existing {
    board_ids: HashSet<BoardId>,
    /// The first board of each name, in the library's order.
    board_names: HashMap<String, BoardId>,
    list_ids: HashSet<ListId>,
    /// The lists the library had before the restore began.
    live_lists: HashSet<ListId>,
    /// The first list of each name in each board.
    list_names: HashMap<(BoardId, String), ListId>,
}

impl Existing {
    fn read(lib: &Batch<'_>, boards: &[Board]) -> Result<Self> {
        let mut have = Self::default();
        for board in boards {
            have.add_board(board);
            for list in lib.lists(board.id)? {
                have.live_lists.insert(list.id);
                have.add_list(&list);
            }
        }
        Ok(have)
    }

    fn add_board(&mut self, board: &Board) {
        self.board_ids.insert(board.id);
        self.board_names
            .entry(name_key(board.name.as_str()))
            .or_insert(board.id);
    }

    fn add_list(&mut self, list: &List) {
        self.list_ids.insert(list.id);
        self.list_names
            .entry((list.board_id, name_key(list.name.as_str())))
            .or_insert(list.id);
    }

    /// The board with this id, or else the first with this name.
    fn board(&self, origin: Option<BoardId>, name: &str) -> Option<BoardId> {
        origin
            .filter(|id| self.board_ids.contains(id))
            .or_else(|| self.board_names.get(&name_key(name)).copied())
    }

    /// The list with this id, in whatever board it is now, or else the first with this name
    /// in `board`.
    fn list(&self, board: BoardId, origin: Option<ListId>, name: &str) -> Option<ListId> {
        origin
            .filter(|id| self.list_ids.contains(id))
            .or_else(|| self.list_names.get(&(board, name_key(name))).copied())
    }
}

/// A sensitive item has no trigger: a file that gives it one is told so, by the preview and the
/// write alike.
pub(crate) fn note_sensitive_trigger(report: &mut ImportReport, title: &str, trigger: &Trigger) {
    report.warn(Warning::Note(Note::TriggerOnSensitive {
        item: title.to_owned(),
        trigger: trigger.to_string(),
    }));
}

/// Records what became of one item's trigger. `claim` is the answer of the index of codes in
/// use ([`snipdeck_core::TriggerIndex::claim`]): `None` when another snippet holds the code (the
/// library's, or an earlier one of this import), so the newcomer comes in without it; else the
/// codes it overlaps with. The preview and the write both report through this, from the same
/// index, so what the preview lists is what the write installs (audit 2026-12-20, A2-7). Returns
/// whether the code is installed.
pub(crate) fn note_trigger(
    report: &mut ImportReport,
    title: &str,
    trigger: &Trigger,
    claim: Option<Vec<Trigger>>,
) -> bool {
    let Some(overlap) = claim else {
        report.warn(Warning::Note(Note::TriggerTaken {
            title: title.to_owned(),
            trigger: trigger.to_string(),
        }));
        return false;
    };
    if !overlap.is_empty() {
        let others: Vec<String> = overlap.iter().map(ToString::to_string).collect();
        report.warn(Warning::Note(Note::TriggerOverlap {
            title: title.to_owned(),
            trigger: trigger.to_string(),
            others: others.join(", "),
        }));
    }
    true
}

fn write(
    lib: &mut Batch<'_>,
    plan: &mut Plan,
    fetch: &mut dyn FnMut(&AssetRef) -> Result<Vec<u8>>,
    report: &mut ImportReport,
) -> Result<()> {
    let tag_ids = write_tags(lib, plan, report)?;
    // The home board is the oldest live one, so a board made here is never older than it: the
    // restore of a backup into a younger library must not move "home" to a restored board (M4).
    // An empty library keeps the archive's dates: its oldest board becomes home.
    let live_boards = lib.boards()?;
    let home_created = live_boards.iter().map(|b| b.created_at).min();
    let mut moved = 0_i64;
    // What a restore reuses, read once and kept up to date here: a look-up for each board and
    // list of the plan made the write quadratic in them (audit 2026-12-20, A1-4 and A2-11).
    let mut have = if plan.reuse_existing {
        Existing::read(lib, &live_boards)?
    } else {
        Existing::default()
    };
    // The same for the codes in use (A3-1).
    let mut book = lib.trigger_book()?;
    // Groups are made once every list is in: two archived lists can land in one live list, and
    // a join by name has to know all the groups of that name that do.
    let archived = archived_groups(plan);
    let mut grouped: Vec<ListGroups> = Vec::new();

    for plan_board in &mut plan.boards {
        let existing_board = if plan.reuse_existing {
            have.board(plan_board.origin, plan_board.name.as_str())
        } else {
            None
        };
        let board_id = if let Some(id) = existing_board {
            id
        } else {
            let created = after_home(plan_board.created_at, home_created, moved);
            if created != plan_board.created_at {
                moved += 1;
            }
            let mut board = Board::new(plan_board.name.clone(), created);
            board.updated_at = plan_board.updated_at.max(created);
            board.accent = plan_board.accent;
            board.icon = plan_board.icon;
            lib.insert_board(&board, Placement::Last)?;
            report.boards_added += 1;
            report.boards.push(board.id);
            have.add_board(&board);
            board.id
        };

        for plan_list in &mut plan_board.lists {
            // A list moved to another board since the backup keeps its id: it is found wherever
            // it is now, so the restore does not make an empty duplicate in the old board (data 4).
            let existing_list = if plan.reuse_existing {
                have.list(board_id, plan_list.origin, plan_list.name.as_str())
            } else {
                None
            };
            let list_id = if let Some(id) = existing_list {
                id
            } else {
                let mut list = List::new(board_id, plan_list.name.clone(), plan_list.created_at);
                list.updated_at = plan_list.updated_at;
                list.accent = plan_list.accent;
                list.icon = plan_list.icon;
                list.view = plan_list.view;
                list.sort = plan_list.sort;
                lib.insert_list(&list, Placement::Last)?;
                report.lists_added += 1;
                have.add_list(&list);
                list.id
            };

            let mut members: Vec<Vec<ItemId>> = vec![Vec::new(); plan_list.groups.len()];
            for plan_item in &mut plan_list.items {
                let (item, formats) = build_item(lib, plan_item, list_id, &tag_ids, fetch)?;
                lib.insert_item(&item, &formats, Placement::Last)?;
                if let Some(slot) = plan_item.group.and_then(|g| members.get_mut(g)) {
                    slot.push(item.id);
                }
                // A code already in use keeps its owner (the library's, or the first in this
                // import); the newcomer comes in without one, and the report says so.
                if let Some(trigger) = plan_item.trigger.as_ref() {
                    if item.sensitive {
                        note_sensitive_trigger(report, &item.title, trigger);
                    } else {
                        let claim = if book.holder(trigger).is_some() {
                            None
                        } else {
                            Some(lib.set_trigger_in(&mut book, item.id, Some(trigger))?)
                        };
                        let _installed = note_trigger(report, &item.title, trigger, claim);
                    }
                }
                report.items_added += 1;
            }
            ListGroups::add(&mut grouped, list_id, &mut plan_list.groups, members);
        }
    }
    for list in grouped {
        // Only a list that was there before this restore can hold a group to join.
        let reuse = have.live_lists.contains(&list.id);
        make_groups(lib, list.id, &list.groups, list.members, reuse, &archived)?;
    }
    mend(lib, &mut plan.mend, fetch)
}

/// Writes the bytes of `formats` into the attachment files again, for rows that name them: a
/// file that is gone or holds something else is replaced, a whole one is left as it is.
fn mend(
    lib: &mut Batch<'_>,
    formats: &mut [PlanFormat],
    fetch: &mut dyn FnMut(&AssetRef) -> Result<Vec<u8>>,
) -> Result<()> {
    for format in formats {
        match format {
            PlanFormat::Single { source, .. } => lib.rewrite(resolve(source, fetch)?)?,
            PlanFormat::Files(files) => {
                for file in files {
                    lib.rewrite(resolve(&mut file.source, fetch)?)?;
                }
            }
        }
    }
    Ok(())
}

/// Every group id the plan archives.
fn archived_groups(plan: &Plan) -> HashSet<GroupId> {
    let lists = plan.boards.iter().flat_map(|board| &board.lists);
    lists
        .flat_map(|list| &list.groups)
        .filter_map(|group| group.origin)
        .collect()
}

/// The groups to make in one list, from every archived list that landed in it.
struct ListGroups {
    id: ListId,
    groups: Vec<PlanGroup>,
    /// The new items of each group, by the group's index.
    members: Vec<Vec<ItemId>>,
}

impl ListGroups {
    fn add(
        all: &mut Vec<Self>,
        id: ListId,
        groups: &mut Vec<PlanGroup>,
        members: Vec<Vec<ItemId>>,
    ) {
        let index = all
            .iter()
            .position(|list| list.id == id)
            .unwrap_or_else(|| {
                all.push(Self {
                    id,
                    groups: Vec::new(),
                    members: Vec::new(),
                });
                all.len() - 1
            });
        let list = &mut all[index];
        let base = list.groups.len();
        list.groups.extend(groups.drain(..).map(|mut group| {
            group.parent = group.parent.map(|parent| parent + base);
            group
        }));
        list.members.extend(members);
    }
}

/// Makes a list's groups. Items skipped as duplicates leave their group short; a group left
/// with nothing in it (and nothing nested in it) is not made.
///
/// With `reuse` (a restore into a list the library already had), a group the list still has is
/// the archived one ([`LiveGroups::pair`]): the items join it, and a group that is gone is made
/// again inside it, where there is room.
fn make_groups(
    lib: &mut Batch<'_>,
    list: ListId,
    groups: &[PlanGroup],
    members: Vec<Vec<ItemId>>,
    reuse: bool,
    archived: &HashSet<GroupId>,
) -> Result<()> {
    // Nothing came in that belongs to a group: the common case of a restore, and free.
    if members.iter().all(Vec::is_empty) {
        return Ok(());
    }
    let live = if reuse {
        LiveGroups::read(lib, list)?
    } else {
        LiveGroups::default()
    };
    let found = live.pair(groups, archived);
    // Nothing to join: every group is made in one pass.
    if found.iter().all(Option::is_none) {
        // A parent comes before the groups nested in it.
        let mut made: Vec<(Group, Vec<ItemId>)> = Vec::with_capacity(groups.len());
        for (plan, ids) in groups.iter().zip(members) {
            let mut group = new_group(list, plan);
            group.parent = plan.parent.map(|p| made[p].0.id);
            made.push((group, ids));
        }
        lib.import_groups(list, &made)?;
        return Ok(());
    }
    for (id, items) in found.iter().zip(&members) {
        if let Some(id) = *id {
            for item in items {
                lib.join_group(*item, id, GroupEnd::Last)?;
            }
        }
    }
    let mut made: Vec<Option<Group>> = vec![None; groups.len()];
    // How many levels each group made here holds, itself included.
    let mut height = vec![0_usize; groups.len()];
    // The deepest first, so that a parent can take the groups nested in it where they stand: a
    // parent comes before them, so going backwards finds children first.
    for index in (0..groups.len()).rev() {
        let plan = &groups[index];
        let inner: Vec<usize> = (index + 1..groups.len())
            .filter(|c| groups[*c].parent == Some(index) && made[*c].is_some())
            .collect();
        let children: Vec<GroupId> = inner
            .iter()
            .filter_map(|c| made[*c].as_ref().map(|g| g.id))
            .collect();
        let ids = &members[index];
        if found[index].is_some() || (ids.is_empty() && children.is_empty()) {
            continue;
        }
        let group = new_group(list, plan);
        if children.is_empty() {
            lib.create_group(&group, ids)?;
        } else {
            lib.restore_group(&group, ids, &children)?;
        }
        height[index] = 1 + inner.iter().map(|c| height[*c]).max().unwrap_or(0);
        made[index] = Some(group);
    }
    // A group made again under one that was still there goes to the end of it. One that has
    // since been moved too deep to hold it leaves the new group on its own.
    let roots: Vec<(GroupId, GroupId)> = (0..groups.len())
        .filter_map(|i| {
            let parent = found[groups[i].parent?]?;
            let group = made[i].as_ref()?.id;
            (live.depth(parent) + 1 + height[i] <= MAX_GROUP_DEPTH).then_some((group, parent))
        })
        .collect();
    if roots.is_empty() {
        return Ok(());
    }
    // Where each group's run ends, kept up to date as runs are moved.
    let mut tails: HashMap<GroupId, ItemId> = lib
        .groups_of(list)?
        .into_iter()
        .filter_map(|run| Some((run.group.id, *run.run.last()?)))
        .collect();
    for (group, parent) in roots {
        let (Some(end), Some(new_end)) = (tails.get(&parent).copied(), tails.get(&group).copied())
        else {
            continue;
        };
        lib.reparent_group(group, Some(parent), Placement::After(end))?;
        // The groups around the parent that ended where it did now end here too.
        let mut at = Some(parent);
        while let Some(id) = at {
            if tails.get(&id) == Some(&end) {
                tails.insert(id, new_end);
            }
            at = live.parent(id);
        }
    }
    Ok(())
}

fn new_group(list: ListId, plan: &PlanGroup) -> Group {
    let mut group = Group::new(list, plan.name.clone());
    group.collapsed = plan.collapsed;
    group.colour = plan.colour;
    group
}

/// The groups a list had before a restore added to it, top to bottom.
#[derive(Default)]
struct LiveGroups(Vec<Group>);

impl LiveGroups {
    fn read(lib: &Batch<'_>, list: ListId) -> Result<Self> {
        let runs = lib.groups_of(list)?;
        Ok(Self(runs.into_iter().map(|run| run.group).collect()))
    }

    fn parent(&self, id: GroupId) -> Option<GroupId> {
        self.0.iter().find(|g| g.id == id).and_then(|g| g.parent)
    }

    /// How many groups are around `id`.
    fn depth(&self, id: GroupId) -> usize {
        std::iter::successors(self.parent(id), |p| self.parent(*p))
            .take(MAX_GROUP_DEPTH)
            .count()
    }

    /// For each archived group, the live group that it is, if any. First by id, wherever it
    /// has been moved or whatever it is called now. Then, outermost first, by name (ignoring
    /// case) under the same parent, and only when that is certain: one archived group of the
    /// list has that parent and name, and one live group does. Ids are new after a restore, so
    /// a name is often all there is; a second group of a name is better than a wrong merge.
    /// `archived` is every id the plan holds: a live group with one of them is that group and
    /// is never taken for another.
    fn pair(&self, groups: &[PlanGroup], archived: &HashSet<GroupId>) -> Vec<Option<GroupId>> {
        let mut found: Vec<Option<GroupId>> = vec![None; groups.len()];
        if self.0.is_empty() {
            return found;
        }
        let mut taken: HashSet<GroupId> = HashSet::new();
        for (slot, plan) in found.iter_mut().zip(groups) {
            *slot = plan
                .origin
                .filter(|id| self.0.iter().any(|g| g.id == *id) && taken.insert(*id));
        }
        let keys: Vec<String> = groups.iter().map(|g| name_key(g.name.as_str())).collect();
        let live_keys: Vec<String> = self.0.iter().map(|g| name_key(g.name.as_str())).collect();
        // A parent comes before the groups nested in it, so it is matched before they are.
        for index in 0..groups.len() {
            if found[index].is_some() {
                continue;
            }
            let parent = match groups[index].parent {
                None => None,
                Some(p) => match found.get(p).copied().flatten() {
                    Some(id) => Some(id),
                    None => continue,
                },
            };
            let key = &keys[index];
            let twins = groups
                .iter()
                .zip(&keys)
                .filter(|(other, other_key)| {
                    let around = other.parent.map(|p| found.get(p).copied().flatten());
                    around == parent.map(Some) && *other_key == key
                })
                .count();
            let mut same = self
                .0
                .iter()
                .zip(&live_keys)
                .filter(|(g, live_key)| g.parent == parent && *live_key == key)
                .map(|(g, _)| g);
            if twins == 1
                && let (Some(live), None) = (same.next(), same.next())
                && !archived.contains(&live.id)
                && taken.insert(live.id)
            {
                found[index] = Some(live.id);
            }
        }
        found
    }
}

fn build_item(
    lib: &mut Batch<'_>,
    plan: &mut PlanItem,
    list: ListId,
    tag_ids: &HashMap<usize, TagId>,
    fetch: &mut dyn FnMut(&AssetRef) -> Result<Vec<u8>>,
) -> Result<(Item, Formats)> {
    let mut item = Item::new(list, plan.title.clone(), plan.kind, plan.created_at);
    item.updated_at = plan.updated_at;
    item.pinned = plan.pinned;
    item.sensitive = plan.sensitive;
    item.always_plain = plan.always_plain;
    item.label = plan.label;
    item.use_count = plan.use_count;
    item.last_used_at = plan.last_used_at;
    item.source_app.clone_from(&plan.source_app);
    item.tags = plan
        .tags
        .iter()
        .filter_map(|index| tag_ids.get(index).copied())
        .collect();

    // The excerpt is derived from the item's own text whenever it has one: an archive's claimed
    // preview is only a fallback for items with no text (DATA-8). An image shows its picture,
    // never an excerpt of its alt text, as the app itself makes it.
    let is_image = plan.kind == ItemKind::Image;
    let has_text = is_image
        || plan.formats.iter().any(|f| {
            matches!(
                f,
                PlanFormat::Single {
                    kind: FormatKind::Text,
                    ..
                }
            )
        });
    if let (Some(preview), false) = (&plan.preview, has_text) {
        item.preview = Item::preview_of(preview, plan.sensitive);
    }
    let mut formats = Vec::with_capacity(plan.formats.len());
    for format in &mut plan.formats {
        match format {
            PlanFormat::Single { kind, source } => {
                let bytes = resolve(source, fetch)?;
                if *kind == FormatKind::Text && !is_image {
                    item.preview = Item::preview_of(preview_text(&bytes), plan.sensitive);
                }
                let content = put(lib, bytes, plan.sensitive)?;
                formats.push(match kind {
                    FormatKind::Text => Format::Text(content),
                    FormatKind::Html => Format::Html(content),
                    FormatKind::Rtf => Format::Rtf(content),
                    FormatKind::Png => Format::Png(content),
                    FormatKind::Files => {
                        return Err(Error::malformed(
                            "format",
                            "`files` is not a single payload",
                        ));
                    }
                });
            }
            PlanFormat::Files(files) => {
                let mut entries = Vec::with_capacity(files.len());
                for file in files {
                    let content = put(lib, resolve(&mut file.source, fetch)?, plan.sensitive)?;
                    entries.push(FileEntry::new(&file.name, content)?);
                }
                formats.push(Format::Files(entries));
            }
        }
    }
    Ok((item, Formats::new(formats)?))
}

/// Stores a payload of an imported item. Sensitive payloads are held in memory until the item
/// is written (encrypted there when the library has a key): `put` would write the plaintext
/// to the blob folder first, and a rollback would leave it on the disk.
fn put(lib: &mut Batch<'_>, bytes: Vec<u8>, sensitive: bool) -> Result<Content> {
    Ok(if sensitive {
        lib.put_sensitive(bytes)?
    } else {
        lib.put(bytes)?
    })
}

fn resolve(
    source: &mut Source,
    fetch: &mut dyn FnMut(&AssetRef) -> Result<Vec<u8>>,
) -> Result<Vec<u8>> {
    match source {
        Source::Bytes(bytes) => Ok(std::mem::take(bytes)),
        Source::Asset(asset) => fetch(asset),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use snipdeck_core::Inline;
    use snipdeck_store::{Store, Trashable};

    use super::*;

    fn at(s: i64) -> Timestamp {
        Timestamp::from_second(1_800_000_000 + s).unwrap()
    }

    fn name(s: &str) -> Name {
        Name::new(s).unwrap()
    }

    fn asset(n: u8) -> Source {
        Source::Asset(AssetRef {
            hash: BlobRef::from_bytes([n; 32]),
            encrypted_for: None,
        })
    }

    fn item(title: &str, source: Source, tags: &[usize]) -> PlanItem {
        let mut item = PlanItem::text(title.to_owned(), String::new(), at(1));
        item.formats = vec![PlanFormat::Single {
            kind: FormatKind::Text,
            source,
        }];
        item.tags = tags.iter().copied().collect();
        item.content_hash = *blake3::hash(title.as_bytes()).as_bytes();
        item
    }

    fn two_boards() -> Plan {
        let mut list_a = PlanList::new(name("A"), at(1));
        list_a.items = vec![
            item("a1", Source::Bytes(b"one".to_vec()), &[0]),
            item("a2", asset(1), &[0, 1]),
        ];
        let mut list_b = PlanList::new(name("B"), at(1));
        list_b.items = vec![item("b1", asset(2), &[1]), item("b2", asset(3), &[])];
        let board = |n: &str, lists| PlanBoard {
            origin: None,
            accent: None,
            icon: None,
            name: name(n),
            created_at: at(1),
            updated_at: at(1),
            lists,
        };
        Plan {
            tag_colours: Vec::new(),
            tag_parents: Vec::new(),
            tags: vec![name("existing"), name("fresh")],
            boards: vec![board("First", vec![list_a]), board("Second", vec![list_b])],
            reuse_existing: false,
            left_out: Vec::new(),
            mend: Vec::new(),
        }
    }

    #[test]
    fn a_sensitive_item_is_known_by_id_and_version_or_by_place_and_time() {
        let item = |origin: Option<ItemId>, title: &str, time| SensitiveItem {
            origin,
            board: "Work".into(),
            list: "Keys".into(),
            title: title.into(),
            updated_at: at(time),
        };
        let (x, y) = (Some(ItemId::generate()), Some(ItemId::generate()));
        let lost =
            |held: &[SensitiveItem], back: &[SensitiveItem]| sensitive_not_among(held, back).len();
        let card = [item(x, "Card", 5)];
        assert_eq!(lost(&card, &card), 0);
        assert_eq!(lost(&card, &[item(x, "Renamed", 9)]), 0, "a newer version");
        assert_eq!(lost(&card, &[item(x, "Card", 4)]), 1, "an older version");
        assert_eq!(
            lost(&card, &[item(y, "Card", 5)]),
            0,
            "restored under a new id"
        );
        assert_eq!(
            lost(&card, &[item(y, "Card", 4)]),
            1,
            "another of the same name"
        );
        let twins = [item(x, "Card", 5), item(y, "Card", 5)];
        assert_eq!(lost(&twins, &card), 1, "one stands for one");
        assert_eq!(lost(&twins, &[item(None, "Card", 5)]), 1);
    }

    fn library() -> Store {
        let mut s = Store::open_in_memory().unwrap();
        s.insert_tag(&Tag::new(name("Existing"))).unwrap();
        let board = Board::new(name("Mine"), at(0));
        s.insert_board(&board, Placement::Last).unwrap();
        let list = List::new(board.id, name("Mine"), at(0));
        s.insert_list(&list, Placement::Last).unwrap();
        let keep = Item::new(list.id, "keep".to_owned(), ItemKind::Text, at(0));
        let content = Content::Inline(Inline::new(b"keep".to_vec()).unwrap());
        s.insert_item(
            &keep,
            &Formats::new(vec![Format::Text(content)]).unwrap(),
            Placement::Last,
        )
        .unwrap();
        let gone = Item::new(list.id, "in the trash".to_owned(), ItemKind::Text, at(0));
        let content = Content::Inline(Inline::new(b"gone".to_vec()).unwrap());
        s.insert_item(
            &gone,
            &Formats::new(vec![Format::Text(content)]).unwrap(),
            Placement::Last,
        )
        .unwrap();
        s.trash(Trashable::Item(gone.id), at(5)).unwrap();
        s
    }

    fn state(s: &Store) -> (usize, usize, usize, usize, Vec<String>) {
        let boards = s.boards().unwrap();
        let lists: usize = boards.iter().map(|b| s.lists(b.id).unwrap().len()).sum();
        let trashed: Vec<String> = s
            .trashed()
            .unwrap()
            .iter()
            .map(|t| format!("{} @ {}", t.label, t.deleted_at))
            .collect();
        (
            boards.len(),
            lists,
            s.all_items().unwrap().len(),
            s.tags().unwrap().len(),
            trashed,
        )
    }

    #[test]
    fn apply_writes_everything_and_reuses_existing_tags() {
        let mut s = library();
        let mut fetch = |_: &AssetRef| Ok(b"big".to_vec());
        let report = apply(
            &mut s,
            &mut two_boards(),
            &mut fetch,
            ImportReport::default(),
        )
        .unwrap();
        assert_eq!(
            (
                report.boards_added,
                report.lists_added,
                report.items_added,
                report.tags_added
            ),
            (2, 2, 4, 1)
        );
        let tags = s.tags().unwrap();
        assert_eq!(tags.len(), 2, "`existing` matched `Existing` ignoring case");
        assert_eq!(s.check_integrity().unwrap(), Vec::<String>::new());
    }

    #[test]
    fn a_failure_at_any_point_leaves_the_library_as_it_was() {
        // Fail on the first, second and third asset fetch: after 0, 1 and 2 items of other
        // boards were already written.
        for fail_at in 0..3 {
            let mut s = library();
            let before = state(&s);
            let mut calls = 0;
            let mut fetch = |_: &AssetRef| {
                calls += 1;
                if calls > fail_at {
                    Err(Error::malformed("test", "injected failure"))
                } else {
                    // Big enough to be a blob file, so blobs are exercised too.
                    Ok(vec![u8::try_from(calls).unwrap(); 100_000])
                }
            };
            let err = apply(
                &mut s,
                &mut two_boards(),
                &mut fetch,
                ImportReport::default(),
            )
            .unwrap_err();
            assert!(matches!(err, Error::Malformed { .. }), "{err}");
            assert_eq!(state(&s), before, "failing at fetch {fail_at}");
            assert_eq!(s.check_integrity().unwrap(), Vec::<String>::new());
            // The transaction removed the blob files it had written: nothing for a sweep.
            assert_eq!(s.gc_blobs(Duration::ZERO).unwrap().blobs, 0);
        }
    }

    /// Security review 2, finding 5: names the store treats as one tag are one tag here.
    #[test]
    fn tags_clash_by_the_stores_key_not_by_lower_casing() {
        let mut s = library();
        s.insert_tag(&Tag::new(name("\u{c9}cole"))).unwrap();
        let mut list = PlanList::new(name("L"), at(1));
        list.items = vec![item("t", Source::Bytes(b"t".to_vec()), &[0, 1, 2])];
        let mut plan = Plan {
            tag_colours: Vec::new(),
            tag_parents: Vec::new(),
            tags: vec![name("Straße"), name("STRASSE"), name("e\u{301}cole")],
            boards: vec![PlanBoard {
                origin: None,
                accent: None,
                icon: None,
                name: name("B"),
                created_at: at(1),
                updated_at: at(1),
                lists: vec![list],
            }],
            reuse_existing: false,
            left_out: Vec::new(),
            mend: Vec::new(),
        };
        let mut fetch = |_: &AssetRef| Ok(Vec::new());
        let report = apply(&mut s, &mut plan, &mut fetch, ImportReport::default()).unwrap();
        assert_eq!(report.tags_added, 1);
        assert_eq!(s.tags().unwrap().len(), 3);
        assert_eq!(s.check_integrity().unwrap(), Vec::<String>::new());
    }

    #[test]
    fn rolling_back_never_touches_what_the_user_trashed() {
        let mut s = library();
        let before = state(&s);
        assert_eq!(before.4.len(), 1);
        let mut fetch = |_: &AssetRef| Err(Error::malformed("test", "boom"));
        apply(
            &mut s,
            &mut two_boards(),
            &mut fetch,
            ImportReport::default(),
        )
        .unwrap_err();
        assert_eq!(state(&s).4, before.4);
    }

    #[test]
    fn what_the_library_has_is_dropped_by_content_and_empty_boards_vanish() {
        use crate::decoded::{Decoded, Known};
        use crate::import::{ImportOptions, MergeStrategy};
        let options = ImportOptions {
            merge: MergeStrategy::SkipDuplicates,
            ..ImportOptions::default()
        };
        let mut plan = two_boards();
        let hash = plan.boards[0].lists[0].items[0].content_hash;
        plan.boards[1].lists[0].items[0].content_hash = hash;
        let items = plan.item_count();
        let mut s = library();
        let report = Decoded::new(plan, ImportReport::default(), &options)
            .preview(&s, Some(&Known::default()))
            .unwrap();
        assert_eq!(report.duplicates_skipped, 0, "b1 repeats a1: both are kept");
        assert_eq!(report.items_added, items);

        // Everything already there: nothing is created, not even a board.
        let again = two_boards();
        let mut all = HashSet::new();
        for i in again
            .boards
            .iter()
            .flat_map(|b| &b.lists)
            .flat_map(|l| &l.items)
        {
            all.insert(i.content_hash);
        }
        let known = Known::from_hashes(all);
        let before = state(&s);
        let report = Decoded::new(again, ImportReport::default(), &options)
            .apply(&mut s, Some(&known))
            .unwrap();
        assert_eq!((report.boards_added, report.items_added), (0, 0));
        assert_eq!(report.duplicates_skipped, items);
        assert_eq!(state(&s), before);
    }

    #[test]
    fn content_hash_ignores_titles_and_distinguishes_format_and_order() {
        let h = |kind: FormatKind, data: &[u8]| {
            let mut hasher = ContentHasher::new();
            hasher.single(kind, blake3::hash(data).as_bytes(), data.len() as u64);
            hasher.finish()
        };
        assert_eq!(h(FormatKind::Text, b"x"), h(FormatKind::Text, b"x"));
        assert_ne!(h(FormatKind::Text, b"x"), h(FormatKind::Html, b"x"));
        assert_ne!(h(FormatKind::Text, b"x"), h(FormatKind::Text, b"y"));
        let mut ab = ContentHasher::new();
        ab.single(FormatKind::Text, &[1; 32], 1);
        ab.single(FormatKind::Html, &[2; 32], 1);
        let mut ba = ContentHasher::new();
        ba.single(FormatKind::Html, &[2; 32], 1);
        ba.single(FormatKind::Text, &[1; 32], 1);
        assert_ne!(ab.finish(), ba.finish(), "preference order matters");
    }

    #[test]
    fn the_stored_hash_of_an_existing_item_matches_the_plan_hash() {
        let mut s = Store::open_in_memory().unwrap();
        let board = Board::new(name("B"), at(0));
        s.insert_board(&board, Placement::Last).unwrap();
        let list = List::new(board.id, name("L"), at(0));
        s.insert_list(&list, Placement::Last).unwrap();
        let big = "x".repeat(100_000);
        for body in ["small", big.as_str()] {
            let it = Item::new(list.id, "t".to_owned(), ItemKind::Text, at(0));
            let content = s.put(body.as_bytes().to_vec()).unwrap();
            s.insert_item(
                &it,
                &Formats::new(vec![Format::Text(content)]).unwrap(),
                Placement::Last,
            )
            .unwrap();
        }
        let known = existing_hashes(&s, true).unwrap().by_item;
        for body in ["small", big.as_str()] {
            let plan = PlanItem::text("other title".to_owned(), body.to_owned(), at(1));
            assert!(
                known.values().any(|h| *h == Some(plan.content_hash)),
                "{} bytes",
                body.len()
            );
        }
    }

    /// Counts `formats` calls; forwards everything to a real store.
    struct Counting<'a>(&'a Store, std::cell::Cell<usize>);

    impl BlobStore for Counting<'_> {
        fn put(&mut self, _: Vec<u8>) -> snipdeck_store::Result<Content> {
            unreachable!("hashing stores nothing")
        }
        fn read<'a>(
            &self,
            content: &'a Content,
        ) -> snipdeck_store::Result<std::borrow::Cow<'a, [u8]>> {
            self.0.read(content)
        }
    }

    impl ItemRepo for Counting<'_> {
        fn sensitive_items(&self) -> snipdeck_store::Result<Vec<ItemId>> {
            self.0.sensitive_items()
        }
        fn items(&self, list: ListId) -> snipdeck_store::Result<Vec<Item>> {
            self.0.items(list)
        }
        fn all_items(&self) -> snipdeck_store::Result<Vec<Item>> {
            self.0.all_items()
        }
        fn custom_colours(
            &self,
            limit: usize,
        ) -> snipdeck_store::Result<Vec<snipdeck_core::Colour>> {
            self.0.custom_colours(limit)
        }
        fn plain_formats(&self) -> snipdeck_store::Result<Vec<(ItemId, Formats)>> {
            self.0.plain_formats()
        }
        fn change_counter(&self) -> u64 {
            self.0.change_counter()
        }
        fn usage_counter(&self) -> u64 {
            self.0.usage_counter()
        }
        fn item(&self, id: ItemId) -> snipdeck_store::Result<Item> {
            self.0.item(id)
        }
        fn formats(&self, id: ItemId) -> snipdeck_store::Result<Formats> {
            self.1.set(self.1.get() + 1);
            self.0.formats(id)
        }
        fn insert_item(
            &mut self,
            _: &Item,
            _: &Formats,
            _: Placement<ItemId>,
        ) -> snipdeck_store::Result<()> {
            unreachable!()
        }
        fn update_item(&mut self, _: &Item, _: Option<&Formats>) -> snipdeck_store::Result<()> {
            unreachable!()
        }
        fn move_item(
            &mut self,
            _: ItemId,
            _: ListId,
            _: Placement<ItemId>,
        ) -> snipdeck_store::Result<()> {
            unreachable!()
        }
        fn seat(&self, _: ItemId) -> snipdeck_store::Result<snipdeck_store::Seat> {
            unreachable!()
        }
        fn seat_item(&mut self, _: ItemId, _: snipdeck_store::Seat) -> snipdeck_store::Result<()> {
            unreachable!()
        }
        fn record_use(&mut self, _: ItemId, _: Timestamp) -> snipdeck_store::Result<()> {
            unreachable!()
        }
        fn search(
            &self,
            query: &snipdeck_core::search::Query,
        ) -> snipdeck_store::Result<snipdeck_core::search::BodyMatches> {
            self.0.search(query)
        }
    }

    #[test]
    fn hashing_plain_items_makes_no_per_item_formats_call() {
        let mut s = Store::open_in_memory().unwrap();
        let board = Board::new(name("B"), at(0));
        s.insert_board(&board, Placement::Last).unwrap();
        let list = List::new(board.id, name("L"), at(0));
        s.insert_list(&list, Placement::Last).unwrap();
        let bodies: Vec<String> = (0..5).map(|n| format!("body {n}")).collect();
        for body in &bodies {
            let it = Item::new(list.id, "t".to_owned(), ItemKind::Text, at(0));
            let content = s.put(body.as_bytes().to_vec()).unwrap();
            s.insert_item(
                &it,
                &Formats::new(vec![Format::Text(content)]).unwrap(),
                Placement::Last,
            )
            .unwrap();
        }
        let counting = Counting(&s, std::cell::Cell::new(0));
        let known = existing_hashes(&counting, true).unwrap().by_item;
        assert_eq!(counting.1.get(), 0);
        assert_eq!(known.len(), bodies.len());
        for body in &bodies {
            let plan = PlanItem::text("x".to_owned(), body.clone(), at(1));
            assert!(known.values().any(|h| *h == Some(plan.content_hash)));
        }
    }
}
