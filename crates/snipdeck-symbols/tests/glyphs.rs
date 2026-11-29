//! Every text cell of the Characters and Kaomoji grids draws something: either a glyph of the
//! bundled symbols font (`crates/snipdeck-ui/fonts/noto`, built by `scripts/symbols_font.py`) or,
//! for a character that is blank by nature, the stand-in label of [`blank_label`].
//!
//! The renderer's own fallback cannot be relied on for these (a lone symbol is shaped as Latin
//! and gets a Latin fallback font), so the cells name the symbols font and this test holds it to
//! the catalogue. A failure lists the entries that would draw as blanks.
#![allow(clippy::unwrap_used, reason = "test helpers outside a #[test] fn")]
use snipdeck_symbols::{Catalog, Kind, blank_label};
use ttf_parser::Face;

static FONT: &[u8] = include_bytes!("../../snipdeck-ui/fonts/noto/SnipdeckSymbols-Regular.ttf");

/// A character that draws nothing by itself inside a longer text: a space, a joiner or variation
/// selector, or a combining mark (it draws on its base, which is checked).
fn rides_along(c: char) -> bool {
    c.is_whitespace()
        || blank_label(&c.to_string()).is_some_and(|l| l == "FMT" || l.starts_with('\u{25CC}'))
}

fn draws(face: &Face<'_>, c: char) -> bool {
    face.glyph_index(c)
        .and_then(|g| face.glyph_bounding_box(g))
        .is_some()
}

fn texts(kind: Kind) -> Vec<(String, String)> {
    let cat = Catalog::get();
    cat.range(kind)
        .map(|i| {
            let s = cat.symbol(i).unwrap();
            (s.name.clone(), s.text.clone().unwrap_or_default())
        })
        .collect()
}

#[test]
fn every_character_and_kaomoji_draws_a_glyph_of_the_bundled_font_or_a_stand_in() {
    let face = Face::parse(FONT, 0).unwrap();
    let mut blank = Vec::new();
    for kind in [Kind::Character, Kind::Kaomoji] {
        for (name, text) in texts(kind) {
            if blank_label(&text).is_some() {
                continue;
            }
            let missing: Vec<String> = text
                .chars()
                .filter(|&c| !rides_along(c) && !draws(&face, c))
                .map(|c| format!("U+{:04X}", u32::from(c)))
                .collect();
            if !missing.is_empty() {
                blank.push(format!("{kind:?} {name:?} {text:?}: {}", missing.join(" ")));
            }
        }
    }
    assert!(
        blank.is_empty(),
        "{} entries would draw blanks (add a source to scripts/symbols_font.py or drop them):\n{}",
        blank.len(),
        blank.join("\n")
    );
}

#[test]
fn the_characters_with_a_stand_in_are_exactly_the_ones_that_draw_nothing() {
    let face = Face::parse(FONT, 0).unwrap();
    let mut labelled = Vec::new();
    for (name, text) in texts(Kind::Character) {
        let c = text.chars().next().unwrap();
        if let Some(label) = blank_label(&text) {
            assert!(
                !draws(&face, c),
                "{name:?} draws a glyph, yet gets the stand-in {label:?}"
            );
            labelled.push(label);
        } else {
            assert!(!c.is_whitespace(), "{name:?} is a space without a stand-in");
        }
    }
    // The fourteen spaces of the catalogue (no-break, en and em quads and spaces, thin, hair...).
    assert_eq!(labelled.len(), 14, "{labelled:?}");
    assert!(labelled.iter().any(|l| l == "EMSP"));
}
