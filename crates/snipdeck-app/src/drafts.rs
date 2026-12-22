//! Drafts of the item editor: what was typed and not yet saved, kept in `drafts/` under the data
//! folder so a crash, a power cut or a closed window does not lose it.
//!
//! One file per editor: `new.json` for the New item editor (`new-2.json` to `new-9.json` for one that
//! was opened with text while other half-typed items were kept), `<item id>.json` for an item being
//! edited. The editor writes it every [`AUTOSAVE_EVERY`] while something changed (the clock and
//! the timer belong to the caller, so tests run on a frozen one), and removes it when the item
//! is saved or the changes are discarded.
//!
//! **A sensitive item never gets a draft.** A draft is plain text on disk, and the point of a
//! sensitive item is that its content is not (encrypted at rest). The
//! editor therefore neither writes a draft while "Sensitive item" is on nor keeps one it wrote
//! before the switch was turned on: see [`Drafts::clear`].
//!
//! Nothing here logs or returns content in an error: failures are `io::Error`s about files.

use std::{
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use snipdeck_core::{CaseMode, ItemId, ItemKind, ItemLabel, TriggerEnd, TriggerOptions};

/// How often the open editor saves its draft.
pub const AUTOSAVE_EVERY: Duration = Duration::from_secs(2);

/// The folder inside the data folder.
pub const FOLDER: &str = "drafts";

/// Drafts older than the format this code reads are ignored (and removed on the next save).
const VERSION: u32 = 1;

/// The most a draft file may weigh when it is read back: the editor's longest text
/// (`MAX_TEXT_BYTES`, doubled for JSON escaping) plus the fields around it. A bigger file is not
/// one of ours. (A 256 KiB cap lost the unsaved edit of any longer text in a crash.)
const MAX_FILE_BYTES: u64 = 2 * crate::item_editor::MAX_TEXT_BYTES as u64 + 256 * 1024;

/// Which editor a draft belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftKey {
    /// The New item editor.
    New,
    /// A New item editor opened with text while the ones before it held other half-typed items
    /// (see [`new_items`](Self::new_items)).
    NewBeside(u8),
    /// The editor of this item.
    Item(ItemId),
}

impl DraftKey {
    /// The drafts of new items, in the order they are taken and brought back.
    pub fn new_items() -> impl Iterator<Item = Self> {
        std::iter::once(Self::New).chain((2..=9).map(Self::NewBeside))
    }

    fn file_name(self) -> String {
        match self {
            Self::New => "new.json".to_owned(),
            Self::NewBeside(number) => format!("new-{number}.json"),
            Self::Item(id) => format!("{id}.json"),
        }
    }
}

/// The Trigger field of a draft: the code as typed (empty: none), when it fires and how it reads case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftTrigger {
    /// The code.
    pub text: String,
    /// `TriggerEnd::key`.
    pub end: String,
    /// `CaseMode::key`.
    pub case: String,
}

impl DraftTrigger {
    /// The field as it stands.
    #[must_use]
    pub fn new(text: &str, options: TriggerOptions) -> Self {
        Self {
            text: text.to_owned(),
            end: options.end.key().to_owned(),
            case: options.case.key().to_owned(),
        }
    }

    /// Its options; one this version does not know is the default.
    #[must_use]
    pub fn options(&self) -> TriggerOptions {
        TriggerOptions {
            end: TriggerEnd::from_key(&self.end).unwrap_or_default(),
            case: CaseMode::from_key(&self.case).unwrap_or_default(),
        }
    }
}

/// What the editor holds, as plain data. Never includes a sensitive item's content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    version: u32,
    /// For an existing item: its `updated_at` when the editor opened. A draft without
    /// [`opened`](Self::opened) (an older version wrote it) is stale once this differs.
    pub base: Option<String>,
    /// The kind (`ItemKind::key`).
    pub kind: String,
    /// The title field.
    pub title: String,
    /// The content field (text kinds).
    pub content: String,
    /// The list's id.
    pub list: String,
    /// The ticked tags' ids.
    pub tags: Vec<String>,
    /// Tags typed in the editor that do not exist yet.
    pub new_tags: Vec<String>,
    /// The path field (a new Image or File item).
    pub source_path: String,
    /// The colour label (`ItemLabel::key`); drafts written before labels existed have none.
    #[serde(default)]
    pub label: Option<String>,
    /// The Trigger field (`None` in a draft an older version wrote).
    #[serde(default)]
    pub trigger: Option<DraftTrigger>,
    /// "Always paste as plain text" (`None` in a draft an older version wrote).
    #[serde(default)]
    pub always_plain: Option<bool>,
    /// For an existing item: what the editor opened with, so that only what was typed is put
    /// back over an item that changed since (a pin, a tag, an Undo).
    #[serde(default)]
    pub opened: Option<DraftBase>,
}

