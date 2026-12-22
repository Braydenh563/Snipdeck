//! The Troubleshoot checks of the Help window: is the data folder writable, does the database
//! pass its integrity check, are there recent backups, is the encryption key there, are the
//! shortcuts set, is the tray icon up, did the app crash lately.
//!
//! [`run`] is pure: it asks a [`DoctorHost`] for facts and turns them into [`Check`]s, so tests
//! run every check passing and failing against a fake. The app's host is
//! `help_binding::WorkerDoctor`. A check carries its facts ([`Detail`]); the window
//! words them through `DoctorTexts` in the language shown, and only the report is English.
//!
//! [`report`] renders the diagnostic report the user can copy: versions, system, setting flags and
//! the check results. It never holds item content. The data folder's path is replaced by
//! `<data folder>` and the user's profile folder by `<home>`, in the checks and in the log lines,
//! however the path is written (see [`hide_folders`]).

use std::fmt::Write as _;

use jiff::civil::Date;

use snipdeck_portable::FolderRisk;

use crate::{controller::SkipReason, settings::HotkeyAction, settings_binding::action_name};

/// Less free space than this on the data folder's drive is a warning.
pub const LOW_SPACE_BYTES: u64 = 200 * 1024 * 1024;
/// A library with this many items or more is warned about: a backup holds 100 000.
pub const NEAR_ITEM_LIMIT: usize = 80_000;
/// Attachments of at least this share of a backup's total-bytes limit (here four fifths, as for
/// the item count) are warned about.
const NEAR_LIMIT_NUMERATOR: u64 = 4;
const NEAR_LIMIT_DENOMINATOR: u64 = 5;
/// A newest backup older than this many days is a warning.
pub const STALE_BACKUP_DAYS: i64 = 3;

/// The bytes of every file under `dir`, `None` when a folder cannot be read. Used for the
/// attachments folder, where a few thousand small files is the usual size.
#[must_use]
pub fn folder_bytes(dir: &std::path::Path) -> Option<u64> {
    let mut total = 0_u64;
    let mut pending = vec![dir.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(&folder).ok()? {
            let entry = entry.ok()?;
            let meta = entry.metadata().ok()?;
            if meta.is_dir() {
                pending.push(entry.path());
            } else {
                total = total.saturating_add(meta.len());
            }
        }
    }
    Some(total)
}

/// The labels of the checks, in the order they are shown.
pub const LABELS: [&str; 8] = [
    "Data folder",
    "Library",
    "Backups",
    "Encryption key",
    "Shortcuts",
    "Tray icon",
    "Crash reports",
    "Typed triggers",
];

/// How a check came out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Fine.
    Ok,
    /// Works, but worth a look.
    Warn,
    /// Broken.
    Fail,
}

impl Status {
    /// The word the report and the screen reader use.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Warn => "Warning",
            Self::Fail => "Problem",
        }
    }
}

/// What a button next to a check does about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fix {
    /// Writes today's backup.
    BackUpNow,
    /// Opens the Settings page.
    OpenSettings,
    /// Opens the folder with the crash reports.
    OpenLogsFolder,
    /// Sets the damaged database aside and restores the newest backup (after a confirmation).
    RebuildFromBackup,
    /// Opens the data folder.
    OpenDataFolder,
}

impl Fix {
    /// The button's number across the Slint boundary (0 is "no fix").
    #[must_use]
    pub const fn code(self) -> i32 {
        match self {
            Self::BackUpNow => 1,
            Self::OpenSettings => 2,
            Self::OpenLogsFolder => 3,
            Self::RebuildFromBackup => 4,
            Self::OpenDataFolder => 5,
        }
    }

    /// The inverse of [`Fix::code`].
    #[must_use]
    pub const fn from_code(code: i32) -> Option<Self> {
        match code {
            1 => Some(Self::BackUpNow),
            2 => Some(Self::OpenSettings),
            3 => Some(Self::OpenLogsFolder),
            4 => Some(Self::RebuildFromBackup),
            5 => Some(Self::OpenDataFolder),
            _ => None,
        }
    }
}

/// One line of the Troubleshoot list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// What was checked (one of [`LABELS`]).
    pub label: &'static str,
    /// How it came out.
    pub status: Status,
    /// What was found. [`Detail`]'s `Display` is the English sentence (for the report); the
    /// window words it in the language shown.
    pub detail: Detail,
    /// What can be done about it, if anything.
    pub fix: Option<Fix>,
}

/// The facts the checks need. Each call may touch the disk; [`run`] calls each once.
pub trait DoctorHost {
    /// Today's local date.
    fn today(&self) -> Date;
    /// Whether a file can be written in the data folder.
    ///
    /// # Errors
    ///
    /// Why not.
    fn data_dir_writable(&self) -> Result<(), String>;
    /// Free bytes on the data folder's drive, if known.
    fn free_bytes(&self) -> Option<u64>;
    /// Where the data folder sits when that is a risk: a network drive or a synced folder.
    fn data_folder_risks(&self) -> Vec<snipdeck_portable::FolderRisk>;
    /// How many items the library holds, when that is known. A backup stops working at
    /// [`snipdeck_portable::Limits`]' item cap, so Help warns well before it.
    fn item_count(&self) -> Option<usize> {
        None
    }
    /// The bytes the library's attachments take on disk, when that is known. A backup holds
    /// at most [`snipdeck_portable::Limits`]' total bytes, so Help warns well before it.
    fn attachment_bytes(&self) -> Option<u64> {
        None
    }
    /// The integrity check's findings, one line per problem (empty when healthy).
    ///
    /// # Errors
    ///
    /// The check could not run.
    fn integrity(&self) -> Result<Vec<String>, String>;
    /// The dates of the backups that exist.
    ///
    /// # Errors
    ///
    /// The backups folder could not be read.
    fn backup_dates(&self) -> Result<Vec<Date>, String>;
    /// How many items are marked sensitive.
    ///
    /// # Errors
    ///
    /// The library could not be read.
    fn sensitive_items(&self) -> Result<usize, String>;
    /// Whether the library has an encryption key ring.
    ///
    /// # Errors
    ///
    /// The library could not be read.
    fn key_ring_exists(&self) -> Result<bool, String>;
    /// How many sensitive items, trashed ones included, are stored as plain text.
    ///
    /// # Errors
    ///
    /// Why the store cannot be read.
    fn plain_sensitive(&self) -> Result<usize, String>;
    /// The global shortcuts the user left unset (on purpose: not a problem).
    fn shortcuts_unset(&self) -> Vec<HotkeyAction>;
    /// The global shortcuts that are set but did not register (another app or shortcut holds the
    /// chord, or the system refused it).
    fn shortcuts_failed(&self) -> Vec<HotkeyAction>;
    /// How many global shortcuts there are in all.
    fn shortcuts_total(&self) -> usize;
    /// Whether the tray icon is in the notification area.
    fn tray_present(&self) -> bool;
    /// The file name of the newest crash report, if any.
    fn newest_crash(&self) -> Option<String>;
    /// Why the last typed trigger that should have expanded did not, if one did not.
    fn last_skipped_trigger(&self) -> Option<SkipReason>;
}

