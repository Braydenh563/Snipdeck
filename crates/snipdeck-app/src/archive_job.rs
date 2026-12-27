//! Writing archives off the UI thread: the daily backup, "Back up now", "Export library" and the
//! salvage copy of "Rebuild from backup". Compressing and encrypting a large library takes long
//! enough to freeze the windows, so the work is a [`ArchiveJob`] (no controller, no main store:
//! it opens its own read-only view of the database, [`Store::open_reader`], and reads one
//! consistent moment of it), and the controller applies the outcome on the UI thread
//! (`Controller::finish_archive`).
//!
//! Slint-free except for the hand-back. [`Offload`] says where `run` happens, as for
//! [`crate::master_job`]: [`Inline`] on the calling thread (tests), [`Threads`] on a worker.
//! A library with no folder (the in-memory demo) never builds a job: the controller writes from
//! the store it holds, in place.
//!
//! The one job that writes the library is [`ArchiveOp::Apply`] (an import, a restore, the
//! restore half of a rebuild; audit A3-2): it opens a second writer ([`Store::open_writer`])
//! and commits everything in one transaction, while the controller's own store refuses writes
//! (`Store::pause_writes`) from before the job is handed out until its outcome is applied.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    rc::Rc,
};

use jiff::{Zoned, civil::Date};
use snipdeck_core::Timestamp;
use snipdeck_core::{BoardId, ItemId, ListId};
use snipdeck_portable::{
    BoardLayout, Decoded, ExportOptions, ImportOptions, KeySource, Known, Library, MergeStrategy,
    SensitivePolicy,
    backup::{self, BackupOutcome},
    export_to_path,
};
use snipdeck_store::{BoardRepo, ItemRepo, ListRepo, Store, Trashable, crypto::DataKey};

use crate::{controller::ImportSource, failure::Cause, maintenance::JobError};

/// What a job writes.
#[derive(Debug)]
pub(crate) enum Work {
    /// Today's backup in `folder`, pruned to `keep` daily files (and the weekly and monthly
    /// copies); or, when `manual`, a backup file of its own.
    Backup {
        folder: PathBuf,
        now: Zoned,
        keep: usize,
        /// "Back up now": a file of its own instead of today's.
        manual: bool,
        /// Also copy the file written into this folder, pruned to `keep` (the Store build's
        /// `Documents\Snipdeck backups`, `store_data`).
        copy_to: Option<PathBuf>,
    },
    /// The whole library as one `.snipdeck` file at `path` (its folder is made first).
    Export { path: PathBuf, now: Timestamp },
    /// Everything a rebuild reads: the backup is read and checked (no library involved), the
    /// salvage copy of the damaged library is written at `salvage` and read back.
    Rebuild {
        backup: PathBuf,
        salvage: PathBuf,
        now: Timestamp,
    },
    /// Reads and checks an import or a restore (no library involved) and the duplicate set of
    /// the snapshot, for the UI thread to preview or apply.
    Decode {
        source: ImportSource,
        layout: BoardLayout,
        now: Timestamp,
    },
    /// Reads the duplicate set again for what [`Work::Decode`] read, when the library changed
    /// meanwhile (`None` once taken).
    Reread(Option<Box<Decoded<'static>>>),
    /// Writes what was read into the library; what to write travels in [`Source::Apply`].
    Apply,
    /// The weekly integrity check.
    Check,
}

/// Which step a job is, so the controller knows what to apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveOp {
    /// The scheduled daily backup.
    DailyBackup,
    /// "Back up now".
    BackupNow,
    /// "Export library".
    Export,
    /// The salvage copy of "Rebuild from backup".
    Salvage,
    /// Reading an import or a restore source.
    Decode,
    /// Writing what was read (an import, a restore, a rebuild) into the library.
    Apply,
    /// The weekly integrity check. It is not the user's archive step: it takes no slot and the
    /// backup and export buttons stay usable.
    Check,
}

