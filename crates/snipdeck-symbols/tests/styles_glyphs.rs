//! Styled text must never draw invisible. The Styles tab turns letters into Mathematical Alphanumeric
//! Symbols, Letterlike Symbols, circled and fullwidth forms and small capitals, none of which IBM Plex
//! Sans has. `crates/snipdeck-ui/fonts/noto/SnipdeckStyles-Regular.ttf` (built by
//! `scripts/symbols_font.py --styles`) is registered as the fallback after Plex; this test holds the two
//! fonts together to every character any style can produce.
#![allow(clippy::unwrap_used, reason = "test helpers outside a #[test] fn")]
use snipdeck_symbols::{FancyStyle, fancy};
use ttf_parser::Face;

static PLEX: &[u8] = include_bytes!("../../snipdeck-ui/fonts/IBMPlexSans-Regular.ttf");
static STYLES: &[u8] = include_bytes!("../../snipdeck-ui/fonts/noto/SnipdeckStyles-Regular.ttf");

fn draws(face: &Face<'_>, c: char) -> bool {
    face.glyph_index(c)
        .and_then(|g| face.glyph_bounding_box(g))
        .is_some()
}

/// Every printable ASCII character: the letters and digits of every style, and the punctuation the
/// fullwidth style also maps.
fn sample() -> String {
    (' '..='~').collect()
}

#[test]
fn every_character_a_style_produces_has_a_glyph_in_plex_or_the_styles_font() {
    let plex = Face::parse(PLEX, 0).unwrap();
    let styles = Face::parse(STYLES, 0).unwrap();
    let mut blank = Vec::new();
    for style in FancyStyle::ALL {
        for c in fancy(&sample(), style).chars() {
            // The ideographic space is a space: it has an advance, no outline.
            let ok = if c.is_whitespace() {
                plex.glyph_index(c).is_some() || styles.glyph_index(c).is_some()
            } else {
                draws(&plex, c) || draws(&styles, c)
            };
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
    let produced: std::collections::HashSet<char> = FancyStyle::ALL
        .into_iter()
        .flat_map(|s| fancy(&sample(), s).chars().collect::<Vec<_>>())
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
