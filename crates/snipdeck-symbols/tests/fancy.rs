//! The fancy-text converter: each style maps plain letters and digits to Unicode look-alikes.

use snipdeck_symbols::{FancyStyle, fancy};

#[test]
fn bold_maps_letters_and_digits_and_keeps_the_rest() {
    assert_eq!(fancy("Hi 9!", FancyStyle::Bold), "𝐇𝐢 𝟗!");
}

#[test]
fn italic_uses_the_planck_constant_for_h() {
    assert_eq!(fancy("hH", FancyStyle::Italic), "ℎ𝐻");
}

#[test]
fn script_fraktur_and_double_struck_fill_their_holes_from_letterlike_symbols() {
    assert_eq!(fancy("BeR", FancyStyle::Script), "ℬℯℛ");
    assert_eq!(fancy("CHZ", FancyStyle::Fraktur), "ℭℌℨ");
    assert_eq!(fancy("CNP1", FancyStyle::DoubleStruck), "ℂℕℙ𝟙");
}

#[test]
fn bold_italic_bold_script_bold_fraktur_sans_and_monospace() {
    assert_eq!(fancy("Aa", FancyStyle::BoldItalic), "𝑨𝒂");
    assert_eq!(fancy("Aa", FancyStyle::BoldScript), "𝓐𝓪");
    assert_eq!(fancy("Aa", FancyStyle::BoldFraktur), "𝕬𝖆");
    assert_eq!(fancy("Aa1", FancyStyle::SansSerif), "𝖠𝖺𝟣");
    assert_eq!(fancy("Aa1", FancyStyle::Monospace), "𝙰𝚊𝟷");
}

#[test]
fn circled_has_its_zero_and_digits() {
    assert_eq!(fancy("Az09", FancyStyle::Circled), "Ⓐⓩ⓪⑨");
}

#[test]
fn fullwidth_maps_ascii_and_the_space() {
    assert_eq!(fancy("A b!", FancyStyle::Fullwidth), "Ａ\u{3000}ｂ！");
}

#[test]
fn small_caps_leaves_capitals_and_digits_alone() {
    assert_eq!(fancy("Hello 7", FancyStyle::SmallCaps), "Hᴇʟʟᴏ 7");
    assert_eq!(fancy("qx", FancyStyle::SmallCaps), "ǫx");
}

#[test]
fn text_outside_ascii_letters_passes_through() {
    assert_eq!(fancy("é日", FancyStyle::Bold), "é日");
    assert_eq!(fancy("", FancyStyle::Bold), "");
}

#[test]
fn every_style_is_listed_once_with_a_distinct_sample() {
    let mut samples: Vec<String> = FancyStyle::ALL.iter().map(|s| fancy("Abc", *s)).collect();
    samples.sort();
    samples.dedup();
    assert_eq!(samples.len(), FancyStyle::ALL.len());
}
