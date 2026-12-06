//! Reading the Windows clipboard history (Win+V) for the "import" in Settings.
//!
//! The decisions are portable and unit-tested here: converting a `WinRT` `DateTime` to a
//! [`Timestamp`], and which history texts are worth importing. The `WinRT` calls are in
//! `windows::clipboard_history` (`cfg(windows)`); off Windows [`read_current_session`] reports
//! [`HistoryRead::Unsupported`].
//!
//! Only what Windows still holds for this sign-in session is available (it is cleared at
//! sign-out and by the user), and only text entries are read. Pinned entries are included.
//!
//! **Unverified:** the Windows side has never run. It compiles against the `windows` crate only;
//! the owner must run it on Windows 10 1809+ / 11 with history on and off (see the Windows test
//! wizard) before this is believed.

use snipdeck_core::Timestamp;

use crate::error::Error;

/// One text entry of the clipboard history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardHistoryEntry {
    /// The text, unchanged.
    pub text: String,
    /// When Windows recorded the copy, if the value is a valid time.
    pub timestamp: Option<Timestamp>,
}

/// What reading the history produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryRead {
    /// The text entries, in the order Windows lists them (newest first). May be empty.
    Entries(Vec<ClipboardHistoryEntry>),
    /// The user has clipboard history off. The UI tells them to turn it on in
    /// Settings > System > Clipboard.
    HistoryDisabled,
    /// Windows refused access to the history (for example by policy).
    AccessDenied,
    /// This platform has no clipboard history to read.
    Unsupported,
}

/// Reads the text entries of the current session's clipboard history.
///
/// Waits up to two seconds for Windows to answer (then fails with [`Error::Unavailable`]), so call it off the UI thread.
///
/// # Errors
///
/// [`Error::Os`] when a `WinRT` call fails for a reason other than the history being off or
/// access denied.
#[cfg(windows)]
pub fn read_current_session() -> Result<HistoryRead, Error> {
    run_bounded(
        &HISTORY_BUSY,
        HISTORY_TIMEOUT,
        crate::windows::clipboard_history::read_current_session,
    )
    .unwrap_or(Err(Error::Unavailable(
        "the clipboard history did not answer",
    )))
}

/// How long the `WinRT` history waits may take before the read gives up (audit 4 M9).
#[cfg(any(windows, test))]
const HISTORY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

/// Set while a history read is running on its helper thread.
#[cfg(windows)]
static HISTORY_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Runs `f` on a helper thread and waits at most `limit` for its result. `None` means it did not
/// finish in time (the thread is left to finish on its own and its result is dropped) or that
/// an earlier call is still stuck: `busy` allows one helper at a time, so a wedged service
/// costs one thread, not one per try.
#[cfg(any(windows, test))]
fn run_bounded<T: Send + 'static>(
    busy: &'static std::sync::atomic::AtomicBool,
    limit: std::time::Duration,
    f: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    use std::sync::atomic::Ordering;
    if busy.swap(true, Ordering::SeqCst) {
        return None;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("clipboard-history".into())
        .spawn(move || {
            // Cleared even if `f` panics, or the flag would stay set until the app restarts.
            struct Clear(&'static std::sync::atomic::AtomicBool);
            impl Drop for Clear {
                fn drop(&mut self) {
                    self.0.store(false, Ordering::SeqCst);
                }
            }
            let _clear = Clear(busy);
            let _ = tx.send(f());
        });
    if spawned.is_err() {
        busy.store(false, Ordering::SeqCst);
        return None;
    }
    rx.recv_timeout(limit).ok()
}

/// Reads the text entries of the current session's clipboard history.
///
/// There is no clipboard history off Windows: this always returns [`HistoryRead::Unsupported`].
///
/// # Errors
///
/// Never, off Windows.
#[cfg(not(windows))]
#[allow(
    clippy::unnecessary_wraps,
    reason = "same signature as the Windows implementation"
)]
pub fn read_current_session() -> Result<HistoryRead, Error> {
    Ok(HistoryRead::Unsupported)
}

/// 100-nanosecond ticks between 1601-01-01 (the `WinRT` / FILETIME epoch) and 1970-01-01.
const TICKS_AT_UNIX_EPOCH: i64 = 116_444_736_000_000_000;
const TICKS_PER_SECOND: i64 = 10_000_000;

/// A `WinRT` `DateTime.UniversalTime` (ticks since 1601-01-01 UTC) as a [`Timestamp`], rounded
/// down to the second. `None` for zero (unset) or a value outside the representable range.
#[must_use]
pub fn timestamp_from_ticks(ticks: i64) -> Option<Timestamp> {
    if ticks <= 0 {
        return None;
    }
    let seconds = ticks
        .checked_sub(TICKS_AT_UNIX_EPOCH)?
        .div_euclid(TICKS_PER_SECOND);
    Timestamp::from_second(seconds).ok()
}

/// Builds an entry from a history item's text and ticks. Blank text is kept: the importer
/// (`import_entries`) warns about it, so the user hears of it.
#[must_use]
pub fn entry_from(text: String, ticks: i64) -> ClipboardHistoryEntry {
    ClipboardHistoryEntry {
        text,
        timestamp: timestamp_from_ticks(ticks),
    }
}

