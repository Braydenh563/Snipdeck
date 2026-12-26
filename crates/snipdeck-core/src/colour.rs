//! The colour of a list, board, group, tag or item: one of the nine named hues, or any sRGB value.

use std::{borrow::Cow, fmt, str::FromStr};

/// A colour as the user chose it (SPEC 5.4).
///
/// Storage and the `.snipdeck` export write [`key`](Self::key): a name (`blue`) or `#rrggbb` in
/// lower case. A name never changes once released; a named colour and a custom value that looks
/// the same stay different choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Colour {
    /// Blue.
    Blue,
    /// Teal.
    Teal,
    /// Green.
    Green,
    /// Amber.
    Amber,
    /// Orange.
    Orange,
    /// Red.
    Red,
    /// Rose.
    Rose,
    /// Violet.
    Violet,
    /// Slate.
    Slate,
    /// Any opaque sRGB value, as red, green and blue.
    Custom([u8; 3]),
}

impl Colour {
    /// The named hues, in the order pickers show them.
    pub const NAMED: [Self; 9] = [
        Self::Blue,
        Self::Teal,
        Self::Green,
        Self::Amber,
        Self::Orange,
        Self::Red,
        Self::Rose,
        Self::Violet,
        Self::Slate,
    ];

    /// The stable key used in storage and exports.
    #[must_use]
    pub fn key(self) -> Cow<'static, str> {
        Cow::Borrowed(match self {
            Self::Blue => "blue",
            Self::Teal => "teal",
            Self::Green => "green",
            Self::Amber => "amber",
            Self::Orange => "orange",
            Self::Red => "red",
            Self::Rose => "rose",
            Self::Violet => "violet",
            Self::Slate => "slate",
            Self::Custom([r, g, b]) => return Cow::Owned(format!("#{r:02x}{g:02x}{b:02x}")),
        })
    }
}

impl fmt::Display for Colour {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.key())
    }
}

/// `#rrggbb` with lower-case digits, and nothing else.
fn custom(text: &str) -> Option<[u8; 3]> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6
        || !digits
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

impl FromStr for Colour {
    type Err = crate::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::NAMED
            .into_iter()
            .find(|c| c.key() == s)
            .or_else(|| custom(s).map(Self::Custom))
            .ok_or_else(|| crate::Error::Parse {
                what: "colour",
                value: s.to_owned(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_named_keys_are_the_stored_words_and_round_trip() {
        let keys: Vec<String> = Colour::NAMED.iter().map(ToString::to_string).collect();
        assert_eq!(
            keys,
            [
                "blue", "teal", "green", "amber", "orange", "red", "rose", "violet", "slate"
            ]
        );
        for c in Colour::NAMED {
            assert_eq!(c.key().parse::<Colour>(), Ok(c));
        }
    }

    #[test]
    fn a_custom_colour_is_lower_case_hex_and_round_trips() {
        for rgb in [[0, 0, 0], [255, 255, 255], [0x3a, 0x7b, 0xd5], [1, 2, 3]] {
            let c = Colour::Custom(rgb);
            assert_eq!(c.key().parse::<Colour>(), Ok(c));
        }
        assert_eq!(Colour::Custom([0x3a, 0x7b, 0xd5]).key(), "#3a7bd5");
    }

    #[test]
    fn no_other_spelling_is_accepted() {
        for junk in [
            "",
            "pink",
            "Blue",
            " blue",
            "blue ",
            "#3A7BD5",
            "#3a7bd",
            "#3a7bd55",
            "3a7bd5",
            "#fff",
            "#3a7bd5ff",
            "#3a7bdg",
            "#+a7bd5",
            "#3a7bd5 ",
            "# a7bd5",
            "#é7bd5",
        ] {
            assert!(
                matches!(junk.parse::<Colour>(), Err(crate::Error::Parse { .. })),
                "{junk:?}"
            );
        }
    }
}