/// The fields of an item when its editor opened: a draft field equal to its one here was not
/// touched, and follows the item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftBase {
    /// The kind (`ItemKind::key`).
    pub kind: String,
    /// The title.
    pub title: String,
    /// [`text_digest`] of the text.
    pub content: String,
    /// The list's id.
    pub list: String,
    /// The ids of its tags.
    pub tags: Vec<String>,
    /// The colour label (`ItemLabel::key`).
    pub label: Option<String>,
    /// Its trigger.
    #[serde(default)]
    pub trigger: Option<DraftTrigger>,
    /// "Always paste as plain text".
    #[serde(default)]
    pub always_plain: Option<bool>,
}

/// A digest that says whether two texts are the same.
#[must_use]
pub fn text_digest(text: &str) -> String {
    blake3::hash(text.as_bytes()).to_hex().to_string()
}

impl Draft {
    /// A draft of these fields.
    #[must_use]
    #[allow(
        clippy::too_many_arguments,
        reason = "a plain record built in one place"
    )]
    pub fn new(
        base: Option<String>,
        kind: ItemKind,
        title: String,
        content: String,
        list: String,
        tags: Vec<String>,
        new_tags: Vec<String>,
        source_path: String,
    ) -> Self {
        Self {
            version: VERSION,
            base,
            kind: kind.key().to_owned(),
            title,
            content,
            list,
            tags,
            new_tags,
            source_path,
            label: None,
            trigger: None,
            always_plain: None,
            opened: None,
        }
    }

    /// The same draft of an item that was `opened` when its editor opened.
    #[must_use]
    pub fn with_opened(mut self, opened: Option<DraftBase>) -> Self {
        self.opened = opened;
        self
    }

    /// The fields as an editor opens with them.
    #[must_use]
    pub fn as_base(&self) -> DraftBase {
        DraftBase {
            kind: self.kind.clone(),
            title: self.title.clone(),
            content: text_digest(&self.content),
            list: self.list.clone(),
            tags: self.tags.clone(),
            label: self.label.clone(),
            trigger: self.trigger.clone(),
            always_plain: self.always_plain,
        }
    }

    /// The same draft with the colour label chosen.
    #[must_use]
    pub fn with_label(mut self, label: Option<ItemLabel>) -> Self {
        self.label = label.map(|l| l.key().to_owned());
        self
    }

    /// The same draft with how the item is used: its trigger and "Always paste as plain text".
    #[must_use]
    pub fn with_use(mut self, trigger: DraftTrigger, always_plain: bool) -> Self {
        self.trigger = Some(trigger);
        self.always_plain = Some(always_plain);
        self
    }

    /// The label the draft holds, if it is one this version knows.
    #[must_use]
    pub fn item_label(&self) -> Option<ItemLabel> {
        self.label.as_deref().and_then(|k| k.parse().ok())
    }

    /// The kind the draft was in, if it is one this version knows.
    #[must_use]
    pub fn item_kind(&self) -> Option<ItemKind> {
        ItemKind::ALL.iter().copied().find(|k| k.key() == self.kind)
    }
}

/// The `drafts/` folder.
#[derive(Debug, Clone)]
pub struct Drafts {
    dir: PathBuf,
}

impl Drafts {
    /// The drafts of the library whose data folder is `data_dir` (the folder is made on the
    /// first save).
    #[must_use]
    pub fn in_data_dir(data_dir: &Path) -> Self {
        Self {
            dir: data_dir.join(FOLDER),
        }
    }

    fn path(&self, key: DraftKey) -> PathBuf {
        self.dir.join(key.file_name())
    }

