//! Backups (SPEC §5.7a): `.snipdeck` zips in a backups folder, one a day, plus manual ones.
//!
//! The functions take the clock as an argument (`now`, a zoned time in the user's time zone, so
//! "once per local day" is decided by the caller's zone) and the backups *folder* as a path
//! (by default `<data folder>/backups`, [`backups_dir`]; the user may choose another), and do
//! nothing else with the outside world, so tests need only a temporary directory.
//!
//! * **Names**: the daily file is `snipdeck-backup-YYYYMMDD.snipdeck`, the local date. A manual
//!   backup is its own file, `snipdeck-backup-YYYYMMDD-HHMMSS.snipdeck`; it never replaces a
//!   daily one and does not count against the daily rotation.
//! * **Atomic**: written as `<name>.part` and renamed when complete, so a crash never leaves a
//!   half-written backup that looks real.
//! * **Read back**: every new backup is opened again and every asset is hashed before it gets its
//!   name; one that cannot be read is removed and the error returned. Today's file also
//!   has to open (counts and manifest agree) to count as "already done": an empty or cut-off
//!   file with today's name is written again.
//! * **Renewed**: today's file is written again when the library changed since, and takes the old
//!   one's place in one rename. Only a file whose manifest carries this library's id is ever
//!   replaced. When the old file has something that neither the new copy nor yesterday's backup
//!   has (an item, or a later version of one), or the new one holds under half as much, the old
//!   one is kept beside it as `-HHMMSS-kept`, by the time it was made.
//! * **Keeping**: the newest `keep` daily files, the newest file of each of the last
//!   [`WEEKS_KEPT`] full weeks, the newest of each of the last [`MONTHS_KEPT`] full months, and
//!   the newest [`MANUAL_KEPT`] manual files. A backup that holds under half the items of the
//!   previous one (or none) prunes nothing that day ([`Shrunk`]).
//! * **Pruning** deletes only regular files whose names match the patterns above exactly
//!   (digits forming a real date), plus stale `<pattern>.part` leftovers. Anything else in the
//!   folder, including folders and symbolic links with such names, is left alone, and the file
//!   just written is never pruned.
//! * **Sensitive items** are encrypted with the key given, or left out of the backup when there
//!   is none; never written in plain text.
//! * **Restore** is an ordinary import ([`crate::import_archive_path`] with `BoardLayout::KeepBoards`).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use jiff::civil::Date;
use jiff::{Timestamp, Zoned};
use snipdeck_store::crypto::DataKey;

use crate::check::{ArchiveSummary, Depth, archive_key_material, read_checked};
use crate::dto::ItemsDoc;
use crate::error::{Error, Result};
use crate::export::{
    ExportOptions, ExportReport, SensitivePolicy, comparable, export_to_part, outline,
};
use crate::plan::Library;

/// How many daily backups to keep by default (SPEC §5.7a).
pub const DEFAULT_KEEP: usize = 7;
/// Full weeks before the current one of which the newest backup is kept.
pub const WEEKS_KEPT: usize = 4;
/// Full months before the current one of which the newest backup is kept.
pub const MONTHS_KEPT: usize = 6;
/// Manual backups kept.
pub const MANUAL_KEPT: usize = 10;

/// The default backups folder inside a data folder.
const DIR: &str = "backups";
const PREFIX: &str = "snipdeck-backup-";
const EXTENSION: &str = ".snipdeck";
const PART: &str = ".part";
/// After the time in the name of a daily file that a renewal set aside.
const KEPT: &str = "-kept";

/// A backup that holds far fewer items than the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shrunk {
    /// Items in the previous backup.
    pub was: usize,
    /// Items in this one.
    pub now: usize,
}

/// What [`run_if_due`] and [`run_manual`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    clippy::large_enum_variant,
    reason = "one value per backup run; boxing would only add a hop"
)]
pub enum BackupOutcome {
    /// Today's backup exists, can be read and holds what the library holds (or may not be
    /// replaced); nothing was written or deleted.
    NotDue {
        /// Today's backup.
        existing: PathBuf,
        /// See [`Created::young`](Self::Created).
        young: bool,
    },
    /// A backup was written and read back.
    Created {
        /// The new file.
        path: PathBuf,
        /// What was written.
        report: ExportReport,
        /// What reading the file back found.
        checked: ArchiveSummary,
        /// Older backups (and stale partial files) that were deleted.
        pruned: Vec<PathBuf>,
        /// Files that matched but could not be deleted; the backup itself succeeded.
        prune_failed: Vec<PathBuf>,
        /// Set when this backup holds under half the items of the previous one; nothing was
        /// pruned then, so the older, fuller copies stay.
        suspect: Option<Shrunk>,
        /// Whether nothing was pruned because this backup is `suspect`, or has nothing in common
        /// with the one before it (a new library after a damaged one), or is a renewal, which never
        /// prunes: a copy folder holds back too.
        prune_held: bool,
        /// Whether this took the place of a file written earlier today.
        renewed: bool,
        /// That earlier file, kept under this name because it holds something this one does not.
        parked: Option<PathBuf>,
        /// Whether an item that `report` names as skipped may be news: this is the day's first
        /// copy, or it lacks an item that the earlier one had.
        newly_skipped: bool,
        /// Whether the library has fewer than two daily backups of its own, so that a change is
        /// worth a new copy sooner.
        young: bool,
    },
}

