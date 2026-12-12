//! The interface language chosen in Settings.
//!
//! Slint registers the bundled catalogues when the first component is created, so a language
//! can only be selected after that: calling it earlier fails with `NoTranslationsBundled` and the
//! window then follows the system language whatever was saved.

use std::sync::atomic::{AtomicU64, Ordering};

static CHANGES: AtomicU64 = AtomicU64::new(0);

/// Applies the saved language `tag` ("de", "pt-BR", ...). Call it right after the first
/// component exists. `""` ("Follow Windows") does nothing: the system language is what Slint
/// picked when it registered the catalogues, and selecting `""` afterwards would force English.
///
/// # Errors
/// The reason, when `tag` names no bundled language (the interface then stays in the system's).
pub fn apply(tag: &str) -> Result<(), String> {
    if tag.is_empty() {
        return Ok(());
    }
    slint::select_bundled_translation(tag)
        .map_err(|e| format!("no translation for {tag:?}: {e}"))?;
    CHANGES.fetch_add(1, Ordering::Relaxed);
    Ok(())
}

/// How many times a language was selected. A window keeps the count it last drew at: text it
/// worded in Rust is set only when its value changes, so a new count means "word everything
/// again" (audit-4 bindings 7: Main and the Panel kept the old language until each value changed).
#[must_use]
pub fn changes() -> u64 {
    CHANGES.load(Ordering::Relaxed)
}
