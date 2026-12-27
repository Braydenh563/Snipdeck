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
    // Every kaomoji tag and icon name has a term now; the characters with no CLDR name (Latin accents, Greek, box
    // drawing) are the labels that still have none, and they read as their English name in every language.
    let catalog = Catalog::get();
    let untranslated = catalog
        .range(Kind::Character)
        .find(|&i| {
            let english = catalog.display_name(i, Lang::En);
            catalog.term(english, Lang::De).is_none()
                && catalog.display_name(i, Lang::De) == english
        })
        .expect("some character has no German name");
    assert_eq!(
        label_of(untranslated, Lang::De),
        label_of(untranslated, Lang::En)
    );
    assert_eq!(
        label_of(untranslated, Lang::De),
        catalog.display_name(untranslated, Lang::En)
    );
}

#[test]
fn every_kaomoji_first_tag_and_icon_name_has_a_term_in_every_language() {
    let catalog = Catalog::get();
    for lang in [Lang::De, Lang::Es, Lang::Fr, Lang::Ja, Lang::Pt, Lang::Zh] {
        for i in catalog
            .range(Kind::Kaomoji)
            .chain(catalog.range(Kind::Icon))
        {
            let sym = catalog.symbol(i).expect("a symbol in range");
            let key = if sym.id.kind() == Kind::Kaomoji {
                sym.keywords.first().unwrap_or(&sym.name)
            } else {
                &sym.name
            };
            assert!(
                catalog.term(key, lang).is_some(),
                "{key:?} has no {lang:?} term"
            );
        }
    }
}
