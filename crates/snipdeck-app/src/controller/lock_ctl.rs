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
use snipdeck_store::UnreadableItem;
use snipdeck_store::crypto::{
    CryptoError, DataKey, KdfParams, KeyProvider, KeyProviderError, KeyRecord, KeyRing,
};

mod backup_key;
mod hello_ctl;

pub(super) use backup_key::BackupKey;
pub use backup_key::{LeftOut, LeftOutWhy};

use super::{
    Controller, Effect, Library, Toast, ToastKind, ToastMessage, editor_ctl::Unparked,
    use_ctl::QueuedUse,
};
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
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// Windows no longer opens the library's key (a reset Windows password, another account): no
    /// master password can help.
    KeyRejected,
    /// The store refused, or the action does not fit the state. Nothing changed.
    Failed,
    /// Sealing the library again under the new key failed. Nothing changed.
    ReSealFailed,
    /// These sensitive items cannot be opened, so they cannot be sealed under the new key. Nothing
    /// changed; what happens to them is the user's decision.
    Unreadable(Vec<UnreadableItem>),
    /// Sealing it again failed for want of disk space. Nothing changed.
    DiskFull,
}

/// What a failed re-seal comes down to: items that cannot be opened and a full disk are named,
/// anything else is [`MasterProblem::ReSealFailed`].
pub(super) fn re_seal_problem(error: &snipdeck_store::Error) -> MasterProblem {
    if let snipdeck_store::Error::Unreadable(items) = error {
        return MasterProblem::Unreadable(items.clone());
    }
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
#[derive(Debug)]
enum Prompt {
    Closed,
    /// Open. `panel_returns`: the Panel was on screen when it was asked for, so it comes back,
    /// with the keyboard, once the library is open (the unlock window took the foreground from
    /// it), unless the user puts the Panel away in the meantime.
    Open {
        panel_returns: bool,
        /// The use that found its item locked and asked for this prompt, and when. The unlock
        /// finishes it; the prompt closing any other way, or asked for again, forgets it.
        wanted: Option<(QueuedUse, Duration)>,
        /// Quit asked for it: it also offers to quit without what a lock holds.
        quitting: bool,
    },
}

/// What the unlock window asks when Quit found sensitive text that only memory holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuitQuestion {
    /// Nothing: Quit did not open it.
    None,
    /// The library is locked: unlock to get the text back, or quit and lose it.
    Locked,
    /// The library is open and the text waits behind an open editor.
    Waiting,
}

/// A use is finished by an unlock that comes within this time: later the user no longer expects
/// a paste.
const WANTED_FOR: Duration = Duration::from_mins(2);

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
    /// The key record and key history of a backup whose password is asked for. The library is
    /// not locked meanwhile (locking takes the offer back). Stored only once the password opened
    /// it.
    offered: Option<backup_key::Offer>,
    /// The key a password entered for a backup opened, until the library locks: the next restore
    /// or rebuild has it even if the library could not keep it (a damaged database), an item it
    /// does not open is damaged, and the password is not asked for again.
    accepted: Option<backup_key::Accepted>,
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
                panel_returns: true,
                ..
            }
        )
    }

    /// The Panel was put away: on purpose (`false`: the unlock no longer brings it back), or by
    /// the focus going to the unlock window (the value it had, kept).
    pub(super) const fn set_panel_returns(&mut self, returns: bool) {
        if let Prompt::Open { panel_returns, .. } = &mut self.prompt {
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
            accepted: None,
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
        CryptoError::Provider(KeyProviderError::Rejected) => MasterProblem::KeyRejected,
        _ => MasterProblem::Failed,
    }
}

/// The toast for sensitive items that stay in plain text because their content cannot be read,
/// after what else there was to say (`done`).
pub(super) fn not_encrypted(done: Option<ToastMessage>, items: Vec<UnreadableItem>) -> Toast {
    Toast {
        kind: ToastKind::Danger,
        message: ToastMessage::ItemsNotEncrypted {
            done: done.map(Box::new),
            items,
        },
    }
}

