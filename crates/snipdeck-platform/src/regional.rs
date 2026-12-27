//! The user's regional format: how this PC writes a short date, a short time and a number
//! (Settings, Time & language, Region). Templates take the numeric order, the clock style and
//! the number marks from it
//! instead of from the interface language (a German Windows with English (UK) formats writes
//! `17/10/2026`, not `17.10.2026`).
//!
//! The patterns are Windows' own (`dd/MM/yyyy`, `h:mm tt`); `snipdeck_core::template::Locale::with_regional`
//! reads them. Only the decoding of the answer is portable; the call itself is
//! `windows::regional` (built on Windows only). Off Windows [`read`] returns [`RegionalPatterns::NONE`], and
//! the template engine keeps the style of the language table.
//!
//! **Unverified on Windows:** `GetLocaleInfoEx` has never run. The owner must check on a PC whose
//! region format differs from its display language (`tools/windows-test`).

/// The short date and short time patterns of the user's regional format, as Windows writes
/// them. A pattern that could not be read is `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegionalPatterns {
    /// `LOCALE_SSHORTDATE`, such as `dd/MM/yyyy`.
    pub short_date: Option<String>,
    /// `LOCALE_SSHORTTIME`, such as `HH:mm` or `h:mm tt`.
    pub short_time: Option<String>,
    /// `LOCALE_SDECIMAL`, the decimal mark.
    pub decimal: Option<String>,
    /// `LOCALE_STHOUSAND`, the thousands separator: often a no-break space.
    pub thousands: Option<String>,
    /// `LOCALE_SGROUPING`, the group sizes: `3;0`, or `3;2;0` for lakhs.
    pub grouping: Option<String>,
}

impl RegionalPatterns {
    /// Nothing known: the language table decides.
    pub const NONE: Self = Self {
        short_date: None,
        short_time: None,
        decimal: None,
        thousands: None,
        grouping: None,
    };
}

/// The text `GetLocaleInfoEx` wrote to `buffer` when it returned `written` (the length with the
/// terminating zero, or 0 for a failure). `None` for a failure or an empty answer.
#[must_use]
pub fn pattern_from_utf16(buffer: &[u16], written: i32) -> Option<String> {
    let text = mark_from_utf16(buffer, written)?.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// Like [`pattern_from_utf16`], but untrimmed: a thousands separator is often a space.
#[must_use]
pub fn mark_from_utf16(buffer: &[u16], written: i32) -> Option<String> {
    let len = usize::try_from(written).ok().filter(|n| *n > 1)?;
    let units = buffer.get(..len)?;
    let units = units.strip_suffix(&[0]).unwrap_or(units);
    String::from_utf16(units).ok().filter(|t| !t.is_empty())
}

/// The user's regional date, time and number patterns.
#[must_use]
pub fn read() -> RegionalPatterns {
    #[cfg(windows)]
    {
        crate::windows::regional::read()
    }
    #[cfg(not(windows))]
    {
        RegionalPatterns::NONE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    #[test]
    fn the_answer_is_the_text_before_the_terminator() {
        let mut buffer = utf16("dd/MM/yyyy");
        let written = i32::try_from(buffer.len()).unwrap();
        buffer.resize(80, 0xFFFF);
        assert_eq!(
            pattern_from_utf16(&buffer, written).as_deref(),
            Some("dd/MM/yyyy")
        );
    }

    #[test]
    fn a_failure_or_an_empty_answer_is_nothing() {
        assert_eq!(pattern_from_utf16(&[0; 8], 0), None);
        assert_eq!(pattern_from_utf16(&[0; 8], -1), None);
        assert_eq!(pattern_from_utf16(&utf16(""), 1), None);
        assert_eq!(pattern_from_utf16(&utf16("   "), 4), None);
        assert_eq!(
            pattern_from_utf16(&utf16("HH:mm"), 99),
            None,
            "past the buffer"
        );
        assert_eq!(
            pattern_from_utf16(&[0xD800, 0], 2),
            None,
            "a broken surrogate"
        );
    }

    #[test]
    fn a_thousands_separator_that_is_a_space_is_kept() {
        let buffer = utf16("\u{a0}");
        assert_eq!(mark_from_utf16(&buffer, 2).as_deref(), Some("\u{a0}"));
        assert_eq!(mark_from_utf16(&utf16(""), 1), None);
    }

    #[test]
    fn off_windows_nothing_is_known() {
        #[cfg(not(windows))]
        assert_eq!(read(), RegionalPatterns::NONE);
    }
}
