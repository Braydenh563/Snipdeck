/// Shorthand for results of storage calls.
pub type Result<T, E = Error> = core::result::Result<T, E>;

/// Everything that can go wrong in storage.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// No live record with this id; it never existed, was purged, or is in the trash.
    #[error("{entity} {id} not found")]
    NotFound {
        /// `"board"`, `"list"`, `"item"`, `"tag"`, `"blob"` or `"key ring"`.
        entity: &'static str,
        /// The id or hash that was looked up.
        id: String,
    },
    /// The only live board cannot be deleted: a library keeps at least one.
    #[error("the only board cannot be deleted")]
    LastBoard,
    /// The default (home) board, the oldest live one, cannot be deleted: it holds the snippets
    /// the other boards group.
    #[error("the default board cannot be deleted")]
    HomeBoard,
    /// A tag with this name, ignoring case, already exists.
    #[error("a tag named `{0}` already exists")]
    TagExists(String),
    /// A tag cannot be nested under itself or under one of its own descendants, nor under a
    /// tag that is not there.
    #[error("a tag cannot be nested under itself, a tag below it or a tag that is gone")]
    TagParent,
    /// A group cannot be nested in itself, in a group inside it, in a group that is gone or
    /// that has nothing live in it, nor deeper than `MAX_GROUP_DEPTH` levels.
    #[error(
        "that group cannot be nested there: groups nest three levels deep at most, never in themselves"
    )]
    GroupParent,
    /// Another live item already has this trigger (case counts).
    #[error("the trigger `{0}` is already used by another item")]
    TriggerTaken(String),
    /// A Sensitive item cannot have a trigger: a short code must not release a secret.
    #[error("a sensitive item cannot have a trigger")]
    SensitiveTrigger,
    /// Stored data did not form a valid core value.
    #[error(transparent)]
    Core(#[from] snipdeck_core::Error),
    /// A record with this id already exists (live or in the trash).
    #[error("{entity} {id} already exists")]
    AlreadyExists {
        /// `"board"`, `"list"`, `"item"`, `"tag"` or `"key ring"`.
        entity: &'static str,
        /// The duplicate id.
        id: String,
    },
    /// Another process is using this data folder (the database is single-writer, ADR-0002).
    #[error(
        "another Snipdeck is already using the data folder `{}`; close it and try again",
        folder.display()
    )]
    Locked {
        /// The data folder.
        folder: std::path::PathBuf,
    },
    /// The store's writes are paused while a second writer holds the database for one long
    /// write (an import or a restore, `Store::pause_writes`). Nothing was changed.
    #[error("the library is busy with an import or a restore; try again when it has finished")]
    Paused,
    /// A rebuild from backup was interrupted and could not be undone on its own. No database
    /// is created; the marker stays and the next start tries again.
    #[error(
        "a rebuild of the library in `{}` was interrupted and could not be undone automatically; \
         the damaged library is set aside in `{}`. Put its files back by hand (the unfinished new \
         library may already be removed), then delete `snipdeck.rebuild` from the data folder",
        folder.display(),
        aside.display()
    )]
    RebuildInterrupted {
        /// The data folder.
        folder: std::path::PathBuf,
        /// The folder the damaged library was set aside in (a pattern when the marker is
        /// unreadable).
        aside: std::path::PathBuf,
    },
    /// The database was written by a newer Snipdeck than this one.
    #[error(
        "this data was saved by a newer Snipdeck (database format {found}, this version \
         understands up to {supported}); update Snipdeck instead of opening it with this version"
    )]
    SchemaTooNew {
        /// The version recorded in the database.
        found: u32,
        /// The newest version this build can open.
        supported: u32,
    },
    /// The file is a SQLite database, but not one of Snipdeck's.
    #[error("`{}` is not a Snipdeck database", path.display())]
    ForeignDatabase {
        /// The offending file.
        path: std::path::PathBuf,
    },
    /// `snipdeck.db` is zero bytes long but the folder holds backups, attachments or a
    /// write-ahead log: what a crashed sync client or a full disk leaves. Opening would start
    /// an empty library beside the real data, so the open is refused and nothing is changed.
    #[error(
        "the database in `{}` is empty, but the folder holds backups or attachments; restore the \
         newest backup instead of starting a new library",
        folder.display()
    )]
    EmptyDatabase {
        /// The data folder.
        folder: std::path::PathBuf,
    },
    /// A migration failed; the database was left at the previous version.
    #[error("migration to database format {version} ({name}) failed: {reason}")]
    Migration {
        /// The version being migrated to.
        version: u32,
        /// The migration's name.
        name: &'static str,
        /// What went wrong.
        reason: String,
        /// The SQLite error behind it, if any.
        #[source]
        source: Option<rusqlite::Error>,
    },
    /// A blob file does not match the hash or length recorded for it.
    #[error("blob {blob} is damaged: {reason}")]
    BlobCorrupt {
        /// The blob's hash.
        blob: String,
        /// What did not match.
        reason: String,
    },
    /// A value cannot be stored, for example a timestamp outside 1677 to 2262 or a sensitive
    /// item that carries a plaintext preview.
    #[error("cannot store this: {0}")]
    Invalid(String),
    /// The database holds something Snipdeck could not have written.
    #[error("the database is inconsistent: {0}")]
    Corrupt(String),
    /// Encrypting or decrypting, or the key ring, failed (wrong password, damaged data).
    #[error(transparent)]
    Crypto(#[from] crate::crypto::CryptoError),
    /// A new key could not be put in place because these encrypted items cannot be opened with
    /// the current one (a damaged payload, a lost attachment file). Nothing was changed: they
    /// are all of them, so that a person can decide about each and try again.
    #[error("{} encrypted item(s) cannot be opened, so the key was not changed", .0.len())]
    Unreadable(Vec<UnreadableItem>),
    /// The content of a sensitive item is encrypted, or must be, and the key ring is locked:
    /// unlock it with [`Store::unlock_key_ring`](crate::Store::unlock_key_ring) first.
    #[error("the encryption key is locked; unlock it to read or change sensitive items")]
    EncryptionLocked,
    /// SQLite reported an error.
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// The file system reported an error.
    #[error("file system error: {0}")]
    Io(#[from] std::io::Error),
}

/// An encrypted item that cannot be opened ([`Error::Unreadable`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadableItem {
    /// The item.
    pub id: snipdeck_core::ItemId,
    /// Its title, possibly empty.
    pub title: String,
    /// Where a person finds it.
    pub place: UnreadablePlace,
    /// What is wrong with it.
    pub why: UnreadableWhy,
}

