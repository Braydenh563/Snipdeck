//! Real formatting for the Styles tab's Formatted rows: an HTML fragment and an RTF document that name the
//! format and no font, so the app that receives them keeps its own.

use snipdeck_symbols::{TextFormat, formatted_html, formatted_rtf};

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
