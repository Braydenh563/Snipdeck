//! Real formatting for the Styles tab's Formatted rows: bold, italic, underline and strikethrough written as an
//! HTML fragment and an RTF document that name the format and no font, so Word, `OneNote` and Outlook apply it
//! to whatever font the text lands in. The Unicode styles of [`crate::fancy`] are other letters; these are the
//! same letters, formatted.

use std::fmt::Write as _;

/// A format the clipboard can carry as real formatting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFormat {
    /// Bold.
    Bold,
    /// Italic.
    Italic,
    /// Bold and italic.
    BoldItalic,
    /// Underline.
    Underline,
    /// Strikethrough.
    Strikethrough,
}

impl TextFormat {
    /// Every format, in the order the Styles tab lists them.
    pub const ALL: [Self; 5] = [
        Self::Bold,
        Self::Italic,
        Self::BoldItalic,
        Self::Underline,
        Self::Strikethrough,
    ];

    /// The HTML tags that open and close the text.
    const fn tags(self) -> (&'static str, &'static str) {
        match self {
            Self::Bold => ("<b>", "</b>"),
            Self::Italic => ("<i>", "</i>"),
            Self::BoldItalic => ("<b><i>", "</i></b>"),
            Self::Underline => ("<u>", "</u>"),
            Self::Strikethrough => ("<s>", "</s>"),
        }
    }

    /// The RTF control words that turn the format on (the group around them ends it).
    const fn control(self) -> &'static str {
        match self {
            Self::Bold => r"\b",
            Self::Italic => r"\i",
            Self::BoldItalic => r"\b\i",
            Self::Underline => r"\ul",
            Self::Strikethrough => r"\strike",
        }
    }
}

/// `text` in `format` as an HTML fragment (no document, no header: the clipboard backend wraps it in `CF_HTML`).
/// Markup is escaped, line breaks are `<br>` and a space that would collapse is `&nbsp;`.
#[must_use]
pub fn formatted_html(text: &str, format: TextFormat) -> String {
    let (open, close) = format.tags();
    let mut out = String::from(open);
    // Whether a space here would collapse into a blank before it (or the start of a line).
    let mut collapses = true;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let was = collapses;
        collapses = false;
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // Word and Outlook collapse a raw tab in HTML to one space.
            '\t' => out.push_str("&nbsp;&nbsp;&nbsp;&nbsp;"),
            '\r' if chars.peek() == Some(&'\n') => collapses = was,
            '\r' | '\n' => {
                out.push_str("<br>");
                collapses = true;
            }
            ' ' if was => out.push_str("&nbsp;"),
            ' ' => {
                out.push(' ');
                collapses = true;
            }
            _ => out.push(c),
        }
    }
    out.push_str(close);
    out
}

/// `text` in `format` as an RTF document: one group with the format's control words and no font table. Non-ASCII
/// is written as `\uN?` escapes (UTF-16 units as signed 16-bit numbers).
#[must_use]
pub fn formatted_rtf(text: &str, format: TextFormat) -> Vec<u8> {
    let mut out = format!(r"{{\rtf1\ansi\uc1{{{} ", format.control());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push_str(r"\\"),
            '{' => out.push_str(r"\{"),
            '}' => out.push_str(r"\}"),
            '\r' => {
                if chars.peek() != Some(&'\n') {
                    out.push_str(r"\par ");
                }
            }
            '\n' => out.push_str(r"\par "),
            '\t' => out.push_str(r"\tab "),
            c if c.is_ascii() && !c.is_ascii_control() => out.push(c),
            c if c.is_ascii() => {}
            c => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    #[allow(
                        clippy::cast_possible_wrap,
                        reason = "RTF writes UTF-16 units as signed 16-bit"
                    )]
                    let _ = write!(out, r"\u{}?", *unit as i16);
                }
            }
        }
    }
    out.push_str("}}");
    out.into_bytes()
}