/// Where an [`UnreadableItem`] is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnreadablePlace {
    /// In the library, in the list of this name.
    List(String),
    /// In the Trash, with an entry of its own.
    Trash,
    /// Inside a trashed list or board: the Trash shows that one, by this name.
    TrashedWith(String),
}

/// What is wrong with an [`UnreadableItem`]. The difference matters for what to advise: only
/// [`UnreadableWhy::Damaged`] is certain to stay that way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnreadableWhy {
    /// The stored data is there, and the library's key does not open it.
    Damaged,
    /// An attachment file is missing, incomplete or cannot be read. It may come back: a sync
    /// client that has not finished, a drive that is not connected, a file in use.
    File,
}

/// What a failed read or write comes down to, when the system says so: the cases a person can
/// do something about. Anything the system does not distinguish is [`Trouble::Other`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// The disk (or the quota on it) has no room left.
    DiskFull,
    /// Another program or another Snipdeck holds the file (a sharing violation, a busy or
    /// locked database).
    InUse,
    /// The file or folder may not be written: a permission is missing or the disk is read-only.
    NotAllowed,
    /// Nothing more specific is known.
    Other,
}

impl Trouble {
    /// The trouble behind a file system error.
    #[must_use]
    pub fn of_io(error: &std::io::Error) -> Self {
        use std::io::ErrorKind;
        // Windows: ERROR_SHARING_VIOLATION (32) and ERROR_LOCK_VIOLATION (33) have no kind of
        // their own on every toolchain.
        if cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33)) {
            return Self::InUse;
        }
        match error.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Self::DiskFull,
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => Self::NotAllowed,
            ErrorKind::ResourceBusy => Self::InUse,
            _ => Self::Other,
        }
    }

    /// The trouble behind a SQLite error.
    #[must_use]
    pub fn of_sqlite(error: &rusqlite::Error) -> Self {
        use rusqlite::ErrorCode;
        match error.sqlite_error_code() {
            Some(ErrorCode::DiskFull) => Self::DiskFull,
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked | ErrorCode::CannotOpen) => {
                Self::InUse
            }
            Some(ErrorCode::ReadOnly | ErrorCode::PermissionDenied) => Self::NotAllowed,
            _ => Self::Other,
        }
    }
}