/// What a finished job made.
#[allow(
    clippy::large_enum_variant,
    reason = "one value per finished job; boxing would only add a hop"
)]
#[derive(Debug)]
pub enum Made {
    /// A backup: what [`backup::run_if_due`] did.
    Backup(BackupOutcome),
    /// A file at the job's path, and what went into it (items left out are named in it).
    File(Box<snipdeck_portable::ExportReport>),
    /// What a rebuild will apply: the backup and the salvage, read.
    Rebuilt(Box<Prepared>),
    /// A decoded source, or why it could not be read.
    Decoded(Box<Result<Ready, snipdeck_portable::Error>>),
    /// What an apply wrote.
    Applied(Box<Wrote>),
    /// What the integrity check found (empty when healthy).
    Checked(Vec<String>),
}

/// What an apply wrote.
#[derive(Debug)]
pub struct Wrote {
    /// The report of the main source.
    pub report: snipdeck_portable::ImportReport,
    /// How many items the extra source (a rebuild's salvage) added; `None`: there was none, or
    /// it could not be written.
    pub recovered: Option<usize>,
    /// What the main source added, for its undo step (asked for, and something was added).
    pub made: Option<WroteThings>,
}

/// What an import added, read on the worker before and after the write, so the UI thread
/// does not read the whole library twice.
#[derive(Debug)]
pub struct WroteThings {
    /// Each new thing at its top level: a new board (its lists and items go with it), a new
    /// list on an old board, a new item in an old list.
    pub top: Vec<Trashable>,
    /// Every new list and item, wherever it sits, so Undo removes only those and not what is
    /// put in the new lists later (M4).
    pub parts: Vec<Trashable>,
}

/// A rebuild's two sources, read on the worker.
#[derive(Debug)]
pub struct Prepared {
    /// The backup, or why it cannot be read (the rebuild then touches nothing).
    pub(crate) backup: Result<Decoded<'static>, snipdeck_portable::Error>,
    /// What the damaged library could still give up (`None`: nothing could be salvaged).
    pub(crate) salvage: Option<Decoded<'static>>,
}

/// A decoded import and the duplicate set of the snapshot it was read beside.
#[derive(Debug)]
pub struct Ready {
    pub(crate) decoded: Decoded<'static>,
    pub(crate) known: Known,
}

/// Where a job reads the library from.
#[derive(Debug)]
pub(crate) enum Source {
    /// A read-only view whose snapshot began when the step did (on the UI thread, so what is
    /// written is the library as it was then, whatever is edited while the worker runs).
    Reader(Box<Store>),
    /// The view could not be made: the job fails with this.
    Failed(JobError),
    /// A library with no folder: the controller writes from its own store, in place.
    InPlace,
    /// Not a read: what an [`ArchiveOp::Apply`] job writes, and where.
    Apply(Box<Applying>),
}

/// What an apply job writes into the library in `folder`.
pub(crate) struct Applying {
    /// The data folder of the open library.
    pub(crate) folder: PathBuf,
    /// A copy of the library's unlocked key, so sensitive items are stored as they would be
    /// through the main store.
    pub(crate) key: Option<DataKey>,
    /// The source: all of it is written in one transaction, or none.
    pub(crate) main: Decoded<'static>,
    /// The duplicate set read beside `main`, when nothing was written since.
    pub(crate) known: Option<Known>,
    /// A second source written after `main` in a transaction of its own (a rebuild's salvage):
    /// if it fails, `main` stays and nothing of this one does.
    pub(crate) extra: Option<Decoded<'static>>,
    /// Work out what `main` added (`Wrote::made`).
    pub(crate) track: bool,
}

impl std::fmt::Debug for Applying {
    /// No content and no key material.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Applying")
            .field("folder", &self.folder)
            .finish_non_exhaustive()
    }
}

impl Applying {
    /// Writes through a second writer on the library's database. The caller's own store must
    /// refuse writes meanwhile (`Store::pause_writes`).
    fn run(self) -> Result<Made, JobError> {
        let mut store = Store::open_writer(&self.folder, self.key).map_err(|e| JobError {
            cause: Cause::of_store(&e),
            detail: e.to_string(),
        })?;
        apply_to(
            &mut store,
            self.main,
            self.known.as_ref(),
            self.extra,
            self.track,
        )
    }
}