fn check(label: &'static str, status: Status, detail: Detail, fix: Option<Fix>) -> Check {
    Check {
        label,
        status,
        detail,
        fix,
    }
}

/// What one check found: a kind and its facts, so the window can word it in any language
/// (`DoctorTexts` in Slint) and the report keeps one English sentence (`Display`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detail {
    /// The data folder cannot be written (why).
    DataNotWritable(String),
    /// Writable, but few megabytes are free.
    LowSpace(u64),
    /// Writable with room to spare.
    Writable,
    /// The integrity check could not run (why).
    IntegrityFailed(String),
    /// No problem found.
    IntegrityOk,
    /// This many problems, the first one worded.
    IntegrityProblems(usize, String),
    /// The backups folder cannot be read (why).
    BackupsUnreadable(String),
    /// No backup yet.
    NoBackup,
    /// The newest backup is old: its date, its age in days, how many are kept.
    BackupStale(String, i64, usize),
    /// The newest backup's date and how many are kept.
    BackupFresh(String, usize),
    /// The items cannot be read (why).
    ItemsUnreadable(String),
    /// No item is sensitive.
    NoSensitive,
    /// This many sensitive items, the key is there.
    KeyPresent(usize),
    /// This many sensitive items are plain text (no key ring yet).
    PlainSensitive(usize),
    /// There is a key, but this many sensitive items could not be encrypted with it.
    NotEncrypted(usize),
    /// The key ring cannot be checked (why).
    KeyUnchecked(String),
    /// Every shortcut that is set is registered.
    ShortcutsAllSet,
    /// None is set (on purpose).
    ShortcutsNoneSet,
    /// These are set but did not register.
    ShortcutsFailed(Vec<HotkeyAction>),
    /// The tray icon is there.
    TrayPresent,
    /// The tray icon is missing.
    TrayMissing,
    /// No crash report.
    NoCrash,
    /// The newest crash report's file name.
    NewestCrash(String),
    /// Not asked (the command line has no tray).
    NotChecked,
    /// No typed trigger was skipped since Snipdeck started.
    NoTriggerSkipped,
    /// Why the last typed trigger was not expanded.
    TriggerSkipped(SkipReason),
    /// The data folder is on a network drive or in a folder a sync service watches.
    DataFolderAtRisk(FolderRisk),
    /// The library is close to the item count a backup can hold: items, limit.
    LibraryNearItemLimit(usize, usize),
    /// The attachments are close to the size a backup can hold: MB, limit in MB.
    LibraryNearSizeLimit(u64, u64),
}

impl Detail {
    /// The number of the kind across the Slint boundary (`DoctorTexts.detail`).
    #[must_use]
    pub const fn code(&self) -> i32 {
        match self {
            Self::DataNotWritable(_) => 0,
            Self::LowSpace(_) => 1,
            Self::Writable => 2,
            Self::IntegrityFailed(_) => 3,
            Self::IntegrityOk => 4,
            Self::IntegrityProblems(..) => 5,
            Self::BackupsUnreadable(_) => 6,
            Self::NoBackup => 7,
            Self::BackupStale(..) => 8,
            Self::BackupFresh(..) => 9,
            Self::ItemsUnreadable(_) => 10,
            Self::NoSensitive => 11,
            Self::KeyPresent(_) => 12,
            Self::PlainSensitive(_) => 13,
            Self::KeyUnchecked(_) => 14,
            Self::ShortcutsAllSet => 15,
            Self::ShortcutsNoneSet => 16,
            Self::ShortcutsFailed(_) => 17,
            Self::TrayPresent => 18,
            Self::TrayMissing => 19,
            Self::NoCrash => 20,
            Self::NewestCrash(_) => 21,
            Self::NotChecked => 22,
            Self::NoTriggerSkipped => 23,
            Self::TriggerSkipped(_) => 24,
            Self::DataFolderAtRisk(_) => 25,
            Self::LibraryNearItemLimit(..) => 26,
            Self::LibraryNearSizeLimit(..) => 27,
            Self::NotEncrypted(_) => 28,
        }
    }

    /// The facts as up to three strings (`a`, `b`, `c` of `DoctorTexts.detail`); `names` words
    /// the unset shortcuts (the window's language, or English for the report).
    #[must_use]
    pub fn args(&self, names: impl Fn(HotkeyAction) -> String) -> [String; 3] {
        let none = String::new;
        match self {
            Self::DataNotWritable(a)
            | Self::IntegrityFailed(a)
            | Self::BackupsUnreadable(a)
            | Self::ItemsUnreadable(a)
            | Self::KeyUnchecked(a)
            | Self::NewestCrash(a) => [a.clone(), none(), none()],
            Self::TriggerSkipped(reason) => [reason.code().to_string(), none(), none()],
            // The sync service's name; empty for a network location.
            Self::DataFolderAtRisk(risk) => [
                match risk {
                    FolderRisk::Network => none(),
                    FolderRisk::Synced(name) => (*name).to_owned(),
                },
                none(),
                none(),
            ],
            Self::LibraryNearItemLimit(n, max) => [n.to_string(), max.to_string(), none()],
            Self::LibraryNearSizeLimit(mb, max) => [mb.to_string(), max.to_string(), none()],
            Self::LowSpace(n) => [n.to_string(), none(), none()],
            Self::KeyPresent(n) | Self::PlainSensitive(n) | Self::NotEncrypted(n) => {
                [n.to_string(), none(), none()]
            }
            Self::IntegrityProblems(n, first) => [n.to_string(), first.clone(), none()],
            Self::BackupStale(date, age, kept) => [date.clone(), age.to_string(), kept.to_string()],
            Self::BackupFresh(date, kept) => [date.clone(), kept.to_string(), none()],
            Self::ShortcutsFailed(unset) => [
                unset
                    .iter()
                    .map(|a| names(*a))
                    .collect::<Vec<_>>()
                    .join(", "),
                none(),
                none(),
            ],
            _ => [none(), none(), none()],
        }
    }
}

