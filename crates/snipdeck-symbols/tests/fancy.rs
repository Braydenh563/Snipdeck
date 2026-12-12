//! The fancy-text converter: each style maps plain letters and digits to Unicode look-alikes.

use snipdeck_symbols::{FancyStyle, fancy, fancy_range, plain};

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

#[test]
fn plain_maps_every_style_back_for_every_ascii_character() {
    let ascii: String = (' '..='~').collect();
    for style in FancyStyle::ALL {
        assert_eq!(plain(&fancy(&ascii, style)), ascii, "{style:?} round-trips");
    }
    assert_eq!(plain("héllo — 日本"), "héllo — 日本", "other text stays");
}

#[test]
fn a_range_is_styled_and_the_rest_stays() {
    // "Hello world": bytes 6..11 is "world".
    assert_eq!(
        fancy_range("Hello world", 6..11, Some(FancyStyle::Bold)),
        "Hello 𝐰𝐨𝐫𝐥𝐝"
    );
    assert_eq!(
        fancy_range("Hello world", 0..5, Some(FancyStyle::Circled)),
        "Ⓗⓔⓛⓛⓞ world"
    );
}

#[test]
fn no_selection_styles_all_the_text() {
    assert_eq!(
        fancy_range("Hi 9", 2..2, Some(FancyStyle::Bold)),
        fancy("Hi 9", FancyStyle::Bold)
    );
    assert_eq!(
        fancy_range("Hi 9", 4..4, Some(FancyStyle::Bold)),
        fancy("Hi 9", FancyStyle::Bold)
    );
}

#[test]
fn restyling_converts_instead_of_stacking() {
    let once = fancy_range("Hello world", 0..5, Some(FancyStyle::Bold));
    let twice = fancy_range(&once, 0..once.find(' ').unwrap(), Some(FancyStyle::Script));
    assert_eq!(twice, "ℋℯ𝓁𝓁ℴ world");
    // A range that spans styled and plain text converts both.
    let all = fancy_range(&once, 0..once.len(), Some(FancyStyle::Fullwidth));
    assert_eq!(all, fancy("Hello world", FancyStyle::Fullwidth));
}

#[test]
fn plain_clears_the_style_from_the_range_only() {
    let both = fancy("Hello world", FancyStyle::Bold);
    let split = both.find(' ').unwrap();
    assert_eq!(
        fancy_range(&both, 0..split, None),
        format!("Hello{}", &both[split..])
    );
    assert_eq!(
        fancy_range(&both, 0..0, None),
        "Hello world",
        "no selection clears all"
    );
}

#[test]
fn a_range_that_cuts_a_character_takes_the_whole_character() {
    let bold = fancy("ab", FancyStyle::Bold); // two 4-byte characters
    assert_eq!(fancy_range(&bold, 1..2, None), format!("a{}", &bold[4..]));
    assert_eq!(
        fancy_range("ab", 1..99, Some(FancyStyle::Bold)),
        "a𝐛",
        "an end past the text is clamped"
    );
}

/// Audit 4, tools 2: applying a style leaves fullwidth punctuation and the ideographic space alone;
/// clearing the style still gives back what a style made.
#[test]
fn applying_a_style_leaves_cjk_punctuation_and_spaces_alone() {
    let text = "你好，Tom！（Hi）\u{3000}ok";
    assert_eq!(
        fancy_range(text, 0..text.len(), Some(FancyStyle::Bold)),
        "你好，𝐓𝐨𝐦！（𝐇𝐢）\u{3000}𝐨𝐤"
    );
    let wide = fancy("Hi, you!", FancyStyle::Fullwidth);
    assert_eq!(fancy_range(&wide, 0..wide.len(), None), "Hi, you!");
}
