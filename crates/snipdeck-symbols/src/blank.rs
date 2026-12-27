//! Characters that are blank by nature: spaces, format characters and lone combining marks.
//!
//! A cell for one of them would be empty however good the fonts are, so the grid draws a stand-in
//! instead (a short label in a box). The text that is copied or typed is still the character.

/// Unicode's own short names (the Names List abbreviations where there is one) for the spaces in the
/// Characters catalogue. Typographic shorthand like these is not translated.
const SPACES: [(char, &str); 15] = [
    ('\u{00A0}', "NBSP"),
    ('\u{2000}', "NQSP"),
    ('\u{2001}', "MQSP"),
    ('\u{2002}', "ENSP"),
    ('\u{2003}', "EMSP"),
    ('\u{2004}', "3/MSP"),
    ('\u{2005}', "4/MSP"),
    ('\u{2006}', "6/MSP"),
    ('\u{2007}', "FSP"),
    ('\u{2008}', "PSP"),
    ('\u{2009}', "THSP"),
    ('\u{200A}', "HSP"),
    ('\u{202F}', "NNBSP"),
    ('\u{205F}', "MMSP"),
    ('\u{3000}', "IDSP"),
];

/// Default-ignorable format characters (general category Cf) and the line and paragraph separators.
fn is_format(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{0600}'..='\u{0605}' | '\u{061C}' | '\u{06DD}' | '\u{070F}' | '\u{180E}'
        | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{2064}'
        | '\u{2066}'..='\u{206F}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}'
        | '\u{E0001}' | '\u{E0020}'..='\u{E007F}' | '\u{E0100}'..='\u{E01EF}')
}

/// The combining-mark blocks (a mark draws on the character before it; alone it has no base).
fn is_combining(c: char) -> bool {
    matches!(c,
        '\u{0300}'..='\u{036F}' | '\u{1AB0}'..='\u{1AFF}' | '\u{1DC0}'..='\u{1DFF}'
        | '\u{20D0}'..='\u{20FF}' | '\u{FE20}'..='\u{FE2F}')
}

/// What a cell shows instead of `text` when `text` is one character that draws nothing: a space's
/// short name, `FMT` for a format character, a control's code point, or a lone combining mark on a
/// dotted circle (U+25CC, the convention for showing a mark without a base). `None` for anything
/// that draws by itself, including every multi-character text.
#[must_use]
pub fn blank_label(text: &str) -> Option<String> {
    let mut chars = text.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    if let Some((_, name)) = SPACES.iter().find(|(s, _)| *s == c) {
        return Some((*name).to_owned());
    }
    if c.is_control() {
        return Some(format!("U+{:04X}", u32::from(c)));
    }
    if c.is_whitespace() {
        return Some("SP".to_owned());
    }
    if is_format(c) {
        return Some("FMT".to_owned());
    }
    if is_combining(c) {
        return Some(format!("\u{25CC}{c}"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::blank_label;

    #[test]
    fn a_space_gets_its_short_name() {
        assert_eq!(blank_label("\u{2003}").as_deref(), Some("EMSP"));
        assert_eq!(blank_label("\u{00A0}").as_deref(), Some("NBSP"));
        assert_eq!(blank_label(" ").as_deref(), Some("SP"));
    }

    #[test]
    fn format_controls_and_lone_marks_get_a_stand_in() {
        assert_eq!(blank_label("\u{200D}").as_deref(), Some("FMT"));
        assert_eq!(blank_label("\u{0009}").as_deref(), Some("U+0009"));
        assert_eq!(blank_label("\u{0301}").as_deref(), Some("\u{25CC}\u{0301}"));
    }

    #[test]
    fn a_visible_character_or_a_longer_text_gets_none() {
        assert_eq!(blank_label("→"), None);
        assert_eq!(blank_label("(^_^)"), None);
        assert_eq!(blank_label("e\u{0301}"), None);
        assert_eq!(blank_label(""), None);
    }
}