impl Error {
    /// What this error, met while loading and opening one encrypted item, says about that item.
    /// `None`: it is about the database or this program, not about the item.
    #[must_use]
    pub fn of_unreadable_item(&self) -> Option<UnreadableWhy> {
        use crate::crypto::CryptoError;
        match self {
            Self::Crypto(CryptoError::AuthenticationFailed | CryptoError::NotEncrypted)
            | Self::Corrupt(_)
            | Self::Core(_)
            // A stored value that is not what its column holds, such as a name that is no text.
            | Self::Sqlite(
                rusqlite::Error::FromSqlConversionFailure(..)
                | rusqlite::Error::InvalidColumnType(..)
                | rusqlite::Error::IntegralValueOutOfRange(..)
                | rusqlite::Error::Utf8Error(..),
            ) => Some(UnreadableWhy::Damaged),
            Self::NotFound { .. } | Self::BlobCorrupt { .. } | Self::Io(_) => {
                Some(UnreadableWhy::File)
            }
            _ => None,
        }
    }

    /// What this error comes down to for the person: a full disk, a file in use, or nothing
    /// more specific.
    #[must_use]
    pub fn trouble(&self) -> Trouble {
        match self {
            Self::Io(e) => Trouble::of_io(e),
            Self::Sqlite(e)
            | Self::Migration {
                source: Some(e), ..
            } => Trouble::of_sqlite(e),
            Self::Locked { .. } | Self::Paused => Trouble::InUse,
            _ => Trouble::Other,
        }
    }

    /// SQLite could not open a file. It does not say why: on Windows a file that another program
    /// holds gives this too.
    #[must_use]
    pub fn is_cannot_open(&self) -> bool {
        matches!(
            self,
            Self::Sqlite(e) | Self::Migration { source: Some(e), .. }
                if e.sqlite_error_code() == Some(rusqlite::ErrorCode::CannotOpen)
        )
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Error as Io, ErrorKind};

    use super::*;
    use crate::crypto::CryptoError;

    /// Only what no wait can mend is called damaged, and a failing database blames no item.
    #[test]
    fn an_item_is_called_damaged_only_when_its_data_is_there_and_does_not_open() {
        for damaged in [
            Error::Crypto(CryptoError::AuthenticationFailed),
            Error::Crypto(CryptoError::NotEncrypted),
            Error::Corrupt("x".to_owned()),
        ] {
            assert_eq!(damaged.of_unreadable_item(), Some(UnreadableWhy::Damaged));
        }
        for file in [
            Error::NotFound {
                entity: "blob",
                id: "x".to_owned(),
            },
            Error::BlobCorrupt {
                blob: "x".to_owned(),
                reason: "it has 1 bytes, expected 2".to_owned(),
            },
            Error::Io(Io::from(ErrorKind::PermissionDenied)),
            Error::Io(Io::from(ErrorKind::ResourceBusy)),
        ] {
            assert_eq!(file.of_unreadable_item(), Some(UnreadableWhy::File));
        }
        for other in [
            Error::Paused,
            Error::EncryptionLocked,
            Error::Crypto(CryptoError::Random),
            Error::Sqlite(rusqlite::Error::QueryReturnedNoRows),
            Error::Sqlite(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error {
                    code: rusqlite::ErrorCode::DatabaseBusy,
                    extended_code: 5,
                },
                None,
            )),
        ] {
            assert_eq!(other.of_unreadable_item(), None, "{other}");
        }
    }

    #[test]
    fn a_full_disk_and_a_file_in_use_are_told_apart() {
        assert_eq!(
            Trouble::of_io(&Io::from(ErrorKind::StorageFull)),
            Trouble::DiskFull
        );
        assert_eq!(
            Trouble::of_io(&Io::from(ErrorKind::QuotaExceeded)),
            Trouble::DiskFull
        );
        assert_eq!(
            Trouble::of_io(&Io::from(ErrorKind::PermissionDenied)),
            Trouble::NotAllowed
        );
        assert_eq!(
            Trouble::of_io(&Io::from(ErrorKind::NotFound)),
            Trouble::Other
        );
    }

    #[test]
    fn sqlite_codes_map_to_the_same_troubles() {
        let failure = |code| {
            rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error {
                    code,
                    extended_code: 0,
                },
                None,
            )
        };
        assert_eq!(
            Error::Sqlite(failure(rusqlite::ErrorCode::DiskFull)).trouble(),
            Trouble::DiskFull
        );
        assert_eq!(
            Error::Sqlite(failure(rusqlite::ErrorCode::DatabaseBusy)).trouble(),
            Trouble::InUse
        );
        assert_eq!(
            Error::Sqlite(failure(rusqlite::ErrorCode::NotADatabase)).trouble(),
            Trouble::Other
        );
        assert_eq!(
            Error::Io(Io::from(ErrorKind::StorageFull)).trouble(),
            Trouble::DiskFull
        );
        assert_eq!(Error::EncryptionLocked.trouble(), Trouble::Other);
    }
}
