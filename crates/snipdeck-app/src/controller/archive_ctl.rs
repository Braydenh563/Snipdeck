//! The controller's half of the archive jobs ([`crate::archive_job`]): "Back up now", the daily
//! backup, "Export library" and the salvage copy of "Rebuild from backup". `begin_*` checks and
//! gathers what the job needs (fast, on the UI thread) and hands back the job; the host runs it
//! on a worker and calls [`Controller::finish_archive`] with the outcome, which raises the toast
//! and applies it (fast, on the UI thread). One archive runs at a time: a second request while
//! one is going is refused.
//!
//! An import, a restore and a rebuild end in a second job, [`ArchiveOp::Apply`], which writes
//! the library on the worker (`begin_apply`): the library's own store refuses writes until its
//! outcome is applied.
//!
//! A library with no folder (the in-memory demo) has nothing for a worker to open, so the job is
//! run in place on the store the controller holds and the step is finished at once
//! ([`Begun::Finished`]).

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

use jiff::{Zoned, tz::TimeZone};
use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};
use snipdeck_portable::{
    Decoded, Known,
    backup::{self, BackupOutcome},
};
use snipdeck_store::Store;

use super::{
    Controller, Toast, ToastKind, ToastMessage,
    lock_ctl::{BackupKey, LeftOut},
    settings_ctl::{Carry, danger, export_path},
};
use crate::{
    archive_job::{self, Applying, ArchiveDone, ArchiveJob, ArchiveOp, Made, Source, Work},
    host::ClipboardText,
    maintenance::JobError,
};

/// What a finished archive step came to, for the caller that started it.
#[derive(Debug)]
pub enum ArchiveEnd {
    /// The daily backup: what it did, or why it could not.
    Daily(Result<BackupOutcome, JobError>),
    /// "Back up now": whether it worked.
    BackupNow(bool),
    /// "Export library": the file written.
    Exported(Option<PathBuf>),
    /// "Rebuild from backup": whether it worked.
    Rebuilt(bool),
    /// An import or restore preview: what it would do, or why the source cannot be read.
    ImportPreview(Result<super::ImportPreview, super::ImportProblem>),
    /// An import or a restore: whether it worked.
    Imported(bool),
    /// The step needs another pass on a worker (a rebuild whose library changed while it was
    /// being copied): run this job, then finish it the same way.
    Again(ArchiveJob),
    /// An outcome for a step that is not running (a stale one): nothing to do.
    Ignored,
}

/// What `begin_*` came to.
#[derive(Debug)]
pub enum Begun {
    /// Nothing started (another archive is running, or the library is locked: the toast says
    /// so).
    Refused,
    /// Done in place, with nothing for a worker to do.
    Finished(ArchiveEnd),
    /// Run this on a worker and give its outcome to [`Controller::finish_archive`].
    Job(ArchiveJob),
}

/// What a running rebuild needs when its salvage copy is written.
pub(super) struct Rebuild {
    pub(super) data_dir: PathBuf,
    pub(super) backup_file: PathBuf,
    pub(super) salvage: PathBuf,
    pub(super) carry: Option<Carry>,
    /// How the backup's own key opens.
    pub(super) key: BackupKey,
    /// The library's change counter when the worker's snapshot was taken: if it has moved by the
    /// time the swap runs, the salvage lacks what was written since.
    pub(super) counter: u64,
    /// How many times the copy was cut again because the library changed meanwhile.
    pub(super) attempt: u8,
}

/// What the controller keeps about the running step beyond the job itself.
pub(super) enum Context {
    None,
    /// The target of an export, for the toast and the caller.
    Export(PathBuf),
    Rebuild(Box<Rebuild>),
    /// An import, a restore or a preview of one.
    Import(Box<ImportRun>),
    /// What is being written into the library by a worker, and what follows it.
    Apply(Box<Applied>),
}

/// What the write of an [`ArchiveOp::Apply`] job is for: what the UI thread does once it is in
/// (or has failed).
pub(super) enum Applied {
    /// An import or a restore.
    Import {
        /// "Restore" (its own toast) rather than "Import…".
        restoring: bool,
        /// The backup's sensitive items that stay out (a restore).
        left_out: Option<LeftOut>,
    },
    /// The restore half of a rebuild: the fresh database is open and the damaged library set
    /// aside; a failure puts the original back.
    Rebuild(super::settings_ctl::Swapping),
}