impl std::fmt::Display for Detail {
    /// The English sentence, as the report prints it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DataNotWritable(e) => write!(f, "Snipdeck cannot write to its data folder: {e}"),
            Self::LowSpace(mb) => {
                write!(f, "Writable, but only {mb} MB are free on its drive.")
            }
            Self::Writable => f.write_str("Writable, with room to spare."),
            Self::IntegrityFailed(e) => write!(f, "The integrity check could not run: {e}"),
            Self::IntegrityOk => f.write_str("The integrity check found no problems."),
            Self::IntegrityProblems(1, first) => {
                write!(f, "The integrity check found 1 problem: {first}")
            }
            Self::IntegrityProblems(n, first) => write!(
                f,
                "The integrity check found {n} problems; the first: {first}"
            ),
            Self::BackupsUnreadable(e) => write!(f, "The backups cannot be read: {e}"),
            Self::NoBackup => f.write_str("No backup has been made yet."),
            Self::BackupStale(date, age, kept) => write!(
                f,
                "The newest backup is from {date}, {age} days ago ({kept} kept)."
            ),
            Self::BackupFresh(date, kept) => write!(f, "Newest backup {date}, {kept} kept."),
            Self::ItemsUnreadable(e) => write!(f, "The items cannot be read: {e}"),
            Self::NoSensitive => f.write_str("No item is marked sensitive."),
            Self::KeyPresent(1) => f.write_str("1 sensitive item, the key is present."),
            Self::KeyPresent(n) => write!(f, "{n} sensitive items, the key is present."),
            Self::PlainSensitive(1) => f.write_str(
                "1 sensitive item is stored as plain text (no encryption key yet): \
                 masked and readable, but not encrypted.",
            ),
            Self::PlainSensitive(n) => write!(
                f,
                "{n} sensitive items are stored as plain text (no encryption key yet): \
                 masked and readable, but not encrypted."
            ),
            Self::NotEncrypted(1) => f.write_str(
                "1 sensitive item is not encrypted: part of its data is missing, damaged or \
                 can’t be read.",
            ),
            Self::NotEncrypted(n) => write!(
                f,
                "{n} sensitive items are not encrypted: part of their data is missing, damaged \
                 or can’t be read."
            ),
            Self::KeyUnchecked(e) => write!(f, "The key cannot be checked: {e}"),
            Self::ShortcutsAllSet => f.write_str("Every shortcut you set is registered."),
            Self::ShortcutsNoneSet => f.write_str("No global shortcut is set."),
            Self::ShortcutsFailed(_) => {
                write!(
                    f,
                    "Not working: {}.",
                    self.args(|a| action_name(a).to_owned())[0]
                )
            }
            Self::TrayPresent => f.write_str("The icon is in the notification area."),
            Self::TrayMissing => {
                f.write_str("No icon in the notification area; closing the Panel quits Snipdeck.")
            }
            Self::NoCrash => f.write_str("No crash report."),
            Self::NewestCrash(name) => write!(f, "The newest crash report is {name}."),
            Self::NotChecked => f.write_str("Not checked from the command line."),
            Self::NoTriggerSkipped => {
                f.write_str("No typed trigger was skipped since Snipdeck started.")
            }
            Self::TriggerSkipped(reason) => f.write_str(reason.sentence()),
            Self::DataFolderAtRisk(risk) => {
                match risk {
                    FolderRisk::Network => {
                        f.write_str("The data folder is in a network location.")?;
                    }
                    FolderRisk::Synced(name) => {
                        write!(f, "The data folder is in a folder {name} syncs.")?;
                    }
                }
                f.write_str(
                    " A sync client or a share can copy the library half-way or open it on two \
                     computers at once, which can damage it. Keep the library on a local disk and \
                     put backups in the synced folder instead.",
                )
            }
            Self::LibraryNearItemLimit(n, max) => write!(
                f,
                "The library holds {n} items; a backup holds at most {max}. Past that, backups \
                 stop. Delete what you no longer need or export a part and remove it."
            ),
            Self::LibraryNearSizeLimit(mb, max) => write!(
                f,
                "The attachments take {mb} MB; a backup holds at most {max} MB in all. Past that, \
                 backups stop. Delete the largest pictures and files you no longer need."
            ),
        }
    }
}

/// Runs every check, in the order of [`LABELS`].
#[must_use]
pub fn run(host: &dyn DoctorHost) -> Vec<Check> {
    vec![
        data_folder(host),
        library(host),
        backups(host),
        encryption(host),
        shortcuts(host),
        tray(host),
        crashes(host),
        typed_triggers(host),
    ]
}

/// The worst status among `checks` (`Ok` for none).
#[must_use]
pub fn worst(checks: &[Check]) -> Status {
    checks
        .iter()
        .fold(Status::Ok, |worst, c| match (worst, c.status) {
            (Status::Fail, _) | (_, Status::Fail) => Status::Fail,
            (Status::Warn, _) | (_, Status::Warn) => Status::Warn,
            _ => Status::Ok,
        })
}

fn data_folder(host: &dyn DoctorHost) -> Check {
    let label = LABELS[0];
    if let Err(e) = host.data_dir_writable() {
        return check(
            label,
            Status::Fail,
            Detail::DataNotWritable(e),
            Some(Fix::OpenDataFolder),
        );
    }
    // The database is several files (`-wal`, `-shm`) that a sync client or a share copies one
    // at a time, and a second computer's lock file does not stop this one.
    if let Some(risk) = host.data_folder_risks().into_iter().next() {
        return check(
            label,
            Status::Warn,
            Detail::DataFolderAtRisk(risk),
            Some(Fix::OpenDataFolder),
        );
    }
    match host.free_bytes() {
        Some(free) if free < LOW_SPACE_BYTES => check(
            label,
            Status::Warn,
            Detail::LowSpace(free / (1024 * 1024)),
            Some(Fix::OpenDataFolder),
        ),
        _ => check(label, Status::Ok, Detail::Writable, None),
    }
}