/// The toast for `done`, a step that opened or changed the key and left the items `left` in plain
/// text.
fn key_toast(done: ToastMessage, left: Vec<UnreadableItem>) -> Toast {
    if left.is_empty() {
        neutral(done)
    } else {
        not_encrypted(Some(done), left)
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
                message: ToastMessage::LibraryKeyNotOpened,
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
        match self.lock.prompt {
            Prompt::Closed => false,
            // The text came back, so there is nothing left to ask.
            Prompt::Open { quitting: true, .. } => self.holds_sensitive_text(),
            Prompt::Open { .. } => true,
        }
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
                message: ToastMessage::CopyKeyUnavailable,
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
            self.lock.prompt = Prompt::Open {
                panel_returns,
                wanted: None,
                quitting: false,
            };
            self.pending.push(Effect::OpenUnlock);
        }
    }

    /// Every way to quit that the user can still answer comes here (Windows ending the session
    /// does not). Text a lock took off the screen is only in memory, so with some held it is not
    /// lost without a question: the unlock window opens and offers both.
    pub(super) fn quit(&mut self) -> Vec<Effect> {
        if self.quit_waits_for_an_editor() {
            return Vec::new();
        }
        if !self.holds_sensitive_text() {
            return vec![Effect::Quit];
        }
        // The window asks one thing at a time.
        self.withdraw_backup_key_offer();
        self.lock.prompt = Prompt::Open {
            panel_returns: self.visible || self.lock.panel_returns(),
            wanted: None,
            quitting: true,
        };
        vec![Effect::OpenUnlock]
    }

    /// Nothing is held any more: a question about quitting has nothing left to ask.
    pub(super) fn quit_question_settled(&mut self) {
        if !self.holds_sensitive_text() && self.quit_question() != QuitQuestion::None {
            self.lock.prompt = Prompt::Closed;
        }
    }

    /// What the unlock window says about quitting.
    #[must_use]
    pub fn quit_question(&self) -> QuitQuestion {
        match self.lock.prompt {
            Prompt::Open { quitting: true, .. } if self.library_locked() => QuitQuestion::Locked,
            Prompt::Open { quitting: true, .. } => QuitQuestion::Waiting,
            _ => QuitQuestion::None,
        }
    }

    /// "Quit and lose it" in the unlock window: what is held is wiped and the app ends.
    pub fn quit_anyway(&mut self) {
        if self.quit_question() == QuitQuestion::None {
            return;
        }
        self.cancel_unlock();
        self.parked_sensitive.clear();
        // Asked again only about a text that was typed since.
        self.quit_later();
    }

    /// `quit`, for a caller that has no effects to hand back.
    pub(super) fn quit_later(&mut self) {
        let effects = self.quit();
        self.pending.extend(effects);
    }

    /// `stopped` found its item locked and its toast asked for the unlock: that unlock finishes it.
    pub(super) fn finish_after_unlock(&mut self, stopped: QueuedUse) {
        let now = self.clock.elapsed();
        if self.library_locked()
            && !self.unlock_is_for_backup()
            && let Prompt::Open { wanted, .. } = &mut self.lock.prompt
        {
            *wanted = Some((stopped, now));
        }
    }

    /// The user closed the unlock window without a password. The library stays locked.
    pub fn cancel_unlock(&mut self) {
        self.lock.prompt = Prompt::Closed;
        if let Some(offer) = self.lock.offered.take() {
            self.lock.declined = Some(offer.backup);
            self.show_toast(neutral(ToastMessage::BackupPasswordLeft));
        }
        // A Hello unlock under way must not open the library after the user said no.
        self.give_up_hello_unlock();
        // A password already being checked must not open the library after the user said no.
        self.give_up_unlock();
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
            MasterProblem::Unreadable(items) => ToastMessage::MasterItemsUnreadable { items },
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
        if self.store.is_unlocked() && self.lock.offered.is_none() {
            self.lock.prompt = Prompt::Closed;
            return Ok(None);
        }
        if password.is_empty() {
            return Err(MasterProblem::CurrentEmpty);
        }
        self.check_not_waiting()?;
        let provider = self.provider()?;
        // The record of the backup whose password is asked for, else the library's own.
        let record = match &self.lock.offered {
            Some(offer) => offer.record.clone(),
            None => self.stored_record()?,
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
        if op != MasterOp::Unlock {
            // The step closes the prompt: a backup's record waiting behind it must not turn the
            // library's next unlock into one for the backup.
            self.withdraw_backup_key_offer();
        }
        match (op, opened) {
            (MasterOp::Unlock, Opened::Key(key)) => self.finish_unlock(key),
            (MasterOp::Set { exists: false }, Opened::Created(key, record)) => {
                self.store
                    .install_key_ring(key, &record)
                    .map_err(|_| MasterProblem::Failed)?;
                self.lock.set = true;
                self.sync_recent_gate();
                self.forget_hello();
                self.note_activity();
                self.show_key_toast(ToastMessage::MasterPasswordSet);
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
                self.show_key_toast(ToastMessage::MasterPasswordSet);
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
                let editor = self.restore_parked_editor();
                self.show_unparked(editor, ToastMessage::MasterPasswordChanged);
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
                let editor = self.restore_parked_editor();
                self.show_unparked(editor, ToastMessage::MasterPasswordRemoved);
                self.refresh_or_notice("removing the master password");
                Ok(())
            }
            _ => Err(MasterProblem::Failed),
        }
    }

    /// What the library's opening says: `done`, and what became of the sensitive editor the lock
    /// had closed when it is not simply back.
    fn show_unparked(&mut self, editor: Unparked, done: ToastMessage) {
        self.show_key_toast(match (editor.lost, done) {
            (true, ToastMessage::Unlocked) => ToastMessage::TypedTextLost { done: None },
            (true, done) => ToastMessage::TypedTextLost {
                done: Some(Box::new(done)),
            },
            (false, ToastMessage::Unlocked) if editor.waits => ToastMessage::UnlockedEditorWaits,
            (false, done) => done,
        });
    }

    /// A password opened `key`: the library's own, or that of a backup it was asked for.
    fn finish_unlock(&mut self, key: DataKey) -> Result<(), MasterProblem> {
        // A write of the library by a worker is under way (a restore): the key cannot
        // be stored or used until it ends. Nothing is consumed; the user tries again.
        if self.store.writes_paused() {
            return Err(MasterProblem::Failed);
        }
        if self.unlock_is_for_backup() {
            let opened = self.take_offered_key(key);
            if opened {
                self.note_password_unlock();
                self.complete_unlock(ToastMessage::BackupPasswordAccepted);
            } else {
                self.lock.prompt = Prompt::Closed;
                self.note_activity();
                self.show_key_toast(ToastMessage::BackupPasswordAccepted);
            }
            return Ok(());
        }
        // The store takes the key of its own record only: any other, or a key for a
        // library with no key ring, changes nothing.
        self.store
            .open_with_key(key)
            .map_err(|_| MasterProblem::Failed)?;
        self.note_password_unlock();
        self.complete_unlock(ToastMessage::Unlocked);
        Ok(())
    }

    /// Says `done`, a step that opened or changed the key, and names what the key could not
    /// encrypt on the way.
    fn show_key_toast(&mut self, done: ToastMessage) {
        let left = self.store.take_left_plain();
        self.show_toast(key_toast(done, left));
    }

    /// The library is open after an unlock (password or Hello), which says `done`.
    fn complete_unlock(&mut self, done: ToastMessage) {
        let panel_returns = self.lock.panel_returns();
        let now = self.clock.elapsed();
        let wanted = match std::mem::replace(&mut self.lock.prompt, Prompt::Closed) {
            Prompt::Open {
                wanted: Some((wanted, since)),
                ..
            } if now.saturating_sub(since) <= WANTED_FOR => Some(wanted),
            _ => None,
        };
        self.note_activity();
        // Entries that aged out while locked go now, not at the next maintenance round.
        self.prune_recent();
        let editor = self.restore_parked_editor();
        self.sync_recent_gate();
        // Unlocking answers the "locked" error on screen, so it replaces it.
        self.show_unparked(editor, done);
        self.refresh_or_notice("unlocking");
        // The clipboard may hold the password just pasted from a password manager.
        let again = wanted.as_ref().is_some_and(|w| self.reads_clipboard(w));
        let pastes = !again && wanted.as_ref().is_some_and(QueuedUse::pastes);
        if pastes && editor.back {
            // The editor that comes back takes the front, so the paste could end up in it.
            self.queue_toast(neutral(ToastMessage::NotPastedWindowChanged));
        } else if let Some(wanted) = wanted {
            // The Panel may be off screen, put away by the focus going to the unlock window.
            self.with_outside(!self.visible, |ctl| {
                if again {
                    ctl.show_toast(neutral(ToastMessage::UnlockedUseAgain));
                } else {
                    ctl.run_queued(wanted);
                }
            });
            // That toast took the place of what was said about the editor.
            if editor.lost {
                self.queue_toast(neutral(ToastMessage::TypedTextLost { done: None }));
            } else if editor.waits {
                self.queue_toast(neutral(ToastMessage::UnlockedEditorWaits));
            }
        }
        // The unlock window had the foreground; the Panel that asked for it is where the user
        // goes on, so it is shown again and takes the keyboard.
        // After a paste they go on in the other app, and its keys must not end up in the Panel.
        if panel_returns && !pastes {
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
    /// revealed row is hidden again, and what is typed in a sensitive editor or quick-add box is held
    /// in memory until the unlock. Does nothing without a master password (the OS-only key
    /// opens at start-up and has nothing to ask for).
    pub fn lock_now(&mut self) {
        if !self.lock.set {
            return;
        }
        // A use that waits for an unlock is not one the user still wants.
        if let Prompt::Open { wanted, .. } = &mut self.lock.prompt {
            *wanted = None;
        }
        // A paste still waiting for its target ends first: its restore needs the store and its
        // clipboard bookkeeping must see the item before the key goes.
        self.drain_paste();
        // A backup's password prompt closes: its key could not be kept in a locked library.
        self.withdraw_backup_key_offer();
        self.lock.accepted = None;
        // A change or removal still being derived must not reopen what is being locked.
        self.invalidate_master();
        // A Hello step under way is told to stop and its outcome is refused; the sealed copy stays
        // (it is what Hello unlocks with).
        self.give_up_hello_step(true);
        // Sensitive text in an open editor or a quick-add box is sealed under the key before it goes.
        let parked = self.park_sensitive_texts();
        self.store.lock_key_ring();
        self.index_cache.forget_recent();
        // A sensitive copy still on the clipboard does not outlive the lock.
        self.clear_pending_clipboard_now();
        self.revealed = None;
        self.panel_revealed = None;
        self.panel_viewer = None;
        self.panel_grid = false;
        self.viewer_pics.get_mut().clear();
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
        self.last_answers.clear();
        if let Some(fill) = &mut self.fill {
            fill.forget_answers();
        }
        // The fill form of a sensitive template holds the decrypted template and its answers.
        if self.close_sensitive_fill() {
            self.show_toast(neutral(ToastMessage::LockedFillClosed));
        }
        self.refresh_or_notice("locking");
    }
}
