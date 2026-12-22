//! The master password's half of the [`Controller`] (SPEC 5.7): setting, changing and removing it,
//! the unlock prompt, and the idle lock. Slint-free like the rest of the controller.
//!
//! The store keeps the data key in a record wrapped by the OS and, when a password is set, sealed
//! under it as well ([`snipdeck_store::crypto::KeyRing`]). This module decides when each of those
//! store calls is made and what the user is told; it never keeps a password. Passwords arrive as
//! `&str` from the window, are handed straight to the store and are not copied, logged or put in
//! an error. (The store takes `&str`, and the window's own text is a Slint string, so the plain
//! text cannot be wiped from this side.)
//!
//! * With a password set, the library starts locked and stays locked until the user types it. The
//!   prompt opens the first time a locked sensitive item is needed ([`Effect::OpenUnlock`]), not
//!   at start-up, so a tray app that starts with Windows does not greet the user with a dialog.
//! * The library locks again after the idle time in the settings ([`master_password::IDLE_LOCK`] by default) without use, by the controller's clock.

use std::{sync::Arc, time::Duration};

use crate::failure::Cause;
use crate::master_job::Opened;
use snipdeck_core::Timestamp;
use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};
use snipdeck_store::crypto::{CryptoError, KdfParams, KeyProvider, KeyRecord, KeyRing};

mod hello_ctl;

use super::{Controller, Effect, Library, Toast, ToastKind, ToastMessage};
use crate::{
    host::ClipboardText,
    master_job::{MasterDone, MasterJob, MasterOp},
    master_password::{self, NewProblem},
};

/// Whether a master password can be used on this machine, and whether one is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MasterState {
    /// The machine cannot protect a key (no DPAPI), so there is no key to put a password on.
    Unavailable,
    /// The key record could not be read (the key store failed), so nobody knows whether a
    /// password is set. Nothing is offered until it can be read.
    KeyUnavailable,
    /// None set.
    NotSet,
    /// Set: the library asks for it.
    Set,
}

/// Why a master password action did not happen. The window words each one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MasterProblem {
    /// The current (or unlock) password was left empty.
    CurrentEmpty,
    /// The current (or unlock) password is not the one set.
    WrongPassword,
    /// The new password is shorter than [`master_password::MIN_LEN`].
    TooShort,
    /// The two typed copies of the new password differ.
    Mismatch,
    /// No key protection on this machine.
    Unavailable,
    /// Too many wrong passwords in a row: wait a moment. Nothing was tried.
    Wait,
    /// Windows Hello did not unlock (cancelled, failed, removed or expired); the password does.
    HelloFailed,
    /// The user cancelled the Hello prompt (the button stays).
    HelloCancelled,
    /// Windows Hello changed since it was set up; the password unlocks and sets it up again.
    HelloChanged,
    /// Windows Hello was turned off because it did not work here.
    HelloTurnedOff,
    /// The store refused, or the action does not fit the state. Nothing changed.
    Failed,
    /// Sealing the library again under the new key failed. Nothing changed.
    ReSealFailed,
    /// Sealing it again failed for want of disk space. Nothing changed.
    DiskFull,
}

/// What a failed re-seal comes down to: a full disk is named, anything else is
/// [`MasterProblem::ReSealFailed`].
pub(super) fn re_seal_problem(error: &snipdeck_store::Error) -> MasterProblem {
    match Cause::of_store(error) {
        Cause::DiskFull => MasterProblem::DiskFull,
        _ => MasterProblem::ReSealFailed,
    }
}

impl From<NewProblem> for MasterProblem {
    fn from(problem: NewProblem) -> Self {
        match problem {
            NewProblem::TooShort => Self::TooShort,
            NewProblem::Mismatch => Self::Mismatch,
        }
    }
}

/// The unlock window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prompt {
    Closed,
    /// Open. `panel_returns`: the Panel was on screen when it was asked for, so it comes back,
    /// with the keyboard, once the library is open (the unlock window took the foreground from
    /// it), unless the user puts the Panel away in the meantime.
    Open {
        panel_returns: bool,
    },
}

