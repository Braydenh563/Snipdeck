//! The key ring on [`Store`] (review M6): the persisted key record, unlocking, and keeping
//! sensitive items encrypted. Item reads and writes encrypt and decrypt in `items.rs`.
//!
//! The data key lives in the `Store` while unlocked and is dropped (zeroized) by
//! [`Store::lock_key_ring`] or when the store is dropped. No OS-specific code is here: the
//! [`KeyRing`] brings a [`KeyProvider`](crate::crypto::KeyProvider) (DPAPI in milestone 2).

use rusqlite::{Connection, OptionalExtension};
use snipdeck_core::{BlobRef, Content, ItemId};

use crate::batch::Post;
use crate::codec::{id_bytes, id_from};
use crate::crypto::{DataKey, KeyRecord, KeyRing, Rotation, open_history, seal_history};
use crate::items::{Written, load_formats, write_formats};
use crate::store::begin;
use crate::{Error, Result, Store, UnreadableItem, UnreadablePlace, UnreadableWhy};

/// Whether a key record is stored.
pub(crate) fn ring_exists(conn: &Connection) -> Result<bool> {
    Ok(conn
        .query_row("SELECT 1 FROM key_ring WHERE id = 1", [], |_| Ok(()))
        .optional()?
        .is_some())
}

fn stored_record(conn: &Connection) -> Result<KeyRecord> {
    let bytes: Vec<u8> = conn
        .query_row("SELECT record FROM key_ring WHERE id = 1", [], |r| r.get(0))
        .optional()?
        .ok_or_else(|| Error::NotFound {
            entity: "key ring",
            id: "1".to_owned(),
        })?;
    Ok(KeyRecord::from_bytes(bytes)?)
}

fn stored_history(conn: &Connection) -> Result<Option<Vec<u8>>> {
    Ok(conn
        .query_row("SELECT history FROM key_ring WHERE id = 1", [], |r| {
            r.get(0)
        })
        .optional()?
        .flatten())
}

/// The keys the library was sealed under before `current`, newest first. Entries `current` does
/// not open (damaged, or from another key) are left out: they must not stand in the way of an
/// unlock or a password change.
fn older_keys(conn: &Connection, current: &DataKey) -> Result<Vec<DataKey>> {
    Ok(stored_history(conn)?
        .and_then(|bytes| open_history(current, &bytes).ok())
        .unwrap_or_default())
}

/// Encrypts every sensitive item whose content is still plain text (made sensitive before
/// encryption was set up), trashed ones included.
///
/// An item whose content cannot be read (a lost attachment file, a damaged row) must not keep the
/// library shut: it is left exactly as it is, still marked as not encrypted, and named. The next
/// call tries it again. A failure to write, or of the database, is no item's fault and fails.
fn encrypt_plain_sensitive(
    conn: &Connection,
    blobs: &mut crate::blobs::Blobs,
    key: &DataKey,
) -> Result<Encrypted> {
    let ids: Vec<Vec<u8>> = conn
        .prepare("SELECT id FROM items WHERE sensitive = 1 AND encrypted = 0")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut done = Encrypted::default();
    for raw in ids {
        let id: ItemId = id_from(&raw)?;
        let bytes = id_bytes(id);
        // Everything is read before anything is written, so what fails here is the item's own.
        let plain = match load_formats(conn, bytes)
            .and_then(|plain| crate::items::check_readable(blobs, &plain).map(|()| plain))
        {
            Ok(plain) => plain,
            Err(e) => {
                let Some(why) = e.of_unreadable_item() else {
                    return Err(e);
                };
                done.left.push(unreadable_item(conn, id, why)?);
                continue;
            }
        };
        done.items += 1;
        done.old.extend(blob_refs(&plain));
        // The stored blobs it consumes are already in `old`; none came from a `put`.
        write_formats(conn, blobs, id, &plain, Some(key))?;
        conn.execute("UPDATE items SET encrypted = 1 WHERE id = ?1", [bytes])?;
        // Sensitive items are indexed by title only already; nothing to change there.
    }
    Ok(done)
}

/// What [`encrypt_plain_sensitive`] did.
#[derive(Default)]
struct Encrypted {
    /// How many items it encrypted.
    items: usize,
    /// The blobs that held their plaintext, to release and scrub after the commit.
    old: Vec<BlobRef>,
    /// The items still in plain text, because their content cannot be read.
    left: Vec<UnreadableItem>,
}

