//! The report a native crash (an access violation, a heap corruption) leaves, built without touching
//! the heap: the process is dying, so the last-chance filter in `windows::exception` may not allocate,
//! take a lock or walk the stack. Everything here writes into a fixed buffer ([`FixedText`]) from plain
//! numbers, so it is unit-tested on every OS, and the file name and first lines match the panic
//! report of the app's `crash` module (`crash-yyyy-mm-dd-hhmmss.txt`, UTC), so the start-up check finds it.

use std::fmt::{self, Write};

use crate::win_logic::exception_name;

/// A fixed-size text buffer that never allocates and cuts what does not fit (at a character edge).
#[derive(Debug)]
pub struct FixedText<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> FixedText<N> {
    /// An empty buffer.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    /// The text written so far.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    /// The text written so far.
    #[must_use]
    pub fn as_str(&self) -> &str {
        // Only whole characters are ever copied in, so this is valid UTF-8.
        std::str::from_utf8(self.as_bytes()).unwrap_or_default()
    }
}

impl<const N: usize> Default for FixedText<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Write for FixedText<N> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let room = N - self.len;
        let mut take = text.len().min(room);
        while !text.is_char_boundary(take) {
            take -= 1;
        }
        self.buf[self.len..self.len + take].copy_from_slice(&text.as_bytes()[..take]);
        self.len += take;
        Ok(())
    }
}

/// A UTC date and time as Windows' `SYSTEMTIME` gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Utc {
    /// Four-digit year.
    pub year: u16,
    /// 1 to 12.
    pub month: u16,
    /// 1 to 31.
    pub day: u16,
    /// 0 to 23.
    pub hour: u16,
    /// 0 to 59.
    pub minute: u16,
    /// 0 to 59.
    pub second: u16,
}

/// What the filter knows when it runs.
#[derive(Debug, Clone, Copy)]
pub struct NativeCrash<'a> {
    /// The app version, from `CARGO_PKG_VERSION`.
    pub version: &'a str,
    /// The operating system and architecture, such as `windows x86_64`.
    pub os: &'a str,
    /// The exception code.
    pub code: u32,
    /// Where it happened.
    pub address: usize,
    /// The address of a known function: subtract it from the one above to find the function in the PDB.
    pub anchor: usize,
    /// The faulting thread's id (its name is not read: that allocates).
    pub thread: u32,
    /// When.
    pub at: Utc,
}

/// The file name for a crash at `at`: `crash-2026-10-18-093045.txt`.
///
/// # Errors
///
/// The writer is full or fails.
pub fn write_file_name(out: &mut impl Write, at: &Utc) -> fmt::Result {
    write!(
        out,
        "crash-{:04}-{:02}-{:02}-{:02}{:02}{:02}.txt",
        at.year, at.month, at.day, at.hour, at.minute, at.second
    )
}

/// The text of the file.
///
/// # Errors
///
/// The writer is full or fails.
pub fn write_report(out: &mut impl Write, crash: &NativeCrash<'_>) -> fmt::Result {
    let at = &crash.at;
    writeln!(out, "Snipdeck crash report")?;
    writeln!(
        out,
        "time: {:04}-{:02}-{:02} {:02}:{:02}:{:02} +00:00",
        at.year, at.month, at.day, at.hour, at.minute, at.second
    )?;
    writeln!(out, "version: {}", crash.version)?;
    writeln!(out, "os: {}", crash.os)?;
    writeln!(out, "thread: id {}", crash.thread)?;
    writeln!(out, "location: unknown")?;
    writeln!(
        out,
        "message: native exception {:#010x} ({}) at address {:#x}",
        crash.code,
        exception_name(crash.code),
        crash.address
    )?;
    writeln!(out, "anchor: crash::install is at {:#x}", crash.anchor)?;
    writeln!(
        out,
        "\nbacktrace:\n(not walked: the process is damaged; the Windows Error Reporting entry holds the stack)"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: Utc = Utc {
        year: 2026,
        month: 10,
        day: 18,
        hour: 9,
        minute: 30,
        second: 45,
    };

    fn crash() -> NativeCrash<'static> {
        NativeCrash {
            version: "1.0.0",
            os: "windows x86_64",
            code: 0xC000_0005,
            address: 0x7ff6_1234,
            anchor: 0x7ff6_0000,
            thread: 4242,
            at: AT,
        }
    }

    #[test]
    fn the_file_name_is_the_one_the_start_up_check_looks_for() {
        let mut name = FixedText::<48>::new();
        write_file_name(&mut name, &AT).expect("fits");
        assert_eq!(name.as_str(), "crash-2026-10-18-093045.txt");
    }

    #[test]
    fn the_report_names_the_code_the_address_and_the_anchor() {
        let mut text = FixedText::<1024>::new();
        write_report(&mut text, &crash()).expect("fits");
        let text = text.as_str();
        assert!(text.starts_with("Snipdeck crash report\ntime: 2026-10-18 09:30:45 +00:00\n"));
        assert!(text.contains("version: 1.0.0\nos: windows x86_64\nthread: id 4242\n"));
        assert!(text.contains(
            "message: native exception 0xc0000005 (access violation) at address 0x7ff61234\n"
        ));
        assert!(text.contains("anchor: crash::install is at 0x7ff60000\n"));
        assert!(text.contains("backtrace:\n"));
    }

    #[test]
    fn a_full_buffer_cuts_instead_of_failing_or_splitting_a_character() {
        let mut text = FixedText::<4>::new();
        write!(text, "ab\u{e9}\u{e9}").expect("never fails");
        assert_eq!(
            text.as_str(),
            "ab\u{e9}",
            "the second é would cross the end"
        );
        write!(text, "more").expect("never fails");
        assert_eq!(
            text.as_str(),
            "ab\u{e9}",
            "nothing after a cut that did not fit"
        );
    }

    #[test]
    fn the_report_fits_the_buffer_the_filter_uses() {
        let mut text = FixedText::<1024>::new();
        let long = NativeCrash {
            version: "10.20.30-rc.1+build.1234567890",
            os: "windows aarch64",
            code: 0xFFFF_FFFF,
            address: usize::MAX,
            anchor: usize::MAX,
            thread: u32::MAX,
            ..crash()
        };
        write_report(&mut text, &long).expect("the longest report fits");
        assert!(text.as_bytes().len() < 1024);
    }
}