/// `E_ACCESSDENIED`: a policy or the user denied the history.
#[cfg(any(windows, test))]
const E_ACCESSDENIED: i32 = 0x8007_0005_u32.cast_signed();
/// `REGDB_E_CLASSNOTREG`: the `WinRT` class is not there (an edition without clipboard history).
#[cfg(any(windows, test))]
const REGDB_E_CLASSNOTREG: i32 = 0x8004_0154_u32.cast_signed();

/// What a failed history call means for the importer, if it is a known "no history here":
/// `AccessDenied` for `E_ACCESSDENIED`, `Unsupported` for a missing class; `None` otherwise.
#[cfg(any(windows, test))]
#[must_use]
pub(crate) fn read_failure(hresult: i32) -> Option<HistoryRead> {
    match hresult {
        E_ACCESSDENIED => Some(HistoryRead::AccessDenied),
        REGDB_E_CLASSNOTREG => Some(HistoryRead::Unsupported),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_convert_to_unix_seconds() {
        // 2021-01-01T00:00:00Z is 1_609_459_200 s after 1970.
        let ticks = TICKS_AT_UNIX_EPOCH + 1_609_459_200 * TICKS_PER_SECOND + 9_999_999;
        assert_eq!(
            timestamp_from_ticks(ticks),
            Some(Timestamp::from_second(1_609_459_200).unwrap())
        );
        assert_eq!(
            timestamp_from_ticks(TICKS_AT_UNIX_EPOCH),
            Some(Timestamp::from_second(0).unwrap())
        );
    }

    #[test]
    fn times_before_1970_round_down() {
        let ticks = TICKS_AT_UNIX_EPOCH - 1;
        assert_eq!(
            timestamp_from_ticks(ticks),
            Some(Timestamp::from_second(-1).unwrap())
        );
    }

    #[test]
    fn unset_and_out_of_range_ticks_give_none() {
        assert_eq!(timestamp_from_ticks(0), None);
        assert_eq!(timestamp_from_ticks(-5), None);
        assert_eq!(timestamp_from_ticks(i64::MAX), None);
    }

    #[test]
    fn blank_text_is_kept_for_the_importer_to_warn_about() {
        assert_eq!(entry_from(" \r\n\t".to_owned(), 1).text, " \r\n\t");
        assert_eq!(entry_from(String::new(), 1).text, "");
        let e = entry_from("  keep me \n".to_owned(), 0);
        assert_eq!(e.text, "  keep me \n");
        assert_eq!(e.timestamp, None);
    }

    #[test]
    fn known_failures_map_to_a_read_outcome() {
        assert_eq!(
            read_failure(0x8007_0005_u32.cast_signed()),
            Some(HistoryRead::AccessDenied)
        );
        assert_eq!(
            read_failure(0x8004_0154_u32.cast_signed()),
            Some(HistoryRead::Unsupported)
        );
        assert_eq!(read_failure(0x8000_4005_u32.cast_signed()), None);
    }

    #[test]
    fn a_stuck_read_gives_up_instead_of_hanging() {
        use std::sync::atomic::AtomicBool;
        use std::time::Duration;
        static BUSY: AtomicBool = AtomicBool::new(false);
        let started = std::time::Instant::now();
        let stuck = run_bounded(&BUSY, Duration::from_millis(50), || {
            std::thread::sleep(Duration::from_millis(600));
            1
        });
        assert_eq!(stuck, None);
        assert!(started.elapsed() < Duration::from_millis(500));
        // Once the stuck read ends, the next one runs.
        let until = std::time::Instant::now() + Duration::from_secs(10);
        while BUSY.load(std::sync::atomic::Ordering::SeqCst) && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(run_bounded(&BUSY, Duration::from_secs(2), || 7), Some(7));
        assert_eq!(HISTORY_TIMEOUT, Duration::from_secs(2));
    }

    #[test]
    fn a_panicking_read_does_not_leave_the_gate_shut() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::time::Duration;
        static BUSY: AtomicBool = AtomicBool::new(false);
        let failed: Option<i32> = run_bounded(&BUSY, Duration::from_millis(500), || {
            panic!("the history read blew up")
        });
        assert_eq!(failed, None);
        let until = std::time::Instant::now() + Duration::from_secs(10);
        while BUSY.load(Ordering::SeqCst) && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(run_bounded(&BUSY, Duration::from_secs(2), || 5), Some(5));
    }

    #[test]
    fn a_stuck_read_is_not_piled_on() {
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
        use std::sync::{Arc, mpsc};
        use std::time::Duration;
        static BUSY: AtomicBool = AtomicBool::new(false);
        let (release, held) = mpsc::channel::<()>();
        let first = run_bounded(&BUSY, Duration::from_millis(50), move || {
            let _ = held.recv();
            1
        });
        assert_eq!(first, None);
        let spawned = Arc::new(AtomicUsize::new(0));
        let again = Arc::clone(&spawned);
        let second = run_bounded(&BUSY, Duration::from_millis(50), move || {
            again.fetch_add(1, Ordering::SeqCst);
            2
        });
        assert_eq!(second, None, "a read while one is stuck fails at once");
        assert_eq!(spawned.load(Ordering::SeqCst), 0, "and starts no thread");
        release.send(()).unwrap();
        let until = std::time::Instant::now() + Duration::from_secs(10);
        while BUSY.load(Ordering::SeqCst) && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(run_bounded(&BUSY, Duration::from_secs(2), || 3), Some(3));
    }

    #[cfg(not(windows))]
    #[test]
    fn off_windows_the_history_is_unsupported() {
        assert_eq!(read_current_session(), Ok(HistoryRead::Unsupported));
    }
}