    /// The items with a draft file here. Files that are not named like an item's draft are not
    /// listed; an unreadable folder lists nothing.
    #[must_use]
    pub fn items(&self) -> Vec<ItemId> {
        let files = fs::read_dir(&self.dir).into_iter().flatten().flatten();
        files
            .filter_map(|file| {
                let name = file.file_name();
                let name = name.to_str()?;
                // A side file a crash left behind holds a whole draft too.
                name.strip_suffix(".json")
                    .or_else(|| name.strip_suffix(".json.tmp"))?
                    .parse()
                    .ok()
            })
            .collect()
    }

    /// Where it is noted since when no item answers for the draft of `id`.
    fn missing_path(&self, id: ItemId) -> PathBuf {
        self.dir.join(format!("{id}.missing"))
    }

    /// Since when (Unix seconds) the library has had no item for the draft of `id`, as noted by
    /// [`note_missing`](Self::note_missing).
    #[must_use]
    pub fn missing_since(&self, id: ItemId) -> Option<i64> {
        let noted = fs::read_to_string(self.missing_path(id)).ok()?;
        noted.trim().parse().ok()
    }

    /// Notes that the library has no item for the draft of `id` at `now` (Unix seconds).
    ///
    /// # Errors
    ///
    /// The note could not be written.
    pub fn note_missing(&self, id: ItemId, now: i64) -> io::Result<()> {
        fs::write(self.missing_path(id), now.to_string())
    }

    /// The item of the draft of `id` is there (again): takes the note away.
    pub fn forget_missing(&self, id: ItemId) {
        let _ = fs::remove_file(self.missing_path(id));
    }

    /// The draft of `key`, if there is one this version can read. A damaged, oversized or
    /// foreign file reads as "no draft" (and stays for the user to look at). When the draft is
    /// unreadable but a finished side file is there, a crash fell between zeroing the old draft
    /// and renaming the new one (see [`save`](Self::save)): the side file is the draft.
    #[must_use]
    pub fn load(&self, key: DraftKey) -> Option<Draft> {
        let path = self.path(key);
        Self::read_file(&path).or_else(|| Self::read_file(&path.with_extension("json.tmp")))
    }

    /// Whether nothing is stored for `key`, not even a file [`load`](Self::load) cannot read. Where
    /// that cannot be told it is yes: the save then fails and says so.
    #[must_use]
    pub fn is_free(&self, key: DraftKey) -> bool {
        let path = self.path(key);
        let gone = |path: &Path| !path.try_exists().unwrap_or(false);
        gone(&path) && gone(&path.with_extension("json.tmp"))
    }

