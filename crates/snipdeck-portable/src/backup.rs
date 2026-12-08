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
//! * **Read back**: every new backup is opened again and every asset is hashed before it
//!   counts; a file that cannot be read is removed and the error returned. Today's file also
//!   has to open (counts and manifest agree) to count as "already done": an empty or cut-off
//!   file with today's name is written again.
//! * **Keeping**: the newest `keep` daily files, the newest file of each of the last
//!   `weeks` full weeks ([`WEEKS_KEPT`] unless the user changed it), the newest of each of the last [`MONTHS_KEPT`] full months, and
//!   the newest [`MANUAL_KEPT`] manual files. A backup that holds under half the items of the
//!   previous one (or none) prunes nothing that day ([`Shrunk`]).
//! * **Pruning** deletes only regular files whose names match the patterns above exactly
//!   (digits forming a real date), plus stale `<pattern>.part` leftovers. Anything else in the
//!   folder, including folders and symbolic links with such names, is left alone, and the file
//!   just written is never pruned.
//! * **Sensitive items** are encrypted with the key given, or left out of the backup when there
//!   is none; never written in plain text.
//! * **Restore** is an ordinary import ([`crate::import_archive_path`] with `BoardLayout::KeepBoards`).

use std::fs;
use std::path::{Path, PathBuf};

use jiff::Zoned;
use jiff::civil::Date;
use snipdeck_store::crypto::DataKey;

use crate::check::{ArchiveSummary, Depth, check_archive_path};
use crate::error::{Error, Result};
use crate::export::{ExportOptions, ExportReport, SensitivePolicy, export_to_path};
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
    /// Today's backup already exists and can be read; nothing was written or deleted.
    NotDue {
        /// Today's backup.
        existing: PathBuf,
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
    parse_owned(name).map(|(date, time, _)| (date, time))
}

