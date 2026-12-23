//! Housekeeping the app does by itself: the daily backup, the Trash purge, the weekly integrity
//! check, and the one-time "closed unexpectedly" notice after a crash.
//!
//! [`Maintenance`] is a plain scheduler. It reads the injected [`Clock`], decides which jobs are
//! due, runs them through [`Jobs`] and returns what happened as [`MaintenanceOutcome`]s for the
//! controller to show. Nothing here touches a window or a timer: the host starts the first
//! [`tick`](Maintenance::tick) [`FIRST_DELAY`] after the Panel is first shown and then every
//! [`TICK_EVERY`], and looks every [`BACKUP_POLL`] whether the backup alone is due
//! ([`backup_tick`](Maintenance::backup_tick)).
//!
//! # Threading
//!
//! The jobs run on the event loop, one short call each, not on a worker thread. The controller
//! owns the only [`Store`] (the data folder's lock forbids a second connection, and the
//! connection is not shared), so a worker has nothing to run on. The backup is the longest job
//! (it exports the library) and goes to a worker with a read-only store of its own; it writes
//! nothing when today's file still holds what the library does.
//!
//! When each job last succeeded is kept in `maintenance.json` in the data folder, so the
//! intervals survive a restart. A missing or damaged file just means "never ran".

use std::{
    cell::RefCell,
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

use jiff::{Zoned, tz::TimeZone};
use serde::{Deserialize, Serialize};
use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};
use snipdeck_portable::backup::BackupOutcome;
use snipdeck_store::Store;

use crate::{
    archive_job::{self, ArchiveJob, ArchiveOp},
    controller::{ArchiveEnd, Begun, Controller},
    crash,
    failure::Cause,
    host::{ClipboardText, Clock},
    toast::{Toast, ToastKind, ToastMessage},
};

/// The first run comes this long after the Panel is first shown.
pub const FIRST_DELAY: Duration = Duration::from_secs(2);
/// How often the host runs [`Maintenance::tick`], and how long a backup or purge waits for the
/// next one.
pub const INTERVAL: Duration = Duration::from_hours(6);
/// How often the host calls [`Maintenance::tick`] after the first time: a little over
/// [`INTERVAL`], for a timer that comes round exactly then finds the last run a few seconds short
/// of it and skips every other turn.
pub const TICK_EVERY: Duration = Duration::from_mins(6 * 60 + 1);
/// How often the host asks [`Maintenance::backup_tick`] whether a backup is due.
pub const BACKUP_POLL: Duration = Duration::from_mins(5);
/// How long the backup waits in a library with fewer than two daily backups: what is added on
/// the first day would otherwise be in none.
pub const YOUNG_INTERVAL: Duration = Duration::from_mins(30);
/// How often orphaned blob files are swept.
pub const GC_INTERVAL: Duration = Duration::from_hours(24);
/// A blob file younger than this is left alone by the sweep: it may be written but not yet
/// attached to an item.
pub const GC_GRACE: Duration = Duration::from_hours(1);
/// How often the integrity check runs.
pub const INTEGRITY_INTERVAL: Duration = Duration::from_hours(7 * 24);
/// The file in the data folder that remembers the last runs.
pub const STATE_FILE: &str = "maintenance.json";

/// When each job last succeeded, and the last crash report the user was told about.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// Unix seconds of the last backup run (a day's file existing counts).
    pub last_backup: Option<i64>,
    /// Unix seconds of the last Trash purge.
    pub last_purge: Option<i64>,
    /// Unix seconds of the last blob sweep.
    pub last_gc: Option<i64>,
    /// Unix seconds of the last integrity check.
    pub last_integrity: Option<i64>,
    /// File name of the newest crash report the user has been told about.
    pub crash_acknowledged: Option<String>,
    /// Unix seconds of the last tick of any run. A jump of more than the Trash's days since
    /// then (a wrong clock, or a library left alone for a month) holds the purge for a day.
    pub last_seen: Option<i64>,
    /// Unix seconds before which the Trash is not purged: set by a forward jump of the clock.
    pub purge_not_before: Option<i64>,
    /// Whether the last backup run found fewer than two daily backups of this library.
    pub young_library: bool,
}

impl State {
    /// Reads the state from `data_dir`. A missing, unreadable or damaged file is the default
    /// state: every job is due once.
    #[must_use]
    pub fn load(data_dir: &Path) -> Self {
        fs::read_to_string(data_dir.join(STATE_FILE))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Writes the state next to the library: a temporary file, flushed, then renamed over the
    /// old one, so a crash leaves the old file or the new one, never half of it.
    ///
    /// # Errors
    ///
    /// The file cannot be written.
    pub fn save(&self, data_dir: &Path) -> io::Result<()> {
        let text = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        // A crash between create and rename leaves `maintenance.json.<pid>-n.tmp`: clear them.
        crate::settings_store::remove_stale_temps(data_dir, STATE_FILE);
        let (mut file, temp) = crate::settings_store::create_temp(data_dir, STATE_FILE)?;
        let written = file
            .write_all(text.as_bytes())
            .and_then(|()| file.sync_all());
        drop(file);
        match written.and_then(|()| fs::rename(&temp, data_dir.join(STATE_FILE))) {
            Ok(()) => Ok(()),
            Err(e) => {
                let _ = fs::remove_file(&temp);
                Err(e)
            }
        }
    }
}

/// Whether a job last run at `last` (Unix seconds) is due at `now` after `interval`: never run,
/// at least `interval` ago, or in the future (the clock was set back).
fn is_due(last: Option<i64>, now: i64, interval: Duration) -> bool {
    let interval = i64::try_from(interval.as_secs()).unwrap_or(i64::MAX);
    last.is_none_or(|last| last > now || now.saturating_sub(last) >= interval)
}

/// What a backup run did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackupResult {
    /// Today's file was written or renewed; `pruned` older ones were deleted.
    Created {
        /// How many old backups went.
        pruned: usize,
        /// Items in the previous backup and in this one, when this one holds under half
        /// (nothing was pruned then).
        shrunk: Option<(usize, usize)>,
        /// How many items could not be written, and the first one's title.
        /// A renewal says so only when an item is missing that the earlier file had.
        skipped: Option<(usize, String)>,
        /// Whether the library has fewer than two daily backups.
        young: bool,
    },
    /// Today's file already holds what the library does.
    NotDue {
        /// As in [`Created`](Self::Created).
        young: bool,
    },
    /// A worker is writing it; [`Maintenance::backup_finished`] takes the outcome. Nothing else
    /// starts a backup until then.
    Started,
}

impl From<BackupOutcome> for BackupResult {
    fn from(outcome: BackupOutcome) -> Self {
        match outcome {
            BackupOutcome::Created {
                pruned,
                suspect,
                report,
                newly_skipped,
                young,
                ..
            } => Self::Created {
                pruned: pruned.len(),
                shrunk: suspect.map(|s| (s.was, s.now)),
                skipped: report
                    .skipped
                    .first()
                    .filter(|_| newly_skipped)
                    .map(|first| (report.skipped.len(), first.title.clone())),
                young,
            },
            BackupOutcome::NotDue { young, .. } => Self::NotDue { young },
        }
    }
}