/// A key ring to store together with the sealing: its record and the key history that goes with it.
struct NewRing<'a> {
    record: &'a KeyRecord,
    history: Option<&'a [u8]>,
}

/// One transaction: stores the key ring if given and encrypts what is still plain. Without a new
/// ring the record already stored must be the one `key` was opened from, and with one it must be
/// the new record: a key nothing stored can bring back never seals anything ([`Error::Invalid`]).
fn seal_in_transaction(
    conn: &mut Connection,
    blobs: &mut crate::blobs::Blobs,
    key: &DataKey,
    new_ring: Option<&NewRing<'_>>,
    paused: bool,
) -> Result<(Encrypted, usize)> {
    let tx = begin(conn, paused)?;
    if let Some(ring) = new_ring {
        tx.execute(
            "INSERT INTO key_ring (id, record, history) VALUES (1, ?1, ?2)",
            rusqlite::params![ring.record.as_bytes(), ring.history],
        )?;
    }
    if !key.is_from(&stored_record(&tx)?) {
        return Err(foreign_key());
    }
    let encrypted = encrypt_plain_sensitive(&tx, blobs, key)?;
    let recent = crate::recent::encrypt_plain(&tx, key)?;
    tx.commit()?;
    Ok((encrypted, recent))
}

fn foreign_key() -> Error {
    Error::Invalid("the key does not belong to this library".to_owned())
}

/// One transaction: re-seals every encrypted item and Recent entry from `old` to `new` and
/// replaces the key record. `old` joins the key history, re-sealed under `new`, so a backup made
/// before the change still restores. What was still in plain text is encrypted under `new`
/// ([`encrypt_plain_sensitive`]). Returns the blobs that held old envelopes or plaintext, and the
/// items left in plain text.
///
/// An item that `old` does not open stops the change: everything rolls back, and
/// [`Error::Unreadable`] names every such item. None is skipped or deleted.
fn reseal_in_transaction(
    conn: &mut Connection,
    blobs: &mut crate::blobs::Blobs,
    old: &DataKey,
    new: &DataKey,
    record: &KeyRecord,
    paused: bool,
) -> Result<(Vec<BlobRef>, Vec<UnreadableItem>)> {
    let tx = begin(conn, paused)?;
    let ids: Vec<Vec<u8>> = tx
        .prepare("SELECT id FROM items WHERE encrypted = 1")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut stale = Vec::new();
    let mut unreadable = Vec::new();
    for raw in ids {
        let id: ItemId = id_from(&raw)?;
        let opened = load_formats(&tx, id_bytes(id)).and_then(|stored| {
            let plain = crate::items::decrypt_formats(blobs, old, id, &stored)?;
            Ok((stored, plain))
        });
        match opened {
            // Once one is known to stop the change, the others are only looked at.
            Ok(_) if !unreadable.is_empty() => {}
            Ok((stored, plain)) => {
                stale.extend(blob_refs(&stored));
                write_formats(&tx, blobs, id, &plain, Some(new))?;
            }
            Err(e) => match e.of_unreadable_item() {
                Some(why) => unreadable.push(unreadable_item(&tx, id, why)?),
                None => return Err(e),
            },
        }
    }
    if !unreadable.is_empty() {
        return Err(Error::Unreadable(unreadable));
    }
    let encrypted = encrypt_plain_sensitive(&tx, blobs, new)?;
    stale.extend(encrypted.old);
    stale.extend(crate::recent::reseal(&tx, blobs, old, new)?);
    let mut history = older_keys(&tx, old)?;
    let retired = old.duplicate().ok_or_else(|| {
        Error::Invalid("the old key could not be kept for earlier backups".to_owned())
    })?;
    history.insert(0, retired);
    tx.execute(
        "UPDATE key_ring SET record = ?1, previous = NULL, history = ?2 WHERE id = 1",
        rusqlite::params![record.as_bytes(), seal_history(new, &history)?],
    )?;
    tx.commit()?;
    Ok((stale, encrypted.left))
}