/// A manual backup's local time in its file name: (hour, minute, second).
pub type TimeOfDay = (i8, i8, i8);

/// A backup file found by [`list_backups`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupFile {
    /// The local date in the file name.
    pub date: Date,
    /// The local time (hour, minute, second) of a manual backup; `None` for a daily one.
    pub time: Option<TimeOfDay>,
    /// Whether it was made by "Back up now".
    pub manual: bool,
    /// The file.
    pub path: PathBuf,
    /// Whether it is a daily one a renewal set aside, because it held something the new one
    /// lacks. Such a file also counts as `manual`: it is no day's backup.
    pub kept: bool,
    /// Its size in bytes.
    pub bytes: u64,
    /// The id of the library that wrote it, from the file name; `None` for a backup made before
    /// libraries had an id.
    pub owner: Option<String>,
}

impl BackupFile {
    /// Whether this backup belongs to a different library than `mine`. A backup without an owner
    /// (made before the id) and a library without an id are never foreign: they are treated as
    /// one's own, as they always were.
    #[must_use]
    pub fn is_foreign_to(&self, mine: Option<&str>) -> bool {
        is_foreign(self.owner.as_deref(), mine)
    }

    /// Whether the library `mine` may delete it: its own, or one from before the id. While its
    /// id cannot be read, no file with an owner is.
    #[must_use]
    pub fn is_deletable_by(&self, mine: Option<&str>) -> bool {
        is_deletable(self.owner.as_deref(), mine)
    }
}

fn is_deletable(owner: Option<&str>, mine: Option<&str>) -> bool {
    owner.is_none() || owner == mine
}

fn is_foreign(owner: Option<&str>, mine: Option<&str>) -> bool {
    matches!((owner, mine), (Some(o), Some(m)) if o != m)
}

/// A library id as it appears in a file name: 16 lowercase hex digits.
fn is_id(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// What [`apply_retention`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Retained {
    /// Deleted files.
    pub removed: Vec<PathBuf>,
    /// Files that should go but could not be deleted.
    pub failed: Vec<PathBuf>,
}

/// The default backups folder of a data folder.
pub fn backups_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(DIR)
}

/// The file name for a day's backup, `snipdeck-backup-YYYYMMDD.snipdeck`.
pub fn file_name(date: Date) -> String {
    format!(
        "{PREFIX}{:04}{:02}{:02}{EXTENSION}",
        date.year(),
        date.month(),
        date.day()
    )
}

/// A name with the owner's id before the extension (`..._<id>.snipdeck`); `None` gives the plain
/// name. A name that is not a valid id is left out.
fn owned(name: String, owner: Option<&str>) -> String {
    match owner.filter(|o| is_id(o)) {
        Some(id) => match name.strip_suffix(EXTENSION) {
            Some(stem) => format!("{stem}_{id}{EXTENSION}"),
            None => name,
        },
        None => name,
    }
}

fn daily_name_for(date: Date, owner: Option<&str>) -> String {
    owned(file_name(date), owner)
}

/// The file name of a manual backup, `snipdeck-backup-YYYYMMDD-HHMMSS[_<id>].snipdeck`.
fn manual_name_for(now: &Zoned, owner: Option<&str>) -> String {
    owned(
        format!(
            "{PREFIX}{:04}{:02}{:02}-{:02}{:02}{:02}{EXTENSION}",
            now.year(),
            now.month(),
            now.day(),
            now.hour(),
            now.minute(),
            now.second()
        ),
        owner,
    )
}

/// The name of a daily file set aside, `snipdeck-backup-YYYYMMDD-HHMMSS-kept[_<id>].snipdeck`:
/// the day of the file it was, and the time it was made.
fn kept_name_for(day: Date, made: &Zoned, owner: Option<&str>) -> String {
    let name = file_name(day);
    let stem = name.strip_suffix(EXTENSION).unwrap_or(&name);
    let (h, m, s) = (made.hour(), made.minute(), made.second());
    owned(format!("{stem}-{h:02}{m:02}{s:02}{KEPT}{EXTENSION}"), owner)
}

/// The date in a daily backup file name, or `None` if `name` is not exactly such a name.
pub fn parse_file_name(name: &str) -> Option<Date> {
    match parse_any(name)? {
        (date, None) => Some(date),
        (_, Some(_)) => None,
    }
}

