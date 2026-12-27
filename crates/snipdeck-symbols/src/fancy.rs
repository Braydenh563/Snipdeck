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

/// Every styled character back to the plain one it was made from (`𝐇` → `H`, `Ａ` → `A`, `①` → `1`, `ɪ` → `i`).
/// This is the Plain row's map: it takes back whatever a style could have written.
fn plain_map() -> &'static std::collections::HashMap<char, char> {
    static MAP: std::sync::OnceLock<std::collections::HashMap<char, char>> =
        std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        let mut all = std::collections::HashMap::new();
        for style in FancyStyle::ALL {
            let math = math_of(style);
            for c in ' '..='~' {
                let styled = convert_char(c, style, math.as_ref());
                if styled != c {
                    all.insert(styled, c);
                }
            }
        }
        all
    })
}

/// A letter of the Mathematical Alphanumeric Symbols block: only a style writes these.
fn is_maths_letter(c: char) -> bool {
    matches!(c, '\u{1D400}'..='\u{1D7FF}')
}

/// A letter that block leaves to Letterlike Symbols (`ℝ`, `ℎ`, `ℬ`): maths text, but also ordinary text.
fn is_letterlike_hole(c: char) -> bool {
    matches!(c, '\u{2100}'..='\u{214F}') && plain_map().contains_key(&c)
}

/// The combining marks other generators put on every letter for "underline" and "strikethrough": low line,
/// double low line, short and long stroke overlays. Not accents: those are text.
fn is_decoration(c: char) -> bool {
    matches!(c, '\u{0332}' | '\u{0333}' | '\u{0335}' | '\u{0336}')
}

fn undecorated(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().filter(|c| !is_decoration(*c))
}

/// `text` with every styled letter, digit and fullwidth character mapped back to plain ASCII, and the combining
/// underline and strike marks removed; all else stays. The Plain row's text.
#[must_use]
pub fn plain(text: &str) -> String {
    let map = plain_map();
    undecorated(text)
        .map(|c| map.get(&c).copied().unwrap_or(c))
        .collect()
}

/// `text` as the letters and digits it was typed in: the maths alphabets (bold, italic, script, fraktur,
/// double-struck, sans-serif, monospace) back to plain and the combining underline and strike marks removed.
/// Nothing else is touched: circled, fullwidth and small-capital characters, the Letterlike letters on their own
/// and fullwidth punctuation are ordinary text (`２０２４年，東京！`, `x ∈ ℝ`, `①`, `ɪ`; audit 5, tools 1) and only
/// the Plain row ([`plain`]) takes them back. A Letterlike letter (the `ℝ` of double-struck `ℝeal`) folds only
/// next to a maths letter. Every style and every preview starts from this, so a maths-styled text never feeds
/// another style (Bold of bold is bold, not a mix).
#[must_use]
pub fn unstyle(text: &str) -> String {
    let map = plain_map();
    let chars: Vec<char> = undecorated(text).collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if !(is_maths_letter(chars[i]) || is_letterlike_hole(chars[i])) {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let run = chars[i..]
            .iter()
            .take_while(|c| is_maths_letter(**c) || is_letterlike_hole(**c))
            .count();
        let fold = chars[i..i + run].iter().any(|c| is_maths_letter(*c));
        out.extend(chars[i..i + run].iter().map(|c| {
            if fold {
                map.get(c).copied().unwrap_or(*c)
            } else {
                *c
            }
        }));
        i += run;
    }
    out
}

/// `text` with `style` applied to the byte `range` only (`None` clears the style there). The range is first
/// mapped back to plain, so re-styling converts instead of stacking. An empty range means all of the text,
/// and a range that cuts a character moves out to its edges.
#[must_use]
pub fn fancy_range(text: &str, range: std::ops::Range<usize>, style: Option<FancyStyle>) -> String {
    let (mut start, mut end) = (
        range.start.min(range.end).min(text.len()),
        range.end.max(range.start).min(text.len()),
    );
    if start == end {
        (start, end) = (0, text.len());
    }
    while !text.is_char_boundary(start) {
        start -= 1;
    }
    while !text.is_char_boundary(end) {
        end += 1;
    }
    // Clearing the style gives back everything a style made. Applying one converts only letters and
    // digits: fullwidth punctuation and U+3000 are ordinary Japanese and Chinese text (audit 4, tools 2).
    let part = match style {
        None => plain(&text[start..end]),
        Some(s) => fancy(&unstyle(&text[start..end]), s),
    };
    format!("{}{}{}", &text[..start], part, &text[end..])
}
