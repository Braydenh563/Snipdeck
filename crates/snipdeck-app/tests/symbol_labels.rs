//! The accessible name of a kaomoji or an icon follows the UI language where its tag or name has
//! a translation (TOOLS audit 3 #3), and stays English where it has none.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use snipdeck_app::symbols_binding::label_of;
use snipdeck_symbols::{Catalog, Kind, Lang};

#[test]
fn a_kaomoji_label_is_its_first_tag_in_the_ui_language() {
    let catalog = Catalog::get();
    let translated = catalog.range(Kind::Kaomoji).find(|&i| {
        let first = catalog.symbol(i).and_then(|s| s.keywords.first());
        first.is_some_and(|t| catalog.term(t, Lang::De).is_some_and(|d| d != t))
    });
    let i = translated.expect("some kaomoji has a first tag with a German term");
    let english = label_of(i, Lang::En);
    let german = label_of(i, Lang::De);
    assert_ne!(english, german);
    assert_eq!(
        Some(german.as_str()),
        catalog.term(&english, Lang::De),
        "the German label is the German term of the English tag"
    );
}

#[test]
fn a_label_without_a_translation_stays_english() {
    let catalog = Catalog::get();
    let untranslated = catalog.range(Kind::Kaomoji).find(|&i| {
        let first = catalog.symbol(i).and_then(|s| s.keywords.first());
        first.is_some_and(|t| catalog.term(t, Lang::De).is_none())
    });
    let i = untranslated.expect("some kaomoji has a first tag with no German term");
    assert_eq!(label_of(i, Lang::De), label_of(i, Lang::En));
}
