//! The editor's whole-text tools: change the case, tidy lines, find and replace, number the lines.
//!
//! Pure functions over a `&str`, so the window only reads the result. Line endings are kept as they are
//! (`\n` or `\r\n`); a tool never changes what it was not asked to.

use std::ops::Range;

use crate::template::placeholder_spans;

/// A change applied to the whole text of an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transform {
    /// Every letter in capitals.
    Upper,
    /// Every letter in small letters.
    Lower,
    /// The first letter of each word in a capital, the rest in small letters.
    Title,
    /// No spaces at the end of a line, and no blank lines before or after the text.
    Trim,
    /// A line that repeats an earlier one is dropped; blank lines are kept.
    Dedupe,
    /// Lines in alphabetical order, ignoring case.
    Sort,
}

impl Transform {
    /// Every transform, in the order the editor lists them.
    pub const ALL: [Self; 6] = [
        Self::Upper,
        Self::Lower,
        Self::Title,
        Self::Trim,
        Self::Dedupe,
        Self::Sort,
    ];

    /// `text` after the change.
    #[must_use]
    pub fn apply(self, text: &str) -> String {
        match self {
            Self::Upper => outside_placeholders(text, |part, _| part.to_uppercase()),
            Self::Lower => outside_placeholders(text, |part, _| part.to_lowercase()),
            Self::Title => outside_placeholders(text, title_case),
            Self::Trim => trim(text),
            Self::Dedupe => map_lines(text, |lines| {
                let mut seen = std::collections::HashSet::new();
                lines
                    .into_iter()
                    .filter(|l| l.trim().is_empty() || seen.insert(*l))
                    .collect()
            }),
            Self::Sort => map_lines(text, |mut lines| {
                lines.sort_by_cached_key(|l| (l.to_lowercase(), (*l).to_owned()));
                lines
            }),
        }
    }
}

/// `text` with `change` made to everything between its placeholders, which stay as written
/// (a date format means something else in other letters). `change` is told whether its part
/// starts the text: what follows a placeholder goes on from the word it makes.
fn outside_placeholders(text: &str, change: impl Fn(&str, bool) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for span in placeholder_spans(text) {
        out.push_str(&change(&text[from..span.start], from == 0));
        out.push_str(&text[span.clone()]);
        from = span.end;
    }
    out.push_str(&change(&text[from..], from == 0));
    out
}

fn title_case(text: &str, mut word_start: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_alphanumeric() {
            if word_start {
                out.extend(c.to_uppercase());
            } else {
                out.extend(c.to_lowercase());
            }
            word_start = false;
        } else {
            // An apostrophe stays inside a word ("don't"), anything else ends it.
            if !matches!(c, '\'' | '\u{2019}') {
                word_start = true;
            }
            out.push(c);
        }
    }
    out
}

/// The text's lines without their ends, and the end it uses (`\r\n` when any line has it).
fn lines_of(text: &str) -> (Vec<&str>, &'static str, bool) {
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    if text.is_empty() {
        return (Vec::new(), eol, false);
    }
    let ended = text.ends_with('\n');
    let body = text.strip_suffix('\n').unwrap_or(text);
    let lines = body
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    (lines, eol, ended)
}

/// Rebuilds the text from `change` of its lines, keeping the line end and a final line end.
fn map_lines<'a>(text: &'a str, change: impl FnOnce(Vec<&'a str>) -> Vec<&'a str>) -> String {
    let (lines, eol, ended) = lines_of(text);
    let mut out = change(lines).join(eol);
    if ended {
        out.push_str(eol);
    }
    out
}

fn trim(text: &str) -> String {
    let (lines, eol, ended) = lines_of(text);
    let mut out = lines
        .iter()
        .map(|l| l.trim_end())
        .collect::<Vec<_>>()
        .join(eol);
    let leading = out.len() - out.trim_start_matches(['\r', '\n']).len();
    out.drain(..leading);
    out.truncate(out.trim_end().len());
    if ended && !out.is_empty() {
        out.push_str(eol);
    }
    out
}

fn same_char(a: char, b: char, match_case: bool) -> bool {
    a == b || (!match_case && a.to_lowercase().eq(b.to_lowercase()))
}

/// How Find reads its needle: the Aa, ab and .* toggles of the find bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FindOpts {
    /// Aa: upper and lower case are different letters.
    pub match_case: bool,
    /// ab: a match is a whole word, with no letter, digit or underscore next to it.
    pub whole_word: bool,
    /// .*: the needle is a regular expression (the replacement may use `$1`).
    pub regex: bool,
}

impl FindOpts {
    /// The options as the bits the window passes (1 case, 2 whole word, 4 regular expression).
    #[must_use]
    pub fn from_bits(bits: i32) -> Self {
        Self {
            match_case: bits & 1 != 0,
            whole_word: bits & 2 != 0,
            regex: bits & 4 != 0,
        }
    }
}

