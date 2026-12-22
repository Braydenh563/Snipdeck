//! Windows Hello unlock, portable half (v1.1 slice 8, `docs/crypto.md` "Windows Hello").
//!
//! This module is only the OS seam: something that can sign a challenge. The sealing of the data
//! key under that signature, the 7-day expiry and the repeatability check live in the store crate
//! (`snipdeck_store::crypto::SealedKey`), which takes the signer as a closure so neither crate
//! depends on the other. The app wires them: `|c| hello.sign_challenge(c)`.
//! [`crate::testing::FakeHello`] is the test double.

use zeroize::Zeroizing;

/// Whether this PC can use Hello right now.
///
/// `NotSetUp` and `Unsupported` both mean: hide the Hello option. They differ only for a hint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelloAvailability {
    /// A Hello credential can be made or used.
    Ready,
    /// Hello exists on this PC but the user has no PIN, face or fingerprint set up.
    NotSetUp,
    /// No Hello on this PC (or not on this OS).
    Unsupported,
}

/// Why a Hello step did not give a signature. All of them fall back to the password and drop the
/// sealed copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HelloError {
    /// The user closed the Hello prompt (or chose the password).
    #[error("Windows Hello was cancelled")]
    Cancelled,
    /// Hello failed.
    #[error("Windows Hello failed")]
    Failed,
    /// The Hello credential or PIN was removed.
    #[error("the Windows Hello credential was removed")]
    Removed,
}

/// The id of one library's own Hello key: 32 lowercase hex digits, random. The library keeps it in
/// its settings.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct HelloKeyId(String);

impl HelloKeyId {
    const LEN: usize = 32;

    /// A new id no other library has. `None` when the system gives no random numbers.
    #[must_use]
    pub fn random() -> Option<Self> {
        use core::fmt::Write as _;
        let mut bytes = [0_u8; Self::LEN / 2];
        getrandom::fill(&mut bytes).ok()?;
        Some(Self(bytes.iter().fold(String::new(), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        })))
    }

    /// The id written as `text`; `None` for anything [`random`](Self::random) does not make.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        (text.len() == Self::LEN && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
            .then(|| Self(text.to_owned()))
    }

    /// The id as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name Windows keeps this key under.
    #[must_use]
    pub fn windows_name(&self) -> String {
        format!("{SHARED_KEY_NAME}-{}", self.0)
    }
}

/// The name of the one key every library of a Windows user shared before each had its own.
const SHARED_KEY_NAME: &str = "Snipdeck";

/// Which Hello key signs. Only a library's own key can be made or deleted
/// ([`HelloAuthenticator`]): another library may still open with the shared one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum HelloKey {
    /// The key that earlier builds made for every library of the Windows user.
    Shared,
    /// A library's own key.
    Own(HelloKeyId),
}

impl HelloKey {
    /// The name Windows keeps the key under.
    #[must_use]
    pub fn windows_name(&self) -> String {
        match self {
            Self::Shared => SHARED_KEY_NAME.to_owned(),
            Self::Own(id) => id.windows_name(),
        }
    }
}

/// The OS side of Hello. Methods block (a prompt may be on screen): call them from a worker.
pub trait HelloAuthenticator: Send + Sync {
    /// Whether Hello can be used. `NotSetUp` and `Unsupported` both mean hide the option.
    fn availability(&self) -> HelloAvailability;
    /// Makes the Hello key `id` if it does not exist yet (may prompt).
    ///
    /// # Errors
    ///
    /// [`HelloError`] when the user cancels or Hello fails.
    fn ensure_credential(&self, id: &HelloKeyId) -> Result<(), HelloError>;
    /// Signs `challenge` with `key` (prompts the user). Deterministic for one key.
    /// The signature is zeroized when dropped.
    ///
    /// # Errors
    ///
    /// [`HelloError::Cancelled`], [`HelloError::Removed`] or [`HelloError::Failed`].
    fn sign_challenge(
        &self,
        key: &HelloKey,
        challenge: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, HelloError>;
    /// Deletes the Hello key `id`, if there is one. No prompt. Called when Hello is turned off, a
    /// library is erased or the master password is removed, so a library's key does not outlive
    /// its use. A missing key is not an error.
    ///
    /// # Errors
    ///
    /// [`HelloError::Failed`] when the OS refuses.
    fn delete_credential(&self, id: &HelloKeyId) -> Result<(), HelloError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_id_reads_back_and_is_never_the_shared_name() {
        let id = HelloKeyId::random().unwrap();
        assert_eq!(HelloKeyId::parse(id.as_str()), Some(id.clone()));
        assert_ne!(HelloKeyId::random().unwrap(), id);
        let name = HelloKey::Own(id.clone()).windows_name();
        assert_eq!(name, format!("Snipdeck-{}", id.as_str()));
        assert_eq!(HelloKey::Shared.windows_name(), "Snipdeck");
    }

    #[test]
    fn only_a_made_id_is_read() {
        let upper = "A".repeat(32);
        let long = "a".repeat(33);
        for text in ["", "abc", &upper, &long, &"g".repeat(32)] {
            assert_eq!(HelloKeyId::parse(text), None, "{text}");
        }
    }
}