/// The date, and for a manual backup its time (hour, minute, second), in a backup file name: `None` if
/// `name` is neither a daily nor a manual backup's name.
pub fn parse_backup_name(name: &str) -> Option<(Date, Option<TimeOfDay>)> {
    parse_any(name)
}

/// The date, and for a manual backup the time, in a backup file name.
fn parse_any(name: &str) -> Option<(Date, Option<TimeOfDay>)> {
    parse_name(name).map(|n| (n.date, n.time))
}

/// What a backup file's name says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupName {
    /// The local date.
    pub date: Date,
    /// The local time of a file that is not a daily one.
    pub time: Option<TimeOfDay>,
    /// See [`BackupFile::kept`].
    pub kept: bool,
    /// The id of the library that wrote it.
    pub owner: Option<String>,
}

impl BackupName {
    /// As [`BackupFile::is_foreign_to`].
    #[must_use]
    pub fn is_foreign_to(&self, mine: Option<&str>) -> bool {
        is_foreign(self.owner.as_deref(), mine)
    }

    /// As [`BackupFile::is_deletable_by`].
    #[must_use]
    pub fn is_deletable_by(&self, mine: Option<&str>) -> bool {
        is_deletable(self.owner.as_deref(), mine)
    }
}

/// Reads a backup file name (`..._<id>` before the extension); `None` for any other name.
#[must_use]
pub fn parse_name(name: &str) -> Option<BackupName> {
    let stem = name.strip_prefix(PREFIX)?.strip_suffix(EXTENSION)?;
    let (stem, owner) = match stem.rsplit_once('_') {
        Some((rest, id)) if is_id(id) => (rest, Some(id.to_owned())),
        Some(_) => return None,
        None => (stem, None),
    };
    let (stem, kept) = match stem.strip_suffix(KEPT) {
        Some(rest) => (rest, true),
        None => (stem, false),
    };
    let (digits, time) = match stem.split_once('-') {
        Some((d, t)) => (d, Some(t)),
        None => (stem, None),
    };
    if digits.len() != 8 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let year: i16 = digits[..4].parse().ok()?;
    let month: i8 = digits[4..6].parse().ok()?;
    let day: i8 = digits[6..].parse().ok()?;
    let date = Date::new(year, month, day).ok()?;
    let time = match time {
        None if kept => return None,
        None => None,
        Some(t) => {
            if t.len() != 6 || !t.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let hour: i8 = t[..2].parse().ok()?;
            let minute: i8 = t[2..4].parse().ok()?;
            let second: i8 = t[4..].parse().ok()?;
            if hour > 23 || minute > 59 || second > 59 {
                return None;
            }
            Some((hour, minute, second))
        }
    };
    Some(BackupName {
        date,
        time,
        kept,
        owner,
    })
}

/// Writes today's backup, or renews it when the library changed since it was written, then prunes
/// old ones (a renewal prunes nothing).
///
/// "Today" is the date of `now` in its own time zone. `keep` is how many daily backups to
/// retain, counting the new one (at least 1; [`DEFAULT_KEEP`] is the product default). `key`
/// encrypts sensitive items; without it they are left out. An item whose attachment cannot be
/// read is left out and named in the report; everything else is written.
///
/// # Errors
///
/// [`Error::Io`]/[`Error::File`] if the folder or file cannot be written, any export error,
/// and the read-back error if the file just written cannot be read (it is removed). A failed
/// backup leaves no partial file, and today's earlier file as it was. Pruning problems are not
/// errors; see [`BackupOutcome::Created::prune_failed`](BackupOutcome).
pub fn run_if_due<L: Library>(
    lib: &L,
    folder: &Path,
    now: &Zoned,
    keep: usize,
    key: Option<&DataKey>,
) -> Result<BackupOutcome> {
    let id = lib.library_id();
    let mine = id.as_deref();
    let name = daily_name_for(now.date(), mine);
    let path = folder.join(&name);
    if let Some(found) = Existing::read(&path)? {
        return match mine {
            Some(mine) if found.may_be_replaced(mine, now) => {
                renew(lib, folder, now, key, &path, &found)
            }
            _ => Ok(not_due(folder, path, mine)),
        };
    }
    // From before the id, the plain name: as good as today's file while nothing changed, and
    // never written over, for nothing in it says whose it is.
    if mine.is_some() {
        let plain = folder.join(file_name(now.date()));
        if let Ok(Some(found)) = Existing::read(&plain)
            && (found.is_newer_than(now) || found.holds(lib, key)?)
        {
            return Ok(not_due(folder, plain, mine));
        }
    }
    let previous = recent(folder, Some(&name), mine).into_iter().next();
    let written = write_checked(lib, folder, now, key, &path)?;
    install(&written.part, &path)?;
    let suspect = previous
        .as_ref()
        .and_then(|was| shrunk(was.summary.items, written.checked.items));
    let another = previous.is_some_and(|was| was.is_unrelated_to(&written.marks));
    let prune_held = suspect.is_some() || another;
    let (pruned, prune_failed) = if prune_held {
        (Vec::new(), Vec::new())
    } else {
        let kept = apply_retention_except(folder, keep.max(1), now.date(), Some(&name), mine);
        (kept.removed, kept.failed)
    };
    Ok(BackupOutcome::Created {
        path,
        report: written.report,
        checked: written.checked,
        pruned,
        prune_failed,
        suspect,
        prune_held,
        renewed: false,
        parked: None,
        newly_skipped: true,
        young: is_young(folder, mine),
    })
}