impl From<bool> for FindOpts {
    /// Plain text, by case only.
    fn from(match_case: bool) -> Self {
        Self {
            match_case,
            ..Self::default()
        }
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The compiled regular expression of `needle` under `opts`, or `None` when it is not one.
fn pattern(needle: &str, opts: FindOpts) -> Option<regex::Regex> {
    let source = if opts.whole_word {
        format!(r"\b(?:{needle})\b")
    } else {
        needle.to_owned()
    };
    regex::RegexBuilder::new(&source)
        .case_insensitive(!opts.match_case)
        .build()
        .ok()
}

/// Whether `needle` is a regular expression that does not compile (the bar says so instead of "No matches").
#[must_use]
pub fn invalid_pattern(needle: &str, opts: impl Into<FindOpts>) -> bool {
    let opts = opts.into();
    opts.regex && !needle.is_empty() && pattern(needle, opts).is_none()
}

/// Where `needle` is in `text`, left to right and without overlap. An empty `needle` is nowhere, and so is a
/// pattern that does not compile or matches nothing but the empty text.
#[must_use]
pub fn find_all(text: &str, needle: &str, opts: impl Into<FindOpts>) -> Vec<Range<usize>> {
    let opts = opts.into();
    if needle.is_empty() {
        return Vec::new();
    }
    if opts.regex {
        return pattern(needle, opts).map_or_else(Vec::new, |re| {
            re.find_iter(text)
                .filter(|m| !m.is_empty())
                .map(|m| m.range())
                .collect()
        });
    }
    let mut found = plain(text, needle, opts.match_case);
    if opts.whole_word {
        found.retain(|m| {
            !text[..m.start].chars().next_back().is_some_and(is_word)
                && !text[m.end..].chars().next().is_some_and(is_word)
        });
    }
    found
}

fn plain(text: &str, needle: &str, match_case: bool) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    if match_case {
        found.extend(text.match_indices(needle).map(|(i, m)| i..i + m.len()));
        return found;
    }
    let n = needle.chars().count();
    let first = needle.chars().next().unwrap_or_default();
    let mut at = 0;
    while at < text.len() {
        let Some(c) = text[at..].chars().next() else {
            break;
        };
        let mut chars = text[at..].chars();
        let hit = same_char(c, first, false)
            && needle
                .chars()
                .all(|w| chars.next().is_some_and(|c| same_char(c, w, false)));
        if hit {
            let end = text[at..]
                .char_indices()
                .nth(n)
                .map_or(text.len(), |(i, _)| at + i);
            found.push(at..end);
            at = end;
        } else {
            at += c.len_utf8();
        }
    }
    found
}

/// How many times `needle` is in `text`.
#[must_use]
pub fn count_matches(text: &str, needle: &str, opts: impl Into<FindOpts>) -> usize {
    find_all(text, needle, opts).len()
}

/// `text` with every match of `needle` replaced by `with`, and how many were. A regular expression's `with` may
/// name its groups (`$1`, `${name}`); `$$` is a dollar sign.
#[must_use]
pub fn replace_all(
    text: &str,
    needle: &str,
    with: &str,
    opts: impl Into<FindOpts>,
) -> (String, usize) {
    let opts = opts.into();
    let found = find_all(text, needle, opts);
    let expand = opts.regex.then(|| pattern(needle, opts)).flatten();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for r in &found {
        out.push_str(&text[last..r.start]);
        match expand.as_ref().and_then(|re| re.captures_at(text, r.start)) {
            Some(caps) => caps.expand(with, &mut out),
            None => out.push_str(with),
        }
        last = r.end;
    }
    out.push_str(&text[last..]);
    (out, found.len())
}

/// `text` with the first match of `needle` that starts at `at` or after it (the first one when none does) replaced
/// by `with`, and the byte offset just after the replacement; `None` when there is no match.
#[must_use]
pub fn replace_one(
    text: &str,
    needle: &str,
    with: &str,
    opts: impl Into<FindOpts>,
    at: usize,
) -> Option<(String, usize)> {
    let opts = opts.into();
    let found = find_all(text, needle, opts);
    let hit = found.iter().find(|m| m.start >= at).or(found.first())?;
    let mut put = String::new();
    match opts
        .regex
        .then(|| pattern(needle, opts))
        .flatten()
        .and_then(|re| re.captures_at(text, hit.start))
    {
        Some(caps) => caps.expand(with, &mut put),
        None => put.push_str(with),
    }
    let mut out = String::with_capacity(text.len() + put.len());
    out.push_str(&text[..hit.start]);
    out.push_str(&put);
    out.push_str(&text[hit.end..]);
    Some((out, hit.start + put.len()))
}

/// The line numbers for a gutter, one per line: "1\n2\n3" for three lines. A text that ends in a line end
/// has an empty last line, which is numbered too (the caret can be on it). Empty text has one line.
#[must_use]
pub fn line_numbers(text: &str) -> String {
    line_numbers_from(text, 1)
}

/// The same, numbering from `first` (a part of a long text goes on from the line after the part before it).
#[must_use]
pub fn line_numbers_from(text: &str, first: usize) -> String {
    let lines = text.matches('\n').count() + 1;
    let mut out = String::with_capacity(lines * 4);
    for n in first..first + lines {
        if n > first {
            out.push('\n');
        }
        out.push_str(&n.to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upper_and_lower_change_every_letter() {
        assert_eq!(Transform::Upper.apply("Hello, wörld 1"), "HELLO, WÖRLD 1");
        assert_eq!(Transform::Lower.apply("Hello, WÖRLD 1"), "hello, wörld 1");
    }

    #[test]
    fn title_case_capitalises_words_and_keeps_apostrophes_inside_them() {
        assert_eq!(
            Transform::Title.apply("the QUICK brown-fox don't\nstop"),
            "The Quick Brown-Fox Don't\nStop"
        );
        assert_eq!(Transform::Title.apply(""), "");
    }

    /// Audit round 6, B L11: "lower case" turned `{date:%d %B %Y}` into another date.
    #[test]
    fn the_case_tools_leave_a_templates_placeholders_alone() {
        let src = "Due {date:%d %B %Y}, {field:Name}{optional:PS} Bye{/optional} {{Ok}}";
        assert_eq!(
            Transform::Lower.apply(src),
            "due {date:%d %B %Y}, {field:Name}{optional:PS} bye{/optional} {{ok}}"
        );
        assert_eq!(
            Transform::Upper.apply(src),
            "DUE {date:%d %B %Y}, {field:Name}{optional:PS} BYE{/optional} {{OK}}"
        );
        assert_eq!(
            Transform::Title.apply("the {field:Day}th of MAY"),
            "The {field:Day}th Of May"
        );
    }

    /// Braces that are not placeholders are text like any other.
    #[test]
    fn braces_that_make_no_template_are_changed_too() {
        assert_eq!(Transform::Upper.apply("a { b: c }"), "A { B: C }");
    }

    #[test]
    fn trim_drops_trailing_spaces_and_blank_edges_but_keeps_indentation() {
        assert_eq!(
            Transform::Trim.apply("\n\n  one  \n\ttwo\t\n\n\n"),
            "  one\n\ttwo\n"
        );
        assert_eq!(Transform::Trim.apply("a  \r\nb \r\n"), "a\r\nb\r\n");
        assert_eq!(Transform::Trim.apply("  \n \n"), "");
        assert_eq!(Transform::Trim.apply("no end  "), "no end");
    }

    #[test]
    fn dedupe_keeps_the_first_of_each_line_and_every_blank_line() {
        assert_eq!(
            Transform::Dedupe.apply("a\nb\na\n\nc\nb\n\nA\n"),
            "a\nb\n\nc\n\nA\n"
        );
        assert_eq!(Transform::Dedupe.apply("x\r\nx\r\ny"), "x\r\ny");
        assert_eq!(Transform::Dedupe.apply(""), "");
    }

    #[test]
    fn sort_orders_lines_ignoring_case_and_keeps_the_final_line_end() {
        assert_eq!(
            Transform::Sort.apply("pear\nApple\nfig\n"),
            "Apple\nfig\npear\n"
        );
        assert_eq!(Transform::Sort.apply("b\r\na"), "a\r\nb");
        // Same letters in another case: a stable, repeatable order.
        assert_eq!(Transform::Sort.apply("b\nB\na"), "a\nB\nb");
        assert_eq!(Transform::Sort.apply("one"), "one");
    }

    #[test]
    fn a_transform_twice_is_the_same_as_once_for_the_idempotent_ones() {
        let text = " Zed \n alpha\n\nalpha\n";
        for t in [
            Transform::Upper,
            Transform::Lower,
            Transform::Title,
            Transform::Trim,
            Transform::Dedupe,
            Transform::Sort,
        ] {
            let once = t.apply(text);
            assert_eq!(t.apply(&once), once, "{t:?}");
        }
    }

    #[test]
    fn find_counts_without_overlap_and_ignores_case_unless_asked() {
        assert_eq!(count_matches("aaaa", "aa", true), 2);
        assert_eq!(count_matches("Cat cat CAT", "cat", false), 3);
        assert_eq!(count_matches("Cat cat CAT", "cat", true), 1);
        assert_eq!(count_matches("anything", "", true), 0);
        assert_eq!(count_matches("", "x", false), 0);
        assert_eq!(count_matches("naïve NAÏVE", "naïve", false), 2);
    }

    #[test]
    fn whole_word_skips_a_match_inside_a_longer_word() {
        let w = FindOpts {
            whole_word: true,
            ..FindOpts::default()
        };
        assert_eq!(count_matches("cat concat cat_x cat. Cat", "cat", w), 3);
        assert_eq!(count_matches("cat concat cat_x cat. Cat", "cat", true), 4);
        let both = FindOpts {
            match_case: true,
            ..w
        };
        assert_eq!(count_matches("cat concat cat_x cat. Cat", "cat", both), 2);
    }

    #[test]
    fn a_regular_expression_finds_and_replaces_with_groups() {
        let re = FindOpts {
            regex: true,
            ..FindOpts::default()
        };
        assert_eq!(count_matches("a1 b22 c", r"[a-z]\d+", re), 2);
        assert_eq!(
            replace_all("a1 b22", r"([a-z])(\d+)", "$2$1", re),
            ("1a 22b".to_owned(), 2)
        );
        assert_eq!(
            count_matches("a.b", ".", true),
            1,
            "plain text is not a pattern"
        );
        assert_eq!(
            count_matches("abc", "x*", re),
            0,
            "an empty match is no match"
        );
        let word = FindOpts {
            whole_word: true,
            ..re
        };
        assert_eq!(count_matches("cat concat", "c.t", word), 1);
    }

    #[test]
    fn a_broken_pattern_matches_nothing_and_is_reported() {
        let re = FindOpts {
            regex: true,
            ..FindOpts::default()
        };
        assert_eq!(count_matches("a(b", "(", re), 0);
        assert!(invalid_pattern("(", re));
        assert!(!invalid_pattern("a(b)", re));
        assert!(!invalid_pattern("(", true), "plain text is never invalid");
        assert!(!invalid_pattern("", re));
    }

    #[test]
    fn replace_one_changes_the_match_at_or_after_the_place_and_wraps() {
        let t = "cat dog cat";
        assert_eq!(
            replace_one(t, "cat", "fox", true, 0),
            Some(("fox dog cat".to_owned(), 3))
        );
        assert_eq!(
            replace_one(t, "cat", "fox", true, 1),
            Some(("cat dog fox".to_owned(), 11))
        );
        assert_eq!(
            replace_one(t, "cat", "fox", true, 9),
            Some(("fox dog cat".to_owned(), 3)),
            "no match after: the first one"
        );
        assert_eq!(replace_one(t, "bird", "x", true, 0), None);
        let re = FindOpts {
            regex: true,
            ..FindOpts::default()
        };
        assert_eq!(
            replace_one("a1 b2", r"([a-z])(\d)", "$2$1", re, 3),
            Some(("a1 2b".to_owned(), 5))
        );
    }

    #[test]
    fn options_come_from_the_windows_bits() {
        assert_eq!(FindOpts::from_bits(0), FindOpts::default());
        assert_eq!(
            FindOpts::from_bits(7),
            FindOpts {
                match_case: true,
                whole_word: true,
                regex: true
            }
        );
        assert!(FindOpts::from_bits(2).whole_word && !FindOpts::from_bits(2).match_case);
    }

    #[test]
    fn find_gives_byte_ranges_on_character_boundaries() {
        let text = "é-é";
        let r = find_all(text, "é", true);
        assert_eq!(r, vec![0..2, 3..5]);
        assert_eq!(&text[r[1].clone()], "é");
    }

    #[test]
    fn replace_all_replaces_each_match_and_says_how_many() {
        assert_eq!(
            replace_all("one Two one", "one", "1", false),
            ("1 Two 1".to_owned(), 2)
        );
        assert_eq!(
            replace_all("One one", "one", "1", true),
            ("One 1".to_owned(), 1)
        );
        assert_eq!(replace_all("a.b.c", ".", "", true), ("abc".to_owned(), 2));
        assert_eq!(
            replace_all("keep", "zzz", "x", true),
            ("keep".to_owned(), 0)
        );
        assert_eq!(replace_all("keep", "", "x", true), ("keep".to_owned(), 0));
        // The replacement is not searched again.
        assert_eq!(replace_all("aa", "a", "aa", true), ("aaaa".to_owned(), 2));
    }

    #[test]
    fn line_numbers_can_start_after_the_lines_of_an_earlier_part() {
        assert_eq!(line_numbers_from("a\nb", 41), "41\n42");
        assert_eq!(line_numbers_from("", 7), "7");
    }

    #[test]
    fn line_numbers_number_every_line_including_the_empty_last_one() {
        assert_eq!(line_numbers(""), "1");
        assert_eq!(line_numbers("a"), "1");
        assert_eq!(line_numbers("a\nb\nc"), "1\n2\n3");
        assert_eq!(line_numbers("a\n"), "1\n2");
        assert_eq!(line_numbers("a\r\nb"), "1\n2");
    }
}