/// Writes `main` into `lib` in one transaction (an error leaves `lib` as it was), then `extra`
/// in another, whose failure is not one of the step. With `track`, also what `main` added:
/// nothing else writes to the library meanwhile (its owner refuses writes), so the
/// difference between the two readings is the import's.
pub(crate) fn apply_to<L: Library>(
    lib: &mut L,
    main: Decoded<'static>,
    known: Option<&Known>,
    extra: Option<Decoded<'static>>,
    track: bool,
) -> Result<Made, JobError> {
    let before = if track { live_things(lib).ok() } else { None };
    let report = main.apply(lib, known).map_err(|e| failure(&e))?;
    let made = before.and_then(|before| {
        let after = live_things(lib).ok()?;
        let top = after.made_since(&before);
        (!top.is_empty()).then(|| WroteThings {
            top,
            parts: after.new_parts(&before),
        })
    });
    let recovered = extra
        .and_then(|decoded| decoded.apply(lib, None).ok())
        .map(|r| r.items_added);
    Ok(Made::Applied(Box::new(Wrote {
        report,
        recovered,
        made,
    })))
}

/// The live boards, lists (with their board) and items (with their list), to tell afterwards
/// what an import made.
struct LiveThings {
    boards: HashSet<BoardId>,
    lists: HashMap<ListId, BoardId>,
    items: Vec<(ItemId, ListId)>,
}

fn live_things<S: BoardRepo + ListRepo + ItemRepo>(
    store: &S,
) -> snipdeck_store::Result<LiveThings> {
    let mut lists = HashMap::new();
    let mut boards = HashSet::new();
    for board in store.boards()? {
        for list in store.lists(board.id)? {
            lists.insert(list.id, board.id);
        }
        boards.insert(board.id);
    }
    let items = store
        .all_items()?
        .iter()
        .map(|i| (i.id, i.list_id))
        .collect();
    Ok(LiveThings {
        boards,
        lists,
        items,
    })
}

impl LiveThings {
    /// Every list and item here that `before` did not have, wherever it sits.
    fn new_parts(&self, before: &Self) -> Vec<Trashable> {
        let old: HashSet<ItemId> = before.items.iter().map(|(i, _)| *i).collect();
        let mut parts: Vec<Trashable> = self
            .lists
            .keys()
            .filter(|l| !before.lists.contains_key(l))
            .map(|l| Trashable::List(*l))
            .collect();
        parts.extend(
            self.items
                .iter()
                .filter(|(i, _)| !old.contains(i))
                .map(|(i, _)| Trashable::Item(*i)),
        );
        parts
    }

    /// What is here and not in `before`, each at its top level: a new board (its lists and
    /// items go with it), a new list on an old board, a new item in an old list.
    fn made_since(&self, before: &Self) -> Vec<Trashable> {
        let mut made: Vec<Trashable> = self
            .boards
            .iter()
            .filter(|b| !before.boards.contains(b))
            .map(|b| Trashable::Board(*b))
            .collect();
        made.extend(
            self.lists
                .iter()
                .filter(|(l, b)| !before.lists.contains_key(l) && before.boards.contains(b))
                .map(|(l, _)| Trashable::List(*l)),
        );
        let old: HashSet<ItemId> = before.items.iter().map(|(i, _)| *i).collect();
        made.extend(
            self.items
                .iter()
                .filter(|(i, l)| !old.contains(i) && before.lists.contains_key(l))
                .map(|(i, _)| Trashable::Item(*i)),
        );
        made
    }
}

impl Source {
    /// A snapshot reader on the data folder `folder` (`None`: no folder).
    pub(crate) fn open(folder: Option<&Path>, key: Option<DataKey>) -> Self {
        let Some(folder) = folder else {
            return Self::InPlace;
        };
        match Store::open_reader(folder, key)
            .and_then(|reader| reader.begin_snapshot().map(|()| reader))
        {
            Ok(reader) => Self::Reader(Box::new(reader)),
            Err(e) => Self::Failed(JobError {
                cause: Cause::of_store(&e),
                detail: e.to_string(),
            }),
        }
    }
}

