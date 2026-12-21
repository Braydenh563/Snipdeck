//! The Windows Hello copy of the data key (`docs/crypto.md` "Windows Hello").
//!
//! Hello signs a random per-seal challenge (kept with the sealed copy, so a new seal has a new
//! secret); `KEK = SHA-256("snipdeck-hello-kek-v1" || signature)`
//! seals the data key with the same AEAD as items. The result, a [`SealedKey`], remembers when
//! the password last unlocked the library; that time is part of what is sealed (the AEAD's
//! associated data), so an edited time does not open. The signer is a closure so this
//! crate needs nothing from the platform crate: the app passes
//! `|challenge| hello.sign_challenge(challenge)`.
//!
//! The copy is kept on disk between runs ([`SealedKey::to_stored`], [`SealedKey::from_stored`]) so
//! Hello can unlock right after a start (owner, 2026-12-20). What is stored is the challenge, the
//! time and the ciphertext: without a signature from the Hello credential (held by Windows, in
//! the TPM where there is one, behind the PIN or biometric) it opens nothing. The stored text
//! names the key record it was sealed for (sealed in as well), and is refused for any other.
//!
//! Because the KEK comes from a signature, the signature must be deterministic. [`SealedKey::seal`]
//! signs twice and refuses a signer whose two answers differ.

use std::time::Duration;

use sha2::{Digest as _, Sha256};
use zeroize::Zeroizing;

use super::CryptoError;
use super::aead;
use super::key::{DataKey, KEY_LEN};
use super::keyring::KeyRecord;

/// Length of the random challenge drawn for each seal.
const CHALLENGE_LEN: usize = 32;
/// The copy is unusable this long after the last password unlock (7 days).
pub const HELLO_MAX_AGE: Duration = Duration::from_hours(7 * 24);

const KEK_DOMAIN: &[u8] = b"snipdeck-hello-kek-v1";
const AAD_DOMAIN: &[u8] = b"snipdeck-hello-seal-v2";
/// The first field of the stored text; a new layout gets a new tag.
const STORED_TAG: &str = "sdh1";
const MARK_LEN: usize = 32;
const STORED_DOMAIN: &[u8] = b"snipdeck-hello-record-v1";

/// The associated data of a seal: the domain, the mark of the key record the copy is for and the
/// time of the password unlock (whole seconds). Neither can be changed in a stored copy without
/// the copy failing to open.
fn aad(mark: &[u8; MARK_LEN], password_unlock_at: Duration) -> Vec<u8> {
    let mut out = AAD_DOMAIN.to_vec();
    out.extend_from_slice(mark);
    out.extend_from_slice(&password_unlock_at.as_secs().to_le_bytes());
    out
}

/// Which key record a stored copy is for: `SHA-256(domain || record)`. The record holds no
/// plaintext key, and neither does this.
fn record_mark(record: &KeyRecord) -> [u8; MARK_LEN] {
    let mut hasher = Sha256::new();
    hasher.update(STORED_DOMAIN);
    hasher.update(record.as_bytes());
    hasher.finalize().into()
}

fn to_hex(bytes: &[u8]) -> String {
    use core::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok())
        .collect()
}

/// Why sealing or opening the Hello copy failed. `E` is the signer's own error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HelloSealError<E> {
    /// More than 7 days since the password unlock (or the clock went back); the signer was not
    /// asked.
    #[error("the Windows Hello copy has expired")]
    Expired,
    /// Two signatures of the same challenge differed: this Hello cannot be used for a key.
    #[error("Windows Hello signatures are not repeatable")]
    NotRepeatable,
    /// The signature did not open the copy, or it is damaged.
    #[error("the Windows Hello copy did not open")]
    Failed,
    /// The signer failed (cancelled, removed, ...).
    #[error("signing failed")]
    Sign(E),
}

fn new_challenge() -> Result<[u8; CHALLENGE_LEN], CryptoError> {
    Ok(*super::key::random::<CHALLENGE_LEN>()?)
}

/// `SHA-256(domain || signature)`, zeroized on drop.
fn kek(signature: &[u8]) -> Zeroizing<[u8; KEY_LEN]> {
    let mut hasher = Sha256::new();
    hasher.update(KEK_DOMAIN);
    hasher.update(signature);
    let mut out = Zeroizing::new([0_u8; KEY_LEN]);
    hasher.finalize_into((&mut *out).into());
    out
}