/// The date, time and owner id in a backup file name (`..._<id>` before the extension).
fn parse_owned(name: &str) -> Option<(Date, Option<TimeOfDay>, Option<String>)> {
    let stem = name.strip_prefix(PREFIX)?.strip_suffix(EXTENSION)?;
    let (stem, owner) = match stem.rsplit_once('_') {
        Some((rest, id)) if is_id(id) => (rest, Some(id.to_owned())),
        Some(_) => return None,
        None => (stem, None),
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
    Some((date, time, owner))
}

/// Writes today's backup unless a readable one exists, then prunes old ones.
///
/// "Today" is the date of `now` in its own time zone. `keep` is how many daily backups to
/// retain, counting the new one (at least 1; [`DEFAULT_KEEP`] is the product default) and `weeks`
/// how many full past weeks keep their newest copy ([`WEEKS_KEPT`] is the default). `key`
/// encrypts sensitive items; without it they are left out. An item whose attachment cannot be
/// read is left out and named in the report; everything else is written.
///
/// # Errors
///
/// [`Error::Io`]/[`Error::File`] if the folder or file cannot be written, any export error,
/// and the read-back error if the file just written cannot be read (it is removed). A failed
/// backup leaves no partial file. Pruning problems are not errors; see
/// [`BackupOutcome::Created::prune_failed`](BackupOutcome).
pub fn run_if_due<L: Library>(
    lib: &L,
    folder: &Path,
    now: &Zoned,
    keep: usize,
    weeks: usize,
    key: Option<&DataKey>,
) -> Result<BackupOutcome> {
    let id = lib.library_id();
    let mine = id.as_deref();
    let name = daily_name_for(now.date(), mine);
    let path = folder.join(&name);
    // Today's file is this library's own: its name, or, from before the id, the plain name.
    let own = std::iter::once(path.clone()).chain(mine.map(|_| folder.join(file_name(now.date()))));
    for existing in own {
        if existing.exists() && check_archive_path(&existing, Depth::Counts).is_ok() {
            return Ok(BackupOutcome::NotDue { existing });
        }
    }
    let previous = newest_summary(folder, Some(&name), mine);
    let (report, checked) = write_checked(lib, folder, now, key, &path)?;
    let suspect = previous.and_then(|was| shrunk(was, checked.items));
    let (pruned, prune_failed) = if suspect.is_some() {
        (Vec::new(), Vec::new())
    } else {
        let kept = apply_retention_except(
            folder,
            Retention { keep: keep.max(1), weeks },
            now.date(),
            Some(&name),
            mine,
        );
        (kept.removed, kept.failed)
    };
    Ok(BackupOutcome::Created {
        path,
        report,
        checked,
        pruned,
        prune_failed,
        suspect,
    })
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
    let (report, checked) = write_checked(lib, folder, now, key, &path)?;
    let kept = apply_retention_except(
        folder,
        Retention {
            keep: usize::MAX,
            weeks: WEEKS_KEPT,
        },
        now.date(),
        Some(&name),
        id.as_deref(),
    );
    Ok(BackupOutcome::Created {
        path,
        report,
        checked,
        pruned: kept.removed,
        prune_failed: kept.failed,
        suspect: None,
    })
}

/// Exports to `path` and reads the file back; a file that does not read back is removed.
fn write_checked<L: Library>(
    lib: &L,
    folder: &Path,
    now: &Zoned,
    key: Option<&DataKey>,
    path: &Path,
) -> Result<(ExportReport, ArchiveSummary)> {
    let id = lib.library_id();
    fs::create_dir_all(folder).map_err(|source| Error::File {
        path: folder.to_owned(),
        source,
    })?;
    let options = ExportOptions {
        sensitive: key.map_or(SensitivePolicy::Skip, SensitivePolicy::Encrypt),
        every_tag: true,
        library_id: id.as_deref(),
        ..ExportOptions::default()
    };
    let report = export_to_path(lib, now.timestamp(), &options, path)?;
    match check_archive_path(path, Depth::Everything) {
        Ok(checked) => Ok((report, checked)),
        Err(error) => {
            let _ = fs::remove_file(path);
            Err(error)
        }
    }
}

/// Whether `now` items after `was` items is a loss big enough to keep the older copies.
fn shrunk(was: usize, now: usize) -> Option<Shrunk> {
    (was >= 4 && now * 2 < was).then_some(Shrunk { was, now })
}

/// What the newest readable backup of this library other than `except` holds, by item count.
fn newest_summary(folder: &Path, except: Option<&str>, mine: Option<&str>) -> Option<usize> {
    list_backups(folder)
        .ok()?
        .into_iter()
        .filter(|f| !f.is_foreign_to(mine))
        .filter(|f| except.is_none_or(|e| f.path.file_name().is_none_or(|n| n != e)))
        .find_map(|f| check_archive_path(&f.path, Depth::Counts).ok())
        .map(|s| s.items)
}

/// The newest backup of this library that can be read, with what it holds. A newer file that is
/// damaged or cut short is skipped, so a rebuild does not fail on it while an older one is fine.
#[must_use]
pub fn newest_readable(folder: &Path, mine: Option<&str>) -> Option<(BackupFile, ArchiveSummary)> {
    list_backups(folder)
        .ok()?
        .into_iter()
        .filter(|f| !f.is_foreign_to(mine))
        .find_map(|f| {
            let summary = check_archive_path(&f.path, Depth::Counts).ok()?;
            Some((f, summary))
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
    let (date, time, owner) = parse_owned(&name)?;
    let meta = entry
        .metadata()
        .ok()
        .filter(|m| entry.file_type().is_ok_and(|t| t.is_file()) && m.is_file())?;
    Some(BackupFile {
        date,
        time,
        manual: time.is_some(),
        path: entry.path(),
        bytes: meta.len(),
        owner,
    })
}

/// Whether `name` is `<backup name>.part` of this library (or of none: from before the id).
fn is_stale_part(name: &str, mine: Option<&str>) -> bool {
    name.strip_suffix(PART)
        .and_then(parse_owned)
        .is_some_and(|(_, _, owner)| !is_foreign(owner.as_deref(), mine))
}

/// Applies the keeping rules to `folder` now (the "Backups to keep" setting changed, or a
/// backup was just made): deletes what falls outside them and stale partial files.
///
/// Only this library's backups count (`mine` is its id): another library's files in the same
/// folder are neither ranked nor deleted. Backups from before the id count as this library's.
pub fn apply_retention(
    folder: &Path,
    keep: usize,
    weeks: usize,
    today: Date,
    mine: Option<&str>,
) -> Retained {
    apply_retention_except(folder, Retention { keep, weeks }, today, None, mine)
}

/// How many of this library's backups in `folder` [`apply_retention`] with these counts would delete now
/// (the number the "keep fewer" confirmation names); nothing is deleted. Another library's files and
/// partial files are not counted.
#[must_use]
pub fn would_remove(
    folder: &Path,
    keep: usize,
    weeks: usize,
    today: Date,
    mine: Option<&str>,
) -> usize {
    let own: Vec<BackupFile> = list_backups(folder)
        .unwrap_or_default()
        .into_iter()
        .filter(|f| !f.is_foreign_to(mine))
        .collect();
    // A daily file dated after today is not ranked and is never deleted.
    kinds(&own, keep, weeks, today)
        .iter()
        .zip(&own)
        .filter(|(kind, file)| kind.is_none() && (file.manual || file.date <= today))
        .count()
}

/// How many daily copies and how many full past weeks the keeping rules hold on to.
#[derive(Debug, Clone, Copy)]
struct Retention {
    keep: usize,
    weeks: usize,
}

/// The keeping rules; `current` (the file just written) is never deleted. A daily file dated
/// after `today` (a clock that was once wrong, or a copied file) is not ranked: it would
/// otherwise hold a slot for ever. It is not deleted either.
fn apply_retention_except(
    folder: &Path,
    rules: Retention,
    today: Date,
    current: Option<&str>,
    mine: Option<&str>,
) -> Retained {
    let Ok(entries) = fs::read_dir(folder) else {
        return Retained::default();
    };
    let mut daily = Vec::new();
    let mut manual = Vec::new();
    let mut stale = Vec::new();
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if current == Some(name.as_str()) {
            continue;
        }
        if let Some(file) = as_backup(&entry) {
            if file.is_foreign_to(mine) {
                continue;
            }
            if file.manual {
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
    let daily_slots = rules.keep.saturating_sub(usize::from(current_is_daily));
    let mut doomed: Vec<PathBuf> = Vec::new();
    for (index, file) in daily.iter().enumerate() {
        if index < daily_slots || tier_pick(&daily, file, rules.weeks, today, current).is_some() {
            continue;
        }
        doomed.push(file.path.clone());
    }
    let manual_slots =
        MANUAL_KEPT.saturating_sub(usize::from(current.is_some() && !current_is_daily));
    doomed.extend(manual.iter().skip(manual_slots).map(|f| f.path.clone()));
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

/// Why a backup is kept: the row tag in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One of the newest "Backups to keep" daily copies.
    Daily,
    /// The newest copy of one of the last "Weekly backups to keep" full weeks.
    Weekly,
    /// The newest copy of one of the last [`MONTHS_KEPT`] full months.
    Monthly,
    /// Made by "Back up now".
    Manual,
}

/// Why each of `files` (as [`list_backups`] returns them, newest first) is kept under the rules
/// of [`apply_retention`] with `keep`, `weeks` and `today`; `None` for a file the rules would delete.
#[must_use]
pub fn kinds(files: &[BackupFile], keep: usize, weeks: usize, today: Date) -> Vec<Option<Kind>> {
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
            tier_pick(&daily, file, weeks, today, None)
        })
        .collect()
}

/// Whether `file` is the newest daily backup of one of the last `weeks` full weeks or
/// [`MONTHS_KEPT`] full months before `today` (counting the file just written as present).
fn tier_pick(
    daily: &[BackupFile],
    file: &BackupFile,
    weeks: usize,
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
    for back in 1..=weeks {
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