/// The slow half of one archive step. `Send`.
#[derive(Debug)]
pub struct ArchiveJob {
    pub(crate) op: ArchiveOp,
    pub(crate) work: Work,
    /// Another job to offload beside this one: a scheduler tick hands out one value, and
    /// [`crate::maintenance::spawn_backup`] starts both.
    pub(crate) also: Option<Box<ArchiveJob>>,
    pub(crate) source: Source,
    /// Keys to read a backup with beside the library's own (`Controller::backup_keys`).
    pub(crate) backup_keys: Vec<DataKey>,
}

/// What a job came to. `Send`.
#[derive(Debug)]
pub struct ArchiveDone {
    pub(crate) op: ArchiveOp,
    pub(crate) made: Result<Made, JobError>,
}

impl ArchiveDone {
    /// The step this is the outcome of.
    #[must_use]
    pub const fn op(&self) -> ArchiveOp {
        self.op
    }

    /// A step that could not run at all (no thread, or the work panicked).
    #[must_use]
    pub fn failed(op: ArchiveOp) -> Self {
        Self {
            op,
            made: Err(JobError::other("the archive worker stopped")),
        }
    }
}

/// How a worker reads a source: encrypted items open with the library's key. A source whose
/// boards keep their own layout is a restore or a rebuild: it is matched item for item
/// (`MergeStrategy::Restore`) so same-text items, tags, empty lists and use counts survive.
/// Any other import skips content duplicates. `older` are the library's earlier data keys
/// (`Library::older_keys`): a backup made before a password change opens with one of them.
fn read_options<'a, L: Library>(
    lib: &'a L,
    older: &'a [DataKey],
    layout: BoardLayout,
) -> ImportOptions<'a> {
    ImportOptions {
        merge: if layout == BoardLayout::KeepBoards {
            MergeStrategy::Restore
        } else {
            MergeStrategy::SkipDuplicates
        },
        layout,
        key: lib.data_key().map_or(KeySource::None, KeySource::Given),
        older_keys: older,
        ..ImportOptions::default()
    }
}

fn failure(e: &snipdeck_portable::Error) -> JobError {
    JobError {
        cause: Cause::of_portable(e),
        detail: e.to_string(),
    }
}

impl ArchiveJob {
    /// Does the work on its own read-only view of the library: one snapshot, so what is written
    /// is the library as it was when the step began.
    #[must_use]
    pub fn run(mut self) -> ArchiveDone {
        let op = self.op;
        let made = match std::mem::replace(&mut self.source, Source::InPlace) {
            // A check of the database itself, not a read of its content.
            Source::Reader(reader) if matches!(self.work, Work::Check) => reader
                .check_integrity()
                .map(Made::Checked)
                .map_err(|e| JobError::other(e.to_string())),
            Source::Reader(reader) => self.run_on(reader.as_ref()),
            Source::Failed(e) => Err(e),
            Source::InPlace => Err(JobError::other("no data folder to read")),
            Source::Apply(applying) => applying.run(),
        };
        ArchiveDone { op, made }
    }

