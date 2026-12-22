//! Where the key of a backup's sensitive items comes from: the one path "Restore", "Rebuild from
//! backup" and the restore preview share (SPEC 5.7, docs/crypto.md).
//!
//! A backup with sealed items carries the key record they were sealed under (one data key per
//! backup). Before the backup is read, [`Controller::prepare_backup_key`] finds out how that
//! record opens; after it is read, [`BackupKey::left_out`] says how many items stayed sealed and
//! why, and [`Controller::ask_backup_password`] asks for the password when that is what is
//! missing, before anything is written. An ordinary import of a `.snipdeck` file does none of
//! this, by design: it never takes over the key of the file.

use std::path::{Path, PathBuf};

use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};
use snipdeck_portable::ImportReport;
use snipdeck_store::crypto::{CryptoError, DataKey, KeyProviderError, KeyRecord, open_history};

use super::{Controller, Effect, Library, MasterOp, Prompt, neutral, ring_on};
use crate::{host::ClipboardText, toast::ToastMessage};

/// Sensitive items of a backup that stay out of the library, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftOut {
    /// How many.
    pub count: usize,
    /// Why no key opened them.
    pub why: LeftOutWhy,
}

/// Why no key opened a backup's sensitive items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftOutWhy {
    /// They need the backup's master password, and the restore will ask for it (a preview).
    AsksPassword,
    /// The backup's master password was asked for and not entered.
    NoPassword,
    /// Another Windows account or PC sealed the backup's key. Nothing here can open it.
    OtherAccount,
    /// Windows key protection does not work at the moment.
    KeyStore,
    /// The backup names no key, and none of the library's opened them.
    NoKey,
    /// The backup's key is open and they still do not open.
    Damaged,
    /// The library is locked, so its own keys could not be tried (a preview).
    LibraryLocked,
}

/// How the key record a backup carries opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opens {
    /// It is the library's own record.
    Own,
    /// The Windows account alone opens it.
    Account,
    /// It takes the master password the backup was made under.
    Password,
    /// It takes a password that was entered since the library was last locked.
    PasswordGiven,
    /// Another Windows account or PC sealed it.
    OtherAccount,
    /// It is damaged.
    BadRecord,
    /// The key protection failed.
    KeyStore,
    /// There is no record, or no key protection to open one with.
    No,
}

/// What is known of the key of one backup while it is being restored, rebuilt from or previewed.
#[derive(Debug)]
pub(in crate::controller) struct BackupKey {
    backup: PathBuf,
    /// The key record and key history the backup carries.
    record: Option<(KeyRecord, Option<Vec<u8>>)>,
    opens: Opens,
    /// Its data key, if it opened.
    key: Option<DataKey>,
    /// The user left this backup's password prompt: it goes ahead without its key this once.
    declined: bool,
    /// The library was locked when this was worked out (only a preview goes on then).
    locked: bool,
}

/// A backup's key record whose password is being asked for. In no store yet.
#[derive(Debug)]
pub(super) struct Offer {
    pub(super) record: KeyRecord,
    pub(super) history: Option<Vec<u8>>,
    pub(super) backup: PathBuf,
}

/// A backup's data key that a password opened, and the record it belongs to.
#[derive(Debug)]
pub(super) struct Accepted {
    record: KeyRecord,
    key: DataKey,
}

impl BackupKey {
    /// The keys to read the backup with beside the library's own, in memory only: its data key,
    /// if it opened, and those of its history.
    pub(in crate::controller) fn keys(&self) -> Vec<DataKey> {
        let Some((_, history, opened)) = self.material() else {
            return Vec::new();
        };
        let older = history
            .and_then(|history| open_history(&opened, &history).ok())
            .unwrap_or_default();
        std::iter::once(opened).chain(older).collect()
    }

    /// The record, the history and the data key, if it opened.
    pub(in crate::controller) fn material(&self) -> Option<(KeyRecord, Option<Vec<u8>>, DataKey)> {
        let (record, history) = self.record.clone()?;
        Some((record, history, self.key.as_ref()?.duplicate()?))
    }