/// What a person needs to find the item `id`: its title and, for one in the Trash, the entry
/// it is under there (the rule of `crate::trash`: what was trashed on its own has its own entry).
fn unreadable_item(conn: &Connection, id: ItemId, why: UnreadableWhy) -> Result<UnreadableItem> {
    let (title, entry, name) = conn.query_row(
        "SELECT i.title,
                CASE WHEN i.deleted_at < min(coalesce(l.deleted_at, i.deleted_at + 1),
                                             coalesce(b.deleted_at, i.deleted_at + 1)) THEN 'item'
                     WHEN l.deleted_at < coalesce(b.deleted_at, l.deleted_at + 1) THEN 'list'
                     WHEN b.deleted_at IS NOT NULL THEN 'board'
                     ELSE '' END,
                CASE WHEN l.deleted_at < coalesce(b.deleted_at, l.deleted_at + 1) THEN l.name
                     WHEN b.deleted_at IS NOT NULL THEN b.name
                     ELSE l.name END
           FROM items i LEFT JOIN lists l ON l.id = i.list_id
                        LEFT JOIN boards b ON b.id = l.board_id
          WHERE i.id = ?1",
        [id_bytes(id)],
        // The row may be the damaged part: a name that is no text, a list that is gone.
        |r| Ok((lossy(r, 0)?, lossy(r, 1)?, lossy(r, 2)?)),
    )?;
    Ok(UnreadableItem {
        id,
        title,
        place: match entry.as_str() {
            "" => UnreadablePlace::List(name),
            "item" => UnreadablePlace::Trash,
            _ => UnreadablePlace::TrashedWith(name),
        },
        why,
    })
}

/// The text of a column, with a mark for each part that is no text; empty when there is none.
fn lossy(row: &rusqlite::Row<'_>, column: usize) -> rusqlite::Result<String> {
    use rusqlite::types::ValueRef;
    Ok(match row.get_ref(column)? {
        ValueRef::Text(bytes) | ValueRef::Blob(bytes) => {
            String::from_utf8_lossy(bytes).into_owned()
        }
        _ => String::new(),
    })
}

fn blob_refs(formats: &snipdeck_core::Formats) -> Vec<BlobRef> {
    let mut out = Vec::new();
    for format in formats {
        match format {
            snipdeck_core::Format::Files(files) => {
                out.extend(files.iter().filter_map(|f| blob_of(f.content())));
            }
            snipdeck_core::Format::Text(c)
            | snipdeck_core::Format::Html(c)
            | snipdeck_core::Format::Rtf(c)
            | snipdeck_core::Format::Png(c) => out.extend(blob_of(c)),
        }
    }
    out
}

fn blob_of(content: &Content) -> Option<BlobRef> {
    match content {
        Content::Blob { blob, .. } => Some(*blob),
        Content::Inline(_) => None,
    }
}

impl Store {
    /// Whether encryption has been set up ([`Store::create_key_ring`]).
    pub fn key_ring_exists(&self) -> Result<bool> {
        ring_exists(&self.conn)
    }

    /// The sensitive items that the last opening, making or changing of the key left in plain text
    /// because their content could not be read; empties the list. Nothing of them was changed, and
    /// the next opening tries again, so the person has to be told.
    pub fn take_left_plain(&mut self) -> Vec<UnreadableItem> {
        core::mem::take(&mut self.left_plain)
    }

    /// Whether any sensitive item, a trashed one included, is still stored as plain text
    /// (made sensitive before encryption was set up). Creating the key ring encrypts them.
    pub fn has_plain_sensitive(&self) -> Result<bool> {
        Ok(self.count_plain_sensitive()? > 0)
    }