/// What [`Jobs::check_integrity`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckResult {
    /// Checked: one line per problem, none when healthy.
    Done(Vec<String>),
    /// A worker is checking; the outcome comes to [`Maintenance::integrity_finished`].
    Started,
    /// Not now (an import or a rebuild is running): it stays due for a later tick.
    Deferred,
}

/// The three jobs, as the scheduler needs them. The app's implementation is [`ControllerJobs`];
/// tests use a fake that records the calls.
pub trait Jobs {
    /// Writes or renews today's backup (the date of `now`) when the library changed, and keeps the newest `backups_keep` (7 unless the user changed it).
    ///
    /// # Errors
    ///
    /// A message for the log.
    fn backup(&mut self, now: &Zoned) -> Result<BackupResult, JobError>;

    /// Deletes the Trash entries trashed before `cutoff`; returns how many.
    ///
    /// # Errors
    ///
    /// A message for the log.
    fn purge_trash(&mut self) -> Result<usize, String>;

    /// Whether a purge now would be refused because an import or a restore is being written:
    /// it then stays due.
    fn purge_held(&self) -> bool {
        false
    }

    /// The "Days in the Trash" setting: a forward clock jump longer than this would expire the
    /// whole Trash at once, so the purge waits a day (audit A2-8).
    fn trash_days(&self) -> u32;

    /// Sweeps blob files nothing uses (leftovers of interrupted writes) older than
    /// [`GC_GRACE`]; returns how many files went.
    ///
    /// # Errors
    ///
    /// A message for the log.
    fn gc_blobs(&mut self) -> Result<usize, String>;

    /// Whether a sweep now would delete nothing because a worker reads the files (today's
    /// backup, started by the same tick): it then stays due.
    fn gc_held(&self) -> bool {
        false
    }

    /// Checks the library, here or on a worker.
    ///
    /// # Errors
    ///
    /// A message for the log.
    fn check_integrity(&mut self) -> Result<CheckResult, String>;

    /// Applies the Recent inbox's retention (the entry cap and the days kept), so a long session
    /// does not keep entries past their days and switching the inbox off does not stop it.
    /// Best effort and quiet: the inbox is a convenience.
    fn prune_recent(&mut self);
}

/// Why a job failed: the cause the person can act on, and the words for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobError {
    /// What the error comes down to (a full disk, a file in use, a locked library, ...).
    pub cause: Cause,
    /// The error's own words, for the diagnostic log.
    pub detail: String,
}

impl JobError {
    /// A failure whose cause is not known.
    #[must_use]
    pub fn other(detail: impl Into<String>) -> Self {
        Self {
            cause: Cause::Other,
            detail: detail.into(),
        }
    }
}

impl JobError {
    /// The backup waits for the archive that is still running.
    #[must_use]
    pub fn busy() -> Self {
        Self {
            cause: Cause::Busy,
            detail: BUSY_MESSAGE.to_owned(),
        }
    }
}

impl std::fmt::Display for JobError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.detail)
    }
}

/// What a [`Maintenance::tick`] found, for [`Controller::report_maintenance`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MaintenanceOutcome {
    /// A backup was written.
    BackupCreated {
        /// How many old backups were deleted.
        pruned: usize,
    },
    /// The backup holds under half the items of the one before; the older ones were kept.
    BackupShrunk {
        /// Items in the previous backup.
        was: usize,
        /// Items in this one.
        now: usize,
    },
    /// The backup was written without some items whose attachments could not be read.
    BackupSkipped {
        /// How many items were left out.
        count: usize,
        /// The first one's title.
        first: String,
    },
    /// The backup could not be made; it is tried again at the next run.
    BackupFailed(JobError),
    /// The clock jumped forward by more than the Trash's days since the last run, so the Trash
    /// purge waits a day: a wrong date must not delete what the person trashed yesterday.
    TrashPurgeHeld,
    /// The Trash purge finished.
    TrashPurged {
        /// How many entries were deleted for good.
        count: usize,
    },
    /// The purge failed.
    TrashPurgeFailed(String),
    /// The blob sweep finished.
    BlobsSwept {
        /// How many unused blob files and leftovers were deleted.
        count: usize,
    },
    /// The sweep failed.
    BlobSweepFailed(String),
    /// The integrity check found nothing wrong.
    IntegrityOk,
    /// The integrity check found these problems.
    IntegrityProblems(Vec<String>),
    /// The integrity check could not run.
    IntegrityFailed(String),
    /// A crash report the user has not been told about: the last run's, or a worker thread's
    /// panic this run (the name dates from when only the first was reported).
    CrashedLastTime,
}

impl MaintenanceOutcome {
    /// The toast to show for this outcome, if it deserves one: a damaged library, a crash, and a
    /// backup or Trash purge that failed (nobody would otherwise know). A backup that waits
    /// for the library to be unlocked is expected and stays quiet; other routine results are only
    /// logged.
    #[must_use]
    pub fn into_toast(self) -> Option<Toast> {
        match self {
            Self::IntegrityProblems(_) => Some(Toast {
                kind: ToastKind::Danger,
                message: ToastMessage::LibraryProblem,
            }),
            Self::CrashedLastTime => Some(Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::CrashedLastTime,
            }),
            Self::BackupShrunk { was, now } => Some(Toast {
                kind: ToastKind::Danger,
                message: ToastMessage::BackupShrunk { was, now },
            }),
            Self::BackupSkipped { count, first } => Some(Toast {
                kind: ToastKind::Danger,
                message: ToastMessage::BackupMadeSkipping { count, first },
            }),
            Self::BackupFailed(JobError {
                cause: Cause::Busy, ..
            }) => None,
            Self::BackupFailed(JobError { cause, .. }) => Some(Toast {
                kind: ToastKind::Danger,
                message: ToastMessage::DailyBackupFailed(cause),
            }),
            Self::TrashPurgeFailed(_) => Some(Toast {
                kind: ToastKind::Danger,
                message: ToastMessage::TrashPurgeFailed,
            }),
            _ => None,
        }
    }

    /// One line for the diagnostic log (`SNIPDECK_LOG=1`). Names counts and the checker's own
    /// words, never library content.
    #[must_use]
    pub fn log_line(&self) -> String {
        match self {
            Self::BackupCreated { pruned } => format!("backup written, {pruned} old ones deleted"),
            Self::BackupShrunk { was, now } => {
                format!("backup holds {now} items, the previous one {was}; older ones kept")
            }
            Self::BackupSkipped { count, .. } => {
                format!("backup written without {count} items whose attachments cannot be read")
            }
            Self::BackupFailed(e) => format!("backup failed: {e}"),
            Self::TrashPurgeHeld => {
                "the clock jumped forward; the Trash purge waits a day".to_owned()
            }
            Self::TrashPurged { count } => format!("{count} expired Trash entries deleted"),
            Self::TrashPurgeFailed(e) => format!("Trash purge failed: {e}"),
            Self::BlobsSwept { count } => format!("{count} unused blob files deleted"),
            Self::BlobSweepFailed(e) => format!("blob sweep failed: {e}"),
            Self::IntegrityOk => "integrity check: ok".to_owned(),
            Self::IntegrityProblems(problems) => {
                format!(
                    "integrity check: {} problems: {}",
                    problems.len(),
                    problems.join("; ")
                )
            }
            Self::IntegrityFailed(e) => format!("integrity check could not run: {e}"),
            Self::CrashedLastTime => "the last run ended in a crash".to_owned(),
        }
    }
}