    /// Does the work reading from `lib`: the store the controller holds, for a library with no
    /// folder.
    pub(crate) fn run_on<L: Library>(&mut self, lib: &L) -> Result<Made, JobError> {
        let options = ExportOptions {
            sensitive: lib
                .data_key()
                .map_or(SensitivePolicy::Skip, SensitivePolicy::Encrypt),
            // The whole library: its unused tags come back with a restore too.
            every_tag: true,
            ..ExportOptions::default()
        };
        let mut older = lib.older_keys();
        older.append(&mut self.backup_keys);
        if let Work::Reread(decoded) = &mut self.work {
            let decoded = *decoded
                .take()
                .ok_or_else(|| JobError::other("nothing to read again"))?;
            let ready = decoded.known_of(lib).map(|known| Ready { decoded, known });
            return Ok(Made::Decoded(Box::new(ready)));
        }
        match &self.work {
            Work::Decode {
                source,
                layout,
                now,
            } => {
                let options = read_options(lib, &older, *layout);
                let ready = source.decode(*now, &options).and_then(|decoded| {
                    decoded.known_of(lib).map(|known| Ready { decoded, known })
                });
                return Ok(Made::Decoded(Box::new(ready)));
            }
            Work::Rebuild {
                backup,
                salvage,
                now,
            } => {
                let read = |file: &Path| {
                    ImportSource::Snipdeck(file.to_path_buf())
                        .decode(*now, &read_options(lib, &older, BoardLayout::KeepBoards))
                };
                let backup = read(backup);
                // An unreadable backup ends the rebuild before it starts: no copy is needed.
                let salvaged = backup.is_ok().then(|| {
                    export_to_path(lib, *now, &options, salvage)
                        .and_then(|_| read(salvage))
                        .ok()
                });
                return Ok(Made::Rebuilt(Box::new(Prepared {
                    backup,
                    salvage: salvaged.flatten(),
                })));
            }
            _ => {}
        }
        match &self.work {
            Work::Backup {
                folder,
                now,
                keep,
                manual,
                copy_to,
            } => {
                let outcome = if *manual {
                    backup::run_manual(lib, folder, now, lib.data_key())
                } else {
                    backup::run_if_due(lib, folder, now, *keep, lib.data_key())
                }
                .map_err(|e| failure(&e))?;
                if let Some(out) = copy_to {
                    copy_backup(&outcome, folder, out, *keep, now.date());
                }
                Ok(Made::Backup(outcome))
            }
            Work::Decode { .. }
            | Work::Reread(_)
            | Work::Rebuild { .. }
            | Work::Apply
            | Work::Check => Err(JobError::other("not an archive step")),
            Work::Export { path, now } => {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| JobError {
                        cause: Cause::of_io(&e),
                        detail: e.to_string(),
                    })?;
                }
                let report = export_to_path(lib, *now, &options, path).map_err(|e| failure(&e))?;
                Ok(Made::File(Box::new(report)))
            }
        }
    }

    /// The step this job is.
    #[must_use]
    pub const fn op(&self) -> ArchiveOp {
        self.op
    }

    /// The path a salvage or export job writes, if it is one.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        match &self.work {
            Work::Export { path, .. } => Some(path),
            Work::Rebuild { salvage, .. } => Some(salvage),
            Work::Backup { .. }
            | Work::Decode { .. }
            | Work::Reread(_)
            | Work::Apply
            | Work::Check => None,
        }
    }
}

/// What to do with a job's outcome, on the UI thread.
pub type Finish = Box<dyn FnOnce(ArchiveDone)>;

/// Where a job's slow half runs.
pub trait Offload {
    /// Runs `job`, then calls `finish` with its outcome on the UI thread.
    fn run(&self, job: ArchiveJob, finish: Finish);

    /// Whether work runs on another thread (so a caller may start slow reads without freezing
    /// the window); false where `run` finishes before it returns.
    fn threaded(&self) -> bool {
        false
    }
}

thread_local! {
    static OFFLOAD: RefCell<Rc<dyn Offload>> = RefCell::new(Rc::new(Inline));
    static WAITING: RefCell<HashMap<u64, Finish>> = RefCell::new(HashMap::new());
    static NEXT_TICKET: RefCell<u64> = const { RefCell::new(0) };
}

/// Uses `offload` for the archive jobs of this (UI) thread. The app calls this once with
/// [`Threads`]; a test may hold the jobs to look at the windows meanwhile.
pub fn set_offload(offload: Rc<dyn Offload>) {
    OFFLOAD.with(|o| *o.borrow_mut() = offload);
}

/// Where a job on this thread runs.
#[must_use]
pub fn offload() -> Rc<dyn Offload> {
    OFFLOAD.with(|o| Rc::clone(&o.borrow()))
}