    /// How many sensitive items, trashed ones included, are still stored as plain text.
    pub fn count_plain_sensitive(&self) -> Result<usize> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM items WHERE sensitive = 1 AND encrypted = 0",
            [],
            |r| r.get(0),
        )?;
        Ok(usize::try_from(n).unwrap_or(0))
    }

    /// Whether any Recent inbox entry is still stored as plain text (no key was available when
    /// it was written, or it predates schema version 5). Creating or unlocking the key ring
    /// encrypts them.
    pub fn has_plain_recent(&self) -> Result<bool> {
        crate::recent::has_plain(&self.conn)
    }

    /// The stored key record (the wrapped data key), if encryption was set up. It is safe to copy:
    /// useless without the OS binding and the master password. Erasing a library uses it to keep
    /// the key while everything else goes ([`Store::adopt_key_record`]).
    pub fn key_record(&self) -> Result<Option<KeyRecord>> {
        if !ring_exists(&self.conn)? {
            return Ok(None);
        }
        stored_record(&self.conn).map(Some)
    }

    /// The key history as stored: the data keys the library was sealed under before the last
    /// password changes, sealed under the current one (`docs/crypto.md`). Safe to copy into a
    /// backup beside [`Store::key_record`]: it opens nothing without the current data key.
    /// `None` when there is no key ring or no key was ever replaced.
    pub fn key_history(&self) -> Result<Option<Vec<u8>>> {
        stored_history(&self.conn)
    }

    /// The data keys the library was sealed under before the current one, newest first, for
    /// restoring a backup made before a password change. Empty while locked.
    pub fn older_keys(&self) -> Result<Vec<DataKey>> {
        match &self.key {
            Some(key) => older_keys(&self.conn, key),
            None => Ok(Vec::new()),
        }
    }

    /// Stores `record` and the key history that goes with it (both as a backup carries them)
    /// as this library's key ring, locked: what a library with no key ring does before it
    /// restores a backup. A `history` that is not one is left out.
    ///
    /// Fails with [`Error::AlreadyExists`] if a key ring exists; nothing changes on error.
    pub fn adopt_key_record(&mut self, record: &KeyRecord, history: Option<&[u8]>) -> Result<()> {
        if self.paused {
            return Err(Error::Paused);
        }
        if self.key_ring_exists()? {
            return Err(Error::AlreadyExists {
                entity: "key ring",
                id: "1".to_owned(),
            });
        }
        let history = history.filter(|h| crate::crypto::is_history(h));
        self.conn.execute(
            "INSERT INTO key_ring (id, record, history) VALUES (1, ?1, ?2)",
            rusqlite::params![record.as_bytes(), history],
        )?;
        Ok(())
    }

    /// Adds `key`, the data key of a backup from another key ring (opened from the record the
    /// backup carries), to this library's key history, with the older keys in that backup's
    /// own `history`: the backup then restores like one of this library's. Returns whether
    /// anything was added. With the history full, `key` replaces the oldest key and the
    /// backup's older keys are left out. Fails with [`Error::EncryptionLocked`] while locked and
    /// with [`Error::Paused`] while writes are paused.
    pub fn remember_key(&mut self, key: DataKey, history: Option<&[u8]>) -> Result<bool> {
        if self.paused {
            return Err(Error::Paused);
        }
        let Some(current) = &self.key else {
            return Err(Error::EncryptionLocked);
        };
        let mut known = older_keys(&self.conn, current)?;
        let theirs = history
            .and_then(|h| open_history(&key, h).ok())
            .unwrap_or_default();
        let max = crate::crypto::HISTORY_MAX;
        let is_new = |known: &[DataKey], candidate: &DataKey| {
            !candidate.same_as(current) && !known.iter().any(|k| k.same_as(candidate))
        };
        let mut added = false;
        // The backup's own key is what the restore that follows needs: with the history full,
        // the oldest key makes room for it.
        if is_new(&known, &key) {
            known.truncate(max - 1);
            known.push(key);
            added = true;
        }
        // Its older keys take free room only.
        for candidate in theirs {
            if known.len() < max && is_new(&known, &candidate) {
                known.push(candidate);
                added = true;
            }
        }
        if !added {
            return Ok(false);
        }
        self.conn.execute(
            "UPDATE key_ring SET history = ?1 WHERE id = 1",
            [seal_history(current, &known)?],
        )?;
        Ok(true)
    }

    /// The payloads of an encrypted item as they are stored, `SNENC2` envelopes bound to the
    /// item and slot, for a backup written while the library is locked. `None` for an item
    /// that is not encrypted. Read the contents with [`BlobStore::read`](crate::BlobStore::read).
    pub fn sealed_formats(&self, id: ItemId) -> Result<Option<snipdeck_core::Formats>> {
        let encrypted: Option<bool> = self
            .conn
            .query_row(
                "SELECT encrypted FROM items WHERE id = ?1",
                [id_bytes(id)],
                |r| r.get(0),
            )
            .optional()?;
        match encrypted {
            Some(true) => load_formats(&self.conn, id_bytes(id)).map(Some),
            _ => Ok(None),
        }
    }

    /// Sets up encryption of sensitive items: makes a new data key, stores the record
    /// that protects it (OS binding through `ring`'s provider, plus the master password if
    /// given), unlocks, and encrypts every sensitive item that is still in plain text.
    ///
    /// Fails with [`Error::AlreadyExists`] if a key ring exists; nothing changes on error.
    pub fn create_key_ring(&mut self, ring: &KeyRing<'_>, password: Option<&str>) -> Result<()> {
        if self.key_ring_exists()? {
            return Err(Error::AlreadyExists {
                entity: "key ring",
                id: "1".to_owned(),
            });
        }
        let (key, record) = ring.create(password)?;
        self.install_key_ring(key, &record)
    }

    /// Finishes [`create_key_ring`](Self::create_key_ring) for a key and record made elsewhere
    /// (by [`KeyRing::create`], possibly on another thread): stores `record`, unlocks with `key`
    /// and encrypts every sensitive item still in plain text.
    ///
    /// Fails with [`Error::AlreadyExists`] if a key ring exists and with [`Error::Invalid`] if
    /// `key` is not the one `record` protects; nothing changes on error.
    pub fn install_key_ring(&mut self, key: DataKey, record: &KeyRecord) -> Result<()> {
        self.adopt_key_ring(key, record, None)
    }

    /// [`adopt_key_record`](Self::adopt_key_record) and
    /// [`open_with_key`](Self::open_with_key) in one transaction: takes over the key ring a
    /// backup carries, with `key` opened from its `record`, and leaves the library open. An
    /// interruption leaves the library either without a key ring or with all of it.
    ///
    /// Fails with [`Error::AlreadyExists`] if a key ring exists and with [`Error::Invalid`] if
    /// `key` is not the one `record` protects; nothing changes on error.
    pub fn adopt_key_ring(
        &mut self,
        key: DataKey,
        record: &KeyRecord,
        history: Option<&[u8]>,
    ) -> Result<()> {
        if self.key_ring_exists()? {
            return Err(Error::AlreadyExists {
                entity: "key ring",
                id: "1".to_owned(),
            });
        }
        // A history this key does not open is of no use, now or later.
        let history = history.filter(|h| open_history(&key, h).is_ok());
        self.seal_and_unlock(key, Some(&NewRing { record, history }))
    }

    /// Finishes [`unlock_key_ring`](Self::unlock_key_ring) for a key opened elsewhere (by
    /// [`KeyRing::unlock`]): unlocks with `key` and encrypts any sensitive item still in plain
    /// text. Does nothing when the library is already open.
    ///
    /// Fails with [`Error::Invalid`] if `key` was not opened from the record this library
    /// stores, and with [`Error::NotFound`] without a key ring; nothing changes then. The stored
    /// payloads are not asked: a damaged one says nothing about the key.
    pub fn open_with_key(&mut self, key: DataKey) -> Result<()> {
        if self.is_unlocked() {
            return Ok(());
        }
        self.seal_and_unlock(key, None)
    }

    /// Unlocks the stored key ring for this session, so sensitive items can be read and
    /// written. Fails with [`Error::NotFound`] if there is none and
    /// [`Error::Crypto`] for a wrong or missing password or a record this OS user cannot open.
    ///
    /// Any sensitive item still in plain text is encrypted on the way; one whose content cannot be
    /// read stays as it is and never keeps the library shut ([`take_left_plain`](Self::take_left_plain)).
    pub fn unlock_key_ring(&mut self, ring: &KeyRing<'_>, password: Option<&str>) -> Result<()> {
        let record = stored_record(&self.conn)?;
        let key = ring.unlock(&record, password)?;
        self.seal_and_unlock(key, None)
    }

    /// Whether the stored key needs a master password to open. `false` when there is no key
    /// ring. Opens the OS binding but not the data key, so it works while locked.
    pub fn has_master_password(&self, ring: &KeyRing<'_>) -> Result<bool> {
        if !ring_exists(&self.conn)? {
            return Ok(false);
        }
        Ok(ring.has_password(&stored_record(&self.conn)?)?)
    }

    /// Sets, changes or removes the master password (`new`; `None` removes it) and **rotates
    /// the data key**: every encrypted item and Recent entry is re-sealed under a fresh key in
    /// one transaction. `current` is the present password. Slow (key derivation); the app runs
    /// [`KeyRing::rotate`] on a worker and finishes with [`Store::rotate_key_ring`].
    pub fn change_master_password(
        &mut self,
        ring: &KeyRing<'_>,
        current: Option<&str>,
        new: Option<&str>,
    ) -> Result<()> {
        let record = stored_record(&self.conn)?;
        let rotation = ring.rotate(&record, current, new)?;
        self.rotate_key_ring(rotation)
    }

    /// Finishes a [`KeyRing::rotate`] made elsewhere: re-seals every encrypted payload from
    /// `rotation.old` to `rotation.new`, stores `rotation.record`, and leaves the library open
    /// under the new key. One transaction, so a crash leaves either the old key and record with
    /// the old payloads or the new ones, never a mix. No older key record is kept, and the
    /// blobs that held old envelopes are scrubbed.
    ///
    /// `rotation.old` must be the key the library is sealed under: the one held while unlocked
    /// or, while locked, the one its record protects. Otherwise [`Error::Invalid`] and
    /// nothing changes. Fails with [`Error::NotFound`] if there is no key ring, and with
    /// [`Error::Unreadable`] if some encrypted items cannot be opened: it names them all, and
    /// the library stays as it was.
    pub fn rotate_key_ring(&mut self, rotation: Rotation) -> Result<()> {
        let Rotation { old, new, record } = rotation;
        let stored = stored_record(&self.conn)?;
        let matches = match &self.key {
            Some(held) => held.same_as(&old),
            None => old.is_from(&stored),
        };
        if !matches || !new.is_from(&record) {
            return Err(foreign_key());
        }
        let mark = self.blobs.mark();
        let resealed = reseal_in_transaction(
            &mut self.conn,
            &mut self.blobs,
            &old,
            &new,
            &record,
            self.paused,
        );
        let (stale, left) = match resealed {
            Ok(done) => {
                self.blobs.end_log();
                done
            }
            Err(e) => {
                self.blobs.rewind(mark);
                self.blobs.end_log();
                return Err(e);
            }
        };
        self.blobs.clear_transient();
        self.key = Some(new);
        self.left_plain = left;
        let mut post = Post::default();
        post.written(Written::default(), stale, true);
        self.finish(post);
        Ok(())
    }

    /// Forgets the data key and every decrypted payload held in memory. Encrypted content
    /// cannot be read or written until [`Store::unlock_key_ring`] (the idle timeout of
    /// SPEC §5.7).
    pub fn lock_key_ring(&mut self) {
        self.key = None;
        self.left_plain.clear();
        self.blobs.clear_transient();
    }

    /// Whether the data key is available.
    pub fn is_unlocked(&self) -> bool {
        self.key.is_some()
    }

    /// The unlocked data key, for encrypting an export with the same key.
    pub fn data_key(&self) -> Option<&DataKey> {
        self.key.as_ref()
    }

    /// A second copy of the unlocked data key, for a library that is moved to a new database
    /// file ("Rebuild from backup") and must open it with the same key. `None` while locked.
    #[doc(hidden)]
    pub fn duplicate_data_key(&self) -> Option<DataKey> {
        self.key.as_ref().and_then(DataKey::duplicate)
    }

    /// Holds `bytes` for a new sensitive item without writing them to disk: small payloads
    /// are inline as usual, larger ones stay in memory until the item they are attached to is
    /// written (encrypted, or as plain text if the item is not sensitive after all). Use it
    /// instead of [`BlobStore::put`](crate::BlobStore::put) for sensitive captures; `put`
    /// would write the plaintext to the blob folder first.
    pub fn put_sensitive(&mut self, bytes: Vec<u8>) -> Result<Content> {
        self.blobs.put_transient(bytes)
    }

    fn seal_and_unlock(&mut self, key: DataKey, new_ring: Option<&NewRing<'_>>) -> Result<()> {
        // The envelope blobs are files: when the transaction fails they must go with it, as in
        // `Store::transaction`.
        let mark = self.blobs.mark();
        let sealed =
            seal_in_transaction(&mut self.conn, &mut self.blobs, &key, new_ring, self.paused);
        let (encrypted, recent) = match sealed {
            Ok(done) => {
                self.blobs.end_log();
                done
            }
            Err(e) => {
                self.blobs.rewind(mark);
                self.blobs.end_log();
                return Err(e);
            }
        };
        self.key = Some(key);
        self.left_plain = encrypted.left;
        if encrypted.items > 0 || recent > 0 {
            let mut post = Post::default();
            post.written(Written::default(), encrypted.old, true);
            self.finish(post);
        }
        Ok(())
    }
}