/// The scheduler. See the module documentation.
pub struct Maintenance {
    data_dir: PathBuf,
    clock: Box<dyn Clock>,
    state: State,
    /// A worker is writing the daily backup.
    backup_running: bool,
    /// The last backup failed: the poll leaves it to the next tick, so its toast comes once in
    /// [`INTERVAL`] and not every [`BACKUP_POLL`].
    backup_failed: bool,
    /// A worker is checking the library.
    integrity_running: bool,
}

impl std::fmt::Debug for Maintenance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Maintenance")
            .field("data_dir", &self.data_dir)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl Maintenance {
    /// A scheduler for `data_dir`, with the saved state loaded.
    #[must_use]
    pub fn new(data_dir: impl Into<PathBuf>, clock: Box<dyn Clock>) -> Self {
        let data_dir = data_dir.into();
        let state = State::load(&data_dir);
        Self {
            data_dir,
            clock,
            state,
            backup_running: false,
            backup_failed: false,
            integrity_running: false,
        }
    }

    /// What is remembered about the last runs.
    #[must_use]
    pub fn state(&self) -> &State {
        &self.state
    }

    /// Runs what is due, saves when something succeeded, and returns what happened. The first
    /// call and every later one look for a crash report the user has not been told about. A failed job leaves
    /// its last-run time alone, so the next tick tries it again.
    pub fn tick(&mut self, jobs: &mut dyn Jobs) -> Vec<MaintenanceOutcome> {
        let now = self.clock.now();
        let seconds = now.as_second();
        let mut outcomes = Vec::new();
        let mut changed = false;

        // Every tick, not on a schedule: it is a quiet query, and the entries' days are counted
        // from the clock now.
        jobs.prune_recent();

        // Every tick: a worker thread's panic leaves a report while the app runs on, and is
        // told about at once, not at the next start. A report already announced is not again.
        if let Some(newest) =
            crash::unacknowledged(&self.data_dir, self.state.crash_acknowledged.as_deref())
        {
            self.state.crash_acknowledged = Some(newest);
            outcomes.push(MaintenanceOutcome::CrashedLastTime);
            changed = true;
        }

        self.backup_failed = false;
        if self.backup_due(seconds) {
            let result = jobs.backup(&now.to_zoned(TimeZone::system()));
            changed |= self.take_backup(seconds, result, &mut outcomes);
        }

        // Against the retention the user set, not the default: with two days in the Trash a
        // three-day leap expires everything, and with ninety a forty-day gap expires nothing
        // that was not due anyway.
        let retention = i64::from(jobs.trash_days()).saturating_mul(86_400);
        let jumped = self
            .state
            .last_seen
            .is_some_and(|seen| seconds.saturating_sub(seen) > retention);
        if jumped {
            self.state.purge_not_before = Some(seconds.saturating_add(86_400));
            outcomes.push(MaintenanceOutcome::TrashPurgeHeld);
        }
        // A hold from a jump that is still ahead of the clock; a hold far beyond a day (the
        // clock went back after it) is stale.
        let held = self
            .state
            .purge_not_before
            .is_some_and(|until| seconds < until && until.saturating_sub(seconds) <= 86_400);
        if self.state.last_seen != Some(seconds) {
            // Saved with the next save; a write on every tick would be churn.
            self.state.last_seen = Some(seconds);
        }
        if !held && is_due(self.state.last_purge, seconds, INTERVAL) && !jobs.purge_held() {
            match jobs.purge_trash() {
                Ok(count) => {
                    self.state.last_purge = Some(seconds);
                    changed = true;
                    outcomes.push(MaintenanceOutcome::TrashPurged { count });
                }
                Err(e) => outcomes.push(MaintenanceOutcome::TrashPurgeFailed(e)),
            }
        }

        changed |= self.sweep(seconds, jobs, &mut outcomes);

        if !self.integrity_running && is_due(self.state.last_integrity, seconds, INTEGRITY_INTERVAL)
        {
            match jobs.check_integrity() {
                Ok(CheckResult::Started) => self.integrity_running = true,
                Ok(CheckResult::Deferred) => {}
                Ok(CheckResult::Done(problems)) => {
                    changed |= self.take_check(seconds, Ok(problems), &mut outcomes);
                }
                Err(e) => changed |= self.take_check(seconds, Err(e), &mut outcomes),
            }
        }

        if changed {
            self.save();
        }
        outcomes
    }

    /// Whether a backup is due at `seconds` and none is running.
    fn backup_due(&self, seconds: i64) -> bool {
        let wait = if self.state.young_library {
            YOUNG_INTERVAL
        } else {
            INTERVAL
        };
        !self.backup_running && is_due(self.state.last_backup, seconds, wait)
    }

    /// The backup alone, when it is due: the host calls this every [`BACKUP_POLL`]. Behind
    /// another archive it says nothing and is due again at the next call.
    pub fn backup_tick(&mut self, jobs: &mut dyn Jobs) -> Vec<MaintenanceOutcome> {
        let now = self.clock.now();
        let seconds = now.as_second();
        let mut outcomes = Vec::new();
        if self.backup_failed || !self.backup_due(seconds) {
            return outcomes;
        }
        let result = jobs.backup(&now.to_zoned(TimeZone::system()));
        if matches!(&result, Err(e) if *e == JobError::busy()) {
            return outcomes;
        }
        if self.take_backup(seconds, result, &mut outcomes) {
            self.save();
        }
        outcomes
    }

    /// Sweeps unused blob files when that is due and no worker holds them. Whether the state
    /// changed.
    fn sweep(
        &mut self,
        seconds: i64,
        jobs: &mut dyn Jobs,
        outcomes: &mut Vec<MaintenanceOutcome>,
    ) -> bool {
        if !is_due(self.state.last_gc, seconds, GC_INTERVAL) || jobs.gc_held() {
            return false;
        }
        match jobs.gc_blobs() {
            Ok(count) => {
                self.state.last_gc = Some(seconds);
                outcomes.push(MaintenanceOutcome::BlobsSwept { count });
                true
            }
            Err(e) => {
                outcomes.push(MaintenanceOutcome::BlobSweepFailed(e));
                false
            }
        }
    }

    /// The due sweep, for when a worker that held it is done: the backup is due at the same
    /// ticks as the sweep, so waiting for a later tick could mean never.
    pub fn sweep_if_due(&mut self, jobs: &mut dyn Jobs) -> Vec<MaintenanceOutcome> {
        let mut outcomes = Vec::new();
        if self.sweep(self.clock.now().as_second(), jobs, &mut outcomes) {
            self.save();
        }
        outcomes
    }

    /// Takes what a backup came to. Whether the state changed.
    fn take_backup(
        &mut self,
        seconds: i64,
        result: Result<BackupResult, JobError>,
        outcomes: &mut Vec<MaintenanceOutcome>,
    ) -> bool {
        match result {
            Ok(BackupResult::Started) => {
                self.backup_running = true;
                false
            }
            Ok(result) => {
                self.state.last_backup = Some(seconds);
                if let BackupResult::Created { young, .. } | BackupResult::NotDue { young } = result
                {
                    self.state.young_library = young;
                }
                if let BackupResult::Created {
                    pruned,
                    shrunk,
                    skipped,
                    ..
                } = result
                {
                    outcomes.push(MaintenanceOutcome::BackupCreated { pruned });
                    if let Some((was, now)) = shrunk {
                        outcomes.push(MaintenanceOutcome::BackupShrunk { was, now });
                    }
                    if let Some((count, first)) = skipped {
                        outcomes.push(MaintenanceOutcome::BackupSkipped { count, first });
                    }
                }
                true
            }
            Err(e) => {
                self.backup_failed = e != JobError::busy();
                outcomes.push(MaintenanceOutcome::BackupFailed(e));
                false
            }
        }
    }

    /// The outcome of a backup a worker was writing ([`BackupResult::Started`]): the same
    /// bookkeeping as for one that finished at once. A failure leaves the last-run time alone, so
    /// the next tick tries again.
    pub fn backup_finished(
        &mut self,
        result: Result<BackupResult, JobError>,
    ) -> Vec<MaintenanceOutcome> {
        self.backup_running = false;
        let mut outcomes = Vec::new();
        if self.take_backup(self.clock.now().as_second(), result, &mut outcomes) {
            self.save();
        }
        outcomes
    }

    /// Takes what a check found. Whether the state changed.
    fn take_check(
        &mut self,
        seconds: i64,
        result: Result<Vec<String>, String>,
        outcomes: &mut Vec<MaintenanceOutcome>,
    ) -> bool {
        match result {
            Ok(problems) => {
                self.state.last_integrity = Some(seconds);
                outcomes.push(if problems.is_empty() {
                    MaintenanceOutcome::IntegrityOk
                } else {
                    MaintenanceOutcome::IntegrityProblems(problems)
                });
                true
            }
            Err(e) => {
                outcomes.push(MaintenanceOutcome::IntegrityFailed(e));
                false
            }
        }
    }

    /// The outcome of a check a worker was running ([`CheckResult::Started`]). A failure leaves
    /// the last-run time alone, so the next tick tries again.
    pub fn integrity_finished(
        &mut self,
        result: Result<Vec<String>, String>,
    ) -> Vec<MaintenanceOutcome> {
        self.integrity_running = false;
        let mut outcomes = Vec::new();
        if self.take_check(self.clock.now().as_second(), result, &mut outcomes) {
            self.save();
        }
        outcomes
    }

    fn save(&self) {
        if let Err(e) = self.state.save(&self.data_dir) {
            crate::trace!("maintenance: cannot save {STATE_FILE}: {e}");
        }
    }
}

