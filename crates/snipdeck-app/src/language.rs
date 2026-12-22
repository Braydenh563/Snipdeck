//! The interface language chosen in Settings.
//!
//! Slint registers the bundled catalogues when the first component is created, so a language
//! can only be selected after that: calling it earlier fails with `NoTranslationsBundled` and the
//! window then follows the system language whatever was saved.

use std::cell::RefCell;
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
    // "Follow Windows" chosen later keeps showing this one until the next start.
    set_shown(tag);
    CHANGES.fetch_add(1, Ordering::Relaxed);
    Ok(())
}

thread_local! {
    // Per thread, as Slint's own choice of catalogue is: everything that words a date runs on the UI thread.
    static SHOWN: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Records the tag of the catalogue this thread's windows loaded.
pub fn set_shown(tag: &str) {
    SHOWN.with_borrow_mut(|shown| tag.clone_into(shown));
}

/// The tag to word dates in: the saved language, or under "Follow Windows" (`""`) the one the windows are showing.
#[must_use]
pub fn effective(saved: &str) -> String {
    if saved.is_empty() {
        SHOWN.with_borrow(Clone::clone)
    } else {
        saved.to_owned()
    }
}

/// How many times a language was selected. A window keeps the count it last drew at: text it
/// worded in Rust is set only when its value changes, so a new count means "word everything
/// again" (audit-4 bindings 7: Main and the Panel kept the old language until each value changed).
#[must_use]
pub fn changes() -> u64 {
    CHANGES.load(Ordering::Relaxed)
}

/// Whether the language changed since `seen` was last updated, and records the count in it. A
/// window that keeps a cache of what it drew, or words text in Rust only when a value changes,
/// asks this on each redraw and words everything again when it says yes (audit-5 bindings 7).
#[must_use]
pub fn changed_since(seen: &std::cell::Cell<u64>) -> bool {
    seen.replace(changes()) != changes()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn a_window_that_saw_an_older_count_is_told_and_records_the_new_one() {
        // Other tests may select a language at the same time, so only the first answer and
        // the direction of the record are fixed.
        let seen = Cell::new(changes().wrapping_add(1_000));
        assert!(changed_since(&seen));
        assert!(seen.get() <= changes());
    }
}
