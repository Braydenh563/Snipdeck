//! Styled text must never draw invisible. The Styles tab turns letters into Mathematical Alphanumeric
//! Symbols, Letterlike Symbols, circled and fullwidth forms and small capitals, none of which IBM Plex
//! Sans has. `crates/snipdeck-ui/fonts/noto/SnipdeckStyles-Regular.ttf` (built by
//! `scripts/symbols_font.py --styles`) holds all of them plus printable ASCII: the Styles tab's rows are drawn
//! in it alone, and elsewhere it is the first fallback after Plex. This test holds the font to every
//! character any style can produce.
#![allow(clippy::unwrap_used, reason = "test helpers outside a #[test] fn")]
use snipdeck_symbols::{FancyStyle, fancy};
use ttf_parser::Face;

static STYLES: &[u8] = include_bytes!("../../snipdeck-ui/fonts/noto/SnipdeckStyles-Regular.ttf");

/// Every printable ASCII character: the letters and digits of every style, and the punctuation the
/// fullwidth style also maps.
fn sample() -> String {
    (' '..='~').collect()
}

#[test]
fn every_character_a_style_produces_has_a_glyph_in_the_styles_font() {
    let styles = Face::parse(STYLES, 0).unwrap();
    let mut blank = Vec::new();
    for style in FancyStyle::ALL {
        for c in fancy(&sample(), style).chars() {
            let ok = styles.glyph_index(c).is_some_and(|g| {
                // A space has an advance and no outline.
                c.is_whitespace() || styles.glyph_bounding_box(g).is_some()
            });
            if !ok {
                blank.push(format!("{style:?} U+{:04X}", u32::from(c)));
            }
        }
    }
    blank.sort();
    blank.dedup();
    assert!(
        blank.is_empty(),
        "{} styled characters would draw invisible (add them to scripts/symbols_font.py --styles):\n{}",
        blank.len(),
        blank.join("\n")
    );
}

#[test]
fn the_styles_font_holds_nothing_a_style_cannot_produce() {
    // Keeps the subset small: a code point no style makes does not belong in the bundle.
    let styles = Face::parse(STYLES, 0).unwrap();
    // The plain ASCII stays in: a row keeps what a style leaves alone (spaces, punctuation, capitals of small caps)
    // and the rows are drawn in this font alone.
    let produced: std::collections::HashSet<char> = FancyStyle::ALL
        .into_iter()
        .flat_map(|s| fancy(&sample(), s).chars().collect::<Vec<_>>())
        .chain(sample().chars())
        .collect();
    let mut extra = Vec::new();
    for sub in styles.tables().cmap.unwrap().subtables {
        sub.codepoints(|cp| {
            if let Some(c) = char::from_u32(cp)
                && !produced.contains(&c)
            {
                extra.push(cp);
            }
        });
    }
    extra.sort_unstable();
    extra.dedup();
    assert!(
        extra.is_empty(),
        "the styles font holds code points no style produces: {extra:X?}"
    );
}