/// What an import step is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ImportPurpose {
    /// Count what would come in; write nothing.
    Preview,
    /// "Import...": write it on one new board.
    Apply,
    /// "Restore": write the backup's own boards.
    Restore,
}

/// What a running import step needs when its source has been read.
pub(super) struct ImportRun {
    pub(super) source: super::ImportSource,
    pub(super) purpose: ImportPurpose,
    /// How the backup's own key opens (a restore or its preview; an import has none).
    pub(super) key: Option<BackupKey>,
    /// The library's change counter when the snapshot was taken (see [`Rebuild::counter`]).
    pub(super) counter: u64,
    /// The duplicate set was read a second time, the library having changed under the first.
    pub(super) reread: bool,
}

/// The number a window uses for a running archive step: 1 a backup (the daily one or "Back up now"), 2 an export,
/// 3 the salvage copy of a rebuild, the reading of an import or restore source, or the write
/// that follows either.
#[must_use]
pub const fn busy_op_of(op: ArchiveOp) -> i32 {
    match op {
        ArchiveOp::DailyBackup | ArchiveOp::BackupNow => 1,
        ArchiveOp::Export => 2,
        ArchiveOp::Salvage | ArchiveOp::Decode | ArchiveOp::Apply => 3,
        ArchiveOp::Check => 0,
    }
}

/// The archive step running now, if any.
#[derive(Default)]
pub(super) struct ArchiveState {
    running: Option<(ArchiveOp, Context)>,
    /// A worker is checking the library ([`Controller::begin_integrity_check`]).
    checking: bool,
    /// Whether an import (not a restore) installs the triggers its file carries. Off unless the
    /// user turned it on in the preview: a trigger types text into other programs.
    pub(super) install_triggers: bool,
}

impl ArchiveState {
    pub(super) const fn is_checking(&self) -> bool {
        self.checking
    }

    pub(super) const fn is_running(&self) -> bool {
        self.running.is_some()
    }
}