fn not_due(folder: &Path, existing: PathBuf, mine: Option<&str>) -> BackupOutcome {
    BackupOutcome::NotDue {
        existing,
        young: is_young(folder, mine),
    }
}

/// Whether `folder` holds fewer than two daily backups that name this library. A library without
/// an id cannot tell its own, and is never young.
fn is_young(folder: &Path, mine: Option<&str>) -> bool {
    mine.is_some()
        && list_backups(folder).is_ok_and(|files| {
            let own = |f: &&BackupFile| !f.manual && f.owner.as_deref() == mine;
            files.iter().filter(own).count() < 2
        })
}

/// A readable backup that has today's name.
struct Existing {
    path: PathBuf,
    summary: ArchiveSummary,
    items: Versions,
    contents: String,
}

impl Existing {
    /// Reads the backup at `path`; `None` when there is none, or it is damaged.
    ///
    /// # Errors
    ///
    /// [`Error::File`] or [`Error::Io`] when a file is there and cannot be opened or read (an
    /// offline cloud file, a failing disk): it may well be a good one.
    fn read(path: &Path) -> Result<Option<Self>> {
        if !path.exists() {
            return Ok(None);
        }
        match read_checked(path, Depth::Counts) {
            Ok((summary, doc)) => Ok(Some(Self {
                path: path.to_owned(),
                summary,
                items: versions(&doc),
                contents: comparable(doc)?,
            })),
            Err(error @ (Error::File { .. } | Error::Io(_))) => Err(error),
            Err(_) => Ok(None),
        }
    }

    fn made_at(&self) -> Option<Timestamp> {
        self.summary.created_at.parse().ok()
    }

    /// Made after `now`: the clock was set back.
    fn is_newer_than(&self, now: &Zoned) -> bool {
        self.made_at().is_some_and(|at| at > now.timestamp())
    }

    /// Whether its manifest names the library `mine` and the clock did not go back.
    fn may_be_replaced(&self, mine: &str, now: &Zoned) -> bool {
        self.summary.library_id.as_deref() == Some(mine) && !self.is_newer_than(now)
    }

    /// Whether the library still holds just what this backup does.
    fn holds<L: Library>(&self, lib: &L, key: Option<&DataKey>) -> Result<bool> {
        Ok(
            comparable(outline(lib, sensitive_policy(key))?)? == self.contents
                && self.has_key_of(lib)?,
        )
    }

    /// Whether the key it carries, if any, is the library's: a changed password is a change.
    fn has_key_of<L: Library>(&self, lib: &L) -> Result<bool> {
        let carried = archive_key_material(&self.path)?;
        Ok(carried.is_none() || carried == lib.key_material())
    }
}

/// The items of a backup, each with when it was last changed.
type Versions = HashMap<String, Option<Timestamp>>;

fn versions(doc: &ItemsDoc) -> Versions {
    doc.boards
        .iter()
        .flat_map(|b| &b.lists)
        .flat_map(|l| &l.items)
        .map(|i| (i.id.clone(), i.updated_at.parse().ok()))
        .collect()
}

/// What tells the contents of one library from those of another: ids, and names with the time they
/// were made, for a rebuild gives everything new ids and keeps those.
fn marks(doc: &ItemsDoc) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut add = |id: &str, name: &str, made: &str| {
        out.insert(id.to_owned());
        out.insert(format!("{made} {name}"));
    };
    for board in &doc.boards {
        add(&board.id, &board.name, &board.created_at);
        for list in &board.lists {
            add(&list.id, &list.name, &list.created_at);
            for item in &list.items {
                add(&item.id, &item.title, &item.created_at);
            }
        }
    }
    out
}

/// Whether `backup` has the item `id` as it was at `at`, or later.
fn has(backup: &Versions, id: &str, at: Option<Timestamp>) -> bool {
    backup.get(id).is_some_and(|theirs| *theirs >= at)
}