/// What the controller knows about the master password. No secret is in it.
#[derive(Debug)]
pub(super) struct LockState {
    /// The stored key needs a password (read from the key record, refreshed by every change).
    pub(super) set: bool,
    /// The key record could not be read at the last look, so `set` is not known.
    unreadable: bool,
    /// The last time the user used the library; the idle lock counts from here.
    active_at: std::cell::Cell<Duration>,
    /// Whether the unlock window is open.
    prompt: Prompt,
    /// A step whose key derivation is running elsewhere ([`MasterJob`]); no other starts.
    busy: Option<MasterOp>,
    /// Counts the times a running step was given up on (the library locked, or the unlock
    /// window closed): an outcome stamped with an older count is dropped.
    generation: u64,
    /// Cost of Argon2id for a new password; `None` is [`KdfParams::DEFAULT`]. Tests make it cheap.
    pub(super) kdf: Option<KdfParams>,
    /// Windows Hello unlock (`hello_ctl.rs`).
    hello: hello_ctl::HelloState,
    /// Wrong passwords in a row (unlock, change, remove); a right one clears it.
    wrong_in_a_row: u32,
    /// No password is tried before this moment (the clock is injected, never read directly).
    wait_until: Option<Timestamp>,
    /// The key record and key history of a backup being restored into a library that has no
    /// key ring, while its password is asked for. Stored only once the password opened it.
    /// With the backup's path.
    offered: Option<(KeyRecord, Option<Vec<u8>>, std::path::PathBuf)>,
    /// The backup whose password prompt the user left without a password (forgotten, say): its
    /// next restore goes ahead without the key and leaves the sensitive items out, instead of
    /// asking again and never restoring the rest. The restore after that asks again.
    declined: Option<std::path::PathBuf>,
}

impl LockState {
    /// Whether the Panel comes back when the unlock asked for from it is done.
    pub(super) const fn panel_returns(&self) -> bool {
        matches!(
            self.prompt,
            Prompt::Open {
                panel_returns: true
            }
        )
    }

    /// The Panel was put away: on purpose (`false`: the unlock no longer brings it back), or by
    /// the focus going to the unlock window (the value it had, kept).
    pub(super) const fn set_panel_returns(&mut self, returns: bool) {
        if let Prompt::Open { panel_returns } = &mut self.prompt {
            *panel_returns = returns;
        }
    }

    pub(super) fn new(now: Duration) -> Self {
        Self {
            set: false,
            unreadable: false,
            active_at: std::cell::Cell::new(now),
            prompt: Prompt::Closed,
            busy: None,
            generation: 0,
            kdf: None,
            hello: hello_ctl::HelloState::default(),
            wrong_in_a_row: 0,
            wait_until: None,
            offered: None,
            declined: None,
        }
    }
}

/// The key ring on `provider` with the cost settings in force.
pub(super) fn ring_on(provider: &dyn KeyProvider, kdf: Option<KdfParams>) -> KeyRing<'_> {
    let ring = KeyRing::new(provider);
    match kdf {
        Some(kdf) => ring.with_kdf_params(kdf),
        None => ring,
    }
}

/// The wait after the `n`th wrong password in a row: none for two, then 2, 4, 8, 16 and 30
/// seconds. A speed bump for typing, not a defence against someone with a copy of the files.
fn wrong_password_wait(n: u32) -> Duration {
    match n {
        0..=2 => Duration::ZERO,
        3..=6 => Duration::from_secs(1 << (n - 2)),
        _ => Duration::from_secs(30),
    }
}

fn problem_of_crypto(error: &CryptoError) -> MasterProblem {
    match error {
        CryptoError::WrongPassword => MasterProblem::WrongPassword,
        CryptoError::EmptyPassword => MasterProblem::CurrentEmpty,
        _ => MasterProblem::Failed,
    }
}