impl<C, K, T> Controller<Store, C, K, T>
where
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    /// Whether an archive is being written. The windows keep their backup and export buttons off
    /// meanwhile.
    #[must_use]
    pub fn archive_busy(&self) -> bool {
        self.archive.running.is_some()
    }

    /// Which job runs now, as the windows number it so the button that started it can show it is working:
    /// 0 none, 1 a backup, 2 an export, 3 a rebuild or an import reading its source (see `busy_op_of`).
    #[must_use]
    pub fn archive_busy_op(&self) -> i32 {
        self.archive
            .running
            .as_ref()
            .map_or(0, |(op, _)| busy_op_of(*op))
    }

    /// Whether a new archive step must not start now: one is running (the toast says so) or the
    /// library is locked (`copy_blocked_by_lock` raises its own toast).
    pub(super) fn refuse_archive(&mut self) -> bool {
        if self.archive_busy() {
            self.show_toast(Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::ArchiveBusy,
            });
            return true;
        }
        self.copy_blocked_by_lock()
    }

    /// The app is quitting with an export or a rebuild's salvage still being written: removes the
    /// half-written `<name>.part` it would leave in the user's folder (best effort; a file the
    /// worker still holds open stays until it is closed). Only the file of the step this
    /// controller started is touched, never another `.part`.
    pub fn abandon_unfinished_archive(&mut self) {
        let path = match &self.archive.running {
            Some((_, Context::Export(path))) => path.clone(),
            Some((_, Context::Rebuild(rebuild))) => rebuild.salvage.clone(),
            _ => return,
        };
        let mut part = path.into_os_string();
        part.push(".part");
        let _ = std::fs::remove_file(PathBuf::from(part));
    }

    pub(super) fn archive_job(&self, op: ArchiveOp, work: Work) -> ArchiveJob {
        // The worker's connection reads the id and cannot make one.
        let _ = self.store.library_id();
        ArchiveJob {
            op,
            work,
            also: None,
            // A library that lives in memory has no database file for a worker to open.
            source: Source::open(
                self.store
                    .folder_lock()
                    .map(snipdeck_store::FolderLock::folder),
                self.store.duplicate_data_key(),
            ),
            backup_keys: Vec::new(),
        }
    }

    /// Marks `job` as the running step; run in place when it has no folder to open.
    pub(super) fn begin_running(&mut self, mut job: ArchiveJob, context: Context) -> Begun {
        if !matches!(job.source, Source::InPlace) {
            // The worker's snapshot must still find the files that edits meanwhile orphan.
            self.store.hold_blob_release(true);
            self.archive.running = Some((job.op, context));
            return Begun::Job(job);
        }
        let done = ArchiveDone {
            op: job.op,
            made: job.run_on(&self.store),
        };
        self.archive.running = Some((job.op, context));
        Begun::Finished(self.finish_archive(done))
    }

    /// Writes `main` (then `extra`, see `archive_job::apply_to`) into the library off the UI
    /// thread: the returned [`ArchiveEnd::Again`] carries the job, and its outcome reaches
    /// `finish_apply` through [`Self::finish_archive`]. From here until then this controller's
    /// store refuses every write (`Store::pause_writes`): the worker's one transaction holds the
    /// database, the edit would otherwise wait on it, and nothing may slip in between the
    /// picture `then` holds and the write. Reads go on and show the library as it was.
    ///
    /// A library with no folder is written in place, on this thread.
    pub(super) fn begin_apply(
        &mut self,
        main: Decoded<'static>,
        known: Option<Known>,
        extra: Option<Decoded<'static>>,
        then: Applied,
    ) -> ArchiveEnd {
        let folder = self
            .store
            .folder_lock()
            .map(|lock| lock.folder().to_path_buf());
        // An import's undo step needs what it made; a rebuild's fresh library has no undo.
        let track = matches!(then, Applied::Import { .. });
        let Some(folder) = folder else {
            let made =
                crate::archive_job::apply_to(&mut self.store, main, known.as_ref(), extra, track);
            return self.finish_apply(then, made);
        };
        let job = ArchiveJob {
            op: ArchiveOp::Apply,
            work: Work::Apply,
            also: None,
            source: Source::Apply(Box::new(Applying {
                folder,
                key: self.store.duplicate_data_key(),
                main,
                known,
                extra,
                track,
            })),
            backup_keys: Vec::new(),
        };
        self.store.pause_writes(true);
        self.archive.running = Some((ArchiveOp::Apply, Context::Apply(Box::new(then))));
        ArchiveEnd::Again(job)
    }

    /// Whether an import, a restore or a rebuild is being read or written.
    pub(crate) fn archive_writing(&self) -> bool {
        matches!(
            self.archive.running,
            Some((ArchiveOp::Salvage | ArchiveOp::Decode | ArchiveOp::Apply, _))
        )
    }

    /// The weekly integrity check as a job for a worker, with its own read connection, so a
    /// large library does not freeze the windows. `None` for a library with no folder, which
    /// the caller checks in place. Its outcome goes to [`Self::finish_integrity_check`].
    pub fn begin_integrity_check(&mut self) -> Option<ArchiveJob> {
        let job = self.archive_job(ArchiveOp::Check, Work::Check);
        if matches!(job.source, Source::InPlace) {
            return None;
        }
        // As for a backup: the worker's snapshot must still find the files.
        self.store.hold_blob_release(true);
        self.archive.checking = true;
        Some(job)
    }

    /// Folds the write-ahead log if a reader held that up earlier. Never waits.
    pub(crate) fn checkpoint_if_owed(&self) {
        self.store.checkpoint_if_owed();
    }

    /// Takes the outcome of [`Self::begin_integrity_check`]'s job: one line per problem.
    ///
    /// # Errors
    ///
    /// The library could not be checked.
    pub fn finish_integrity_check(&mut self, done: ArchiveDone) -> Result<Vec<String>, JobError> {
        self.archive.checking = false;
        self.store.hold_blob_release(self.archive.running.is_some());
        self.store.checkpoint_if_owed();
        match done.made {
            Ok(Made::Checked(problems)) => Ok(problems),
            Ok(_) => Err(JobError::other("not an integrity check")),
            Err(e) => Err(e),
        }
    }

    /// "Back up now": a backup file of its own in the backups folder; it never replaces the
    /// daily one (the usual moment to press it is after something went wrong).
    pub fn begin_backup_now(&mut self, data_dir: &Path) -> Begun {
        // A locked library is backed up too: its sensitive items go in sealed, as stored.
        if self.archive_busy() {
            self.show_toast(Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::ArchiveBusy,
            });
            return Begun::Refused;
        }
        let job = self.archive_job(
            ArchiveOp::BackupNow,
            Work::Backup {
                folder: self.settings.backup_folder(data_dir),
                now: self.clock.now().to_zoned(TimeZone::system()),
                keep: self.backup_keep(),
                manual: true,
                copy_to: self.backup_copy_to.clone(),
            },
        );
        self.begin_running(job, Context::None)
    }

    /// The scheduled backup: today's, written or renewed when the library changed.
    ///
    /// # Errors
    ///
    /// An archive is running: the next tick tries again.
    pub fn begin_daily_backup(&mut self, data_dir: &Path, now: &Zoned) -> Result<Begun, JobError> {
        if self.archive_busy() {
            return Err(JobError::busy());
        }
        // A locked library is backed up too: its sensitive items go in as they are stored,
        // sealed (audit A1-1). Nothing is deferred.
        let job = self.archive_job(
            ArchiveOp::DailyBackup,
            Work::Backup {
                folder: self.settings.backup_folder(data_dir),
                now: now.clone(),
                keep: self.backup_keep(),
                manual: false,
                copy_to: self.backup_copy_to.clone(),
            },
        );
        Ok(self.begin_running(job, Context::None))
    }

    /// Also copies every backup written into `folder` (the Store build's Documents folder),
    /// pruned to the same count; `None` makes no copy.
    pub fn set_backup_copy_folder(&mut self, folder: Option<PathBuf>) {
        self.backup_copy_to = folder;
    }

    fn backup_keep(&self) -> usize {
        usize::try_from(self.settings.backups_keep).unwrap_or(backup::DEFAULT_KEEP)
    }

    /// Exports the whole library as one `.snipdeck` file in `folder`, under a name that does not
    /// overwrite an earlier export. Sensitive items go in encrypted, or are left out when the
    /// library has no key.
    pub fn begin_export(&mut self, folder: &Path) -> Begun {
        if self.refuse_archive() {
            return Begun::Refused;
        }
        let now = self.clock.now();
        let path = export_path(folder, now.to_zoned(TimeZone::system()).date());
        let job = self.archive_job(
            ArchiveOp::Export,
            Work::Export {
                path: path.clone(),
                now,
            },
        );
        self.begin_running(job, Context::Export(path))
    }

    /// Applies the outcome of the step that was running: its toast and its effect on the library.
    /// A step that is not the running one (a stale outcome) is ignored.
    pub fn finish_archive(&mut self, done: ArchiveDone) -> ArchiveEnd {
        let Some((op, context)) = self.archive.running.take() else {
            return ArchiveEnd::Ignored;
        };
        if op != done.op {
            self.archive.running = Some((op, context));
            return ArchiveEnd::Ignored;
        }
        // The snapshot is closed: files orphaned meanwhile can go now, unless the integrity
        // check is still reading its own.
        self.store.hold_blob_release(self.archive.checking);
        // Its snapshot is gone too, so a checkpoint it held up can run.
        self.store.checkpoint_if_owed();
        match (op, done.made, context) {
            (ArchiveOp::DailyBackup, made, _) => ArchiveEnd::Daily(made.map(|made| match made {
                Made::Backup(outcome) => outcome,
                Made::File(_)
                | Made::Decoded(_)
                | Made::Rebuilt(_)
                | Made::Applied(..)
                | Made::Checked(_) => BackupOutcome::NotDue {
                    existing: PathBuf::new(),
                    young: false,
                },
            })),
            (ArchiveOp::BackupNow, made, _) => {
                let worked = made.is_ok();
                self.show_toast(match made {
                    Ok(Made::Backup(BackupOutcome::Created {
                        suspect: Some(shrunk),
                        ..
                    })) => Toast {
                        kind: ToastKind::Danger,
                        message: ToastMessage::BackupShrunk {
                            was: shrunk.was,
                            now: shrunk.now,
                        },
                    },
                    Ok(Made::Backup(BackupOutcome::Created { report, .. }))
                        if !report.skipped.is_empty() =>
                    {
                        Toast {
                            kind: ToastKind::Danger,
                            message: ToastMessage::BackupMadeSkipping {
                                count: report.skipped.len(),
                                first: first_title(&report.skipped),
                            },
                        }
                    }
                    Ok(_) => Toast {
                        kind: ToastKind::Success,
                        message: ToastMessage::BackupMade,
                    },
                    Err(e) => {
                        // The toast gives the cause; the log names an item that is too big.
                        crate::trace!("backup failed: {e}");
                        danger(ToastMessage::BackupFailed(e.cause))
                    }
                });
                ArchiveEnd::BackupNow(worked)
            }
            (ArchiveOp::Export, made, Context::Export(path)) => match made {
                Ok(made) => {
                    let file = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    self.show_toast(match made {
                        Made::File(report) if !report.skipped.is_empty() => Toast {
                            kind: ToastKind::Danger,
                            message: ToastMessage::ExportedSkipping {
                                file,
                                count: report.skipped.len(),
                                first: first_title(&report.skipped),
                            },
                        },
                        _ => Toast {
                            kind: ToastKind::Success,
                            message: ToastMessage::Exported { file },
                        },
                    });
                    ArchiveEnd::Exported(Some(path))
                }
                Err(e) => {
                    self.show_toast(danger(ToastMessage::ExportFailed(e.cause)));
                    ArchiveEnd::Exported(None)
                }
            },
            (ArchiveOp::Salvage, made, Context::Rebuild(rebuild)) => {
                self.finish_rebuild(*rebuild, made)
            }
            (ArchiveOp::Decode, made, Context::Import(run)) => self.finish_import(*run, made),
            (ArchiveOp::Apply, made, Context::Apply(then)) => {
                // The worker's transaction is over (committed, or rolled back by its error or
                // its panic): this store writes again, and what it cached is stale.
                self.store.pause_writes(false);
                self.store.note_outside_write();
                self.store.checkpoint_if_owed();
                self.finish_apply(*then, made)
            }
            // A context that does not belong to its step cannot be built.
            (_, _, _) => ArchiveEnd::Ignored,
        }
    }
}

