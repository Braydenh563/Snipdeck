//! Real formatting for the Styles tab's Formatted rows: an HTML fragment and an RTF document that name the
//! format and no font, so the app that receives them keeps its own.

use snipdeck_symbols::{
    FancyStyle, TextFormat, fancy, formatted_html, formatted_plain, formatted_rtf, unstyle,
};

#[test]
fn every_format_is_one_html_tag() {
    assert_eq!(formatted_html("Hi", TextFormat::Bold), "<b>Hi</b>");
    assert_eq!(formatted_html("Hi", TextFormat::Italic), "<i>Hi</i>");
    assert_eq!(
        formatted_html("Hi", TextFormat::BoldItalic),
        "<b><i>Hi</i></b>"
    );
    assert_eq!(formatted_html("Hi", TextFormat::Underline), "<u>Hi</u>");
    assert_eq!(formatted_html("Hi", TextFormat::Strikethrough), "<s>Hi</s>");
}

#[test]
fn html_escapes_markup_and_keeps_line_breaks_and_spaces() {
    assert_eq!(
        formatted_html("a<b>&\"c\"", TextFormat::Bold),
        "<b>a&lt;b&gt;&amp;&quot;c&quot;</b>"
    );
    assert_eq!(
        formatted_html("a\r\nb\nc", TextFormat::Bold),
        "<b>a<br>b<br>c</b>"
    );
    assert_eq!(formatted_html("a  b", TextFormat::Bold), "<b>a &nbsp;b</b>");
    assert_eq!(formatted_html(" a", TextFormat::Bold), "<b>&nbsp;a</b>");
}

#[test]
fn html_keeps_a_tab_as_four_non_breaking_spaces() {
    assert_eq!(
        formatted_html("a\tb", TextFormat::Bold),
        "<b>a&nbsp;&nbsp;&nbsp;&nbsp;b</b>"
    );
}

#[test]
fn every_format_is_one_rtf_group_with_no_font_table() {
    assert_eq!(
        formatted_rtf("Hi", TextFormat::Bold),
        br"{\rtf1\ansi\uc1{\b Hi}}"
    );
    assert_eq!(
        formatted_rtf("Hi", TextFormat::Italic),
        br"{\rtf1\ansi\uc1{\i Hi}}"
    );
    assert_eq!(
        formatted_rtf("Hi", TextFormat::BoldItalic),
        br"{\rtf1\ansi\uc1{\b\i Hi}}"
    );
    assert_eq!(
        formatted_rtf("Hi", TextFormat::Underline),
        br"{\rtf1\ansi\uc1{\ul Hi}}"
    );
    assert_eq!(
        formatted_rtf("Hi", TextFormat::Strikethrough),
        br"{\rtf1\ansi\uc1{\strike Hi}}"
    );
    assert!(!String::from_utf8_lossy(&formatted_rtf("Hi", TextFormat::Bold)).contains("fonttbl"));
}

#[test]
fn rtf_escapes_its_syntax_and_writes_non_ascii_as_unicode_escapes() {
    assert_eq!(
        formatted_rtf(r"a\b{c}", TextFormat::Bold),
        br"{\rtf1\ansi\uc1{\b a\\b\{c\}}}".to_vec()
    );
    assert_eq!(
        formatted_rtf("a\nb\tc", TextFormat::Bold),
        br"{\rtf1\ansi\uc1{\b a\par b\tab c}}".to_vec()
    );
    // é is U+00E9; 日 is U+65E5; 😀 is the pair D83D DE00 (written as signed 16-bit numbers).
    assert_eq!(
        formatted_rtf("é日😀", TextFormat::Bold),
        br"{\rtf1\ansi\uc1{\b \u233?\u26085?\u-10179?\u-8704?}}".to_vec()
    );
}

#[test]
fn the_formats_are_the_five_the_styles_tab_offers() {
    assert_eq!(TextFormat::ALL.len(), 5);
}

// ---- The plain-text flavour: what Notepad and every other plain field takes (owner playtest 2026-12-20, #15:
// "the formatting options make no difference") ----------------------------------------------------------------

#[test]
fn the_plain_flavour_of_bold_and_italic_is_the_unicode_look_alike() {
    assert_eq!(
        formatted_plain("Hi 1", TextFormat::Bold),
        fancy("Hi 1", FancyStyle::Bold)
    );
    assert_eq!(
        formatted_plain("Hi", TextFormat::Italic),
        fancy("Hi", FancyStyle::Italic)
    );
    assert_eq!(
        formatted_plain("Hi", TextFormat::BoldItalic),
        fancy("Hi", FancyStyle::BoldItalic)
    );
    for f in [TextFormat::Bold, TextFormat::Italic, TextFormat::BoldItalic] {
        assert_ne!(formatted_plain("Snipdeck", f), "Snipdeck", "{f:?}");
    }
}

#[test]
fn the_plain_flavour_of_underline_and_strike_marks_every_letter() {
    assert_eq!(
        formatted_plain("Hi", TextFormat::Underline),
        "H\u{332}i\u{332}"
    );
    assert_eq!(
        formatted_plain("Hi", TextFormat::Strikethrough),
        "H\u{336}i\u{336}"
    );
    // A space between words is marked too (the line runs on); line ends and tabs are not.
    assert_eq!(
        formatted_plain("a b\r\nc\td", TextFormat::Strikethrough),
        "a\u{336} \u{336}b\u{336}\r\nc\u{336}\td\u{336}"
    );
}

#[test]
fn a_mark_never_splits_an_accent_an_emoji_sequence_or_a_flag() {
    // e + combining acute: one mark, after the accent.
    assert_eq!(
        formatted_plain("e\u{301}", TextFormat::Underline),
        "e\u{301}\u{332}"
    );
    // A ZWJ family, a skin tone, a variation selector and a flag each stay one cluster.
    for cluster in [
        "👨\u{200D}👩\u{200D}👧",
        "👍🏽",
        "❤\u{FE0F}",
        "🇳🇿",
        "1\u{FE0F}\u{20E3}",
    ] {
        assert_eq!(
            formatted_plain(cluster, TextFormat::Strikethrough),
            format!("{cluster}\u{336}"),
            "{cluster}"
        );
    }
}

#[test]
fn a_mark_at_the_ragged_edges_of_a_text() {
    let u = |t| formatted_plain(t, TextFormat::Underline);
    // A joiner the text ends on joins nothing: its cluster is still marked.
    assert_eq!(u("a\u{200D}"), "a\u{200D}\u{332}");
    // An accent with no letter before it is its own cluster.
    assert_eq!(u("\u{301}a"), "\u{301}\u{332}a\u{332}");
    // Three regional indicators: one flag and one left over.
    assert_eq!(u("🇳🇿🇳"), "🇳🇿\u{332}🇳\u{332}");
    // A lone carriage return is a line end as well.
    assert_eq!(u("a\rb"), "a\u{332}\rb\u{332}");
}

#[test]
fn the_plain_flavour_goes_back_to_the_typed_letters() {
    // What the Styles editor does with a pasted decorated text: `unstyle` gives the letters back.
    for f in TextFormat::ALL {
        assert_eq!(
            unstyle(&formatted_plain("Hello World 12", f)),
            "Hello World 12"
        );
    }
}

#[test]
fn an_empty_text_stays_empty_in_every_plain_flavour() {
    for f in TextFormat::ALL {
        assert_eq!(formatted_plain("", f), "");
    }
}