/// Writes a new copy in the place of `old`, today's file at `path`, when the library changed.
fn renew<L: Library>(
    lib: &L,
    folder: &Path,
    now: &Zoned,
    key: Option<&DataKey>,
    path: &Path,
    old: &Existing,
) -> Result<BackupOutcome> {
    let mine = lib.library_id();
    let mine = mine.as_deref();
    if old.holds(lib, key)? {
        return Ok(not_due(folder, path.to_owned(), mine));
    }
    let written = write_checked(lib, folder, now, key, path)?;
    let swapped = (|| {
        // What cannot be read is left out each time: the same contents again are no change.
        if written.contents == old.contents && old.has_key_of(lib)? {
            let _ = fs::remove_file(&written.part);
            return Ok(None);
        }
        let suspect = shrunk(old.summary.items, written.checked.items);
        let parked = if must_stay(folder, old, &written.items, mine) {
            Some(park(folder, now, old, mine)?)
        } else {
            None
        };
        if let Err(error) = install(&written.part, path) {
            if let Some(aside) = &parked {
                // Back to its own name. If that fails too it is still there, and whole.
                let _ = fs::rename(aside, path);
            }
            return Err(error);
        }
        Ok(Some((suspect, parked)))
    })();
    match swapped {
        Ok(None) => Ok(not_due(folder, path.to_owned(), mine)),
        Ok(Some((suspect, parked))) => Ok(BackupOutcome::Created {
            path: path.to_owned(),
            report: written.report,
            checked: written.checked,
            pruned: Vec::new(),
            prune_failed: Vec::new(),
            suspect,
            prune_held: true,
            renewed: true,
            parked,
            newly_skipped: old.items.keys().any(|id| !written.items.contains_key(id)),
            young: is_young(folder, mine),
        }),
        Err(error) => {
            let _ = fs::remove_file(&written.part);
            Err(error)
        }
    }
}

/// Whether `old` must stay beside `new`: it has an item, or a later version of one, that is in
/// neither `new`, nor a file set aside today, nor the last backup of an earlier day. When `new`
/// holds under half as much, or nothing, an earlier day's backup is not enough. Why an item is
/// gone (deleted, purged, damaged, another copy of the library) makes no difference.
fn must_stay(folder: &Path, old: &Existing, new: &Versions, mine: Option<&str>) -> bool {
    let lost: Vec<_> = old
        .items
        .iter()
        .filter(|(id, at)| !has(new, id, **at))
        .collect();
    if lost.is_empty() {
        return false;
    }
    let little_left = new.is_empty() || shrunk(old.items.len(), new.len()).is_some();
    let name = old.path.file_name().and_then(|n| n.to_str());
    let others: Vec<Candidate> = recent(folder, name, mine)
        .into_iter()
        .filter(|c| c.summary.library_id.as_deref() == mine)
        .filter(|c| c.file.kept || (!c.file.manual && !little_left))
        .collect();
    lost.iter()
        .any(|(id, at)| !others.iter().any(|c| has(&c.items, id, **at)))
}

/// Gives `old`, today's file, the name of one set aside, so that it stays beside the copy that
/// takes its place. Never writes over a file.
fn park(folder: &Path, now: &Zoned, old: &Existing, mine: Option<&str>) -> Result<PathBuf> {
    let made = old
        .made_at()
        .map_or_else(|| now.clone(), |at| at.to_zoned(now.time_zone().clone()));
    let free = (0..60).find_map(|seconds| {
        let at = made.checked_add(jiff::Span::new().seconds(seconds)).ok()?;
        let path = folder.join(kept_name_for(now.date(), &at, mine));
        (!path.exists()).then_some(path)
    });
    let fail = |source| Error::File {
        path: old.path.clone(),
        source,
    };
    let aside = free.ok_or_else(|| fail(std::io::ErrorKind::AlreadyExists.into()))?;
    fs::rename(&old.path, &aside).map_err(fail)?;
    Ok(aside)
}

/// Writes a manual backup, `snipdeck-backup-YYYYMMDD-HHMMSS.snipdeck`: a file of its own that
/// never replaces a daily backup and does not count against the daily rotation. Only the
/// newest [`MANUAL_KEPT`] manual backups are kept.
///
/// # Errors
///
/// As [`run_if_due`].
pub fn run_manual<L: Library>(
    lib: &L,
    folder: &Path,
    now: &Zoned,
    key: Option<&DataKey>,
) -> Result<BackupOutcome> {
    let id = lib.library_id();
    let name = manual_name_for(now, id.as_deref());
    let path = folder.join(&name);
    let written = write_checked(lib, folder, now, key, &path)?;
    install(&written.part, &path)?;
    let kept = apply_retention_except(folder, usize::MAX, now.date(), Some(&name), id.as_deref());
    Ok(BackupOutcome::Created {
        path,
        report: written.report,
        checked: written.checked,
        pruned: kept.removed,
        prune_failed: kept.failed,
        suspect: None,
        prune_held: false,
        renewed: false,
        parked: None,
        newly_skipped: true,
        young: is_young(folder, id.as_deref()),
    })
}