fn neutral(message: ToastMessage) -> Toast {
    Toast {
        kind: ToastKind::Success,
        message,
    }
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    /// Uses `kdf` for master passwords set from now on (tests pass a cheap one; the app keeps
    /// [`KdfParams::DEFAULT`]).
    pub fn set_kdf_params(&mut self, kdf: KdfParams) {
        self.lock.kdf = Some(kdf);
    }

    /// Reads from the key record whether a password is set. Called at start-up and after
    /// anything that can change the record.
    pub(super) fn refresh_master(&mut self) {
        let (set, unreadable) = match self.editor_env.keys.as_deref() {
            Some(provider) => {
                let ring = ring_on(provider, self.lock.kdf);
                match self.store.has_master_password(&ring) {
                    Ok(set) => (set, false),
                    Err(e) => {
                        crate::trace!("key record not read: {e}");
                        (false, true)
                    }
                }
            }
            None => (false, false),
        };
        self.lock.set = set;
        self.lock.unreadable = unreadable;
        if self.lock.unreadable {
            // Not "no password": the Settings row offers nothing, and the user is told.
            self.show_toast(Toast {
                kind: ToastKind::Danger,
                message: ToastMessage::KeyUnavailable,
            });
        }
    }

    /// Whether a master password is set, or cannot be.
    #[must_use]
    pub fn master_password_state(&self) -> MasterState {
        if self.editor_env.keys.is_none() {
            MasterState::Unavailable
        } else if self.lock.unreadable {
            MasterState::KeyUnavailable
        } else if self.lock.set {
            MasterState::Set
        } else {
            MasterState::NotSet
        }
    }

    /// A master password is set and the key is not open.
    #[must_use]
    pub fn library_locked(&self) -> bool {
        self.lock.set && !self.store.is_unlocked()
    }

    /// Whether the unlock window should be open.
    #[must_use]
    pub fn unlock_prompt_open(&self) -> bool {
        self.lock.prompt != Prompt::Closed
    }

    /// Marks the user as active now, which restarts the idle count.
    pub(super) fn note_activity(&mut self) {
        self.lock.active_at.set(self.clock.elapsed());
    }

    /// For revealing a sensitive row: `false`, with the unlock window asked for, when the key is
    /// locked; otherwise counts it as use and says `true`.
    pub(super) fn reveal_allowed(&mut self) -> bool {
        if self.library_locked() {
            self.request_unlock();
            return false;
        }
        self.note_activity();
        true
    }

    /// For a copy of the whole library (backup, export, restore): `true` when the key exists and
    /// is not open, so the copy would leave out the sensitive items or lose them. The unlock
    /// window is asked for when a password is what is missing; the toast says why nothing was
    /// done. A copy never goes ahead on a locked library.
    pub(super) fn copy_blocked_by_lock(&mut self) -> bool {
        if !matches!(self.store.key_ring_exists(), Ok(true)) || self.store.is_unlocked() {
            return false;
        }
        if self.library_locked() {
            self.request_unlock();
            self.show_toast(neutral(ToastMessage::UnlockFirst));
        } else {
            self.show_toast(Toast {
                kind: ToastKind::Danger,
                message: ToastMessage::KeyUnavailable,
            });
        }
        true
    }

    /// Asks for the unlock window if the library is locked behind a password. The host opens it
    /// ([`Effect::OpenUnlock`], through [`take_pending`](Self::take_pending)).
    pub fn request_unlock(&mut self) {
        if self.library_locked() {
            // A second ask while the window is open keeps what the first one saw.
            let panel_returns = self.visible || self.lock.panel_returns();
            self.lock.prompt = Prompt::Open { panel_returns };
            self.pending.push(Effect::OpenUnlock);
        }
    }

    /// A library with no key ring is about to restore `backup`: takes over the key record the
    /// backup carries, so its sensitive items open (audit A2-2). A record this Windows account
    /// opens alone is stored and opened at once. One sealed with a master password is stored
    /// only after that password opened it: `true` then, the unlock window is asked for, and the
    /// restore is not started (the user restores again once the library is open). When the user
    /// closes that window without the password, the next restore of the same backup brings back
    /// everything but its sensitive items.
    ///
    /// A library that has a key ring of its own and is open adds the key of such a backup to its
    /// key history instead, when this Windows account opens the backup's record alone.
    pub(super) fn backup_key_wanted(&mut self, backup: &std::path::Path) -> bool {
        // A record offered by an earlier restore that was left is not kept for this one.
        self.lock.offered = None;
        // The user left the password prompt of this backup: this one restore goes ahead without
        // its key (the owner's call, review of #228); the next one asks again.
        let declined = self
            .lock
            .declined
            .take()
            .is_some_and(|d| d.as_path() == backup);
        let Ok(has_ring) = self.store.key_ring_exists() else {
            return false;
        };
        let Some(provider) = self.editor_env.keys.clone() else {
            return false;
        };
        let Ok(Some((record, history))) = snipdeck_portable::archive_key_material(backup) else {
            return false;
        };
        let Ok(record) = KeyRecord::from_bytes(record) else {
            return false;
        };
        let ring = ring_on(provider.as_ref(), self.lock.kdf);
        if has_ring {
            let own = matches!(self.store.key_record(), Ok(Some(own)) if own.as_bytes() == record.as_bytes());
            if !own
                && self.store.is_unlocked()
                && matches!(ring.has_password(&record), Ok(false))
                && let Ok(key) = ring.unlock(&record, None)
                && let Err(e) = self.store.remember_key(key, history.as_deref())
            {
                crate::trace!("backup key not kept: {e}");
            }
            return false;
        }
        match ring.has_password(&record) {
            // The user already left this backup's prompt: restore what opens without it.
            Ok(true) if declined => false,
            Ok(true) => {
                self.lock.offered = Some((record, history, backup.to_owned()));
                self.lock.prompt = Prompt::Open {
                    panel_returns: false,
                };
                self.pending.push(Effect::OpenUnlock);
                self.show_toast(neutral(ToastMessage::BackupNeedsPassword));
                true
            }
            Ok(false) => {
                // Opened before it is stored: a record of another Windows account changes nothing.
                if let Ok(key) = ring.unlock(&record, None)
                    && self
                        .store
                        .adopt_key_record(&record, history.as_deref())
                        .is_ok()
                {
                    if let Err(e) = self.store.open_with_key(key) {
                        crate::trace!("backup key not opened: {e}");
                    }
                    self.refresh_master();
                    self.sync_recent_gate();
                }
                false
            }
            // Not a record this account can read: the restore says which items it left out.
            Err(_) => false,
        }
    }

    /// Forgets the backup key that was offered and the backup whose password was left: they
    /// belong to the library that is gone (erased).
    pub(super) fn forget_backup_key_offer(&mut self) {
        self.lock.offered = None;
        self.lock.declined = None;
    }

    /// The user closed the unlock window without a password. The library stays locked.
    pub fn cancel_unlock(&mut self) {
        self.lock.prompt = Prompt::Closed;
        if let Some((_, _, backup)) = self.lock.offered.take() {
            self.lock.declined = Some(backup);
        }
        // A Hello unlock under way must not open the library after the user said no.
        self.give_up_hello_unlock();
        // A password already being checked must not open the library after the user said no.
        if self.lock.busy == Some(MasterOp::Unlock) {
            self.invalidate_master();
        }
    }

    // ---- Steps in three parts ------------------------------------------------------------------
    //
    // `begin_*` checks and gathers (fast), the job derives keys (slow, `MasterJob::run`, anywhere),
    // and `finish_master` applies the outcome (fast). Until `finish_master` or `abort_master`
    // the controller is busy and refuses another step, and nothing else about the password
    // changes.

    /// The step running elsewhere, if any. The windows show it and disable their buttons.
    #[must_use]
    pub fn master_busy(&self) -> Option<MasterOp> {
        self.lock.busy
    }

    /// Whether `done` is the outcome of the step that is running now. It is not when the library
    /// was locked, or the unlock window closed, while the key was being derived: the window then
    /// only stops waiting, and [`finish_master`](Self::finish_master) would drop it anyway.
    #[must_use]
    pub fn master_current(&self, done: &MasterDone) -> bool {
        self.lock.busy.is_some() && done.generation == self.lock.generation
    }

    /// A master password step failed after its form was closed: the toast says so, and what to
    /// try.
    pub fn report_master_failed(&mut self, problem: MasterProblem) {
        let message = match problem {
            MasterProblem::ReSealFailed => ToastMessage::MasterReSealFailed,
            MasterProblem::DiskFull => ToastMessage::ChangeFailed(Cause::DiskFull),
            _ => ToastMessage::MasterNotChanged,
        };
        self.show_toast(Toast {
            kind: ToastKind::Danger,
            message,
        });
    }

    /// Gives up on the running step: its outcome, when it comes, is dropped with its key.
    fn invalidate_master(&mut self) {
        self.lock.generation = self.lock.generation.wrapping_add(1);
        self.lock.busy = None;
    }

    /// Marks the step as running and stamps the job so a stale outcome can be told.
    fn start(&mut self, job: MasterJob) -> MasterJob {
        self.lock.busy = Some(job.op());
        job.stamped(self.lock.generation)
    }

    /// The first part of unlocking with the master password. `Ok(None)`: the
    /// library is open already, so there is nothing to derive.
    ///
    /// # Errors
    ///
    /// [`MasterProblem::CurrentEmpty`], [`MasterProblem::Unavailable`] or
    /// [`MasterProblem::Failed`] (another step is running). A wrong password only
    /// [`finish_master`](Self::finish_master) can tell.
    pub fn begin_unlock_with_password(
        &mut self,
        password: &str,
    ) -> Result<Option<MasterJob>, MasterProblem> {
        self.check_idle()?;
        if self.store.is_unlocked() {
            self.lock.prompt = Prompt::Closed;
            return Ok(None);
        }
        if password.is_empty() {
            return Err(MasterProblem::CurrentEmpty);
        }
        self.check_not_waiting()?;
        let provider = self.provider()?;
        // The record of a backup being restored into a library with no key ring, else its own.
        let record = match &self.lock.offered {
            Some((record, _, _)) if matches!(self.store.key_ring_exists(), Ok(false)) => {
                record.clone()
            }
            _ => self.stored_record()?,
        };
        let job = MasterJob::unlock(record, password, provider, self.lock.kdf);
        Ok(Some(self.start(job)))
    }

    /// The first part of setting a master password.
    ///
    /// # Errors
    ///
    /// [`MasterProblem::Unavailable`] without key
    /// protection, [`MasterProblem::TooShort`], [`MasterProblem::Mismatch`], or
    /// [`MasterProblem::Failed`] (a password is already set, the store refused, or another step
    /// is running).
    pub fn begin_set_master_password(
        &mut self,
        new: &str,
        again: &str,
    ) -> Result<MasterJob, MasterProblem> {
        self.check_idle_for_change()?;
        let provider = self.provider()?;
        if self.lock.set || self.lock.unreadable {
            return Err(MasterProblem::Failed);
        }
        master_password::check_new(new, again).map_err(MasterProblem::from)?;
        let exists = self
            .store
            .key_ring_exists()
            .map_err(|_| MasterProblem::Failed)?;
        let job = if exists {
            // Opens the key when it is not open yet (no password is set, so this is quick), then
            // wraps it under the new password.
            let record = self.stored_record()?;
            MasterJob::rekey(
                MasterOp::Set { exists },
                record,
                None,
                Some(new),
                provider,
                self.lock.kdf,
            )
        } else {
            MasterJob::create(new, provider, self.lock.kdf)
        };
        Ok(self.start(job))
    }

    /// The first part of changing the master password.
    ///
    /// # Errors
    ///
    /// [`MasterProblem::CurrentEmpty`], [`MasterProblem::TooShort`], [`MasterProblem::Mismatch`],
    /// [`MasterProblem::Unavailable`] or [`MasterProblem::Failed`] (none is set, or another step
    /// is running). A wrong current password only [`finish_master`](Self::finish_master) can
    /// tell.
    pub fn begin_change_master_password(
        &mut self,
        current: &str,
        new: &str,
        again: &str,
    ) -> Result<MasterJob, MasterProblem> {
        self.check_idle_for_change()?;
        let provider = self.check_can_change(current)?;
        master_password::check_new(new, again).map_err(MasterProblem::from)?;
        let record = self.stored_record()?;
        let job = MasterJob::rekey(
            MasterOp::Change,
            record,
            Some(current),
            Some(new),
            provider,
            self.lock.kdf,
        );
        Ok(self.start(job))
    }

    /// The first part of removing the master password.
    ///
    /// # Errors
    ///
    /// [`MasterProblem::CurrentEmpty`], [`MasterProblem::Unavailable`] or
    /// [`MasterProblem::Failed`] (none is set, or another step is running). A wrong current
    /// password only [`finish_master`](Self::finish_master) can tell.
    pub fn begin_remove_master_password(
        &mut self,
        current: &str,
    ) -> Result<MasterJob, MasterProblem> {
        self.check_idle_for_change()?;
        let provider = self.check_can_change(current)?;
        let record = self.stored_record()?;
        let job = MasterJob::rekey(
            MasterOp::Remove,
            record,
            Some(current),
            None,
            provider,
            self.lock.kdf,
        );
        Ok(self.start(job))
    }

    /// Applies the outcome of a [`MasterJob`]: stores the new record, opens the library, and tells
    /// the user. Frees the controller whatever the outcome.
    ///
    /// # Errors
    ///
    /// [`MasterProblem::WrongPassword`] for an unlock, change or removal with the wrong
    /// password; [`MasterProblem::Failed`] for anything else that went wrong. Nothing changed.
    pub fn finish_master(&mut self, done: MasterDone) -> Result<(), MasterProblem> {
        if !self.master_current(&done) {
            // Locked or cancelled meanwhile: nothing is applied and the key is wiped on drop.
            return Err(MasterProblem::Failed);
        }
        self.lock.busy = None;
        let op = done.op;
        let opened = match done.outcome {
            Ok(opened) => opened,
            Err(e) => {
                // A first password has no "current" to get wrong.
                let problem = if matches!(op, MasterOp::Set { .. }) {
                    MasterProblem::Failed
                } else {
                    problem_of_crypto(&e)
                };
                if problem == MasterProblem::WrongPassword {
                    self.note_wrong_password();
                }
                return Err(problem);
            }
        };
        if !matches!(op, MasterOp::Set { .. }) {
            self.lock.wrong_in_a_row = 0;
            self.lock.wait_until = None;
        }
        match (op, opened) {
            (MasterOp::Unlock, Opened::Key(key)) => {
                // A write of the library by a worker is under way (a restore): the key cannot
                // be stored or used until it ends. Nothing is consumed; the user tries again.
                if self.store.writes_paused() {
                    return Err(MasterProblem::Failed);
                }
                // The password opened a backup's key record: the library takes it now.
                let offered = self.lock.offered.take();
                if matches!(self.store.key_ring_exists(), Ok(false)) {
                    // A library with no key ring has no key of its own to open: with no
                    // backup record offered (a later restore withdrew it) nothing is opened,
                    // or the items sealed under this key could never be read again.
                    let Some((record, history, _)) = offered else {
                        return Err(MasterProblem::Failed);
                    };
                    self.store
                        .adopt_key_record(&record, history.as_deref())
                        .map_err(|_| MasterProblem::Failed)?;
                    self.lock.set = true;
                }
                self.store
                    .open_with_key(key)
                    .map_err(|_| MasterProblem::Failed)?;
                self.note_password_unlock();
                self.complete_unlock();
                Ok(())
            }
            (MasterOp::Set { exists: false }, Opened::Created(key, record)) => {
                self.store
                    .install_key_ring(key, &record)
                    .map_err(|_| MasterProblem::Failed)?;
                self.lock.set = true;
                self.sync_recent_gate();
                self.forget_hello();
                self.note_activity();
                self.show_toast(neutral(ToastMessage::MasterPasswordSet));
                self.refresh_or_notice("setting a master password");
                Ok(())
            }
            (MasterOp::Set { exists: true }, Opened::Rotated(rotation)) => {
                // The data key is replaced and everything re-sealed in one transaction; the
                // key record that opened without a password is gone with the old key.
                self.store
                    .rotate_key_ring(rotation)
                    .map_err(|e| re_seal_problem(&e))?;
                self.lock.set = true;
                self.sync_recent_gate();
                self.lock.prompt = Prompt::Closed;
                self.forget_hello();
                self.note_activity();
                self.show_toast(neutral(ToastMessage::MasterPasswordSet));
                self.refresh_or_notice("setting a master password");
                Ok(())
            }
            (MasterOp::Change, Opened::Rotated(rotation)) => {
                self.store
                    .rotate_key_ring(rotation)
                    .map_err(|e| re_seal_problem(&e))?;
                // The key changed, so a Hello copy no longer fits: the password just proved
                // counts as a fresh unlock, and the host seals a new copy (one prompt).
                self.lock.prompt = Prompt::Closed;
                self.note_password_unlock();
                self.note_activity();
                // Changed from a locked library: what was being typed comes back (audit A2-3).
                self.restore_parked_editor();
                self.show_toast(neutral(ToastMessage::MasterPasswordChanged));
                self.refresh_or_notice("changing the master password");
                Ok(())
            }
            (MasterOp::Remove, Opened::Rotated(rotation)) => {
                self.store
                    .rotate_key_ring(rotation)
                    .map_err(|e| re_seal_problem(&e))?;
                // The record is OS-only from here, so there is no password to ask for.
                self.lock.set = false;
                self.sync_recent_gate();
                self.lock.prompt = Prompt::Closed;
                self.forget_hello();
                self.note_activity();
                self.restore_parked_editor();
                self.show_toast(neutral(ToastMessage::MasterPasswordRemoved));
                self.refresh_or_notice("removing the master password");
                Ok(())
            }
            _ => Err(MasterProblem::Failed),
        }
    }

    /// The library is open after an unlock (password or Hello).
    fn complete_unlock(&mut self) {
        let panel_returns = self.lock.panel_returns();
        self.lock.prompt = Prompt::Closed;
        self.note_activity();
        // Entries that aged out while locked go now, not at the next maintenance round.
        self.prune_recent();
        let had_parked_editor = self.parked_editor.is_some();
        let editor_back = self.restore_parked_editor();
        self.sync_recent_gate();
        // Unlocking answers the "locked" error on screen, so it replaces it.
        if had_parked_editor && !editor_back {
            self.show_toast(neutral(ToastMessage::LockedEditorClosed));
        } else {
            self.show_toast(neutral(ToastMessage::Unlocked));
        }
        self.refresh_or_notice("unlocking");
        // The unlock window had the foreground; the Panel that asked for it is where the user
        // goes on, so it is shown again and takes the keyboard.
        if panel_returns {
            let back = self.reveal_panel();
            self.pending.extend(back);
        }
    }

    fn check_idle(&self) -> Result<(), MasterProblem> {
        if self.lock.busy.is_some() {
            return Err(MasterProblem::Failed);
        }
        Ok(())
    }

    /// Whether a step that rewrites what an archive in progress is reading (a restore, an import,
    /// a master password step) must wait. Raises the busy toast when so.
    pub(super) fn refuse_while_archiving(&mut self) -> bool {
        if self.archive.is_running() {
            self.show_toast(Toast {
                kind: ToastKind::Neutral,
                message: ToastMessage::ArchiveBusy,
            });
            return true;
        }
        false
    }

    /// Like [`Self::check_idle`], and no archive is being written: a rebuild captures the key
    /// record before its worker starts, so changing the password meanwhile would be undone.
    fn check_idle_for_change(&mut self) -> Result<(), MasterProblem> {
        self.check_idle()?;
        if self.refuse_while_archiving() {
            return Err(MasterProblem::Failed);
        }
        Ok(())
    }

    /// Refuses a password try while the wait after wrong ones runs.
    fn check_not_waiting(&self) -> Result<(), MasterProblem> {
        match self.lock.wait_until {
            Some(until) if self.clock.now() < until => Err(MasterProblem::Wait),
            _ => Ok(()),
        }
    }

    fn note_wrong_password(&mut self) {
        self.lock.wrong_in_a_row = self.lock.wrong_in_a_row.saturating_add(1);
        let wait = wrong_password_wait(self.lock.wrong_in_a_row);
        self.lock.wait_until = self
            .clock
            .now()
            .checked_add(wait)
            .ok()
            .filter(|_| !wait.is_zero());
    }

    fn provider(&self) -> Result<Arc<dyn KeyProvider>, MasterProblem> {
        self.editor_env
            .keys
            .clone()
            .ok_or(MasterProblem::Unavailable)
    }

    fn stored_record(&self) -> Result<KeyRecord, MasterProblem> {
        match self.store.key_record() {
            Ok(Some(record)) => Ok(record),
            _ => Err(MasterProblem::Failed),
        }
    }

    /// The checks every change or removal starts with. Gives the key protection to use.
    fn check_can_change(&self, current: &str) -> Result<Arc<dyn KeyProvider>, MasterProblem> {
        let provider = self.provider()?;
        if !self.lock.set {
            return Err(MasterProblem::Failed);
        }
        if current.is_empty() {
            return Err(MasterProblem::CurrentEmpty);
        }
        self.check_not_waiting()?;
        Ok(provider)
    }

    /// Whether the search index is built (see [`crate::index_cache::IndexCache::search_ready`]).
    #[must_use]
    pub fn search_ready(&self) -> bool {
        self.index_cache.search_ready()
    }

    /// Builds the search index in idle time (see [`crate::index_cache::IndexCache::warm`]).
    pub fn warm_search(&self) {
        self.index_cache.warm();
    }

    // ---- The idle lock -------------------------------------------------------------------------

    /// The idle time before a master password locks the library again (the setting).
    #[must_use]
    pub fn idle_lock(&self) -> Duration {
        Duration::from_mins(u64::from(self.settings.idle_lock_minutes))
    }

    /// How long until the idle lock is due, while a password is set and the library is open. The
    /// host arms a timer for this and then calls [`lock_if_idle`](Self::lock_if_idle).
    #[must_use]
    pub fn idle_lock_wait(&self) -> Option<Duration> {
        if !self.lock.set || !self.store.is_unlocked() {
            return None;
        }
        // Monotonic: a wall clock set back or forward neither delays nor hastens the lock.
        let idle = self
            .clock
            .elapsed()
            .saturating_sub(self.lock.active_at.get());
        Some(self.idle_lock().saturating_sub(idle))
    }

    /// Locks the library if it has been idle for the idle time. Returns whether it locked.
    pub fn lock_if_idle(&mut self) -> bool {
        match self.idle_lock_wait() {
            Some(wait) if wait.is_zero() => {
                self.lock_now();
                true
            }
            _ => false,
        }
    }

    /// Locks the library now: the key and every decrypted payload held in memory are dropped, a
    /// revealed row is hidden again, and an editor of a sensitive item is closed. Does nothing without a master password (the OS-only key
    /// opens at start-up and has nothing to ask for).
    pub fn lock_now(&mut self) {
        if !self.lock.set {
            return;
        }
        // A paste still waiting for its target ends first: its restore needs the store and its
        // clipboard bookkeeping must see the item before the key goes.
        self.drain_paste();
        // A change or removal still being derived must not reopen what is being locked.
        self.invalidate_master();
        // A Hello step under way is told to stop and its outcome is refused; the sealed copy stays
        // (it is what Hello unlocks with).
        self.give_up_hello_step(true);
        // An open editor of a sensitive item is sealed under the key before it goes.
        let parked = self.park_sensitive_item_editor();
        self.store.lock_key_ring();
        self.index_cache.forget_recent();
        // A sensitive copy still on the clipboard does not outlive the lock.
        self.clear_pending_clipboard_now();
        self.revealed = None;
        self.panel_revealed = None;
        self.panel_viewer = None;
        self.panel_grid = false;
        self.picker_revealed = None;
        self.sync_recent_gate();
        // The editor's window closes with the lock; what was typed waits sealed for the unlock.
        match parked {
            Some(super::editor_ctl::Parked::Kept) => {
                self.show_toast(neutral(ToastMessage::LockedEditorKept));
            }
            Some(super::editor_ctl::Parked::Dropped) => {
                self.show_toast(neutral(ToastMessage::LockedEditorClosed));
            }
            None => {}
        }
        // The fill form of a sensitive template holds the decrypted template and its answers.
        if self.close_sensitive_fill() {
            self.show_toast(neutral(ToastMessage::LockedFillClosed));
        }
        self.refresh_or_notice("locking");
    }
}