/// Runs the job on the calling thread, so the step is done when `run` returns.
#[derive(Debug, Clone, Copy, Default)]
pub struct Inline;

impl Offload for Inline {
    fn run(&self, job: ArchiveJob, finish: Finish) {
        finish(guarded(job));
    }
}

fn deliver(ticket: u64, done: ArchiveDone) {
    if let Some(finish) = WAITING.with(|w| w.borrow_mut().remove(&ticket)) {
        finish(done);
    }
}

/// Runs the job on a worker thread and hands the outcome to the Slint event loop, which calls
/// `finish`. Must be used from the UI thread.
#[derive(Debug, Clone, Copy, Default)]
pub struct Threads;

impl Offload for Threads {
    fn threaded(&self) -> bool {
        true
    }

    fn run(&self, job: ArchiveJob, finish: Finish) {
        let ticket = NEXT_TICKET.with(|n| {
            let mut n = n.borrow_mut();
            *n += 1;
            *n
        });
        WAITING.with(|w| w.borrow_mut().insert(ticket, finish));
        let op = job.op;
        let spawned = std::thread::Builder::new()
            .name("snipdeck-archive".to_owned())
            .spawn(move || {
                let done = guarded(job);
                // The event loop being gone means the app is closing; nobody to tell.
                let _ = slint::invoke_from_event_loop(move || deliver(ticket, done));
            });
        if spawned.is_err() {
            deliver(ticket, ArchiveDone::failed(op));
        }
    }
}

/// Runs `job`; a panic becomes a failed outcome, so the controller is never left busy for ever.
fn guarded(job: ArchiveJob) -> ArchiveDone {
    guard(job.op, || job.run())
}

/// Runs `work`; a panic is logged with its message and becomes a failed outcome of `op`.
pub(crate) fn guard(op: ArchiveOp, work: impl FnOnce() -> ArchiveDone) -> ArchiveDone {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|payload| {
        let what = payload
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "(no message)".to_owned());
        crate::trace!("archive worker panicked ({op:?}): {what}");
        ArchiveDone::failed(op)
    })
}

/// Copies the file a backup run wrote to `out`; a run that wrote none copies nothing. The backup is
/// made by then, so a copy that fails is logged and is not a failed backup.
fn copy_backup(outcome: &BackupOutcome, folder: &Path, out: &Path, keep: usize, today: Date) {
    let BackupOutcome::Created {
        path, prune_held, ..
    } = outcome
    else {
        return;
    };
    // Today's daily file goes over its earlier copy, so the files set aside today go first, one
    // that could not be copied last time included.
    let made = path
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(backup::parse_name);
    let aside = backup::list_backups(folder)
        .unwrap_or_default()
        .into_iter()
        .filter(|f| f.kept && f.date == today)
        .filter(|f| {
            made.as_ref()
                .is_some_and(|m| m.time.is_none() && m.owner == f.owner)
        })
        .map(|f| f.path)
        .filter(|f| f.file_name().is_none_or(|n| !out.join(n).exists()));
    let keep = if *prune_held { usize::MAX } else { keep };
    for file in aside.chain([path.clone()]) {
        if let Err(e) =
            crate::store_data::copy_out(&crate::store_data::RealFs, &file, out, keep, today)
        {
            crate::trace!("backup copy to {}: {e}", out.display());
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panicking_worker_becomes_a_failed_outcome_of_its_step() {
        for done in [
            guard(ArchiveOp::Export, || panic!("boom")),
            guard(ArchiveOp::Export, || panic!("{}", String::from("boom"))),
            guard(ArchiveOp::Export, || std::panic::panic_any(7_u8)),
        ] {
            assert_eq!(done.op(), ArchiveOp::Export);
            assert!(done.made.is_err());
        }
        let fine = guard(ArchiveOp::BackupNow, || ArchiveDone {
            op: ArchiveOp::BackupNow,
            made: Ok(Made::File(Box::default())),
        });
        assert!(fine.made.is_ok(), "no panic, no change");
    }
}