/// A backup written and read back, still under its partial name.
struct Written {
    part: PathBuf,
    report: ExportReport,
    checked: ArchiveSummary,
    items: Versions,
    marks: HashSet<String>,
    contents: String,
}

/// Gives the finished partial file its name, in one step. A failure removes the partial file.
fn install(part: &Path, path: &Path) -> Result<()> {
    fs::rename(part, path).map_err(|source| {
        let _ = fs::remove_file(part);
        Error::File {
            path: path.to_owned(),
            source,
        }
    })
}

/// Locked (or with no key at all), the encrypted items go in as they are stored: a backup must not
/// wait for an unlock (audit A1-1).
fn sensitive_policy(key: Option<&DataKey>) -> SensitivePolicy<'_> {
    key.map_or(SensitivePolicy::Sealed, SensitivePolicy::Encrypt)
}

/// Exports to `<path>.part` and reads the file back; a file that does not read back is removed.
fn write_checked<L: Library>(
    lib: &L,
    folder: &Path,
    now: &Zoned,
    key: Option<&DataKey>,
    path: &Path,
) -> Result<Written> {
    let id = lib.library_id();
    fs::create_dir_all(folder).map_err(|source| Error::File {
        path: folder.to_owned(),
        source,
    })?;
    let options = ExportOptions {
        sensitive: sensitive_policy(key),
        carry_key: true,
        every_tag: true,
        library_id: id.as_deref(),
        ..ExportOptions::default()
    };
    let (part, report) = export_to_part(lib, now.timestamp(), &options, path)?;
    let read = read_checked(&part, Depth::Everything).and_then(|(checked, doc)| {
        let (items, marks) = (versions(&doc), marks(&doc));
        Ok((checked, items, marks, comparable(doc)?))
    });
    match read {
        Ok((checked, items, marks, contents)) => Ok(Written {
            part,
            report,
            checked,
            items,
            marks,
            contents,
        }),
        Err(error) => {
            let _ = fs::remove_file(&part);
            Err(error)
        }
    }
}

/// Whether `now` items after `was` items is a loss big enough to keep the older copies.
fn shrunk(was: usize, now: usize) -> Option<Shrunk> {
    (was >= 4 && now * 2 < was).then_some(Shrunk { was, now })
}

/// The backup of this library to rebuild from, with what it holds: the newest that can be read. A
/// newer file that is damaged or cut short is skipped, so a rebuild does not fail on it while an
/// older one is fine. So is one that shares no board, list or item with the backup before it: a new
/// library in the folder of a damaged one wrote that, and what the user wants back is in the older
/// file.
#[must_use]
pub fn newest_readable(folder: &Path, mine: Option<&str>) -> Option<(BackupFile, ArchiveSummary)> {
    let mut files = recent(folder, None, mine);
    let last = files.first()?;
    let id = last.summary.library_id.as_ref();
    let before = |id: Option<&String>| {
        files
            .iter()
            .position(|c| c.summary.library_id.as_ref() == id && c.is_unrelated_to(&last.marks))
    };
    // One from before the id may be another library's in a shared folder, so it comes second.
    let before = id.and_then(|_| before(id).or_else(|| before(None)));
    let chosen = files.swap_remove(before.unwrap_or(0));
    Some((chosen.file, chosen.summary))
}

/// A backup that could be read.
struct Candidate {
    file: BackupFile,
    summary: ArchiveSummary,
    items: Versions,
    marks: HashSet<String>,
}

impl Candidate {
    /// Whether the two are of different databases, whatever their library id says: a new library
    /// was started in the folder of a damaged one.
    fn is_unrelated_to(&self, other: &HashSet<String>) -> bool {
        !self.items.is_empty() && self.marks.is_disjoint(other)
    }
}

/// The readable backups of the two newest days that have one, the one made last first. The names
/// do not say which that is (a daily file is renewed after a manual one was made, and the date
/// goes back on a journey west); the manifest does.
fn recent(folder: &Path, except: Option<&str>, mine: Option<&str>) -> Vec<Candidate> {
    let files: Vec<BackupFile> = list_backups(folder)
        .unwrap_or_default()
        .into_iter()
        .filter(|f| !f.is_foreign_to(mine))
        .filter(|f| except.is_none_or(|e| f.path.file_name().is_none_or(|n| n != e)))
        .collect();
    let mut found: Vec<Candidate> = files
        .chunk_by(|a, b| a.date == b.date)
        .map(|day| day.iter().filter_map(candidate).collect::<Vec<_>>())
        .filter(|day| !day.is_empty())
        .take(2)
        .flatten()
        .collect();
    found.sort_by_key(|c| std::cmp::Reverse(c.summary.created_at.parse::<Timestamp>().ok()));
    found
}

fn candidate(file: &BackupFile) -> Option<Candidate> {
    let (summary, doc) = read_checked(&file.path, Depth::Counts).ok()?;
    Some(Candidate {
        file: file.clone(),
        summary,
        items: versions(&doc),
        marks: marks(&doc),
    })
}