fn library(host: &dyn DoctorHost) -> Check {
    let label = LABELS[1];
    // A damaged library can be rebuilt from the newest backup; with none, the folder is the way out.
    let fix = if host.backup_dates().is_ok_and(|dates| !dates.is_empty()) {
        Fix::RebuildFromBackup
    } else {
        Fix::OpenDataFolder
    };
    let limits = snipdeck_portable::Limits::default();
    let near = host
        .item_count()
        .filter(|n| *n >= NEAR_ITEM_LIMIT)
        .map(|n| Detail::LibraryNearItemLimit(n, limits.max_items))
        .or_else(|| {
            host.attachment_bytes()
                .filter(|n| {
                    *n >= limits.max_total_bytes / NEAR_LIMIT_DENOMINATOR * NEAR_LIMIT_NUMERATOR
                })
                .map(|n| {
                    Detail::LibraryNearSizeLimit(
                        n / (1024 * 1024),
                        limits.max_total_bytes / (1024 * 1024),
                    )
                })
        });
    match host.integrity() {
        Err(e) => check(label, Status::Fail, Detail::IntegrityFailed(e), Some(fix)),
        Ok(problems) if problems.is_empty() => match near {
            Some(detail) => check(label, Status::Warn, detail, None),
            None => check(label, Status::Ok, Detail::IntegrityOk, None),
        },
        Ok(problems) => check(
            label,
            Status::Fail,
            Detail::IntegrityProblems(problems.len(), problems[0].clone()),
            Some(fix),
        ),
    }
}

fn backups(host: &dyn DoctorHost) -> Check {
    let label = LABELS[2];
    let dates = match host.backup_dates() {
        Ok(dates) => dates,
        Err(e) => {
            return check(
                label,
                Status::Warn,
                Detail::BackupsUnreadable(e),
                Some(Fix::BackUpNow),
            );
        }
    };
    let Some(newest) = dates.iter().max().copied() else {
        return check(label, Status::Warn, Detail::NoBackup, Some(Fix::BackUpNow));
    };
    let age = host
        .today()
        .since(newest)
        .map_or(0, |span| i64::from(span.get_days()));
    if age > STALE_BACKUP_DAYS {
        check(
            label,
            Status::Warn,
            Detail::BackupStale(newest.to_string(), age, dates.len()),
            Some(Fix::BackUpNow),
        )
    } else {
        check(
            label,
            Status::Ok,
            Detail::BackupFresh(newest.to_string(), dates.len()),
            None,
        )
    }
}

fn encryption(host: &dyn DoctorHost) -> Check {
    let label = LABELS[3];
    let sensitive = match host.sensitive_items() {
        Ok(n) => n,
        Err(e) => return check(label, Status::Warn, Detail::ItemsUnreadable(e), None),
    };
    let key = host.key_ring_exists();
    if matches!(key, Ok(true)) {
        match host.plain_sensitive() {
            Ok(0) => {}
            Ok(n) => return check(label, Status::Warn, Detail::NotEncrypted(n), None),
            Err(e) => return check(label, Status::Warn, Detail::ItemsUnreadable(e), None),
        }
    }
    if sensitive == 0 {
        return check(label, Status::Ok, Detail::NoSensitive, None);
    }
    match key {
        Ok(true) => check(label, Status::Ok, Detail::KeyPresent(sensitive), None),
        Ok(false) => check(label, Status::Warn, Detail::PlainSensitive(sensitive), None),
        Err(e) => check(label, Status::Warn, Detail::KeyUnchecked(e), None),
    }
}

fn shortcuts(host: &dyn DoctorHost) -> Check {
    let label = LABELS[4];
    // A shortcut left unset is the user's choice, so it is not a warning; one that is set but did
    // not register is.
    let failed = host.shortcuts_failed();
    if !failed.is_empty() {
        return check(
            label,
            Status::Warn,
            Detail::ShortcutsFailed(failed),
            Some(Fix::OpenSettings),
        );
    }
    if host.shortcuts_unset().len() >= host.shortcuts_total() {
        check(label, Status::Ok, Detail::ShortcutsNoneSet, None)
    } else {
        check(label, Status::Ok, Detail::ShortcutsAllSet, None)
    }
}

fn tray(host: &dyn DoctorHost) -> Check {
    if host.tray_present() {
        check(LABELS[5], Status::Ok, Detail::TrayPresent, None)
    } else {
        check(LABELS[5], Status::Warn, Detail::TrayMissing, None)
    }
}

fn crashes(host: &dyn DoctorHost) -> Check {
    match host.newest_crash() {
        None => check(LABELS[6], Status::Ok, Detail::NoCrash, None),
        Some(name) => check(
            LABELS[6],
            Status::Warn,
            Detail::NewestCrash(name),
            Some(Fix::OpenLogsFolder),
        ),
    }
}

fn typed_triggers(host: &dyn DoctorHost) -> Check {
    match host.last_skipped_trigger() {
        None => check(LABELS[7], Status::Ok, Detail::NoTriggerSkipped, None),
        Some(reason) => check(LABELS[7], Status::Ok, Detail::TriggerSkipped(reason), None),
    }
}

/// What the report says about this machine and this build.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReportInfo {
    /// Snipdeck's version.
    pub version: String,
    /// The operating system and its build.
    pub os: String,
    /// The display scale ("150%").
    pub dpi: String,
    /// Whether this copy runs "as administrator".
    pub elevated: bool,
    /// Setting flags as `(name, value)`: booleans and numbers only, never text the user typed.
    pub flags: Vec<(String, String)>,
    /// The data folder's path, replaced by `<data folder>` wherever it appears.
    pub data_dir: String,
    /// The user's profile folder (`%USERPROFILE%`, `$HOME`), replaced by `<home>` wherever it
    /// appears: a backup folder or a log line can name a path outside the data folder.
    pub home_dir: String,
    /// The last lines of `logs/snipdeck.log` (see [`crate::log`]), oldest first.
    pub log_tail: Vec<String>,
}