/// Equality without an early exit.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0_u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

/// The data key sealed under Hello, plus when the password last unlocked the library.
#[derive(Clone)]
pub struct SealedKey {
    blob: Vec<u8>,
    /// Random per seal: the value Hello signed to make the wrapping key.
    challenge: [u8; CHALLENGE_LEN],
    /// Which key record the copy is for ([`record_mark`]); sealed in.
    mark: [u8; MARK_LEN],
    password_unlock_at: Duration,
}

impl core::fmt::Debug for SealedKey {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SealedKey")
            .field("password_unlock_at", &self.password_unlock_at)
            .finish_non_exhaustive()
    }
}

impl SealedKey {
    /// Seals `key`. `sign` is asked for the signature of a fresh random challenge twice. `now` (since
    /// the Unix epoch) is the time of the password unlock that produced `key`.
    ///
    /// # Errors
    ///
    /// [`HelloSealError::Sign`] from `sign`; [`HelloSealError::NotRepeatable`] if the two
    /// signatures differ; [`HelloSealError::Failed`] if sealing fails.
    pub fn seal<E>(
        key: &DataKey,
        record: &KeyRecord,
        now: Duration,
        mut sign: impl FnMut(&[u8]) -> Result<Zeroizing<Vec<u8>>, E>,
    ) -> Result<Self, HelloSealError<E>> {
        let challenge = new_challenge().map_err(|_| HelloSealError::Failed)?;
        let first = sign(&challenge).map_err(HelloSealError::Sign)?;
        let second = sign(&challenge).map_err(HelloSealError::Sign)?;
        if !same(&first, &second) {
            return Err(HelloSealError::NotRepeatable);
        }
        let kek = kek(&first);
        let mark = record_mark(record);
        let blob = aead::seal(&kek, &aad(&mark, now), key.expose().as_slice())
            .map_err(|_| HelloSealError::Failed)?;
        Ok(Self {
            blob,
            challenge,
            mark,
            password_unlock_at: Duration::from_secs(now.as_secs()),
        })
    }

    /// Seals `key` with one signature of a fresh random challenge: one Hello prompt. Only for a Hello
    /// whose signatures [`seal`](Self::seal) already found repeatable (checked when the user turned
    /// Hello on); a signer that later changes simply fails to open the copy and the password is
    /// asked.
    ///
    /// # Errors
    ///
    /// [`HelloSealError::Sign`] from `sign`; [`HelloSealError::Failed`] if sealing fails.
    pub fn seal_once<E>(
        key: &DataKey,
        record: &KeyRecord,
        now: Duration,
        sign: impl FnOnce(&[u8]) -> Result<Zeroizing<Vec<u8>>, E>,
    ) -> Result<Self, HelloSealError<E>> {
        let challenge = new_challenge().map_err(|_| HelloSealError::Failed)?;
        let signature = sign(&challenge).map_err(HelloSealError::Sign)?;
        let kek = kek(&signature);
        let mark = record_mark(record);
        let blob = aead::seal(&kek, &aad(&mark, now), key.expose().as_slice())
            .map_err(|_| HelloSealError::Failed)?;
        Ok(Self {
            blob,
            challenge,
            mark,
            password_unlock_at: Duration::from_secs(now.as_secs()),
        })
    }

    /// Opens the key. Expired (checked first, so Hello is not prompted for nothing) or not, `sign`
    /// is only called when the copy is still valid at `now`.
    ///
    /// # Errors
    ///
    /// [`HelloSealError::Expired`], [`HelloSealError::Sign`] from `sign`, or
    /// [`HelloSealError::Failed`] when the signature does not open the copy.
    pub fn open<E>(
        &self,
        now: Duration,
        sign: impl FnOnce(&[u8]) -> Result<Zeroizing<Vec<u8>>, E>,
    ) -> Result<DataKey, HelloSealError<E>> {
        if self.is_expired(now) {
            return Err(HelloSealError::Expired);
        }
        let signature = sign(&self.challenge).map_err(HelloSealError::Sign)?;
        let kek = kek(&signature);
        let plain = aead::open(&kek, &aad(&self.mark, self.password_unlock_at), &self.blob)
            .map_err(|_| HelloSealError::Failed)?;
        DataKey::from_slice(&plain).ok_or(HelloSealError::Failed)
    }

