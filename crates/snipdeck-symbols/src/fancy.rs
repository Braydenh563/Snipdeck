//! The fancy-text converter: plain letters and digits to the Unicode look-alikes people paste into
//! bios and posts (maths bold, script, fraktur, circled, fullwidth, small caps). Pure mapping.

/// A style of the converter, in the order the UI lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FancyStyle {
    /// Mathematical bold: 𝐀𝐛𝟏.
    Bold,
    /// Mathematical italic: 𝐴𝑏.
    Italic,
    /// Mathematical bold italic: 𝑨𝒃.
    BoldItalic,
    /// Script: 𝒜𝒷.
    Script,
    /// Bold script: 𝓐𝓫.
    BoldScript,
    /// Fraktur: 𝔄𝔟.
    Fraktur,
    /// Bold fraktur: 𝕬𝖇.
    BoldFraktur,
    /// Double-struck: 𝔸𝕓𝟙.
    DoubleStruck,
    /// Sans-serif: 𝖠𝖻𝟣.
    SansSerif,
    /// Monospace: 𝙰𝚋𝟷.
    Monospace,
    /// Circled: Ⓐⓑ①.
    Circled,
    /// Fullwidth: Ａｂ１.
    Fullwidth,
    /// Small capitals: ᴀʙᴄ.
    SmallCaps,
}

impl FancyStyle {
    /// Every style, in display order.
    pub const ALL: [Self; 13] = [
        Self::Bold,
        Self::Italic,
        Self::BoldItalic,
        Self::Script,
        Self::BoldScript,
        Self::Fraktur,
        Self::BoldFraktur,
        Self::DoubleStruck,
        Self::SansSerif,
        Self::Monospace,
        Self::Circled,
        Self::Fullwidth,
        Self::SmallCaps,
    ];
}

/// Where a style's capitals, small letters and digits start (code points of the Mathematical
/// Alphanumeric Symbols block), and the letters that block leaves to Letterlike Symbols.
struct Math {
    upper: u32,
    lower: u32,
    digit: Option<u32>,
    holes: &'static [(char, char)],
}

const fn math(upper: u32, lower: u32, digit: Option<u32>, holes: &'static [(char, char)]) -> Math {
    Math {
        upper,
        lower,
        digit,
        holes,
    }
}

fn math_of(style: FancyStyle) -> Option<Math> {
    Some(match style {
        FancyStyle::Bold => math(0x1D400, 0x1D41A, Some(0x1D7CE), &[]),
        FancyStyle::Italic => math(0x1D434, 0x1D44E, None, &[('h', '\u{210E}')]),
        FancyStyle::BoldItalic => math(0x1D468, 0x1D482, None, &[]),
        FancyStyle::Script => math(
            0x1D49C,
            0x1D4B6,
            None,
            &[
                ('B', 'ℬ'),
                ('E', 'ℰ'),
                ('F', 'ℱ'),
                ('H', 'ℋ'),
                ('I', 'ℐ'),
                ('L', 'ℒ'),
                ('M', 'ℳ'),
                ('R', 'ℛ'),
                ('e', 'ℯ'),
                ('g', 'ℊ'),
                ('o', 'ℴ'),
            ],
        ),
        FancyStyle::BoldScript => math(0x1D4D0, 0x1D4EA, None, &[]),
        FancyStyle::Fraktur => math(
            0x1D504,
            0x1D51E,
            None,
            &[('C', 'ℭ'), ('H', 'ℌ'), ('I', 'ℑ'), ('R', 'ℜ'), ('Z', 'ℨ')],
        ),
        FancyStyle::BoldFraktur => math(0x1D56C, 0x1D586, None, &[]),
        FancyStyle::DoubleStruck => math(
            0x1D538,
            0x1D552,
            Some(0x1D7D8),
            &[
                ('C', 'ℂ'),
                ('H', 'ℍ'),
                ('N', 'ℕ'),
                ('P', 'ℙ'),
                ('Q', 'ℚ'),
                ('R', 'ℝ'),
                ('Z', 'ℤ'),
            ],
        ),
        FancyStyle::SansSerif => math(0x1D5A0, 0x1D5BA, Some(0x1D7E2), &[]),
        FancyStyle::Monospace => math(0x1D670, 0x1D68A, Some(0x1D7F6), &[]),
        FancyStyle::Circled | FancyStyle::Fullwidth | FancyStyle::SmallCaps => return None,
    })
}

const SMALL_CAPS: &str = "ᴀʙᴄᴅᴇꜰɢʜɪᴊᴋʟᴍɴᴏᴘǫʀꜱᴛᴜᴠᴡxʏᴢ";

fn offset(base: u32, by: u32) -> char {
    char::from_u32(base + by).unwrap_or('\u{FFFD}')
}

fn convert_char(c: char, style: FancyStyle, math: Option<&Math>) -> char {
    if let Some(m) = math {
        if let Some(&(_, to)) = m.holes.iter().find(|(from, _)| *from == c) {
            return to;
        }
        return match c {
            'A'..='Z' => offset(m.upper, c as u32 - 'A' as u32),
            'a'..='z' => offset(m.lower, c as u32 - 'a' as u32),
            '0'..='9' => m.digit.map_or(c, |d| offset(d, c as u32 - '0' as u32)),
            _ => c,
        };
    }
    match style {
        FancyStyle::Circled => match c {
            'A'..='Z' => offset(0x24B6, c as u32 - 'A' as u32),
            'a'..='z' => offset(0x24D0, c as u32 - 'a' as u32),
            '0' => '\u{24EA}',
            '1'..='9' => offset(0x2460, c as u32 - '1' as u32),
            _ => c,
        },
        FancyStyle::Fullwidth => match c {
            ' ' => '\u{3000}',
            '!'..='~' => offset(0xFF01, c as u32 - '!' as u32),
            _ => c,
        },
        FancyStyle::SmallCaps => match c {
            'a'..='z' => SMALL_CAPS
                .chars()
                .nth((c as u32 - 'a' as u32) as usize)
                .unwrap_or(c),
            _ => c,
        },
        _ => c,
    }
}

/// `text` written in `style`. Letters and digits the style has are mapped; everything else
/// (spaces, punctuation, accented letters, other scripts) stays as typed.
#[must_use]
pub fn fancy(text: &str, style: FancyStyle) -> String {
    let math = math_of(style);
    text.chars()
        .map(|c| convert_char(c, style, math.as_ref()))
        .collect()
}