/// The diagnostic report as text.
#[must_use]
pub fn report(info: &ReportInfo, checks: &[Check]) -> String {
    let mut out = String::new();
    out.push_str("Snipdeck diagnostic report\n");
    let _ = write!(
        out,
        "Version: {}\nSystem: {}\nDisplay scale: {}\n",
        info.version, info.os, info.dpi
    );
    if info.elevated {
        out.push_str(
            "Running as administrator: files sent to this copy by a later launch are refused\n",
        );
    }
    out.push_str("\nSettings\n");
    for (name, value) in &info.flags {
        let _ = writeln!(out, "  {name}: {value}");
    }
    out.push_str("\nChecks\n");
    for c in checks {
        let _ = writeln!(out, "  [{}] {}: {}", c.status.word(), c.label, c.detail);
    }
    if !info.log_tail.is_empty() {
        out.push_str("\nRecent warnings\n");
        for line in &info.log_tail {
            let _ = writeln!(out, "  {line}");
        }
    }
    hide_folders(
        &out,
        &[
            (&info.data_dir, "<data folder>"),
            (&info.home_dir, "<home>"),
        ],
    )
}

/// The Windows prefix of a path that skips its parsing (`\\?\C:\...`), as `canonicalize` gives.
const VERBATIM: &str = "\\\\?\\";

/// A character as path matching sees it: either separator is one, and case does not count
/// (Windows paths ignore it; elsewhere hiding one path too many costs nothing).
fn path_char(c: char) -> char {
    if c == '\\' {
        '/'
    } else {
        // Upper case first, as Windows compares names: the two small sigmas are one letter.
        let upper = c.to_uppercase().next().unwrap_or(c);
        upper.to_lowercase().next().unwrap_or(upper)
    }
}

/// A folder as [`hide_folders`] looks for it: without the [`VERBATIM`] prefix and trailing
/// separators, each character through [`path_char`]. `None` for a path too short to be a
/// folder of the user's (empty, `/`, `C:\`), which would match all over the text.
fn folder_needle(folder: &str) -> Option<Vec<char>> {
    let folder = folder.strip_prefix(VERBATIM).unwrap_or(folder);
    let needle: Vec<char> = folder
        .trim_end_matches(['/', '\\'])
        .chars()
        .map(path_char)
        .collect();
    (needle.len() > 2).then_some(needle)
}

/// How many bytes of `text` the folder `needle` covers at its start; `None` when `text` does not
/// start with it, or goes on with a letter or digit (`...\ann` is not `...\annabel`).
fn folder_len(text: &str, needle: &[char]) -> Option<usize> {
    let mut chars = text.char_indices();
    for want in needle {
        let (_, c) = chars.next()?;
        if path_char(c) != *want {
            return None;
        }
    }
    match chars.next() {
        Some((_, c)) if c.is_alphanumeric() => None,
        Some((at, _)) => Some(at),
        None => Some(text.len()),
    }
}