/// The message of a backup deferred behind another archive.
const BUSY_MESSAGE: &str = "another backup or export is running, backup deferred";

/// The jobs on the app's own library, run through the controller that owns it.
pub struct ControllerJobs<'a, C: Clipboard, K, T> {
    controller: &'a mut Controller<Store, C, K, T>,
    data_dir: &'a Path,
    /// The daily backup, when it went to a worker: the host runs it ([`spawn_backup`]).
    started: Option<ArchiveJob>,
    /// The integrity check, when it went to a worker.
    check: Option<ArchiveJob>,
}

impl<'a, C: Clipboard, K, T> ControllerJobs<'a, C, K, T> {
    /// Jobs on `controller`'s library, with backups in `data_dir`.
    pub fn new(controller: &'a mut Controller<Store, C, K, T>, data_dir: &'a Path) -> Self {
        Self {
            controller,
            data_dir,
            started: None,
            check: None,
        }
    }
}

impl<C, K, T> Jobs for ControllerJobs<'_, C, K, T>
where
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    fn backup(&mut self, now: &Zoned) -> Result<BackupResult, JobError> {
        match self.controller.begin_daily_backup(self.data_dir, now)? {
            Begun::Job(job) => {
                self.started = Some(job);
                Ok(BackupResult::Started)
            }
            Begun::Finished(ArchiveEnd::Daily(done)) => done.map(BackupResult::from),
            Begun::Refused | Begun::Finished(_) => Err(JobError::busy()),
        }
    }

    /// The controller cuts at its own clock's `now` minus the `trash_days` setting.
    fn purge_trash(&mut self) -> Result<usize, String> {
        self.controller
            .purge_expired_trash()
            .map_err(|e| e.to_string())
    }

    fn purge_held(&self) -> bool {
        self.controller.store().writes_paused()
    }

    fn trash_days(&self) -> u32 {
        self.controller.settings().trash_days
    }

    fn gc_blobs(&mut self) -> Result<usize, String> {
        self.controller
            .sweep_blobs(GC_GRACE)
            .map_err(|e| e.to_string())
    }

    fn gc_held(&self) -> bool {
        self.controller.store().blob_sweep_held()
    }

    fn check_integrity(&mut self) -> Result<CheckResult, String> {
        if self.controller.archive_writing() {
            return Ok(CheckResult::Deferred);
        }
        if let Some(job) = self.controller.begin_integrity_check() {
            self.check = Some(job);
            return Ok(CheckResult::Started);
        }
        self.controller
            .store()
            .check_integrity()
            .map(CheckResult::Done)
            .map_err(|e| e.to_string())
    }

    fn prune_recent(&mut self) {
        self.controller.prune_recent();
    }
}

/// What one [`run`] did.
#[derive(Debug)]
pub struct Run {
    /// How many outcomes were reported to the controller.
    pub outcomes: usize,
    /// What a worker is to do (the daily backup, the integrity check or both): pass it to
    /// [`spawn_backup`] once no borrow of the controller or the scheduler is held.
    pub backup: Option<ArchiveJob>,
}

/// Runs one [`Maintenance::tick`] on `controller` and hands each outcome to
/// [`Controller::report_maintenance`]. The host calls this from its timers.
pub fn run<C, K, T>(
    maintenance: &mut Maintenance,
    controller: &mut Controller<Store, C, K, T>,
) -> Run
where
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    run_with(maintenance, controller, |m, jobs| m.tick(jobs))
}