/// The newest readable backup of this library; with none, the newest readable one of any library.
/// A new install has a new library id, so its own backups are none and the kept backup folder's
/// files are all "another library's": a rebuild must still find them.
#[must_use]
pub fn newest_readable_or_other(
    folder: &Path,
    mine: Option<&str>,
) -> Option<(BackupFile, ArchiveSummary)> {
    newest_readable(folder, mine).or_else(|| newest_readable(folder, None))
}

/// The backups in `folder`, newest first. A missing folder is an empty list.
///
/// # Errors
///
/// [`Error::File`] if the folder exists but cannot be read.
pub fn list_backups(folder: &Path) -> Result<Vec<BackupFile>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => {
            return Err(Error::File {
                path: folder.to_owned(),
                source,
            });
        }
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        if let Some(file) = as_backup(&entry) {
            found.push(file);
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse((f.date, f.time)));
    Ok(found)
}

/// Deletes the backup `file`. Only a regular file with an exact backup name, directly in `folder`, goes: anything else is
/// refused and left alone. A file already gone is fine.
///
/// # Errors
///
/// [`Error::File`] if `file` is not a backup in `folder` or the delete fails.
pub fn delete_backup(folder: &Path, file: &BackupFile) -> Result<()> {
    let refuse = |kind: std::io::ErrorKind, why: &str| Error::File {
        path: file.path.clone(),
        source: std::io::Error::new(kind, why.to_owned()),
    };
    if file.path.parent() != Some(folder) {
        return Err(refuse(
            std::io::ErrorKind::InvalidInput,
            "not in the backups folder",
        ));
    }
    let name_ok = file
        .path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| parse_any(n).is_some());
    if !name_ok {
        return Err(refuse(
            std::io::ErrorKind::InvalidInput,
            "not a backup name",
        ));
    }
    match fs::symlink_metadata(&file.path) {
        Ok(meta) if meta.is_file() => {}
        Ok(_) => {
            return Err(refuse(
                std::io::ErrorKind::InvalidInput,
                "not a regular file",
            ));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(source) => {
            return Err(Error::File {
                path: file.path.clone(),
                source,
            });
        }
    }
    fs::remove_file(&file.path).map_err(|source| Error::File {
        path: file.path.clone(),
        source,
    })
}

/// A directory entry as a backup file, if (and only if) it is a regular file with an exact
/// backup name. `DirEntry::file_type` does not follow symbolic links, so a link is never one.
fn as_backup(entry: &fs::DirEntry) -> Option<BackupFile> {
    let name = entry.file_name().into_string().ok()?;
    let BackupName {
        date,
        time,
        kept,
        owner,
    } = parse_name(&name)?;
    let meta = entry
        .metadata()
        .ok()
        .filter(|m| entry.file_type().is_ok_and(|t| t.is_file()) && m.is_file())?;
    Some(BackupFile {
        date,
        time,
        manual: time.is_some(),
        kept,
        path: entry.path(),
        bytes: meta.len(),
        owner,
    })
}

/// Whether `name` is `<backup name>.part` of this library (or of none: from before the id).
fn is_stale_part(name: &str, mine: Option<&str>) -> bool {
    name.strip_suffix(PART)
        .and_then(parse_name)
        .is_some_and(|n| n.is_deletable_by(mine))
}

/// Applies the keeping rules to `folder` now (the "Backups to keep" setting changed, or a
/// backup was just made): deletes what falls outside them and stale partial files.
///
/// Only this library's backups count (`mine` is its id): another library's files in the same
/// folder are neither ranked nor deleted. Backups from before the id count as this library's.
pub fn apply_retention(folder: &Path, keep: usize, today: Date, mine: Option<&str>) -> Retained {
    apply_retention_except(folder, keep, today, None, mine)
}

