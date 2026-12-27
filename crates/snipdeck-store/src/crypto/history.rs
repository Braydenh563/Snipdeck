//! The key history: the data keys a library was sealed under before, each sealed under the
//! current one (`docs/crypto.md`, "Backups across a key rotation"). It lets a backup made
//! before a password change restore; it opens nothing without the current data key.
//!
//! Layout: `"SNKH1" | entry*`, each entry `nonce (24) | ciphertext (32) | tag (16)`, newest
//! first. The whole blob is re-sealed at every rotation.

use super::CryptoError;
use super::aead::{NONCE_LEN, TAG_LEN, open, seal};
use super::key::{DataKey, KEY_LEN};

const MAGIC: &[u8; 5] = b"SNKH1";
const ENTRY_LEN: usize = NONCE_LEN + KEY_LEN + TAG_LEN;
/// The most older keys kept; a rotation past it drops the oldest.
pub const HISTORY_MAX: usize = 32;

/// Seals `older` (newest first) under `current`. More than [`HISTORY_MAX`] keys are cut to the
/// newest.
///
/// # Errors
///
/// [`CryptoError::Random`] or [`CryptoError::Primitive`].
pub fn seal_history(current: &DataKey, older: &[DataKey]) -> Result<Vec<u8>, CryptoError> {
    let kept = &older[..older.len().min(HISTORY_MAX)];
    let mut out = Vec::with_capacity(MAGIC.len() + kept.len() * ENTRY_LEN);
    out.extend_from_slice(MAGIC);
    for key in kept {
        out.extend_from_slice(&seal(current.expose(), MAGIC, key.expose().as_slice())?);
    }
    Ok(out)
}

/// Whether `bytes` have the shape of a history (header, whole entries, at most
/// [`HISTORY_MAX`]). Says nothing about which key opens it.
#[must_use]
pub fn is_history(bytes: &[u8]) -> bool {
    bytes
        .strip_prefix(MAGIC.as_slice())
        .is_some_and(|b| b.len() % ENTRY_LEN == 0 && b.len() / ENTRY_LEN <= HISTORY_MAX)
}

/// Opens a blob made by [`seal_history`]: the older keys, newest first. An entry that does not
/// open (a damaged byte) is left out and takes no other with it: each may be the only key to a
/// backup.
///
/// # Errors
///
/// [`CryptoError::InvalidKeyRecord`] for bytes that are not a history (or hold more than
/// [`HISTORY_MAX`] entries); [`CryptoError::AuthenticationFailed`] when it has entries and
/// `current` opens none of them.
pub fn open_history(current: &DataKey, bytes: &[u8]) -> Result<Vec<DataKey>, CryptoError> {
    let body = bytes
        .strip_prefix(MAGIC.as_slice())
        .filter(|b| b.len() % ENTRY_LEN == 0 && b.len() / ENTRY_LEN <= HISTORY_MAX)
        .ok_or(CryptoError::InvalidKeyRecord)?;
    let keys: Vec<DataKey> = body
        .as_chunks::<ENTRY_LEN>()
        .0
        .iter()
        .filter_map(|entry| DataKey::from_slice(&open(current.expose(), MAGIC, entry).ok()?))
        .collect();
    if keys.is_empty() && !body.is_empty() {
        return Err(CryptoError::AuthenticationFailed);
    }
    Ok(keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(tag: u8) -> DataKey {
        DataKey::from_bytes([tag; KEY_LEN])
    }

    #[test]
    fn a_history_round_trips_newest_first_and_hides_the_keys() {
        let sealed = seal_history(&key(9), &[key(2), key(1)]).unwrap();
        assert_eq!(sealed.len(), 5 + 2 * 72);
        assert!(!sealed.windows(8).any(|w| w == [2_u8; 8] || w == [1_u8; 8]));
        let opened = open_history(&key(9), &sealed).unwrap();
        assert_eq!(opened.len(), 2);
        assert!(opened[0].same_as(&key(2)) && opened[1].same_as(&key(1)));
    }

    #[test]
    fn another_key_or_a_changed_byte_opens_nothing() {
        let mut sealed = seal_history(&key(9), &[key(2)]).unwrap();
        assert!(matches!(
            open_history(&key(8), &sealed),
            Err(CryptoError::AuthenticationFailed)
        ));
        let last = sealed.len() - 1;
        sealed[last] ^= 1;
        assert!(matches!(
            open_history(&key(9), &sealed),
            Err(CryptoError::AuthenticationFailed)
        ));
    }

    #[test]
    fn a_damaged_entry_takes_no_other_with_it() {
        let mut sealed = seal_history(&key(9), &[key(3), key(2), key(1)]).unwrap();
        sealed[MAGIC.len() + ENTRY_LEN] ^= 1;
        let opened = open_history(&key(9), &sealed).unwrap();
        assert_eq!(opened.len(), 2);
        assert!(opened[0].same_as(&key(3)) && opened[1].same_as(&key(1)));
    }

    #[test]
    fn foreign_cut_or_oversized_bytes_are_invalid() {
        let sealed = seal_history(&key(9), &[key(2)]).unwrap();
        for bad in [&b"SNKEY1"[..], &sealed[..sealed.len() - 1], &[]] {
            assert!(matches!(
                open_history(&key(9), bad),
                Err(CryptoError::InvalidKeyRecord)
            ));
        }
        let many: Vec<DataKey> = (0..40).map(key).collect();
        let cut = seal_history(&key(99), &many).unwrap();
        let opened = open_history(&key(99), &cut).unwrap();
        assert_eq!(opened.len(), HISTORY_MAX);
        assert!(opened[0].same_as(&key(0)), "the newest are the ones kept");
        let mut over = cut.clone();
        over.extend_from_slice(&cut[5..5 + 72]);
        assert!(matches!(
            open_history(&key(99), &over),
            Err(CryptoError::InvalidKeyRecord)
        ));
    }

    #[test]
    fn an_empty_history_is_just_the_header() {
        let sealed = seal_history(&key(9), &[]).unwrap();
        assert_eq!(sealed, b"SNKH1");
        assert!(open_history(&key(9), &sealed).unwrap().is_empty());
    }
}