/// The title of the first item an export left out, cut to fit a toast.
fn first_title(skipped: &[snipdeck_portable::SkippedItem]) -> String {
    crate::toast::cut_title(skipped.first().map_or("", |s| s.title.as_str()))
}

/// Runs what a `begin_*` call came to: a job goes to the archive offload and, when it is done on
/// the UI thread, `controller` finishes it and `after` hears the end. With no job (refused, or
/// done at once) `after` runs now. Call it with no borrow of `controller` held.
pub fn spawn<C, K, T>(
    controller: &Rc<RefCell<Controller<Store, C, K, T>>>,
    begun: Begun,
    after: impl FnOnce(ArchiveEnd) + 'static,
) where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    let job = match begun {
        Begun::Refused => return after(ArchiveEnd::Ignored),
        Begun::Finished(end) => return after(end),
        Begun::Job(job) => job,
    };
    let controller_weak = Rc::downgrade(controller);
    archive_job::offload().run(
        job,
        Box::new(move |done| {
            let Some(controller) = controller_weak.upgrade() else {
                return;
            };
            let end = controller.borrow_mut().finish_archive(done);
            match end {
                // Another pass on a worker; the caller hears only the last end.
                ArchiveEnd::Again(job) => spawn(&controller, Begun::Job(job), after),
                end => after(end),
            }
            crate::binding::redraw_all();
        }),
    );
    // Every window shows the busy state from the start.
    crate::binding::redraw_all();
}
