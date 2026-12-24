//! The fancy-text converter: each style maps plain letters and digits to Unicode look-alikes.

use snipdeck_symbols::{FancyStyle, fancy, fancy_range, plain, unstyle};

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

// ---- Unstyle: every styled letter back to plain text, so a style never feeds another ----------------------

/// The styles written from the Mathematical Alphanumeric Symbols block (U+1D400-1D7FF).
fn math_styles() -> impl Iterator<Item = FancyStyle> {
    FancyStyle::ALL.into_iter().filter(|s| {
        !matches!(
            s,
            FancyStyle::Circled | FancyStyle::Fullwidth | FancyStyle::SmallCaps
        )
    })
}

#[test]
fn unstyle_round_trips_every_maths_style() {
    // Letters, digits and the Letterlike holes (h, B, C, R...) of a styled word come back whole.
    let word = "HelloWorld0123456789qxzhHBCEFIJLMNPQRZegoy";
    // A space and punctuation stay as typed.
    let line = "Hello, World! 42 qx";
    for style in math_styles() {
        assert_eq!(unstyle(&fancy(word, style)), word, "{style:?}");
        assert_eq!(unstyle(&fancy(line, style)), line, "{style:?}");
    }
}

#[test]
fn unstyle_leaves_characters_the_user_typed() {
    // Audit 5, tools 1: these are text, not output of a style, and the automatic fold must not touch them.
    for typed in [
        "２０２４年，東京！",
        "x \u{2208} \u{211D}",
        "\u{2460}\u{2461}",
        "\u{26A}",
        "ɪ",
        "Ｔｏｍ，\u{3000}ok",
        "\u{24B6}\u{24D0}",
        "ʜɪ",
        "\u{210E}",
        "\u{211D}\u{210D}",
    ] {
        assert_eq!(unstyle(typed), typed, "{typed:?}");
    }
    // The fancy styles that are not maths ones stay out of the automatic fold, and the Plain row still undoes them.
    for style in [
        FancyStyle::Circled,
        FancyStyle::Fullwidth,
        FancyStyle::SmallCaps,
    ] {
        let styled = fancy("Hi 42", style);
        assert_eq!(unstyle(&styled), styled, "{style:?}");
    }
    assert_eq!(plain(&fancy("Hi 42", FancyStyle::Circled)), "Hi 42");
    assert_eq!(plain(&fancy("Hi 42", FancyStyle::Fullwidth)), "Hi 42");
    assert_eq!(plain(&fancy("hi", FancyStyle::SmallCaps)), "hi");
}

#[test]
fn a_letterlike_hole_folds_only_inside_a_run_of_maths_letters() {
    // `ℝeal` in double-struck: the capital R has no code point in the maths block, so it sits in Letterlike Symbols.
    let styled = fancy("Real", FancyStyle::DoubleStruck);
    assert!(styled.starts_with('\u{211D}'));
    assert_eq!(unstyle(&styled), "Real");
    assert_eq!(
        unstyle(&format!("{styled} \u{211D}")),
        "Real \u{211D}",
        "a hole after a space is a typed letter"
    );
    assert_eq!(unstyle("\u{211D}"), "\u{211D}");
    assert_eq!(unstyle("x \u{2208} \u{211D}"), "x \u{2208} \u{211D}");
}

#[test]
fn unstyle_of_a_styled_text_equals_the_plain_text_for_every_maths_style_pair() {
    let text = "Snip Deck 42";
    for a in math_styles() {
        assert_eq!(
            unstyle(&fancy(&unstyle(&fancy(text, a)), a)),
            unstyle(&fancy(text, a))
        );
        for b in FancyStyle::ALL {
            assert_eq!(
                fancy(&unstyle(&fancy(text, a)), b),
                fancy(text, b),
                "{a:?} then {b:?}"
            );
        }
    }
}

#[test]
fn a_circled_fullwidth_or_small_caps_text_restyles_through_plain() {
    // These three are not folded automatically (their characters are also ordinary text), so the Plain row
    // is the way back before another style.
    let text = "Snip Deck 42";
    for a in [
        FancyStyle::Circled,
        FancyStyle::Fullwidth,
        FancyStyle::SmallCaps,
    ] {
        for b in FancyStyle::ALL {
            assert_eq!(
                fancy(&unstyle(&plain(&fancy(text, a))), b),
                fancy(text, b),
                "{a:?} then plain then {b:?}"
            );
        }
    }
}

#[test]
fn unstyle_drops_the_combining_underline_and_strike_marks() {
    assert_eq!(unstyle("H\u{332}i\u{332}"), "Hi");
    assert_eq!(unstyle("H\u{333}i\u{333}"), "Hi");
    assert_eq!(unstyle("H\u{335}i\u{336}"), "Hi");
    assert_eq!(
        unstyle(&fancy("Hi", FancyStyle::Bold).replace('\u{1D422}', "\u{1D422}\u{336}")),
        "Hi"
    );
    // Accents are not styles.
    assert_eq!(unstyle("e\u{301}"), "e\u{301}");
}

#[test]
fn plain_drops_the_combining_marks_too() {
    assert_eq!(plain("H\u{332}i\u{336}"), "Hi");
}

#[test]
fn restyling_a_styled_text_never_stacks() {
    let bold = fancy("Hi there", FancyStyle::Bold);
    assert_eq!(fancy_range(&bold, 0..0, Some(FancyStyle::Bold)), bold);
    assert_eq!(
        fancy_range("H\u{332}i", 0..0, Some(FancyStyle::Bold)),
        fancy("Hi", FancyStyle::Bold)
    );
}