    /// Whether the copy was sealed for `record`. A copy opens only while the library's key record
    /// is the one it was sealed for (the library was not erased or restored, the password not
    /// changed since).
    #[must_use]
    pub fn is_for(&self, record: &KeyRecord) -> bool {
        same(&self.mark, &record_mark(record))
    }

    /// The copy as text for the settings file: the tag, the mark of its key record, the time of
    /// the password unlock (seconds), the challenge and the ciphertext, in hex. No key and no
    /// signature is in it.
    #[must_use]
    pub fn to_stored(&self) -> String {
        format!(
            "{STORED_TAG}:{}:{}:{}:{}",
            to_hex(&self.mark),
            self.password_unlock_at.as_secs(),
            to_hex(&self.challenge),
            to_hex(&self.blob)
        )
    }

    /// Reads a copy back. `None` for text that is not a stored copy, or that was sealed for a key
    /// record other than `record`: such a copy must never open this library, so Hello is not
    /// asked for it. (A mark edited to match does not help: the mark is sealed in.)
    #[must_use]
    pub fn from_stored(text: &str, record: &KeyRecord) -> Option<Self> {
        let mut parts = text.split(':');
        if parts.next()? != STORED_TAG {
            return None;
        }
        let mark: [u8; MARK_LEN] = from_hex(parts.next()?)?.try_into().ok()?;
        let at = parts.next()?.parse::<u64>().ok()?;
        let challenge: [u8; CHALLENGE_LEN] = from_hex(parts.next()?)?.try_into().ok()?;
        let blob = from_hex(parts.next()?)?;
        if blob.is_empty() || parts.next().is_some() {
            return None;
        }
        let copy = Self {
            blob,
            challenge,
            mark,
            password_unlock_at: Duration::from_secs(at),
        };
        copy.is_for(record).then_some(copy)
    }

    /// When the password last unlocked the library.
    #[must_use]
    pub fn password_unlock_at(&self) -> Duration {
        self.password_unlock_at
    }