/// [`run`] for [`Maintenance::backup_tick`].
pub fn run_backup<C, K, T>(
    maintenance: &mut Maintenance,
    controller: &mut Controller<Store, C, K, T>,
) -> Run
where
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    run_with(maintenance, controller, |m, jobs| m.backup_tick(jobs))
}

fn run_with<C, K, T>(
    maintenance: &mut Maintenance,
    controller: &mut Controller<Store, C, K, T>,
    tick: impl FnOnce(&mut Maintenance, &mut dyn Jobs) -> Vec<MaintenanceOutcome>,
) -> Run
where
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    let data_dir = maintenance.data_dir.clone();
    // Before the tick starts a reader of its own.
    controller.checkpoint_if_owed();
    let mut jobs = ControllerJobs::new(controller, &data_dir);
    let outcomes = tick(maintenance, &mut jobs);
    let check = jobs.check.take();
    let backup = match jobs.started.take() {
        Some(mut job) => {
            job.also = check.map(Box::new);
            Some(job)
        }
        None => check,
    };
    let count = outcomes.len();
    for outcome in outcomes {
        controller.report_maintenance(outcome);
    }
    Run {
        outcomes: count,
        backup,
    }
}

/// Hands what [`run`] started to the archive offload. When a job is done, on the UI thread, the
/// controller takes it, raises its toast and `maintenance` notes the time. With the inline
/// offload that is already known on return.
pub fn spawn_backup<C, K, T>(
    mut job: ArchiveJob,
    maintenance: &Rc<RefCell<Maintenance>>,
    controller: &Rc<RefCell<Controller<Store, C, K, T>>>,
) where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    if let Some(also) = job.also.take() {
        spawn_backup(*also, maintenance, controller);
    }
    let maintenance = Rc::clone(maintenance);
    let data_dir = maintenance.borrow().data_dir.clone();
    let controller = Rc::downgrade(controller);
    archive_job::offload().run(
        job,
        Box::new(move |done| {
            let Some(controller) = controller.upgrade() else {
                return;
            };
            {
                let mut controller = controller.borrow_mut();
                let outcomes = if done.op() == ArchiveOp::Check {
                    let result = controller.finish_integrity_check(done);
                    maintenance
                        .borrow_mut()
                        .integrity_finished(result.map_err(|e| e.detail))
                } else if let ArchiveEnd::Daily(result) = controller.finish_archive(done) {
                    maintenance
                        .borrow_mut()
                        .backup_finished(result.map(BackupResult::from))
                } else {
                    Vec::new()
                };
                for outcome in outcomes {
                    controller.report_maintenance(outcome);
                }
                // The worker's hold is over: a sweep its tick had to leave runs now.
                let swept = maintenance
                    .borrow_mut()
                    .sweep_if_due(&mut ControllerJobs::new(&mut controller, &data_dir));
                for outcome in swept {
                    controller.report_maintenance(outcome);
                }
            }
            crate::binding::redraw_all();
        }),
    );
    crate::binding::redraw_all();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::FixedClock;
    use snipdeck_core::Timestamp;

    const HOUR: i64 = 3600;
    const DAY: i64 = 86_400;

    fn at(seconds: i64) -> Timestamp {
        Timestamp::from_second(seconds).unwrap()
    }

    /// 2026-10-18T09:00:00Z.
    fn t0() -> i64 {
        "2026-10-18T09:00:00Z"
            .parse::<Timestamp>()
            .unwrap()
            .as_second()
    }

    #[test]
    fn saving_the_state_clears_temp_files_a_crash_left() {
        let dir = tempfile::tempdir().unwrap();
        let stale = dir.path().join(format!("{STATE_FILE}.4242-0.tmp"));
        let other = dir.path().join("settings.json.4242-0.tmp");
        fs::write(&stale, b"half").unwrap();
        fs::write(&other, b"kept for the settings writer").unwrap();
        State::default().save(dir.path()).unwrap();
        assert!(!stale.exists());
        assert!(other.exists(), "only this file's own temps");
        assert!(dir.path().join(STATE_FILE).is_file());
    }

    #[test]
    fn a_backup_behind_another_archive_is_tried_again_on_the_next_tick() {
        // A deferred backup keeps `last_backup` unset, so it is due again at once.
        let dir = tempfile::tempdir().unwrap();
        let (mut m, clock) = rig(dir.path());
        let mut jobs = FakeJobs {
            backup_result: Some(Err(JobError::busy())),
            ..FakeJobs::default()
        };
        let out = m.tick(&mut jobs);
        assert!(out.contains(&MaintenanceOutcome::BackupFailed(JobError::busy())));
        assert_eq!(m.state().last_backup, None);
        jobs.backup_result = None;
        clock.set(at(t0() + 60));
        m.tick(&mut jobs);
        assert_eq!(jobs.backups.len(), 2, "tried again on the next tick");
        assert!(m.state().last_backup.is_some());
    }

    #[derive(Default)]
    struct FakeJobs {
        backups: Vec<Timestamp>,
        purges: usize,
        /// The "Days in the Trash" setting; `None` is the default.
        trash_days: Option<u32>,
        checks: usize,
        sweeps: usize,
        prunes: usize,
        gc_result: Option<Result<usize, String>>,
        backup_result: Option<Result<BackupResult, JobError>>,
        purge_result: Option<Result<usize, String>>,
        integrity_result: Option<Result<Vec<String>, String>>,
    }

    impl Jobs for FakeJobs {
        fn backup(&mut self, now: &Zoned) -> Result<BackupResult, JobError> {
            self.backups.push(now.timestamp());
            self.backup_result
                .clone()
                .unwrap_or(Ok(BackupResult::Created {
                    pruned: 0,
                    shrunk: None,
                    skipped: None,
                    young: false,
                }))
        }
        fn purge_trash(&mut self) -> Result<usize, String> {
            self.purges += 1;
            self.purge_result.clone().unwrap_or(Ok(0))
        }
        fn trash_days(&self) -> u32 {
            self.trash_days
                .unwrap_or(crate::settings::TRASH_DAYS_DEFAULT)
        }
        fn gc_blobs(&mut self) -> Result<usize, String> {
            self.sweeps += 1;
            self.gc_result.clone().unwrap_or(Ok(0))
        }
        fn check_integrity(&mut self) -> Result<CheckResult, String> {
            self.checks += 1;
            self.integrity_result
                .clone()
                .unwrap_or(Ok(Vec::new()))
                .map(CheckResult::Done)
        }
        fn prune_recent(&mut self) {
            self.prunes += 1;
        }
    }

    fn rig(dir: &Path) -> (Maintenance, FixedClock) {
        let clock = FixedClock::new(at(t0()));
        (Maintenance::new(dir, Box::new(clock.clone())), clock)
    }

    #[test]
    fn the_first_tick_runs_every_job_with_the_clock_s_now() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, _clock) = rig(dir.path());
        let mut jobs = FakeJobs::default();
        let out = m.tick(&mut jobs);
        assert_eq!(jobs.backups, [at(t0())]);
        assert_eq!(jobs.checks, 1);
        assert_eq!(
            out,
            [
                MaintenanceOutcome::BackupCreated { pruned: 0 },
                MaintenanceOutcome::TrashPurged { count: 0 },
                MaintenanceOutcome::BlobsSwept { count: 0 },
                MaintenanceOutcome::IntegrityOk,
            ]
        );
    }

    #[test]
    fn a_daily_backup_that_shrank_or_left_items_out_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, _clock) = rig(dir.path());
        let mut jobs = FakeJobs {
            backup_result: Some(Ok(BackupResult::Created {
                pruned: 0,
                shrunk: Some((120, 3)),
                skipped: Some((2, "Screenshot".to_owned())),
                young: false,
            })),
            ..FakeJobs::default()
        };
        let out = m.tick(&mut jobs);
        assert!(out.contains(&MaintenanceOutcome::BackupShrunk { was: 120, now: 3 }));
        let toasts: Vec<_> = out
            .into_iter()
            .filter_map(MaintenanceOutcome::into_toast)
            .collect();
        assert!(
            toasts
                .iter()
                .any(|t| t.message == ToastMessage::BackupShrunk { was: 120, now: 3 })
        );
        assert!(toasts.iter().any(|t| t.message
            == ToastMessage::BackupMadeSkipping {
                count: 2,
                first: "Screenshot".to_owned()
            }));
    }

    #[test]
    fn every_tick_prunes_the_recent_inbox_even_when_nothing_else_is_due() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, clock) = rig(dir.path());
        let mut jobs = FakeJobs::default();
        m.tick(&mut jobs);
        clock.set(at(t0() + 60));
        assert!(m.tick(&mut jobs).is_empty(), "no other job is due");
        assert_eq!(jobs.prunes, 2);
    }

    #[test]
    fn a_forward_clock_jump_holds_the_purge_for_a_day() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, clock) = rig(dir.path());
        let mut jobs = FakeJobs::default();
        m.tick(&mut jobs);
        assert_eq!(jobs.purges, 1);

        // The clock leaps a year ahead: nothing is purged, and the person is not told of
        // a purge that did not happen.
        clock.set(at(t0() + 365 * DAY));
        let out = m.tick(&mut jobs);
        assert!(out.contains(&MaintenanceOutcome::TrashPurgeHeld), "{out:?}");
        assert_eq!(jobs.purges, 1, "no purge on the jump");
        clock.set(at(t0() + 365 * DAY + 12 * HOUR));
        m.tick(&mut jobs);
        assert_eq!(jobs.purges, 1, "still held half a day later");

        // A day later the clock has kept its date: the purge runs.
        clock.set(at(t0() + 366 * DAY + HOUR));
        m.tick(&mut jobs);
        assert_eq!(jobs.purges, 2);
    }

    /// Audit A2-8: the jump is measured against the retention the user set.
    #[test]
    fn a_jump_longer_than_a_short_retention_holds_the_purge() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, clock) = rig(dir.path());
        let mut jobs = FakeJobs {
            trash_days: Some(1),
            ..FakeJobs::default()
        };
        m.tick(&mut jobs);
        assert_eq!(jobs.purges, 1);

        // Two days ahead (a BIOS reset, a resumed VM): everything in a one-day Trash would
        // expire at once.
        clock.set(at(t0() + 2 * DAY));
        let out = m.tick(&mut jobs);
        assert!(out.contains(&MaintenanceOutcome::TrashPurgeHeld), "{out:?}");
        assert_eq!(jobs.purges, 1, "no purge on the jump");

        // The app keeps running (it ticks through the day) and the clock keeps its date: a day
        // after the jump the purge runs.
        clock.set(at(t0() + 2 * DAY + 12 * HOUR));
        m.tick(&mut jobs);
        assert_eq!(jobs.purges, 1, "still held");
        clock.set(at(t0() + 3 * DAY + HOUR));
        let out = m.tick(&mut jobs);
        assert!(
            !out.contains(&MaintenanceOutcome::TrashPurgeHeld),
            "{out:?}"
        );
        assert_eq!(jobs.purges, 2);
    }

    #[test]
    fn a_gap_shorter_than_a_long_retention_is_not_a_jump() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, clock) = rig(dir.path());
        let mut jobs = FakeJobs {
            trash_days: Some(90),
            ..FakeJobs::default()
        };
        m.tick(&mut jobs);
        clock.set(at(t0() + 40 * DAY));
        let out = m.tick(&mut jobs);
        assert!(
            !out.contains(&MaintenanceOutcome::TrashPurgeHeld),
            "{out:?}"
        );
        assert_eq!(jobs.purges, 2, "nothing expires early: the purge runs");
    }

    #[test]
    fn a_month_long_gap_survives_a_restart_as_a_jump_too() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, _clock) = rig(dir.path());
        m.tick(&mut FakeJobs::default());
        drop(m);
        let clock = FixedClock::new(at(t0() + 40 * DAY));
        let mut m = Maintenance::new(dir.path(), Box::new(clock));
        let mut jobs = FakeJobs::default();
        let out = m.tick(&mut jobs);
        assert!(out.contains(&MaintenanceOutcome::TrashPurgeHeld));
        assert_eq!(jobs.purges, 0);
    }

    #[test]
    fn the_purge_runs_on_the_first_tick_and_then_every_six_hours() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, _clock) = rig(dir.path());
        let mut jobs = FakeJobs::default();
        m.tick(&mut jobs);
        assert_eq!(jobs.purges, 1);
    }

    #[test]
    fn backup_and_purge_wait_exactly_six_hours() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, clock) = rig(dir.path());
        let mut jobs = FakeJobs::default();
        m.tick(&mut jobs);

        clock.set(at(t0() + 6 * HOUR - 1));
        assert!(m.tick(&mut jobs).is_empty(), "one second early");
        assert_eq!((jobs.backups.len(), jobs.purges), (1, 1));

        clock.set(at(t0() + 6 * HOUR));
        let out = m.tick(&mut jobs);
        assert_eq!((jobs.backups.len(), jobs.purges), (2, 2), "{out:?}");
        assert_eq!(jobs.backups[1], at(t0() + 6 * HOUR));
        assert_eq!(jobs.checks, 1, "the integrity check is weekly");
    }

    #[test]
    fn blobs_are_swept_daily_to_the_second() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, clock) = rig(dir.path());
        let mut jobs = FakeJobs::default();
        m.tick(&mut jobs);
        assert_eq!(jobs.sweeps, 1);
        clock.set(at(t0() + DAY - 1));
        m.tick(&mut jobs);
        assert_eq!(jobs.sweeps, 1, "one second early");
        clock.set(at(t0() + DAY));
        let out = m.tick(&mut jobs);
        assert_eq!(jobs.sweeps, 2);
        assert!(out.contains(&MaintenanceOutcome::BlobsSwept { count: 0 }));
        assert_eq!(
            MaintenanceOutcome::BlobsSwept { count: 2 }.log_line(),
            "2 unused blob files deleted"
        );
    }

    #[test]
    fn the_integrity_check_runs_weekly_to_the_second() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, clock) = rig(dir.path());
        let mut jobs = FakeJobs::default();
        m.tick(&mut jobs);
        // Tick every 6 h for a week less one second: still one check.
        let mut t = t0();
        while t + 6 * HOUR < t0() + 7 * DAY {
            t += 6 * HOUR;
            clock.set(at(t));
            m.tick(&mut jobs);
        }
        clock.set(at(t0() + 7 * DAY - 1));
        m.tick(&mut jobs);
        assert_eq!(jobs.checks, 1);
        clock.set(at(t0() + 7 * DAY));
        m.tick(&mut jobs);
        assert_eq!(jobs.checks, 2);
    }

    #[test]
    fn a_backup_that_exists_already_is_not_reported_but_counts_as_run() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, clock) = rig(dir.path());
        let mut jobs = FakeJobs {
            backup_result: Some(Ok(BackupResult::NotDue { young: false })),
            ..FakeJobs::default()
        };
        let out = m.tick(&mut jobs);
        assert!(
            !out.iter()
                .any(|o| matches!(o, MaintenanceOutcome::BackupCreated { .. }))
        );
        assert_eq!(m.state().last_backup, Some(t0()));
        clock.set(at(t0() + HOUR));
        m.tick(&mut jobs);
        assert_eq!(jobs.backups.len(), 1);
    }

    #[test]
    fn a_failed_job_is_tried_again_at_the_next_tick() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, clock) = rig(dir.path());
        let mut jobs = FakeJobs {
            backup_result: Some(Err(JobError::other("disk full"))),
            purge_result: Some(Err("locked".into())),
            gc_result: Some(Err("in use".into())),
            integrity_result: Some(Err("busy".into())),
            ..FakeJobs::default()
        };
        let out = m.tick(&mut jobs);
        assert_eq!(
            out,
            [
                MaintenanceOutcome::BackupFailed(JobError::other("disk full")),
                MaintenanceOutcome::TrashPurgeFailed("locked".into()),
                MaintenanceOutcome::BlobSweepFailed("in use".into()),
                MaintenanceOutcome::IntegrityFailed("busy".into()),
            ]
        );
        assert_eq!(
            State {
                last_seen: None,
                ..m.state().clone()
            },
            State::default(),
            "nothing is marked as run"
        );
        assert!(!dir.path().join(STATE_FILE).exists());

        clock.set(at(t0() + 1));
        jobs.backup_result = None;
        jobs.purge_result = None;
        jobs.gc_result = None;
        jobs.integrity_result = None;
        m.tick(&mut jobs);
        assert_eq!(
            (jobs.backups.len(), jobs.purges, jobs.sweeps, jobs.checks),
            (2, 2, 2, 2)
        );
    }

    #[test]
    fn a_failed_backup_or_trash_purge_is_a_danger_toast_naming_the_cause() {
        let danger = |message| Toast {
            kind: ToastKind::Danger,
            message,
        };
        let full = JobError {
            cause: Cause::DiskFull,
            detail: "file system error: no space".into(),
        };
        assert_eq!(
            MaintenanceOutcome::BackupFailed(full).into_toast(),
            Some(danger(ToastMessage::DailyBackupFailed(Cause::DiskFull)))
        );
        assert_eq!(
            MaintenanceOutcome::BackupFailed(JobError::other("x")).into_toast(),
            Some(danger(ToastMessage::DailyBackupFailed(Cause::Other)))
        );
        assert_eq!(
            MaintenanceOutcome::TrashPurgeFailed("x".into()).into_toast(),
            Some(danger(ToastMessage::TrashPurgeFailed))
        );
    }

    #[test]
    fn problems_become_a_danger_toast_and_a_clean_check_does_not() {
        let problems = MaintenanceOutcome::IntegrityProblems(vec!["x".into()]);
        let toast = problems.clone().into_toast().expect("a toast");
        assert_eq!(toast.kind, ToastKind::Danger);
        assert_eq!(toast.message, ToastMessage::LibraryProblem);
        for quiet in [
            MaintenanceOutcome::IntegrityOk,
            MaintenanceOutcome::BackupCreated { pruned: 1 },
            MaintenanceOutcome::BackupFailed(JobError::busy()),
            MaintenanceOutcome::TrashPurged { count: 3 },
            MaintenanceOutcome::BlobsSwept { count: 2 },
            MaintenanceOutcome::BlobSweepFailed("x".into()),
        ] {
            assert_ne!(quiet.log_line(), "");
            assert_eq!(quiet.clone().into_toast(), None, "{quiet:?}");
        }
        assert_eq!(
            MaintenanceOutcome::CrashedLastTime
                .into_toast()
                .unwrap()
                .message,
            ToastMessage::CrashedLastTime
        );
        assert!(problems.log_line().contains("1 problems: x"));
    }

    #[test]
    fn the_state_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, clock) = rig(dir.path());
        let mut jobs = FakeJobs::default();
        m.tick(&mut jobs);
        let saved = State::load(dir.path());
        assert_eq!(
            saved,
            State {
                last_backup: Some(t0()),
                last_purge: Some(t0()),
                last_gc: Some(t0()),
                last_integrity: Some(t0()),
                crash_acknowledged: None,
                last_seen: Some(t0()),
                purge_not_before: None,
                young_library: false,
            }
        );
        assert!(
            fs::read_dir(dir.path()).unwrap().all(|e| !e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".tmp")),
            "no temporary file is left"
        );

        // A new process an hour later: nothing is due.
        clock.set(at(t0() + HOUR));
        let mut again = Maintenance::new(dir.path(), Box::new(clock.clone()));
        assert_eq!(again.tick(&mut jobs), Vec::new());
        assert_eq!(jobs.backups.len(), 1);
        // And at six hours it is.
        clock.set(at(t0() + 6 * HOUR));
        again.tick(&mut jobs);
        assert_eq!(jobs.backups.len(), 2);
    }

    #[test]
    fn a_missing_or_damaged_file_means_everything_is_due() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(State::load(dir.path()), State::default());
        for junk in [
            "",
            "not json",
            "{\"last_backup\": \"soon\"}",
            "42",
            "[\"x\"]",
            "\u{0}\u{0}",
        ] {
            fs::write(dir.path().join(STATE_FILE), junk).unwrap();
            assert_eq!(State::load(dir.path()), State::default(), "{junk:?}");
            let (mut m, _clock) = rig(dir.path());
            let mut jobs = FakeJobs::default();
            m.tick(&mut jobs);
            assert_eq!(jobs.backups.len(), 1, "{junk:?}");
            // The damaged file was replaced by a good one.
            assert_eq!(State::load(dir.path()).last_backup, Some(t0()));
        }
    }

    #[test]
    fn unknown_and_missing_fields_are_tolerated() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(STATE_FILE),
            r#"{"last_backup": 5, "from_a_newer_version": true}"#,
        )
        .unwrap();
        let state = State::load(dir.path());
        assert_eq!(state.last_backup, Some(5));
        assert_eq!(state.last_purge, None);
    }

    #[test]
    fn a_clock_set_back_does_not_stall_the_jobs() {
        assert!(is_due(Some(1000), 999, INTERVAL));
        assert!(!is_due(Some(1000), 1000, INTERVAL));
        assert!(is_due(None, 0, INTERVAL));
        let six = i64::try_from(INTERVAL.as_secs()).unwrap();
        assert!(!is_due(Some(0), six - 1, INTERVAL));
        assert!(is_due(Some(0), six, INTERVAL));
        assert!(!is_due(Some(i64::MIN), i64::MIN, INTERVAL));
        assert!(is_due(Some(i64::MIN), i64::MAX, INTERVAL), "no overflow");
    }

    #[test]
    fn a_new_crash_report_is_announced_once() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, clock) = rig(dir.path());
        let mut jobs = FakeJobs::default();
        assert!(
            !m.tick(&mut jobs)
                .contains(&MaintenanceOutcome::CrashedLastTime)
        );

        // The app died; the next start finds the report.
        let report = crash::Report {
            message: "boom".into(),
            location: None,
            thread: None,
            backtrace: String::new(),
        };
        let died = clock.now().to_zoned(TimeZone::UTC);
        crash::write_report(dir.path(), &died, &report).unwrap();
        clock.set(at(t0() + 10 * HOUR));
        let mut next = Maintenance::new(dir.path(), Box::new(clock.clone()));
        assert_eq!(next.tick(&mut jobs)[0], MaintenanceOutcome::CrashedLastTime);
        assert_eq!(
            next.state().crash_acknowledged.as_deref(),
            Some("crash-2026-10-18-090000.txt")
        );

        // Not again, in this process or the next.
        clock.set(at(t0() + 20 * HOUR));
        assert!(
            !next
                .tick(&mut jobs)
                .contains(&MaintenanceOutcome::CrashedLastTime)
        );
        let mut third = Maintenance::new(dir.path(), Box::new(clock.clone()));
        assert!(
            !third
                .tick(&mut jobs)
                .contains(&MaintenanceOutcome::CrashedLastTime)
        );

        // A later crash is a new one.
        let later = at(t0() + 21 * HOUR).to_zoned(TimeZone::UTC);
        crash::write_report(dir.path(), &later, &report).unwrap();
        let mut fourth = Maintenance::new(dir.path(), Box::new(clock.clone()));
        assert!(
            fourth
                .tick(&mut jobs)
                .contains(&MaintenanceOutcome::CrashedLastTime)
        );
    }

    #[test]
    fn a_report_written_while_running_is_announced_on_the_next_tick_once() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, clock) = rig(dir.path());
        let mut jobs = FakeJobs::default();
        m.tick(&mut jobs);
        let report = crash::Report {
            message: "worker".into(),
            location: None,
            thread: None,
            backtrace: String::new(),
        };
        crash::write_report(dir.path(), &clock.now().to_zoned(TimeZone::UTC), &report).unwrap();
        clock.set(at(t0() + 6 * HOUR));
        assert!(
            m.tick(&mut jobs)
                .contains(&MaintenanceOutcome::CrashedLastTime),
            "a worker thread's panic is told about while the app still runs"
        );
        clock.set(at(t0() + 7 * HOUR));
        assert!(
            !m.tick(&mut jobs)
                .contains(&MaintenanceOutcome::CrashedLastTime),
            "and only once"
        );
    }

    const MINUTE: i64 = 60;

    #[test]
    fn a_young_library_is_backed_up_half_an_hour_after_the_first_time_also_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, clock) = rig(dir.path());
        let mut jobs = FakeJobs {
            backup_result: Some(Ok(BackupResult::NotDue { young: true })),
            ..FakeJobs::default()
        };
        // The first tick comes two seconds after the timers start, the polls every five minutes.
        clock.set(at(t0() + 2));
        m.tick(&mut jobs);
        for poll in 1..=6 {
            clock.set(at(t0() + poll * 5 * MINUTE));
            m.backup_tick(&mut jobs);
        }
        assert_eq!(jobs.backups.len(), 1, "two seconds early");
        clock.set(at(t0() + 35 * MINUTE));
        m.backup_tick(&mut jobs);
        assert_eq!(jobs.backups.len(), 2);
        assert_eq!(jobs.purges, 1, "only the backup is asked for");

        let mut again = Maintenance::new(dir.path(), Box::new(clock.clone()));
        clock.set(at(t0() + 50 * MINUTE));
        again.tick(&mut jobs);
        assert_eq!(jobs.backups.len(), 2);
        clock.set(at(t0() + 65 * MINUTE));
        jobs.backup_result = Some(Ok(BackupResult::NotDue { young: false }));
        again.backup_tick(&mut jobs);
        assert_eq!(jobs.backups.len(), 3);
        // Grown up: six hours from here.
        clock.set(at(t0() + 65 * MINUTE + 6 * HOUR - 1));
        again.backup_tick(&mut jobs);
        assert_eq!(jobs.backups.len(), 3);
        clock.set(at(t0() + 65 * MINUTE + 6 * HOUR));
        again.backup_tick(&mut jobs);
        assert_eq!(jobs.backups.len(), 4);
    }

    #[test]
    fn a_backup_and_a_purge_are_every_six_hours_though_the_first_run_started_late() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, clock) = rig(dir.path());
        let mut jobs = FakeJobs::default();
        clock.set(at(t0() + 2));
        m.tick(&mut jobs);
        // The host's timers start together: the first run is late by two seconds.
        for turn in 1..=4 {
            let every = i64::try_from(TICK_EVERY.as_secs()).unwrap();
            clock.set(at(t0() + turn * every));
            m.tick(&mut jobs);
        }
        assert_eq!((jobs.backups.len(), jobs.purges), (5, 5), "none is skipped");
    }

    #[test]
    fn a_failed_backup_is_told_once_and_left_to_the_next_tick() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, clock) = rig(dir.path());
        let mut jobs = FakeJobs {
            backup_result: Some(Err(JobError::other("disk full"))),
            ..FakeJobs::default()
        };
        assert_eq!(m.backup_tick(&mut jobs).len(), 1);
        clock.set(at(t0() + 5 * MINUTE));
        assert_eq!(m.backup_tick(&mut jobs), []);
        assert_eq!(jobs.backups.len(), 1);
        m.tick(&mut jobs);
        assert_eq!(jobs.backups.len(), 2);
    }

    #[test]
    fn a_poll_behind_another_archive_says_nothing_and_comes_again() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, _clock) = rig(dir.path());
        let mut jobs = FakeJobs {
            backup_result: Some(Err(JobError::busy())),
            ..FakeJobs::default()
        };
        assert_eq!(m.backup_tick(&mut jobs), []);
        m.tick(&mut jobs);
        jobs.backup_result = None;
        assert_eq!(
            m.backup_tick(&mut jobs),
            [MaintenanceOutcome::BackupCreated { pruned: 0 }]
        );
    }
}