/// `text` with each `(folder, name)` of `folders` replaced by its name wherever the folder's path
/// appears: in either case, with either separator, with or without the `\\?\` prefix. An earlier
/// pair wins over a later one, so the data folder goes before the profile folder that holds it.
#[must_use]
pub fn hide_folders(text: &str, folders: &[(&str, &str)]) -> String {
    let needles: Vec<(Vec<char>, &str)> = folders
        .iter()
        .filter_map(|(folder, name)| Some((folder_needle(folder)?, *name)))
        .collect();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let hit = needles
            .iter()
            .find_map(|(needle, name)| Some((folder_len(rest, needle)?, *name)));
        if let Some((len, name)) = hit {
            let kept = out.len();
            let prefix = out
                .char_indices()
                .rev()
                .take(VERBATIM.len())
                .last()
                .filter(|(at, _)| out[*at..].chars().map(path_char).eq("//?/".chars()))
                .map_or(kept, |(at, _)| at);
            out.truncate(prefix);
            out.push_str(name);
            rest = &rest[len..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host with every fact settable; `Default` is a healthy machine on 2026-10-19.
    struct Fake {
        writable: Result<(), String>,
        free: Option<u64>,
        integrity: Result<Vec<String>, String>,
        backups: Result<Vec<Date>, String>,
        sensitive: Result<usize, String>,
        key: Result<bool, String>,
        plain: usize,
        unset: Vec<HotkeyAction>,
        failed: Vec<HotkeyAction>,
        tray: bool,
        crash: Option<String>,
        skipped: Option<SkipReason>,
        risks: Vec<snipdeck_portable::FolderRisk>,
        items: Option<usize>,
        attachments: Option<u64>,
    }

    impl Default for Fake {
        fn default() -> Self {
            Self {
                writable: Ok(()),
                free: Some(10 * 1024 * 1024 * 1024),
                integrity: Ok(Vec::new()),
                backups: Ok(vec![
                    Date::constant(2026, 10, 18),
                    Date::constant(2026, 10, 17),
                ]),
                sensitive: Ok(0),
                key: Ok(true),
                plain: 0,
                unset: Vec::new(),
                failed: Vec::new(),
                tray: true,
                crash: None,
                skipped: None,
                risks: Vec::new(),
                items: None,
                attachments: None,
            }
        }
    }

    impl DoctorHost for Fake {
        fn today(&self) -> Date {
            Date::constant(2026, 10, 19)
        }
        fn data_dir_writable(&self) -> Result<(), String> {
            self.writable.clone()
        }
        fn free_bytes(&self) -> Option<u64> {
            self.free
        }
        fn data_folder_risks(&self) -> Vec<snipdeck_portable::FolderRisk> {
            self.risks.clone()
        }
        fn item_count(&self) -> Option<usize> {
            self.items
        }
        fn attachment_bytes(&self) -> Option<u64> {
            self.attachments
        }
        fn integrity(&self) -> Result<Vec<String>, String> {
            self.integrity.clone()
        }
        fn backup_dates(&self) -> Result<Vec<Date>, String> {
            self.backups.clone()
        }
        fn sensitive_items(&self) -> Result<usize, String> {
            self.sensitive.clone()
        }
        fn key_ring_exists(&self) -> Result<bool, String> {
            self.key.clone()
        }
        fn plain_sensitive(&self) -> Result<usize, String> {
            Ok(self.plain)
        }
        fn shortcuts_unset(&self) -> Vec<HotkeyAction> {
            self.unset.clone()
        }
        fn shortcuts_failed(&self) -> Vec<HotkeyAction> {
            self.failed.clone()
        }
        fn shortcuts_total(&self) -> usize {
            4
        }
        fn tray_present(&self) -> bool {
            self.tray
        }
        fn newest_crash(&self) -> Option<String> {
            self.crash.clone()
        }
        fn last_skipped_trigger(&self) -> Option<SkipReason> {
            self.skipped
        }
    }

    fn only(host: &Fake, label: &str) -> Check {
        run(host).into_iter().find(|c| c.label == label).unwrap()
    }

    #[test]
    fn a_healthy_machine_passes_every_check_in_order() {
        let checks = run(&Fake::default());
        let labels: Vec<_> = checks.iter().map(|c| c.label).collect();
        assert_eq!(labels, LABELS);
        assert!(
            checks
                .iter()
                .all(|c| c.status == Status::Ok && c.fix.is_none()),
            "{checks:?}"
        );
        assert_eq!(worst(&checks), Status::Ok);
    }

    #[test]
    fn the_data_folder_fails_when_unwritable_and_warns_when_nearly_full() {
        let fail = only(
            &Fake {
                writable: Err("read-only".into()),
                ..Fake::default()
            },
            "Data folder",
        );
        assert_eq!(fail.status, Status::Fail);
        assert!(fail.detail.to_string().contains("read-only"));
        let warn = only(
            &Fake {
                free: Some(50 * 1024 * 1024),
                ..Fake::default()
            },
            "Data folder",
        );
        assert_eq!(warn.status, Status::Warn);
        assert!(warn.detail.to_string().contains("50 MB"));
        let unknown = only(
            &Fake {
                free: None,
                ..Fake::default()
            },
            "Data folder",
        );
        assert_eq!(unknown.status, Status::Ok);
    }

    #[test]
    fn a_library_near_the_backup_item_limit_warns() {
        let near = only(
            &Fake {
                items: Some(NEAR_ITEM_LIMIT),
                ..Fake::default()
            },
            "Library",
        );
        assert_eq!(near.status, Status::Warn);
        assert!(near.detail.to_string().contains("100000"));
        let fine = only(
            &Fake {
                items: Some(NEAR_ITEM_LIMIT - 1),
                ..Fake::default()
            },
            "Library",
        );
        assert_eq!(fine.status, Status::Ok);
    }

    #[test]
    fn a_library_whose_attachments_near_the_backup_size_limit_warns() {
        let limit = snipdeck_portable::Limits::default().max_total_bytes;
        let near = only(
            &Fake {
                attachments: Some(limit / 5 * 4),
                ..Fake::default()
            },
            "Library",
        );
        assert_eq!(near.status, Status::Warn);
        assert!(
            near.detail.to_string().contains("8192 MB"),
            "{}",
            near.detail
        );
        let fine = only(
            &Fake {
                attachments: Some(limit / 5 * 4 - 1),
                ..Fake::default()
            },
            "Library",
        );
        assert_eq!(fine.status, Status::Ok);
    }

    #[test]
    fn the_library_fails_on_a_finding_or_when_the_check_cannot_run() {
        let found = only(
            &Fake {
                integrity: Ok(vec!["row 3 missing".into(), "x".into()]),
                ..Fake::default()
            },
            "Library",
        );
        assert_eq!(found.status, Status::Fail);
        assert!(
            found.detail.to_string().contains("2 problem")
                && found.detail.to_string().contains("row 3 missing")
        );
        let broken = only(
            &Fake {
                integrity: Err("locked".into()),
                ..Fake::default()
            },
            "Library",
        );
        assert_eq!(broken.status, Status::Fail);
    }

    #[test]
    fn a_data_folder_on_a_share_or_in_a_synced_folder_is_a_warning() {
        use snipdeck_portable::FolderRisk;
        let ok = only(&Fake::default(), "Data folder");
        assert_eq!(ok.status, Status::Ok);
        for (risk, word) in [
            (FolderRisk::Network, "network"),
            (FolderRisk::Synced("OneDrive"), "OneDrive"),
        ] {
            let row = only(
                &Fake {
                    risks: vec![risk],
                    ..Fake::default()
                },
                "Data folder",
            );
            assert_eq!(row.status, Status::Warn);
            assert_eq!(row.fix, Some(Fix::OpenDataFolder));
            let said = row.detail.to_string();
            assert!(said.contains(word) && said.contains("backups"), "{said}");
        }
    }

    #[test]
    fn a_damaged_library_offers_a_rebuild_with_a_backup_and_the_folder_without() {
        let damaged = |backups| {
            only(
                &Fake {
                    integrity: Ok(vec!["row 3 missing".into()]),
                    backups,
                    ..Fake::default()
                },
                "Library",
            )
        };
        assert_eq!(
            damaged(Ok(vec![Date::constant(2026, 10, 18)])).fix,
            Some(Fix::RebuildFromBackup)
        );
        assert_eq!(damaged(Ok(Vec::new())).fix, Some(Fix::OpenDataFolder));
        assert_eq!(damaged(Err("x".into())).fix, Some(Fix::OpenDataFolder));
        assert_eq!(only(&Fake::default(), "Library").fix, None);
    }

    #[test]
    fn a_count_of_one_is_worded_as_one() {
        let one = [
            Detail::IntegrityProblems(1, "row 3 missing".into()).to_string(),
            Detail::KeyPresent(1).to_string(),
            Detail::PlainSensitive(1).to_string(),
        ];
        assert_eq!(one[0], "The integrity check found 1 problem: row 3 missing");
        assert_eq!(one[1], "1 sensitive item, the key is present.");
        assert!(one[2].starts_with("1 sensitive item is stored as plain text"));
        let many = [
            Detail::IntegrityProblems(2, "x".into()).to_string(),
            Detail::KeyPresent(2).to_string(),
            Detail::PlainSensitive(2).to_string(),
        ];
        assert_eq!(
            many[0],
            "The integrity check found 2 problems; the first: x"
        );
        assert_eq!(many[1], "2 sensitive items, the key is present.");
        assert!(many[2].starts_with("2 sensitive items are stored as plain text"));
        for text in one.iter().chain(&many) {
            assert!(!text.contains("(s)"), "{text}");
        }
    }

    #[test]
    fn data_folder_problems_offer_the_folder() {
        let fail = only(
            &Fake {
                writable: Err("read-only".into()),
                ..Fake::default()
            },
            "Data folder",
        );
        assert_eq!(fail.fix, Some(Fix::OpenDataFolder));
        let low = only(
            &Fake {
                free: Some(50 * 1024 * 1024),
                ..Fake::default()
            },
            "Data folder",
        );
        assert_eq!(low.fix, Some(Fix::OpenDataFolder));
    }

    #[test]
    fn backups_warn_when_missing_or_stale_and_offer_a_backup() {
        let none = only(
            &Fake {
                backups: Ok(Vec::new()),
                ..Fake::default()
            },
            "Backups",
        );
        assert_eq!(
            (none.status, none.fix),
            (Status::Warn, Some(Fix::BackUpNow))
        );
        let stale = only(
            &Fake {
                backups: Ok(vec![Date::constant(2026, 10, 10)]),
                ..Fake::default()
            },
            "Backups",
        );
        assert_eq!(
            (stale.status, stale.fix),
            (Status::Warn, Some(Fix::BackUpNow))
        );
        assert!(
            stale.detail.to_string().contains("2026-10-10")
                && stale.detail.to_string().contains("9 days")
        );
        let fresh = only(&Fake::default(), "Backups");
        assert_eq!((fresh.status, fresh.fix), (Status::Ok, None));
        assert!(
            fresh.detail.to_string().contains("2026-10-18")
                && fresh.detail.to_string().contains("2 kept")
        );
        let unreadable = only(
            &Fake {
                backups: Err("denied".into()),
                ..Fake::default()
            },
            "Backups",
        );
        assert_eq!(unreadable.status, Status::Warn);
    }

    #[test]
    fn the_key_matters_only_when_sensitive_items_exist() {
        let none = only(
            &Fake {
                sensitive: Ok(0),
                key: Ok(false),
                ..Fake::default()
            },
            "Encryption key",
        );
        assert_eq!(none.status, Status::Ok);
        let missing = only(
            &Fake {
                sensitive: Ok(3),
                key: Ok(false),
                ..Fake::default()
            },
            "Encryption key",
        );
        // Not a failure: without a key the items are plain text, readable but not encrypted.
        assert_eq!(missing.status, Status::Warn);
        assert!(missing.detail.to_string().contains("plain text"));
        assert!(!missing.detail.to_string().contains("cannot be read"));
        let present = only(
            &Fake {
                sensitive: Ok(3),
                key: Ok(true),
                ..Fake::default()
            },
            "Encryption key",
        );
        assert_eq!(present.status, Status::Ok);
        // One the key could not encrypt is said, also when it is in the Trash (not counted above).
        for sensitive in [0, 3] {
            let left = only(
                &Fake {
                    sensitive: Ok(sensitive),
                    plain: 1,
                    ..Fake::default()
                },
                "Encryption key",
            );
            assert_eq!(left.status, Status::Warn);
            assert_eq!(left.detail, Detail::NotEncrypted(1));
            assert!(left.detail.to_string().contains("is not encrypted"));
        }
    }

    #[test]
    fn a_shortcut_that_fails_to_register_warns_and_one_left_unset_does_not() {
        // A conflict or a refused chord warns and points to Settings.
        let failed = only(
            &Fake {
                failed: vec![HotkeyAction::Picker],
                ..Fake::default()
            },
            "Shortcuts",
        );
        assert_eq!(
            (failed.status, failed.fix),
            (Status::Warn, Some(Fix::OpenSettings))
        );
        assert!(failed.detail.to_string().contains("Open the Picker"));
        // Left unset on purpose: no warning, no fix.
        let some = only(
            &Fake {
                unset: vec![HotkeyAction::Capture],
                ..Fake::default()
            },
            "Shortcuts",
        );
        assert_eq!((some.status, some.fix), (Status::Ok, None));
        assert_eq!(some.detail, Detail::ShortcutsAllSet);
        let all = only(
            &Fake {
                unset: HotkeyAction::ALL.to_vec(),
                ..Fake::default()
            },
            "Shortcuts",
        );
        assert_eq!(
            (all.status, all.detail),
            (Status::Ok, Detail::ShortcutsNoneSet)
        );
    }

    #[test]
    fn a_missing_tray_icon_warns() {
        assert_eq!(
            only(
                &Fake {
                    tray: false,
                    ..Fake::default()
                },
                "Tray icon"
            )
            .status,
            Status::Warn
        );
    }

    #[test]
    fn the_typed_trigger_row_says_what_was_skipped_or_that_nothing_was() {
        let none = only(&Fake::default(), "Typed triggers");
        assert_eq!(
            (none.status, none.detail.to_string()),
            (
                Status::Ok,
                "No typed trigger was skipped since Snipdeck started.".to_owned()
            )
        );
        let host = Fake {
            skipped: Some(SkipReason::PasswordField),
            ..Fake::default()
        };
        let row = only(&host, "Typed triggers");
        let said = row.detail.to_string();
        assert!(said.contains("password box"), "{said}");
    }

    #[test]
    fn a_crash_report_warns_and_offers_the_logs_folder() {
        let c = only(
            &Fake {
                crash: Some("crash-2026-10-18.txt".into()),
                ..Fake::default()
            },
            "Crash reports",
        );
        assert_eq!((c.status, c.fix), (Status::Warn, Some(Fix::OpenLogsFolder)));
        assert!(c.detail.to_string().contains("crash-2026-10-18.txt"));
    }

    #[test]
    fn the_worst_status_wins() {
        let checks = run(&Fake {
            tray: false,
            integrity: Err("x".into()),
            ..Fake::default()
        });
        assert_eq!(worst(&checks), Status::Fail);
        assert_eq!(
            worst(&run(&Fake {
                tray: false,
                ..Fake::default()
            })),
            Status::Warn
        );
    }

    #[test]
    fn fix_codes_round_trip() {
        for fix in [
            Fix::BackUpNow,
            Fix::OpenSettings,
            Fix::OpenLogsFolder,
            Fix::RebuildFromBackup,
            Fix::OpenDataFolder,
        ] {
            assert_eq!(Fix::from_code(fix.code()), Some(fix));
        }
        assert_eq!(Fix::from_code(0), None);
    }

    #[test]
    fn the_report_lists_versions_flags_and_checks_and_hides_the_data_folder_path() {
        let info = ReportInfo {
            version: "0.1.0".into(),
            os: "Windows 11 build 26100".into(),
            dpi: "150%".into(),
            elevated: false,
            flags: vec![("close to tray".into(), "on".into())],
            data_dir: "C:\\Users\\ann\\AppData\\Snipdeck".into(),
            home_dir: "C:\\Users\\ann".into(),
            log_tail: vec!["2026-10-19T10:00:00Z the hotkey Ctrl+Alt+Space is taken".into()],
        };
        let checks = run(&Fake {
            integrity: Err("cannot open C:\\Users\\ann\\AppData\\Snipdeck\\library.db".into()),
            ..Fake::default()
        });
        let text = report(&info, &checks);
        assert!(text.contains("Version: 0.1.0") && text.contains("Display scale: 150%"));
        assert!(!text.contains("administrator"));
        let elevated = ReportInfo {
            elevated: true,
            ..info.clone()
        };
        assert!(report(&elevated, &checks).contains("Running as administrator"));
        assert!(text.contains("close to tray: on"));
        assert!(text.contains("Recent warnings\n  2026-10-19T10:00:00Z the hotkey"));
        assert!(text.contains("[Problem] Library"));
        assert!(text.contains("<data folder>\\library.db"));
        // "ann" alone also matches the "cannot" of the error text.
        assert!(
            !text.contains("\\ann\\"),
            "the user name in the path is hidden"
        );
    }

    const DATA: &str = "C:\\Users\\Ann\\AppData\\Local\\Snipdeck";
    const HOME: &str = "C:\\Users\\Ann";

    fn hidden(text: &str) -> String {
        hide_folders(text, &[(DATA, "<data folder>"), (HOME, "<home>")])
    }

    #[test]
    fn a_folder_is_hidden_however_its_path_is_written() {
        for (written, want) in [
            (
                "open C:\\Users\\Ann\\AppData\\Local\\Snipdeck\\library.db",
                "open <data folder>\\library.db",
            ),
            (
                "open c:\\users\\ANN\\appdata\\local\\snipdeck\\library.db",
                "open <data folder>\\library.db",
            ),
            (
                "open C:/Users/Ann/AppData/Local/Snipdeck/library.db",
                "open <data folder>/library.db",
            ),
            (
                "open \\\\?\\C:\\Users\\Ann\\AppData\\Local\\Snipdeck\\library.db failed",
                "open <data folder>\\library.db failed",
            ),
            (
                "backup to C:\\Users\\Ann\\Documents\\Backups failed",
                "backup to <home>\\Documents\\Backups failed",
            ),
            ("\\\\?\\c:\\users\\ann", "<home>"),
            ("in 'C:\\Users\\Ann'.", "in '<home>'."),
        ] {
            assert_eq!(hidden(written), want, "{written}");
        }
    }

    #[test]
    fn another_folder_that_starts_alike_is_left_as_it_is() {
        for text in [
            "C:\\Users\\Annabel\\notes.txt",
            "C:\\Users\\Ann2",
            "C:\\Users\\Public\\Snipdeck",
            "\\\\?\\D:\\Tools",
        ] {
            assert_eq!(hidden(text), text);
        }
    }

    #[test]
    fn a_folder_given_with_the_verbatim_prefix_or_a_trailing_separator_still_matches() {
        let text = "open C:\\Users\\Ann\\AppData\\Local\\Snipdeck\\library.db";
        for data in [
            "\\\\?\\C:\\Users\\Ann\\AppData\\Local\\Snipdeck",
            "C:\\Users\\Ann\\AppData\\Local\\Snipdeck\\",
        ] {
            assert_eq!(
                hide_folders(text, &[(data, "<data folder>")]),
                "open <data folder>\\library.db",
                "{data}"
            );
        }
    }

    #[test]
    fn a_folder_too_short_to_be_the_users_hides_nothing() {
        let text = "open /var/lib/x and C:\\Windows\\y";
        for folder in ["", "/", "C:\\", "\\\\?\\C:\\"] {
            assert_eq!(
                hide_folders(text, &[(folder, "<home>")]),
                text,
                "{folder:?}"
            );
        }
    }

    #[test]
    fn a_name_with_letters_outside_ascii_is_matched_in_either_case() {
        assert_eq!(
            hide_folders(
                "open c:\\users\\élodie\\x — done",
                &[("C:\\Users\\Élodie", "<home>")]
            ),
            "open <home>\\x — done"
        );
        assert_eq!(
            hide_folders(
                "open c:\\users\\σοφος\\x",
                &[("C:\\Users\\ΣΟΦΟΣ", "<home>")]
            ),
            "open <home>\\x"
        );
    }

    #[test]
    fn the_report_hides_the_profile_folder_in_checks_and_in_log_lines() {
        let info = ReportInfo {
            data_dir: DATA.into(),
            home_dir: HOME.into(),
            log_tail: vec![
                "2026-10-19T10:00:00Z backup to c:\\users\\ann\\OneDrive\\Backups failed".into(),
                "2026-10-19T10:00:01Z cannot open \\\\?\\C:\\Users\\Ann\\AppData\\Local\\Snipdeck\\blobs"
                    .into(),
            ],
            ..ReportInfo::default()
        };
        let checks = run(&Fake {
            backups: Err("cannot list C:/Users/Ann/Documents/Backups".into()),
            ..Fake::default()
        });
        let text = report(&info, &checks);
        assert!(
            text.contains("backup to <home>\\OneDrive\\Backups failed"),
            "{text}"
        );
        assert!(text.contains("cannot open <data folder>\\blobs"), "{text}");
        assert!(
            text.contains("cannot list <home>/Documents/Backups"),
            "{text}"
        );
        // "ann" alone also matches the "cannot" of the error texts.
        let lower = text.to_lowercase();
        assert!(
            !lower.contains("\\ann") && !lower.contains("/ann"),
            "{text}"
        );
    }
}