/// The keeping rules; `current` (the file just written) is never deleted. A daily file dated
/// after `today` (a clock that was once wrong, or a copied file) is not ranked: it would
/// otherwise hold a slot for ever. It is not deleted either.
fn apply_retention_except(
    folder: &Path,
    keep: usize,
    today: Date,
    current: Option<&str>,
    mine: Option<&str>,
) -> Retained {
    let Ok(entries) = fs::read_dir(folder) else {
        return Retained::default();
    };
    let mut daily = Vec::new();
    let mut manual = Vec::new();
    let mut kept = Vec::new();
    let mut stale = Vec::new();
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if current == Some(name.as_str()) {
            continue;
        }
        if let Some(file) = as_backup(&entry) {
            if !file.is_deletable_by(mine) {
                continue;
            }
            if file.kept {
                kept.push(file);
            } else if file.manual {
                manual.push(file);
            } else if file.date <= today {
                daily.push(file);
            }
        } else if is_stale_part(&name, mine) && entry.file_type().is_ok_and(|t| t.is_file()) {
            stale.push(entry.path());
        }
    }
    daily.sort_by_key(|f| std::cmp::Reverse(f.date));
    manual.sort_by_key(|f| std::cmp::Reverse((f.date, f.time)));

    // The file just written is one of the daily slots (when it is a daily file).
    let current_is_daily = current.is_some_and(|c| parse_file_name(c).is_some());
    let daily_slots = keep.saturating_sub(usize::from(current_is_daily));
    let mut doomed: Vec<PathBuf> = Vec::new();
    for (index, file) in daily.iter().enumerate() {
        if index < daily_slots || tier_pick(&daily, file, today, current).is_some() {
            continue;
        }
        doomed.push(file.path.clone());
    }
    let manual_slots =
        MANUAL_KEPT.saturating_sub(usize::from(current.is_some() && !current_is_daily));
    doomed.extend(manual.iter().skip(manual_slots).map(|f| f.path.clone()));
    // A file set aside stays for as long as the daily file of its day would.
    let days = daily
        .iter()
        .map(|f| f.date)
        .chain(current.and_then(parse_file_name));
    if let Some(oldest) = oldest_day_kept(days, keep) {
        doomed.extend(kept.into_iter().filter(|f| f.date < oldest).map(|f| f.path));
    }
    doomed.extend(stale);

    let mut out = Retained::default();
    for path in doomed {
        match fs::remove_file(&path) {
            Ok(()) => out.removed.push(path),
            Err(_) => out.failed.push(path),
        }
    }
    out
}

/// The oldest of the newest `keep` days that have a daily backup, or `None` while there are fewer:
/// files set aside before it go.
#[must_use]
pub fn oldest_day_kept(days: impl IntoIterator<Item = Date>, keep: usize) -> Option<Date> {
    let days: BTreeSet<Date> = days.into_iter().collect();
    days.into_iter().rev().nth(keep.max(1) - 1)
}

/// Why a backup is kept: the row tag in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One of the newest "Backups to keep" daily copies.
    Daily,
    /// The newest copy of one of the last [`WEEKS_KEPT`] full weeks.
    Weekly,
    /// The newest copy of one of the last [`MONTHS_KEPT`] full months.
    Monthly,
    /// Made by "Back up now".
    Manual,
}

/// Why each of `files` (as [`list_backups`] returns them, newest first) is kept under the rules
/// of [`apply_retention`] with `keep` and `today`; `None` for a file the rules would delete.
#[must_use]
pub fn kinds(files: &[BackupFile], keep: usize, today: Date) -> Vec<Option<Kind>> {
    let daily: Vec<BackupFile> = files
        .iter()
        .filter(|f| !f.manual && f.date <= today)
        .cloned()
        .collect();
    files
        .iter()
        .map(|file| {
            if file.manual {
                return Some(Kind::Manual);
            }
            if daily.iter().take(keep).any(|d| d.path == file.path) {
                return Some(Kind::Daily);
            }
            tier_pick(&daily, file, today, None)
        })
        .collect()
}

/// Whether `file` is the newest daily backup of one of the last [`WEEKS_KEPT`] full weeks or
/// [`MONTHS_KEPT`] full months before `today` (counting the file just written as present).
fn tier_pick(
    daily: &[BackupFile],
    file: &BackupFile,
    today: Date,
    current: Option<&str>,
) -> Option<Kind> {
    let current_date = current.and_then(parse_file_name);
    let newest_in = |same: &dyn Fn(Date) -> bool| {
        daily
            .iter()
            .map(|f| f.date)
            .chain(current_date)
            .filter(|d| same(*d))
            .max()
    };
    let week_of = |d: Date| {
        let w = d.iso_week_date();
        (w.year(), w.week())
    };
    let this_week = today.iso_week_date();
    for back in 1..=WEEKS_KEPT {
        let Some(monday) = today
            .checked_sub(
                jiff::Span::new().days(i64::from(this_week.weekday().to_monday_zero_offset())),
            )
            .ok()
            .and_then(|m| {
                m.checked_sub(jiff::Span::new().weeks(i64::try_from(back).unwrap_or(i64::MAX)))
                    .ok()
            })
        else {
            continue;
        };
        let target = week_of(monday);
        if newest_in(&|d| week_of(d) == target) == Some(file.date) {
            return Some(Kind::Weekly);
        }
    }
    for back in 1..=MONTHS_KEPT {
        let Some(first) = today
            .first_of_month()
            .checked_sub(jiff::Span::new().months(i64::try_from(back).unwrap_or(i64::MAX)))
            .ok()
        else {
            continue;
        };
        let target = (first.year(), first.month());
        if newest_in(&|d| (d.year(), d.month()) == target) == Some(file.date) {
            return Some(Kind::Monthly);
        }
    }
    None
}