    /// Whether the copy is unusable at `now`: [`HELLO_MAX_AGE`] has passed (exactly 7 days counts)
    /// or the clock is earlier than the password unlock.
    #[must_use]
    pub fn is_expired(&self, now: Duration) -> bool {
        match now.checked_sub(self.password_unlock_at) {
            Some(age) => age >= HELLO_MAX_AGE,
            None => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::crypto::key::test_bytes;

    const T0: Duration = Duration::from_hours(500_000);

    fn key() -> DataKey {
        DataKey::from_bytes(test_bytes::<KEY_LEN>(1))
    }

    fn signer(secret: &'static [u8]) -> impl Fn(&[u8]) -> Result<Zeroizing<Vec<u8>>, ()> {
        move |challenge| {
            let mut v = secret.to_vec();
            v.extend_from_slice(challenge);
            Ok(Zeroizing::new(v))
        }
    }

    fn record(tag: u8) -> KeyRecord {
        let mut bytes = b"SNKEY1".to_vec();
        bytes.extend_from_slice(&[tag; 40]);
        KeyRecord::from_bytes(bytes).unwrap()
    }

    #[test]
    fn a_stored_copy_reads_back_and_opens() {
        let sealed = SealedKey::seal_once(&key(), &record(1), T0, signer(b"a")).unwrap();
        let text = sealed.to_stored();
        let back = SealedKey::from_stored(&text, &record(1)).expect("the same record");
        assert_eq!(back.password_unlock_at(), T0);
        assert!(back.open(T0, signer(b"a")).unwrap().same_as(&key()));
        assert_eq!(
            back.open(T0, signer(b"b")).unwrap_err(),
            HelloSealError::Failed,
            "still only the signature opens it"
        );
    }

    #[test]
    fn the_stored_text_holds_no_key_and_no_signature() {
        let secret: &'static [u8] = b"signature-secret";
        let sealed = SealedKey::seal_once(&key(), &record(1), T0, signer(secret)).unwrap();
        let text = sealed.to_stored();
        assert!(text.is_ascii());
        assert!(!text.contains(&to_hex(key().expose().as_slice())));
        assert!(!text.contains(&to_hex(secret)));
        assert!(!text.contains(&to_hex(&*kek(&signer(secret)(&sealed.challenge).unwrap()))));
    }

    #[test]
    fn a_stored_copy_is_refused_for_another_key_record() {
        let sealed = SealedKey::seal_once(&key(), &record(1), T0, signer(b"a")).unwrap();
        let text = sealed.to_stored();
        assert!(SealedKey::from_stored(&text, &record(2)).is_none());
    }

    #[test]
    fn damaged_stored_text_is_refused_not_trusted() {
        let sealed = SealedKey::seal_once(&key(), &record(1), T0, signer(b"a")).unwrap();
        let text = sealed.to_stored();
        for bad in [
            String::new(),
            "sdh1".to_owned(),
            text.replacen("sdh1", "sdh2", 1),
            format!("{text}:00"),
            text[..text.len() - 1].to_owned(),
            text.replace(':', ";"),
            format!("{}zz", &text[..text.len() - 2]),
            "sdh1:é:1:00:00".to_owned(),
            // A sign is not a hex digit, whatever a number parser makes of it.
            format!("{}+1", &text[..text.len() - 2]),
        ] {
            assert!(SealedKey::from_stored(&bad, &record(1)).is_none(), "{bad}");
        }
    }

    /// A copy kept from before a password change, its mark edited to the new record's: it reads
    /// back, and does not open.
    #[test]
    fn an_edited_record_mark_does_not_open() {
        let sealed = SealedKey::seal_once(&key(), &record(1), T0, signer(b"a")).unwrap();
        assert!(sealed.is_for(&record(1)) && !sealed.is_for(&record(2)));
        let text = sealed.to_stored();
        let edited = text.replacen(
            &to_hex(&record_mark(&record(1))),
            &to_hex(&record_mark(&record(2))),
            1,
        );
        assert_ne!(edited, text);
        let back = SealedKey::from_stored(&edited, &record(2)).expect("well formed");
        assert_eq!(
            back.open(T0, signer(b"a")).unwrap_err(),
            HelloSealError::Failed
        );
    }

    /// The 7 days cannot be stretched by editing the stored time: the time is sealed in.
    #[test]
    fn an_edited_unlock_time_does_not_open() {
        let sealed = SealedKey::seal_once(&key(), &record(1), T0, signer(b"a")).unwrap();
        let text = sealed.to_stored();
        let later = T0 + HELLO_MAX_AGE;
        let secs = T0.as_secs().to_string();
        let edited = text.replacen(&format!(":{secs}:"), &format!(":{}:", later.as_secs()), 1);
        assert_ne!(edited, text);
        let back = SealedKey::from_stored(&edited, &record(1)).expect("well formed");
        assert!(!back.is_expired(later), "the edit makes it look fresh");
        assert_eq!(
            back.open(later, signer(b"a")).unwrap_err(),
            HelloSealError::Failed,
            "but it no longer opens"
        );
        // Unedited, it has expired by then.
        let honest = SealedKey::from_stored(&text, &record(1)).unwrap();
        assert_eq!(
            honest.open(later, signer(b"a")).unwrap_err(),
            HelloSealError::Expired
        );
    }

    #[test]
    fn seal_then_open_round_trips() {
        let sealed = SealedKey::seal(&key(), &record(1), T0, signer(b"a")).unwrap();
        let opened = sealed.open(T0, signer(b"a")).unwrap();
        assert!(opened.same_as(&key()));
    }

    #[test]
    fn every_seal_signs_its_own_random_challenge_and_open_replays_it() {
        let seen = std::cell::RefCell::new(Vec::<Vec<u8>>::new());
        let rec = |c: &[u8]| {
            seen.borrow_mut().push(c.to_vec());
            signer(b"a")(c)
        };
        let a = SealedKey::seal_once(&key(), &record(1), T0, rec).unwrap();
        let b = SealedKey::seal_once(&key(), &record(1), T0, rec).unwrap();
        a.open(T0, rec).unwrap();
        let seen = seen.borrow();
        assert_ne!(seen[0], seen[1], "two seals shared a challenge");
        assert_eq!(seen[0], seen[2], "open must sign the stored challenge");
        assert!(seen[0].len() >= 32);
        // A copy opened with another copy's challenge does not open.
        let mut swapped = b.clone();
        swapped.challenge = a.challenge;
        assert_eq!(
            swapped.open(T0, signer(b"a")).unwrap_err(),
            HelloSealError::Failed
        );
    }

    #[test]
    fn seal_once_signs_once_and_opens_like_seal() {
        let calls = Cell::new(0_u8);
        let counted = |c: &[u8]| {
            calls.set(calls.get() + 1);
            signer(b"a")(c)
        };
        let sealed = SealedKey::seal_once(&key(), &record(1), T0, counted).unwrap();
        assert_eq!(calls.get(), 1);
        assert!(sealed.open(T0, signer(b"a")).unwrap().same_as(&key()));
        assert_eq!(
            sealed.open(T0, signer(b"b")).unwrap_err(),
            HelloSealError::Failed
        );
    }

    #[test]
    fn a_different_signature_does_not_open() {
        let sealed = SealedKey::seal(&key(), &record(1), T0, signer(b"a")).unwrap();
        let err = sealed.open(T0, signer(b"b")).unwrap_err();
        assert_eq!(err, HelloSealError::Failed);
    }

    #[test]
    fn seal_signs_twice_and_refuses_a_changing_signature() {
        let calls = Cell::new(0_u8);
        let flip = |_: &[u8]| -> Result<Zeroizing<Vec<u8>>, ()> {
            calls.set(calls.get() + 1);
            Ok(Zeroizing::new(vec![calls.get()]))
        };
        let err = SealedKey::seal(&key(), &record(1), T0, flip).unwrap_err();
        assert_eq!(err, HelloSealError::NotRepeatable);
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn expires_at_exactly_seven_days_and_when_the_clock_goes_back() {
        let sealed = SealedKey::seal(&key(), &record(1), T0, signer(b"a")).unwrap();
        assert!(!sealed.is_expired(T0));
        assert!(!sealed.is_expired(T0 + Duration::from_hours(167)));
        assert!(sealed.is_expired(T0 + HELLO_MAX_AGE));
        assert!(sealed.is_expired(Duration::from_hours(499_999)));
        assert_eq!(HELLO_MAX_AGE, Duration::from_hours(168));
    }

    #[test]
    fn an_expired_copy_does_not_prompt() {
        let sealed = SealedKey::seal(&key(), &record(1), T0, signer(b"a")).unwrap();
        let asked = Cell::new(false);
        let err = sealed
            .open(T0 + HELLO_MAX_AGE, |c| {
                asked.set(true);
                signer(b"a")(c)
            })
            .unwrap_err();
        assert_eq!(err, HelloSealError::Expired);
        assert!(!asked.get());
    }

    #[test]
    fn signer_errors_pass_through() {
        let sealed = SealedKey::seal(&key(), &record(1), T0, signer(b"a")).unwrap();
        let err = sealed.open(T0, |_| Err("cancelled")).unwrap_err();
        assert_eq!(err, HelloSealError::Sign("cancelled"));
        let err = SealedKey::seal(&key(), &record(1), T0, |_| {
            Err::<Zeroizing<Vec<u8>>, _>("x")
        })
        .unwrap_err();
        assert_eq!(err, HelloSealError::Sign("x"));
    }

    #[test]
    fn a_truncated_blob_fails() {
        let mut sealed = SealedKey::seal(&key(), &record(1), T0, signer(b"a")).unwrap();
        sealed.blob.truncate(10);
        assert_eq!(
            sealed.open(T0, signer(b"a")).unwrap_err(),
            HelloSealError::Failed
        );
    }

    #[test]
    fn fresh_nonce_and_no_plain_key_in_the_blob() {
        let a = SealedKey::seal(&key(), &record(1), T0, signer(b"a")).unwrap();
        let b = SealedKey::seal(&key(), &record(1), T0, signer(b"a")).unwrap();
        assert_ne!(a.blob, b.blob);
        let plain = key();
        assert!(
            !a.blob
                .windows(KEY_LEN)
                .any(|w| w == plain.expose().as_slice())
        );
    }

    #[test]
    fn debug_shows_no_blob_bytes() {
        let sealed = SealedKey::seal(&key(), &record(1), T0, signer(b"a")).unwrap();
        let text = format!("{sealed:?} {sealed:#?}");
        assert!(!text.contains("blob"));
        let hex = sealed.blob[..8]
            .iter()
            .fold(String::new(), |acc, b| acc + &format!("{b:02x}"));
        let dec = format!("{:?}", &sealed.blob[..4]);
        assert!(!text.contains(&hex) && !text.contains(&dec));
    }
}
