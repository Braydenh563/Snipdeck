//! The library bound the controller works over, and its implementation for the real store.

use snipdeck_store::{
    Batch, BlobStore, BoardRepo, GroupRepo, ItemRepo, ListRepo, RecentRepo, Store, TagRepo,
    TrashRepo, TriggerRepo,
    crypto::{DataKey, KeyRecord, KeyRing, Rotation},
};

/// What the controller needs from the library: every repository trait in one bound, and a way
/// to make several writes land together (or not at all).
pub trait Library:
    BoardRepo
    + ListRepo
    + ItemRepo
    + TagRepo
    + TrashRepo
    + GroupRepo
    + BlobStore
    + RecentRepo
    + TriggerRepo
{
    /// Runs `f` in one store transaction: what it does through the [`Batch`] commits together
    /// when `f` returns `Ok`, and none of it happens when it returns `Err`.
    ///
    /// # Errors
    ///
    /// What `f` returns, or the store failing to begin or commit.
    fn atomically<T>(
        &mut self,
        f: impl FnOnce(&mut Batch<'_>) -> snipdeck_store::Result<T>,
    ) -> snipdeck_store::Result<T>;

    /// Whether encryption of sensitive items has been set up.
    ///
    /// # Errors
    ///
    /// The store failing to read.
    fn key_ring_exists(&self) -> snipdeck_store::Result<bool>;

    /// Whether any sensitive item, a trashed one included, is stored as plain text (it was made
    /// sensitive before a key existed). Setting up encryption encrypts it.
    ///
    /// # Errors
    ///
    /// The store failing to read.
    fn has_plain_sensitive(&self) -> snipdeck_store::Result<bool>;

    /// The sensitive items the last opening of the key left in plain text
    /// ([`Store::take_left_plain`]).
    fn take_left_plain(&mut self) -> Vec<snipdeck_store::UnreadableItem>;

    /// Whether any Recent inbox entry is stored as plain text (kept before a key existed, or by
    /// version 4). Setting up encryption encrypts it.
    ///
    /// # Errors
    ///
    /// The store failing to read.
    fn has_plain_recent(&self) -> snipdeck_store::Result<bool>;

    /// Sets up encryption, with a master password if `password` is `Some`, and leaves the library
    /// unlocked.
    ///
    /// # Errors
    ///
    /// The key could not be made or wrapped, or the store failed.
    fn create_key_ring(
        &mut self,
        ring: &KeyRing<'_>,
        password: Option<&str>,
    ) -> snipdeck_store::Result<()>;

    /// Opens the stored key. `password` is the master password, `None` when none is set.
    ///
    /// # Errors
    ///
    /// The key does not open (a wrong or missing password, another user's key), or the store
    /// failed.
    fn unlock_key_ring(
        &mut self,
        ring: &KeyRing<'_>,
        password: Option<&str>,
    ) -> snipdeck_store::Result<()>;

    /// Whether the stored key needs a master password (`false` with no key).
    ///
    /// # Errors
    ///
    /// The OS binding rejected the record, or the store failed.
    fn has_master_password(&self, ring: &KeyRing<'_>) -> snipdeck_store::Result<bool>;

    /// The stored key record, if encryption was set up. A master password step re-wraps a copy of
    /// it elsewhere ([`crate::master_job::MasterJob`]).
    ///
    /// # Errors
    ///
    /// The store failing to read.
    fn key_record(&self) -> snipdeck_store::Result<Option<KeyRecord>>;

    /// Stores a backup's key record and key history as this library's key ring, locked
    /// ([`Store::adopt_key_record`]).
    ///
    /// # Errors
    ///
    /// The library already has a key ring, the history is not one, or the store failed.
    fn adopt_key_record(
        &mut self,
        record: &KeyRecord,
        history: Option<&[u8]>,
    ) -> snipdeck_store::Result<()>;

    /// Takes over a key record and key history opened elsewhere as this library's key ring, and
    /// leaves the library open ([`Store::adopt_key_ring`]).
    ///
    /// # Errors
    ///
    /// The library already has a key ring, the key is not the record's, or the store failed.
    /// Nothing changes on error.
    fn adopt_key_ring(
        &mut self,
        key: DataKey,
        record: &KeyRecord,
        history: Option<&[u8]>,
    ) -> snipdeck_store::Result<()>;

    /// Adds a backup's data key (and that backup's older keys) to the key history
    /// ([`Store::remember_key`]).
    ///
    /// # Errors
    ///
    /// The library is locked, or the store failed.
    fn remember_key(
        &mut self,
        key: DataKey,
        history: Option<&[u8]>,
    ) -> snipdeck_store::Result<bool>;

    /// The data keys the library was sealed under before the current one, newest first; empty
    /// while locked ([`Store::older_keys`]).
    ///
    /// # Errors
    /// The database could not be read.
    fn older_data_keys(&self) -> snipdeck_store::Result<Vec<DataKey>>;

    /// Finishes setting up encryption with a key and record made elsewhere, and leaves the library
    /// unlocked.
    ///
    /// # Errors
    ///
    /// A key ring exists already, or the store failed. Nothing changes on error.
    fn install_key_ring(&mut self, key: DataKey, record: &KeyRecord) -> snipdeck_store::Result<()>;

    /// Opens the library with a key opened elsewhere. Does nothing when it is open.
    ///
    /// # Errors
    ///
    /// The store failed.
    fn open_with_key(&mut self, key: DataKey) -> snipdeck_store::Result<()>;

    /// Whether writes through this library are refused while a worker writes beside it
    /// ([`Store::writes_paused`]).
    fn writes_paused(&self) -> bool;

    /// Re-seals everything under the new data key of a rotation made elsewhere (a set, changed
    /// or removed master password) and leaves the library open.
    ///
    /// # Errors
    ///
    /// There is no key ring, the old key is not this library's, or the store failed. Nothing
    /// changes on error.
    fn rotate_key_ring(&mut self, rotation: Rotation) -> snipdeck_store::Result<()>;

    /// Forgets the key and every decrypted payload held in memory (the idle lock).
    fn lock_key_ring(&mut self);

    /// Whether the key is open.
    fn is_unlocked(&self) -> bool;

    /// A second copy of the open key (to seal under Windows Hello); `None` while locked.
    fn duplicate_data_key(&self) -> Option<DataKey>;

    /// A mark of the folder the library is in ([`Store::folder_mark`]).
    fn folder_mark(&self, salt: &str) -> String;
}

impl Library for Store {
    fn atomically<T>(
        &mut self,
        f: impl FnOnce(&mut Batch<'_>) -> snipdeck_store::Result<T>,
    ) -> snipdeck_store::Result<T> {
        self.transaction(f)
    }

    fn key_ring_exists(&self) -> snipdeck_store::Result<bool> {
        Store::key_ring_exists(self)
    }

    fn has_plain_sensitive(&self) -> snipdeck_store::Result<bool> {
        Store::has_plain_sensitive(self)
    }

    fn take_left_plain(&mut self) -> Vec<snipdeck_store::UnreadableItem> {
        Store::take_left_plain(self)
    }

    fn has_plain_recent(&self) -> snipdeck_store::Result<bool> {
        Store::has_plain_recent(self)
    }

    fn create_key_ring(
        &mut self,
        ring: &KeyRing<'_>,
        password: Option<&str>,
    ) -> snipdeck_store::Result<()> {
        Store::create_key_ring(self, ring, password)
    }

    fn unlock_key_ring(
        &mut self,
        ring: &KeyRing<'_>,
        password: Option<&str>,
    ) -> snipdeck_store::Result<()> {
        Store::unlock_key_ring(self, ring, password)
    }

    fn has_master_password(&self, ring: &KeyRing<'_>) -> snipdeck_store::Result<bool> {
        Store::has_master_password(self, ring)
    }

    fn key_record(&self) -> snipdeck_store::Result<Option<KeyRecord>> {
        Store::key_record(self)
    }

    fn adopt_key_record(
        &mut self,
        record: &KeyRecord,
        history: Option<&[u8]>,
    ) -> snipdeck_store::Result<()> {
        Store::adopt_key_record(self, record, history)
    }

    fn adopt_key_ring(
        &mut self,
        key: DataKey,
        record: &KeyRecord,
        history: Option<&[u8]>,
    ) -> snipdeck_store::Result<()> {
        Store::adopt_key_ring(self, key, record, history)
    }

    fn remember_key(
        &mut self,
        key: DataKey,
        history: Option<&[u8]>,
    ) -> snipdeck_store::Result<bool> {
        Store::remember_key(self, key, history)
    }

    fn older_data_keys(&self) -> snipdeck_store::Result<Vec<DataKey>> {
        Store::older_keys(self)
    }

    fn install_key_ring(&mut self, key: DataKey, record: &KeyRecord) -> snipdeck_store::Result<()> {
        Store::install_key_ring(self, key, record)
    }

    fn open_with_key(&mut self, key: DataKey) -> snipdeck_store::Result<()> {
        Store::open_with_key(self, key)
    }

    fn writes_paused(&self) -> bool {
        Store::writes_paused(self)
    }

    fn rotate_key_ring(&mut self, rotation: Rotation) -> snipdeck_store::Result<()> {
        Store::rotate_key_ring(self, rotation)
    }

    fn lock_key_ring(&mut self) {
        Store::lock_key_ring(self);
    }

    fn is_unlocked(&self) -> bool {
        Store::is_unlocked(self)
    }

    fn duplicate_data_key(&self) -> Option<DataKey> {
        Store::duplicate_data_key(self)
    }

    fn folder_mark(&self, salt: &str) -> String {
        Store::folder_mark(self, salt)
    }
}