    /// The sensitive items the read backup leaves out, if any, and why.
    pub(in crate::controller) fn left_out(&self, report: &ImportReport) -> Option<LeftOut> {
        let why = match self.opens {
            // One key seals a whole backup: with some items open, no other key would help.
            _ if report.sensitive_opened > 0 => LeftOutWhy::Damaged,
            Opens::OtherAccount => LeftOutWhy::OtherAccount,
            Opens::Account | Opens::BadRecord => LeftOutWhy::Damaged,
            _ if self.locked => LeftOutWhy::LibraryLocked,
            Opens::Own | Opens::PasswordGiven => LeftOutWhy::Damaged,
            Opens::Password if self.declined => LeftOutWhy::NoPassword,
            Opens::Password => LeftOutWhy::AsksPassword,
            Opens::KeyStore => LeftOutWhy::KeyStore,
            Opens::No => LeftOutWhy::NoKey,
        };
        (report.sensitive_skipped > 0).then_some(LeftOut {
            count: report.sensitive_skipped,
            why,
        })
    }
}

/// How a record that did not open is named.
fn not_opened(error: &CryptoError) -> Opens {
    match error {
        CryptoError::Provider(KeyProviderError::Rejected) => Opens::OtherAccount,
        CryptoError::Provider(KeyProviderError::Unavailable(_)) => Opens::KeyStore,
        _ => Opens::BadRecord,
    }
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    /// Works out how the key of `backup` opens; nothing is stored. With `write` (a restore or a
    /// rebuild, not a preview) an earlier prompt ends and an answer to it is used up. A password
    /// is not asked for here: only reading the backup tells whether it is needed.
    pub(in crate::controller) fn prepare_backup_key(
        &mut self,
        backup: &Path,
        write: bool,
    ) -> BackupKey {
        let declined = if write {
            // A record offered by an earlier restore is not kept for this one.
            self.withdraw_backup_key_offer();
            // The user left this backup's prompt: this one restore goes ahead without its key
            // (the owner's call, review of #228); the next one asks again.
            self.lock.declined.take()
        } else {
            self.lock.declined.clone()
        }
        .is_some_and(|left| left == backup);
        let (record, unread) = match snipdeck_portable::archive_key_material(backup) {
            Ok(Some((record, history))) => match KeyRecord::from_bytes(record) {
                Ok(record) => (Some((record, history)), Opens::No),
                Err(_) => (None, Opens::BadRecord),
            },
            // An archive that cannot be read fails with its own message when it is read.
            Ok(None) | Err(_) => (None, Opens::No),
        };
        let (opens, key) = record
            .as_ref()
            .map_or((unread, None), |(record, _)| self.how_it_opens(record));
        BackupKey {
            backup: backup.to_owned(),
            record,
            opens,
            key,
            declined,
            locked: self.library_locked(),
        }
    }

    fn how_it_opens(&self, record: &KeyRecord) -> (Opens, Option<DataKey>) {
        // Open, or waiting for its own password; a library whose own key broke falls through to
        // why it does not open.
        if (self.store.is_unlocked() || self.library_locked())
            && matches!(self.store.key_record(), Ok(Some(own)) if own == *record)
        {
            return (Opens::Own, None);
        }
        let Some(provider) = self.editor_env.keys.as_deref() else {
            return (Opens::No, None);
        };
        let ring = ring_on(provider, self.lock.kdf);
        match ring.has_password(record) {
            Ok(true) => match &self.lock.accepted {
                Some(given) if given.record == *record => {
                    (Opens::PasswordGiven, given.key.duplicate())
                }
                _ => (Opens::Password, None),
            },
            Ok(false) => match ring.unlock(record, None) {
                Ok(key) => (Opens::Account, Some(key)),
                Err(e) => (not_opened(&e), None),
            },
            Err(e) => (not_opened(&e), None),
        }
    }

    /// Puts the backup's key, if it opened, into the library, so that later restores have it too:
    /// as its key ring if it has none, and into its key history otherwise. Its own key ring is
    /// never replaced. An error means the library has no key to seal the backup's items with
    /// (one that could not be added to the history is only traced: this restore has it in
    /// memory).
    pub(in crate::controller) fn keep_backup_key(
        &mut self,
        key: &BackupKey,
    ) -> snipdeck_store::Result<()> {
        let Some((record, history, opened)) = key.material() else {
            return Ok(());
        };
        if self.store.key_ring_exists()? {
            if let Err(e) = self.store.remember_key(opened, history.as_deref()) {
                crate::trace!("backup key not kept: {e}");
            }
            return Ok(());
        }
        self.store
            .adopt_key_ring(opened, &record, history.as_deref())?;
        let left = self.store.take_left_plain();
        if !left.is_empty() {
            self.show_toast(super::not_encrypted(None, left));
        }
        self.refresh_master();
        self.sync_recent_gate();
        Ok(())
    }

    /// The backup has been read and nothing is written yet: whether its password has to be asked
    /// for first. `true`: the unlock window is asked for, the toast says how many items wait for
    /// it, and the caller stops (the user starts again once the password is in, or without it).
    pub(in crate::controller) fn ask_backup_password(
        &mut self,
        key: &BackupKey,
        report: &ImportReport,
    ) -> bool {
        let Some(LeftOut {
            count,
            why: LeftOutWhy::AsksPassword,
        }) = key.left_out(report)
        else {
            return false;
        };
        let Some((record, history)) = &key.record else {
            return false;
        };
        self.withdraw_backup_key_offer();
        // An unlock already being derived is for another record.
        self.give_up_unlock();
        self.lock.offered = Some(Offer {
            record: record.clone(),
            history: history.clone(),
            backup: key.backup.clone(),
        });
        self.lock.prompt = Prompt::Open {
            panel_returns: false,
            wanted: None,
            quitting: false,
        };
        // The user is about to type: the idle lock (which closes this prompt) starts over.
        self.note_activity();
        self.pending.push(Effect::OpenUnlock);
        self.show_toast(neutral(ToastMessage::BackupNeedsPassword { count }));
        true
    }

    /// Whether the unlock window asks for the password of a backup, not the library's own.
    #[must_use]
    pub fn unlock_is_for_backup(&self) -> bool {
        self.lock.offered.is_some()
    }

    /// The password opened the record on offer: its key goes into the library, as its key ring
    /// if it has none and into its key history otherwise, and stays in memory until the library
    /// locks. `true`: the library itself was opened by it. A library that cannot keep it (a
    /// damaged one, about to be rebuilt) is no obstacle: the key in memory is what the next
    /// restore or rebuild uses.
    pub(super) fn take_offered_key(&mut self, key: DataKey) -> bool {
        let Some(offer) = self.lock.offered.take() else {
            return false;
        };
        let history = offer.history.as_deref();
        self.lock.accepted = key.duplicate().map(|key| Accepted {
            record: offer.record.clone(),
            key,
        });
        let kept = self.store.key_ring_exists().and_then(|own_ring| {
            if own_ring {
                self.store.remember_key(key, history)?;
            } else {
                self.store.adopt_key_ring(key, &offer.record, history)?;
            }
            Ok(!own_ring)
        });
        match kept {
            Ok(opens_library) => {
                self.lock.set |= opens_library;
                opens_library
            }
            Err(e) => {
                crate::trace!("backup key not kept: {e}");
                false
            }
        }
    }

    /// Takes the offered record back and closes its prompt. A password being checked for it is
    /// given up: its key belongs to no other record.
    pub(super) fn withdraw_backup_key_offer(&mut self) {
        if self.lock.offered.take().is_some() {
            self.lock.prompt = Prompt::Closed;
            self.give_up_unlock();
        }
    }

    /// Drops the outcome of an unlock that is being derived.
    pub(super) fn give_up_unlock(&mut self) {
        if self.lock.busy == Some(MasterOp::Unlock) {
            self.invalidate_master();
        }
    }

    /// Forgets the backup key on offer, the backup whose password was left and the one whose
    /// password was entered: they belong to the library that is gone (erased).
    pub(in crate::controller) fn forget_backup_key_offer(&mut self) {
        self.withdraw_backup_key_offer();
        self.lock.declined = None;
        self.lock.accepted = None;
    }
}