    fn read_file(path: &Path) -> Option<Draft> {
        let meta = fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
            return None;
        }
        let bytes = fs::read(path).ok()?;
        let draft: Draft = serde_json::from_slice(&bytes).ok()?;
        (draft.version == VERSION).then_some(draft)
    }

    /// Writes the draft of `key`, replacing the last one. Written to a side file and renamed, so a
    /// crash in the middle leaves the previous draft whole.
    ///
    /// # Errors
    ///
    /// The draft is over the size `load` reads back (256 KiB), or the folder or file
    /// could not be written.
    pub fn save(&self, key: DraftKey, draft: &Draft) -> io::Result<()> {
        let bytes = serde_json::to_vec(draft).map_err(io::Error::other)?;
        // A file `load` would refuse is never written: it could not be offered after a crash, and
        // would only sit on the disk. Checked on the encoded size, since JSON escapes can make a
        // text under `DRAFT_TEXT_MAX_BYTES` six times longer. The caller treats this kind
        // (`InvalidInput`) as "too big for a draft", not as a failed write.
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the draft is too big to keep",
            ));
        }
        fs::create_dir_all(&self.dir)?;
        let path = self.path(key);
        let side = path.with_extension("json.tmp");
        // Flushed to disk before the rename can make it visible, as the settings file is.
        let mut file = fs::File::create(&side)?;
        file.write_all(&bytes).and_then(|()| file.sync_all())?;
        drop(file);
        // The draft being replaced may hold text the user has since marked sensitive: zero it
        // before the rename unlinks it, or its blocks stay readable. A crash between the two leaves a
        // zero-filled draft (which does not parse) next to the finished side file; `load` falls
        // back to the side file, so nothing is lost.
        overwrite_with_zeros(&path);
        fs::rename(&side, &path)
    }

    /// Removes the draft of `key`; no draft is not an error. The file is first overwritten in
    /// place with zeros and flushed (best effort, errors ignored), so a draft that was written
    /// before "Sensitive item" was ticked does not stay recoverable from the disk's free space.
    ///
    /// # Errors
    ///
    /// The file exists and could not be removed.
    pub fn clear(&self, key: DraftKey) -> io::Result<()> {
        if let DraftKey::Item(id) = key {
            self.forget_missing(id);
        }
        let path = self.path(key);
        // A side file a crash left behind holds a whole draft too.
        let side = path.with_extension("json.tmp");
        overwrite_with_zeros(&side);
        let _ = fs::remove_file(&side);
        overwrite_with_zeros(&path);
        match fs::remove_file(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

/// Overwrites a file in place with zeros and flushes it. Best effort: errors are ignored, and a
/// journalling or copy-on-write file system or an SSD may still keep older blocks.
fn overwrite_with_zeros(path: &Path) {
    use std::io::Write as _;
    let Ok(meta) = fs::metadata(path) else {
        return;
    };
    // Any size: a draft over `MAX_FILE_BYTES` (written by an earlier version) is zeroed too.
    if !meta.is_file() {
        return;
    }
    let Ok(mut file) = fs::OpenOptions::new().write(true).open(path) else {
        return;
    };
    let zeros = [0_u8; 8192];
    let mut left = meta.len();
    while left > 0 {
        let n = usize::try_from(left.min(zeros.len() as u64)).unwrap_or(zeros.len());
        if file.write_all(&zeros[..n]).is_err() {
            return;
        }
        left -= n as u64;
    }
    let _ = file.sync_all();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(content: &str) -> Draft {
        Draft::new(
            None,
            ItemKind::Code,
            "Title".into(),
            content.into(),
            "list".into(),
            vec!["tag".into()],
            vec!["fresh".into()],
            String::new(),
        )
    }

    #[test]
    fn saving_over_a_draft_zeroes_the_one_it_replaces() {
        let dir = tempfile::tempdir().expect("dir");
        let drafts = Drafts::in_data_dir(dir.path());
        let key = DraftKey::New;
        drafts.save(key, &draft("first secret text")).expect("save");
        // A second name for the old file stands for what a recovery tool would still see.
        let alias = dir.path().join("alias");
        fs::hard_link(drafts.path(key), &alias).expect("link");
        drafts.save(key, &draft("second")).expect("save again");
        let seen = fs::read(&alias).expect("alias");
        assert!(
            seen.iter().all(|b| *b == 0),
            "the replaced draft was zeroed"
        );
        assert_eq!(drafts.load(key).expect("draft").content, "second");
    }

    #[test]
    fn a_crash_between_zeroing_and_the_rename_still_loads_the_new_draft() {
        let dir = tempfile::tempdir().expect("dir");
        let drafts = Drafts::in_data_dir(dir.path());
        let key = DraftKey::New;
        drafts.save(key, &draft("old")).expect("save");
        // The state a crash leaves: the old draft zero-filled, the new one finished on the side.
        let path = drafts.path(key);
        overwrite_with_zeros(&path);
        let side = path.with_extension("json.tmp");
        fs::write(&side, serde_json::to_vec(&draft("new")).expect("json")).expect("side");
        assert_eq!(drafts.load(key).expect("recovered").content, "new");
    }

    #[test]
    fn a_draft_too_big_to_read_back_is_refused_and_a_stale_one_is_zeroed_on_clear() {
        let dir = tempfile::tempdir().expect("dir");
        let drafts = Drafts::in_data_dir(dir.path());
        let key = DraftKey::New;
        let big = "x".repeat(usize::try_from(MAX_FILE_BYTES).expect("fits") + 1);
        let refused = drafts.save(key, &draft(&big)).expect_err("too big");
        assert_eq!(refused.kind(), io::ErrorKind::InvalidInput);
        assert!(!drafts.path(key).exists(), "nothing was written");

        // A file from an earlier version, over the limit `load` reads.
        fs::create_dir_all(&drafts.dir).expect("dir");
        fs::write(drafts.path(key), big.as_bytes()).expect("stale");
        let alias = dir.path().join("alias.bin");
        fs::hard_link(drafts.path(key), &alias).expect("link");
        assert_eq!(drafts.load(key), None, "not offered");
        drafts.clear(key).expect("clear");
        assert!(!drafts.path(key).exists());
        assert!(fs::read(&alias).expect("alias").iter().all(|b| *b == 0));
    }

    #[test]
    fn clearing_overwrites_the_draft_with_zeros_before_removing_it() {
        let dir = tempfile::tempdir().expect("dir");
        let drafts = Drafts::in_data_dir(dir.path());
        let key = DraftKey::New;
        drafts.save(key, &draft("the early text")).expect("save");
        // A second name for the same file: it outlives the removal and shows what was left in it.
        let alias = dir.path().join("alias.bin");
        fs::hard_link(drafts.path(key), &alias).expect("link");
        let length = fs::metadata(&alias).expect("meta").len();
        assert!(fs::read(&alias).expect("read").starts_with(b"{"));

        drafts.clear(key).expect("clear");
        assert!(!drafts.path(key).exists());
        let left = fs::read(&alias).expect("alias");
        assert_eq!(u64::try_from(left.len()).expect("len"), length);
        assert!(left.iter().all(|b| *b == 0), "the old bytes were zeroed");
    }

    #[test]
    fn clearing_a_missing_draft_is_fine() {
        let dir = tempfile::tempdir().expect("dir");
        Drafts::in_data_dir(dir.path())
            .clear(DraftKey::New)
            .expect("no draft is not an error");
    }

    #[test]
    fn a_draft_round_trips_and_clearing_removes_it() {
        let dir = tempfile::tempdir().expect("dir");
        let drafts = Drafts::in_data_dir(dir.path());
        assert_eq!(drafts.load(DraftKey::New), None);
        drafts
            .save(DraftKey::New, &draft("fn main() {}"))
            .expect("save");
        let back = drafts.load(DraftKey::New).expect("draft");
        assert_eq!(back, draft("fn main() {}"));
        assert_eq!(back.item_kind(), Some(ItemKind::Code));
        drafts.clear(DraftKey::New).expect("clear");
        assert_eq!(drafts.load(DraftKey::New), None);
        drafts
            .clear(DraftKey::New)
            .expect("clearing nothing is fine");
    }

    #[test]
    fn each_editor_has_its_own_file_and_a_newer_save_replaces_the_older() {
        let dir = tempfile::tempdir().expect("dir");
        let drafts = Drafts::in_data_dir(dir.path());
        let id = ItemId::generate();
        drafts.save(DraftKey::New, &draft("a")).expect("save");
        drafts.save(DraftKey::Item(id), &draft("b")).expect("save");
        drafts.save(DraftKey::Item(id), &draft("c")).expect("save");
        assert_eq!(drafts.load(DraftKey::New).expect("new").content, "a");
        assert_eq!(drafts.load(DraftKey::Item(id)).expect("item").content, "c");
        let mut names: Vec<String> = fs::read_dir(dir.path().join(FOLDER))
            .expect("dir")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names.len(), 2, "no side file is left behind: {names:?}");
    }

    #[test]
    fn damaged_foreign_and_oversized_files_read_as_no_draft() {
        let dir = tempfile::tempdir().expect("dir");
        let drafts = Drafts::in_data_dir(dir.path());
        drafts.save(DraftKey::New, &draft("x")).expect("save");
        let path = dir.path().join(FOLDER).join("new.json");
        fs::write(&path, b"{ not json").expect("write");
        assert_eq!(drafts.load(DraftKey::New), None);
        fs::write(&path, br#"{"version":99,"kind":"text","title":"","content":"","list":"","tags":[],"new_tags":[],"source_path":"","base":null}"#).expect("write");
        assert_eq!(drafts.load(DraftKey::New), None, "another version");
        fs::write(
            &path,
            vec![b' '; usize::try_from(MAX_FILE_BYTES).expect("fits") + 1],
        )
        .expect("write");
        assert_eq!(drafts.load(DraftKey::New), None, "too big to be ours");
    }
}
