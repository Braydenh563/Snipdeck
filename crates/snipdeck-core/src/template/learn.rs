//! A template learned from examples: a few texts that are nearly the same become one template.
//! What they share stays as it is and what differs becomes a blank.
//!
//! [`learn`] splits every text into words and marks, finds the words all of them share in the same
//! order, and turns each gap between those into one placeholder:
//!
//! - a passage only some texts have becomes `{optional:…}`, a tick box;
//! - days written the same way become `{pickdate:…}`;
//! - values that each come up at least twice become `{choice:…}`;
//! - anything else becomes `{field:…}`, or `{multiline:…}` over several lines;
//! - a blank some texts leave out sits in a tick box of its own ("Name?"), with the space before it.
//!
//! A gap that repeats an earlier one asks nothing new: the same values use the same name, and a
//! first name after a full name is `{value:Name|firstword}`. Filled in with the values of one of
//! the texts, the template gives that text back; where only the spaces or empty lines differ, it has
//! those of the first. Pure: no clock, no library.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation as _;

use super::{
    DateStyle, Locale, Template, escape, escape_arg, parse_pick_date, prompt_key,
    transform::{Transform, apply},
};

/// The most blanks a learned template has. Texts that need more are not versions of one text.
pub const MAX_BLANKS: usize = 20;
/// The longest title, in characters.
const MAX_TITLE: usize = 60;
/// The most table cells one template's texts are compared with, all together (4 bytes each).
const MAX_CELLS: usize = 6_000_000;
/// The most text one template is learned from, all examples together, in bytes. Snippets are far
/// smaller; the limit keeps a few whole files selected by mistake from holding the window up.
pub const MAX_BYTES: usize = 200_000;
/// The longest name of a blank, in characters.
const MAX_NAME_CHARS: usize = 32;
/// The most examples a question shows.
pub const MAX_EXAMPLES: usize = 3;
/// The longest example, in characters.
const MAX_EXAMPLE_CHARS: usize = 40;
/// The share of the shortest text (in letters and digits, percent) every text must have in common.
const MIN_SHARED_PERCENT: usize = 30;

/// The names a blank gets when the text around it suggests none, in the user's language.
#[derive(Debug, Clone, Copy)]
pub struct Words<'a> {
    /// After a greeting or under a sign-off: "Name".
    pub name: &'a str,
    /// A day: "Date".
    pub date: &'a str,
    /// Anything else: "Blank {}", with the number of the blank for `{}`.
    pub blank: &'a str,
}

/// What [`learn`] made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Learned {
    /// The template's text. It parses.
    pub text: String,
    /// A name for it, from the words the texts share; empty when there is none to tell it by.
    pub title: String,
    /// What it asks for, in the order of the text.
    pub questions: Vec<Question>,
}

/// One question of a learned template. The tick box a question some texts leave out sits in is not
/// one of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// Its name in the template.
    pub name: String,
    /// What the texts have there: up to [`MAX_EXAMPLES`] different ones, each on one line and cut short.
    pub examples: Vec<String>,
}

/// Why no template came out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Fewer than two texts with something in them.
    TooFew,
    /// The texts are the same (spaces apart): there is nothing to leave blank.
    Same,
    /// They share too little to be versions of one text.
    TooDifferent,
    /// Too much text to compare.
    TooLong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Word,
    /// One character of a script written without spaces.
    Glyph,
    Mark,
    /// A whole day, with the format it is written in (empty: the locale's own).
    Day(&'static str),
}

/// One word, mark or day. `gap` is the white space before it.
#[derive(Debug, Clone)]
struct Token {
    at: Range<usize>,
    gap: Range<usize>,
    kind: Kind,
    /// How much a match of it counts: longer words more.
    weight: u32,
}

struct Source<'a> {
    text: &'a str,
    tokens: Vec<Token>,
}

impl<'a> Source<'a> {
    fn new(text: &'a str, locale: Locale) -> Self {
        let mut tokens: Vec<Token> = Vec::new();
        let mut from = 0;
        while from < text.len() {
            let rest = &text[from..];
            let start = from + (rest.len() - rest.trim_start().len());
            if start >= text.len() {
                break;
            }
            let after_word = start > 0
                && text[..start]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_alphanumeric);
            let (len, kind) = (!after_word)
                .then(|| day_at(&text[start..], locale))
                .flatten()
                .unwrap_or_else(|| word_at(&text[start..]));
            tokens.push(Token {
                at: start..start + len,
                gap: from..start,
                kind,
                weight: weight_of(&text[start..start + len]),
            });
            from = start + len;
        }
        Self { text, tokens }
    }

    fn word(&self, index: usize) -> &'a str {
        &self.text[self.tokens[index].at.clone()]
    }

    fn space_before(&self, index: usize) -> &'a str {
        &self.text[self.tokens[index].gap.clone()]
    }

    /// The text of the tokens in `range`, with the spaces between them.
    fn slice(&self, range: &Range<usize>) -> &'a str {
        if range.is_empty() {
            return "";
        }
        &self.text[self.tokens[range.start].at.start..self.tokens[range.end - 1].at.end]
    }

    /// How many words are in `range`, counted up to `most`.
    fn words_in(&self, range: &Range<usize>, most: usize) -> usize {
        range
            .clone()
            .filter(|&i| self.tokens[i].kind != Kind::Mark)
            .take(most)
            .count()
    }
}

fn weight_of(word: &str) -> u32 {
    let letters = word.chars().filter(|c| c.is_alphanumeric()).take(8).count();
    u32::try_from(letters).unwrap_or(8) * 2 + 1
}

fn alphanumerics(text: &str) -> usize {
    text.chars().filter(|c| c.is_alphanumeric()).count()
}

/// Whether `c` belongs to a script that puts no spaces between words.
fn unspaced(c: char) -> bool {
    matches!(u32::from(c),
        0x0E00..=0x0EFF | 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF
        | 0x2_0000..=0x3_FFFF)
}

/// The word or mark `text` starts with, and its length. Digits stay with the marks inside a number
/// ("1,200.50", "14:05", "12/03/2026"), letters with an apostrophe ("don't").
fn word_at(text: &str) -> (usize, Kind) {
    let first = text.graphemes(true).next().unwrap_or_default();
    let head = first.chars().next().unwrap_or(' ');
    if unspaced(head) {
        return (first.len(), Kind::Glyph);
    }
    if !head.is_alphanumeric() {
        return (first.len(), Kind::Mark);
    }
    let mut end = 0;
    let mut chars = text.char_indices().peekable();
    let mut last = ' ';
    while let Some((at, c)) = chars.next() {
        let next = chars.peek().map_or(' ', |&(_, n)| n);
        let joins = last.is_ascii_digit()
            && next.is_ascii_digit()
            && matches!(c, '.' | ',' | ':' | '/' | '-')
            || last.is_alphabetic() && next.is_alphabetic() && matches!(c, '\'' | '’');
        let part = c.is_alphanumeric() && !unspaced(c)
            // Marks that combine with the letter before them.
            || !c.is_alphanumeric() && !c.is_whitespace() && !c.is_ascii()
                && unicode_normalization::char::is_combining_mark(c);
        if !part && !joins {
            break;
        }
        last = c;
        end = at + c.len_utf8();
    }
    (end.max(first.len()), Kind::Word)
}

/// The day `text` starts with, if it is written in one of the ways a `pickdate` can write back:
/// `2026-03-14`, the locale's own numbers, `14 March 2026` or `March 14, 2026`.
fn day_at(text: &str, locale: Locale) -> Option<(usize, Kind)> {
    let (len, _) = word_at(text);
    let word = &text[..len];
    if word.starts_with(|c: char| c.is_ascii_digit()) && word.len() >= 8 {
        // Only a day the form takes back.
        let day = parse_pick_date(word, locale.date)?;
        let writes = |style: DateStyle| style.write(day.year(), day.month(), day.day()) == word;
        if writes(DateStyle::ISO) {
            return Some((len, Kind::Day("%Y-%m-%d")));
        }
        return writes(locale.date).then_some((len, Kind::Day("")));
    }
    let parts: Vec<(usize, &str)> = {
        let mut at = 0;
        let mut parts = Vec::with_capacity(4);
        while parts.len() < 4 && at < text.len() {
            let (len, _) = word_at(&text[at..]);
            parts.push((at, &text[at..at + len]));
            at += len;
            if text[at..].starts_with(' ') {
                at += 1;
            }
        }
        parts
    };
    let end = |i: usize| parts[i].0 + parts[i].1.len();
    let month = |i: usize| -> Option<bool> {
        let word = parts.get(i)?.1;
        if locale.lang.months().contains(&word) {
            return Some(true);
        }
        locale.lang.months_abbr().contains(&word).then_some(false)
    };
    let day = |i: usize| -> bool {
        parts.get(i).is_some_and(|(_, w)| {
            !w.starts_with('0') && w.parse::<u8>().is_ok_and(|d| (1..=31).contains(&d))
        })
    };
    let year = |i: usize| {
        parts.get(i).is_some_and(|(_, w)| {
            w.len() == 4 && w.parse::<u16>().is_ok_and(|y| (1900..2200).contains(&y))
        })
    };
    // "May" is both the full and the short name: it is read as the full one.
    if day(0)
        && year(2)
        && text[..end(2)] == format!("{} {} {}", parts[0].1, parts[1].1, parts[2].1)
    {
        let format = if month(1)? { "%-d %B %Y" } else { "%-d %b %Y" };
        return Some((end(2), Kind::Day(format)));
    }
    if day(1)
        && year(3)
        && text[..end(3)] == format!("{} {}, {}", parts[0].1, parts[1].1, parts[3].1)
    {
        let format = if month(0)? {
            "%B %-d, %Y"
        } else {
            "%b %-d, %Y"
        };
        return Some((end(3), Kind::Day(format)));
    }
    None
}

/// For each token of `a`, the token of `b` it is matched with: the heaviest run of equal tokens in
/// the same order. Takes the cells it needs from `room`; `None` when they are not there.
fn align(first: &Source<'_>, other: &Source<'_>, room: &mut usize) -> Option<Vec<Option<usize>>> {
    let (firsts, others) = (first.tokens.len(), other.tokens.len());
    let same = |i: usize, j: usize| first.word(i) == other.word(j);
    let head = (0..firsts.min(others)).take_while(|&i| same(i, i)).count();
    let tail = (0..firsts.min(others) - head)
        .take_while(|&i| same(firsts - 1 - i, others - 1 - i))
        .count();
    let (rows, cols) = (firsts - head - tail, others - head - tail);
    let cells = (rows + 1).checked_mul(cols + 1)?;
    *room = room.checked_sub(cells)?;
    let mut table = vec![0_u32; cells];
    let cell = |i: usize, j: usize| i * (cols + 1) + j;
    for i in (0..rows).rev() {
        for j in (0..cols).rev() {
            let skip = table[cell(i + 1, j)].max(table[cell(i, j + 1)]);
            table[cell(i, j)] = if same(head + i, head + j) {
                skip.max(table[cell(i + 1, j + 1)] + first.tokens[head + i].weight)
            } else {
                skip
            };
        }
    }
    let mut pairs = vec![None; firsts];
    for (i, pair) in pairs.iter_mut().enumerate().take(head) {
        *pair = Some(i);
    }
    for i in 0..tail {
        pairs[firsts - 1 - i] = Some(others - 1 - i);
    }
    let (mut i, mut j) = (0, 0);
    while i < rows && j < cols {
        let here = table[cell(i, j)];
        if same(head + i, head + j)
            && here == table[cell(i + 1, j + 1)] + first.tokens[head + i].weight
        {
            pairs[head + i] = Some(head + j);
            i += 1;
            j += 1;
        } else if here == table[cell(i + 1, j)] {
            i += 1;
        } else {
            j += 1;
        }
    }
    Some(pairs)
}

/// The tokens every text shares, in order: for each, its index in every text.
struct Shared(Vec<Vec<usize>>);

impl Shared {
    fn of(sources: &[Source<'_>]) -> Option<Self> {
        let (first, others) = sources.split_first()?;
        let mut room = MAX_CELLS;
        let mut pairs = Vec::with_capacity(others.len());
        for other in others {
            pairs.push(align(first, other, &mut room)?);
        }
        let rows = (0..first.tokens.len())
            .filter_map(|i| {
                let mut row = vec![i];
                for p in &pairs {
                    row.push(p[i]?);
                }
                Some(row)
            })
            .collect();
        Some(Self(rows))
    }

    /// Gap `at`: what each text has before shared token `at` (after the last one, at the end).
    fn gap(&self, at: usize, sources: &[Source<'_>]) -> Vec<Range<usize>> {
        sources
            .iter()
            .enumerate()
            .map(|(k, s)| {
                let from = at.checked_sub(1).map_or(0, |p| self.0[p][k] + 1);
                let to = self.0.get(at).map_or(s.tokens.len(), |row| row[k]);
                from..to
            })
            .collect()
    }

    /// Drops a stray word or comma two long gaps happen to share, so that a rewritten sentence is one
    /// blank and not a row of splinters.
    fn drop_strays(&mut self, sources: &[Source<'_>]) {
        /// The most words around a stray that matter.
        const ENOUGH: usize = 4;
        let words = |gap: &[Range<usize>]| {
            gap.iter()
                .zip(sources)
                .map(|(range, s)| s.words_in(range, ENOUGH))
                .max()
                .unwrap_or(0)
        };
        let first = &sources[0];
        // The gaps with something in them, each with the shared token it ends at.
        let mut open: Vec<(usize, Vec<Range<usize>>)> = (0..=self.0.len())
            .map(|at| (at, self.gap(at, sources)))
            .filter(|(_, gap)| gap.iter().any(|r| !r.is_empty()))
            .collect();
        let mut dropped = vec![false; self.0.len()];
        let mut here = 0;
        while here + 1 < open.len() {
            let run = open[here].0..open[here + 1].0;
            let (mut count, mut letters, mut glyphs) = (0, 0, 0);
            for row in &self.0[run.clone()] {
                match first.tokens[row[0]].kind {
                    Kind::Mark => {}
                    Kind::Glyph => {
                        count += 1;
                        glyphs += 1;
                    }
                    Kind::Word | Kind::Day(_) => {
                        count += 1;
                        letters += alphanumerics(first.word(row[0]));
                    }
                }
            }
            let around = words(&open[here].1).min(words(&open[here + 1].1));
            let stray = if glyphs > 0 {
                count == 1 && around >= 1
            } else if count == 0 {
                around >= 3
            } else {
                count <= 2 && letters <= 6 && around >= 4
            };
            if !stray {
                here += 1;
                continue;
            }
            // The two gaps and the run between them are one gap, which may make the run before it a
            // stray too.
            dropped[run].fill(true);
            let (at, after) = open.remove(here + 1);
            let (ends, gap) = &mut open[here];
            *ends = at;
            for (range, next) in gap.iter_mut().zip(after) {
                range.end = next.end;
            }
            here = here.saturating_sub(1);
        }
        let mut dropped = dropped.into_iter();
        self.0.retain(|_| !dropped.next().unwrap_or(false));
    }
}

/// One text blank already made: its name and what each text has there.
struct Blank<'a> {
    name: String,
    /// Can be shown again by `{value:…}`.
    text: bool,
    /// The tick box it sits in, when some texts leave it out.
    skip: Option<String>,
    placeholder: String,
    values: Vec<&'a str>,
}

/// One template from `examples`, which should be versions of one text: see the module docs. The
/// first example gives the wording of what they share, its spaces and its line breaks.
///
/// # Errors
///
/// Why they do not make a template.
pub fn learn(examples: &[&str], words: &Words<'_>, locale: Locale) -> Result<Learned, Refusal> {
    let (text, blanks) = work_out(examples, words, locale)?;
    Ok(Learned {
        title: title_of(&text),
        text,
        questions: questions_of(&blanks),
    })
}

/// The questions behind `blanks`.
fn questions_of(blanks: &[Blank<'_>]) -> Vec<Question> {
    let is_box = |name: &str| blanks.iter().any(|b| b.skip.as_deref() == Some(name));
    blanks
        .iter()
        .filter(|b| !is_box(&b.name))
        .map(|b| {
            let mut seen: Vec<&str> = Vec::new();
            for value in b.values.iter().filter(|v| !v.is_empty()) {
                if seen.len() < MAX_EXAMPLES && !seen.contains(value) {
                    seen.push(value);
                }
            }
            Question {
                name: b.name.clone(),
                examples: seen.into_iter().map(example_of).collect(),
            }
        })
        .collect()
}

/// `value` on one line, cut to the length of an example.
fn example_of(value: &str) -> String {
    let mut out = String::new();
    // Enough words to fill it: a value can be a whole page.
    for word in value.split_whitespace().take(MAX_EXAMPLE_CHARS + 1) {
        if !out.is_empty() {
            out.push(' ');
        }
        out.extend(word.chars().take(MAX_EXAMPLE_CHARS + 1));
    }
    if out.chars().count() > MAX_EXAMPLE_CHARS {
        out = out.chars().take(MAX_EXAMPLE_CHARS - 1).collect();
        out.truncate(out.trim_end().len());
        out.push('…');
    }
    out
}

/// A name for the template `text`: the words its first telling line starts with, up to the first
/// blank ("Thank you for your order"). Empty when they are too few to tell it by.
fn title_of(text: &str) -> String {
    let line = text
        .lines()
        .nth(crate::card_title::title_line_index(text))
        .unwrap_or_default();
    let said = line.split(['{', '}']).next().unwrap_or_default();
    let mut title = String::new();
    for word in said.split_whitespace() {
        if title.chars().count() + word.chars().count() >= MAX_TITLE {
            break;
        }
        if !title.is_empty() {
            title.push(' ');
        }
        title.push_str(word);
    }
    let title = title.trim_end_matches(|c: char| !c.is_alphanumeric());
    // Two words, or as much in a script that puts no spaces between them.
    if title.contains(' ') || title.chars().filter(|c| !c.is_ascii()).count() >= 4 {
        title.to_owned()
    } else {
        String::new()
    }
}

/// The words all of `sources` share, when they are enough to call the texts alike.
fn shared_words(sources: &[Source<'_>]) -> Result<Shared, Refusal> {
    let mut shared = Shared::of(sources).ok_or(Refusal::TooLong)?;
    shared.drop_strays(sources);
    let first = &sources[0];
    let kept: usize = shared
        .0
        .iter()
        .map(|row| alphanumerics(first.word(row[0])))
        .sum();
    let shortest = sources
        .iter()
        .map(|s| alphanumerics(s.text))
        .min()
        .unwrap_or(0);
    if kept == 0 || kept * 100 < shortest * MIN_SHARED_PERCENT {
        return Err(Refusal::TooDifferent);
    }
    Ok(shared)
}

/// [`learn`]'s template, with its blanks and what each example has in them.
fn work_out<'a>(
    examples: &[&'a str],
    words: &Words<'_>,
    locale: Locale,
) -> Result<(String, Vec<Blank<'a>>), Refusal> {
    if examples.iter().map(|t| t.len()).sum::<usize>() > MAX_BYTES {
        return Err(Refusal::TooLong);
    }
    let sources: Vec<Source<'a>> = examples
        .iter()
        .map(|text| Source::new(text, locale))
        .filter(|s| !s.tokens.is_empty())
        .collect();
    if sources.len() < 2 {
        return Err(Refusal::TooFew);
    }
    let shared = shared_words(&sources)?;
    let first = &sources[0];

    let mut text = String::new();
    let mut blanks: Vec<Blank<'a>> = Vec::new();
    for at in 0..=shared.0.len() {
        let gap = shared.gap(at, &sources);
        let next = shared.0.get(at);
        if gap.iter().any(|r| !r.is_empty()) {
            let pieces = split_lines(gap, &sources, &blanks, at == 0);
            let last = pieces.len() - 1;
            for (i, gap) in pieces.into_iter().enumerate() {
                let full = gap.iter().position(|r| !r.is_empty()).unwrap_or(0);
                let before = sources[full].space_before(gap[full].start);
                // The next piece writes the space between them.
                let after = match next {
                    Some(row) if i == last => sources[full].space_before(row[full]),
                    _ => "",
                };
                let values: Vec<&str> = gap.iter().zip(&sources).map(|(r, s)| s.slice(r)).collect();
                if let Some(passage) = passage_of(&values) {
                    write_passage(
                        &mut text,
                        &mut blanks,
                        passage,
                        values,
                        [before, after],
                        at == 0,
                    );
                } else {
                    let known = blanks
                        .iter()
                        .find_map(|b| again(b, &values).map(|p| (p, b.skip.clone())));
                    let (shown, skip) = known.unwrap_or_else(|| {
                        let day = day_of(&gap, &sources);
                        let name = name_of(&shared, at, &sources, &values, day.is_some(), words)
                            .unwrap_or_else(|| numbered(words.blank, &blanks));
                        new_blank(&mut blanks, &name, values, day)
                    });
                    match skip {
                        Some(skip) => {
                            // At the very start the space after it goes with it.
                            let (foot, after) = if at == 0 { (after, "") } else { ("", after) };
                            let skip = escape_arg(&skip);
                            text.extend(["{optional:", &skip, "}", before, &shown, foot]);
                            text.extend(["{/optional}", after]);
                        }
                        None => text.extend([before, &shown, after]),
                    }
                }
                if blanks.len() > MAX_BLANKS {
                    return Err(Refusal::TooDifferent);
                }
            }
        } else if let Some(row) = next {
            text.push_str(first.space_before(row[0]));
        }
        if let Some(row) = next {
            text.push_str(&escape(first.word(row[0])));
        }
    }
    if blanks.is_empty() {
        return Err(Refusal::Same);
    }
    if Template::parse(&text).is_err() {
        return Err(Refusal::TooDifferent);
    }
    Ok((text, blanks))
}

/// Writes a `passage` only some texts have as a tick box, with the space that goes with it.
fn write_passage<'a>(
    text: &mut String,
    blanks: &mut Vec<Blank<'a>>,
    passage: &str,
    values: Vec<&'a str>,
    [before, after]: [&str; 2],
    at_start: bool,
) {
    let name = unique(&passage_name(passage), blanks);
    // At the very start the space after the passage goes with it.
    let (head, foot, rest) = if at_start {
        ("", after, "")
    } else {
        (before, "", after)
    };
    let placeholder = format!(
        "{{optional:{}}}{}{{/optional}}",
        escape_arg(&name),
        escape(&format!("{head}{passage}{foot}")),
    );
    text.extend([&placeholder, rest]);
    blanks.push(Blank {
        name,
        text: false,
        skip: None,
        placeholder,
        values,
    });
}

/// Adds a blank called `name` that holds `values`; its placeholder, and its tick box's name if it has one.
fn new_blank<'a>(
    blanks: &mut Vec<Blank<'a>>,
    name: &str,
    values: Vec<&'a str>,
    day: Option<&'static str>,
) -> (String, Option<String>) {
    let name = unique(name, blanks);
    let (placeholder, text) = placeholder(&name, &values, day);
    // What some texts leave out goes with the space beside it, so that "Hi Ana," without the name is "Hi,"
    // and not "Hi ,": in a tick box of its own.
    let skip = values
        .contains(&"")
        .then(|| unique(&format!("{name}?"), blanks));
    if let Some(skip) = &skip {
        blanks.push(Blank {
            name: skip.clone(),
            text: false,
            skip: None,
            placeholder: format!("{{optional:{}}}", escape_arg(skip)),
            values: values.clone(),
        });
    }
    blanks.push(Blank {
        name,
        text,
        skip: skip.clone(),
        placeholder: placeholder.clone(),
        values,
    });
    (placeholder, skip)
}

/// `gap`, or its two halves when some texts only add whole lines after (or before) a value that is
/// asked for already: "4417" beside "5133", a line break and "Please sign for it" is the order
/// number again and a passage. Without that value nothing says which line is which.
fn split_lines(
    gap: Vec<Range<usize>>,
    sources: &[Source<'_>],
    blanks: &[Blank<'_>],
    at_start: bool,
) -> Vec<Vec<Range<usize>>> {
    if gap.iter().any(Range::is_empty) {
        return vec![gap];
    }
    // The tokens of a text's part that start a line, its first one aside.
    let lines = |range: &Range<usize>, s: &Source<'_>| -> Vec<usize> {
        (range.start + 1..range.end)
            .filter(|&i| s.space_before(i).contains('\n'))
            .collect()
    };
    let starts: Vec<Vec<usize>> = gap.iter().zip(sources).map(|(r, s)| lines(r, s)).collect();
    if starts.iter().all(Vec::is_empty) || starts.iter().all(|l| !l.is_empty()) {
        return vec![gap];
    }
    let halves = |cuts: Vec<usize>| -> (Vec<Range<usize>>, Vec<Range<usize>>) {
        gap.iter()
            .zip(cuts)
            .map(|(r, cut)| (r.start..cut, cut..r.end))
            .unzip()
    };
    let texts = |half: &[Range<usize>]| -> Vec<&str> {
        half.iter().zip(sources).map(|(r, s)| s.slice(r)).collect()
    };
    let fits = |value: &[Range<usize>], passage: &[Range<usize>]| {
        let value = texts(value);
        passage_of(&texts(passage)).is_some() && blanks.iter().any(|b| again(b, &value).is_some())
    };
    let cuts = |pick: fn(&Vec<usize>) -> Option<usize>, or: fn(&Range<usize>) -> usize| {
        starts
            .iter()
            .zip(&gap)
            .map(|(l, r)| pick(l).unwrap_or_else(|| or(r)))
            .collect()
    };
    let (value, passage) = halves(cuts(|l| l.first().copied(), |r| r.end));
    if fits(&value, &passage) {
        return vec![value, passage];
    }
    let (passage, value) = halves(cuts(|l| l.last().copied(), |r| r.start));
    if !at_start && fits(&value, &passage) {
        return vec![passage, value];
    }
    vec![gap]
}

/// The one passage of `values` that some texts have and the others lack.
fn passage_of<'a>(values: &[&'a str]) -> Option<&'a str> {
    if values.iter().all(|v| !v.is_empty()) {
        return None;
    }
    let passage = values.iter().find(|v| !v.is_empty())?;
    values
        .iter()
        .all(|v| v.is_empty() || v == passage)
        .then_some(passage)
}

/// The first words of `passage`, the name of its tick box; "…" after them when there are more.
fn passage_name(passage: &str) -> String {
    let mut name = String::new();
    let mut whole = true;
    for word in passage.split_whitespace() {
        if !name.is_empty() && name.chars().count() + word.chars().count() + 2 > MAX_NAME_CHARS {
            whole = false;
            break;
        }
        if !name.is_empty() {
            name.push(' ');
        }
        name.push_str(word);
    }
    let trimmed = name.trim_matches(|c: char| !c.is_alphanumeric());
    let name = if trimmed.is_empty() { &name } else { trimmed };
    let mut short: String = name.chars().take(MAX_NAME_CHARS - 1).collect();
    if !whole || short.len() < name.len() {
        short.push('…');
    }
    short
}

/// How to show `values` with an answer that is already asked for, if one gives them.
fn again(blank: &Blank<'_>, values: &[&str]) -> Option<String> {
    if blank.values == values {
        // The same passage twice still needs its text twice.
        return (!blank.placeholder.starts_with("{optional:")).then(|| blank.placeholder.clone());
    }
    if !blank.text {
        return None;
    }
    [
        Transform::Upper,
        Transform::Lower,
        Transform::FirstWord,
        Transform::LastWord,
    ]
    .into_iter()
    .find(|t| {
        blank
            .values
            .iter()
            .zip(values)
            .all(|(old, new)| apply(*t, old) == **new)
    })
    .map(|t| format!("{{value:{}|{}}}", escape_arg(&blank.name), t.keyword()))
}

/// The format of a gap that is one day in every text, written the same way.
fn day_of(gap: &[Range<usize>], sources: &[Source<'_>]) -> Option<&'static str> {
    let mut format = None;
    for (range, source) in gap.iter().zip(sources) {
        if range.is_empty() {
            continue;
        }
        let Kind::Day(this) = source.tokens.get(range.start)?.kind else {
            return None;
        };
        if range.len() != 1 || *format.get_or_insert(this) != this {
            return None;
        }
    }
    format
}

/// The placeholder for `values`, and whether its answer is text `{value:…}` can shape.
fn placeholder(name: &str, values: &[&str], day: Option<&'static str>) -> (String, bool) {
    let name = escape_arg(name);
    match day {
        Some("") => return (format!("{{pickdate:{name}}}"), false),
        Some(format) => return (format!("{{pickdate:{name}|{format}}}"), false),
        None => {}
    }
    if values.iter().any(|v| v.contains('\n')) {
        return (format!("{{multiline:{name}}}"), false);
    }
    let mut options: Vec<&str> = Vec::new();
    for value in values.iter().filter(|v| !v.is_empty()) {
        if !options.contains(value) {
            options.push(value);
        }
    }
    let twice = |o: &&str| values.iter().filter(|v| *v == o).count() >= 2;
    if options.len() >= 2 && options.iter().all(twice) {
        let mut out = format!("{{choice:{name}");
        for option in options {
            out.push('|');
            out.push_str(&escape_arg(option));
        }
        out.push('}');
        return (out, false);
    }
    (format!("{{field:{name}}}"), true)
}

/// `name`, with a number after it when another blank has it.
fn unique(name: &str, blanks: &[Blank<'_>]) -> String {
    let taken = |n: &str| blanks.iter().any(|b| prompt_key(&b.name) == prompt_key(n));
    if !taken(name) {
        return name.to_owned();
    }
    // One of these is free: there is one more number than there are blanks.
    (2..=blanks.len() + 2)
        .map(|n| format!("{name} {n}"))
        .find(|n| !taken(n))
        .unwrap_or_default()
}

/// `pattern` with the first number for its `{}` that no blank has: "Blank 1", "Blank 2".
fn numbered(pattern: &str, blanks: &[Blank<'_>]) -> String {
    let with = |n: usize| {
        let number = n.to_string();
        if pattern.contains("{}") {
            pattern.replacen("{}", &number, 1)
        } else {
            format!("{pattern} {number}")
        }
    };
    (1..=blanks.len() + 1)
        .map(with)
        .find(|n| blanks.iter().all(|b| prompt_key(&b.name) != prompt_key(n)))
        .unwrap_or_else(|| with(blanks.len() + 1))
}

/// Words before a name in a greeting, in the languages Snipdeck speaks.
const GREETINGS: &[&str] = &[
    "hi",
    "hello",
    "hey",
    "dear",
    "morning",
    "afternoon",
    "evening",
    "hola",
    "querido",
    "querida",
    "estimado",
    "estimada",
    "hallo",
    "liebe",
    "lieber",
    "moin",
    "bonjour",
    "bonsoir",
    "salut",
    "cher",
    "chère",
    "olá",
    "oi",
    "caro",
    "cara",
    "prezado",
    "prezada",
];
/// Words before a name when it is written with a capital: "Thanks Anna", but "Thanks again".
const THANKS: &[&str] = &[
    "thanks", "thank", "cheers", "danke", "gracias", "merci", "obrigado", "obrigada",
];
/// Words a thing is named after: "your plan Basic" is about a plan, "see you Friday" about nothing.
const DETERMINERS: &[&str] = &[
    "a", "an", "the", "your", "our", "my", "this", "der", "die", "das", "den", "dem", "ein",
    "eine", "einen", "ihr", "ihre", "ihren", "dein", "deine", "unser", "unsere", "el", "la", "un",
    "una", "su", "tu", "nuestro", "nuestra", "le", "une", "votre", "ton", "ta", "notre", "o", "um",
    "uma", "seu", "sua", "nosso", "nossa",
];
/// Words that ask by themselves, as on a ticket or a letter: "From", "To".
const DIRECTIONS: &[&str] = &[
    "from", "to", "von", "nach", "desde", "hasta", "depuis", "vers", "para",
];
/// Words that say nothing about the blank after them.
const EMPTY_WORDS: &[&str] = &[
    "a", "an", "the", "and", "or", "of", "is", "are", "was", "were", "be", "been", "you", "your",
    "our", "my", "i", "we", "it", "that", "this", "s", "der", "die", "das", "den", "dem", "des",
    "ein", "eine", "einen", "und", "ist", "ihr", "ihre", "el", "la", "los", "las", "un", "una",
    "y", "es", "de", "del", "le", "les", "une", "et", "est", "du", "o", "os", "as", "um", "uma",
    "e", "é", "do", "da", "dos", "at", "on", "in", "by", "for", "with", "until", "till", "since",
    "after", "before", "about", "around", "than", "not", "only", "um", "am", "im", "bis", "mit",
    "für", "vor", "seit", "ab", "en", "con", "por", "à", "au", "pour", "avec", "dans", "avant",
    "após", "em", "no", "na", "com", "até", "has", "have", "had", "costs", "got", "took", "paid",
    "spent", "kostet", "hat", "cuesta", "tiene", "coûte", "custa", "tem",
];

/// The shared words just before gap `at` on the same line, nearest first, and whether the line starts
/// there.
fn words_before(
    shared: &Shared,
    at: usize,
    sources: &[Source<'_>],
    values: &[&str],
) -> (Vec<usize>, bool) {
    let first = &sources[0];
    let mut line_start = at == 0;
    let mut before: Vec<usize> = Vec::new();
    let full = values.iter().position(|v| !v.is_empty()).unwrap_or(0);
    let mut space = sources[full].space_before(shared.gap(at, sources)[full].start);
    let mut row = at;
    while row > 0 && before.len() < 5 {
        if space.contains('\n') {
            line_start = true;
            break;
        }
        let token = shared.0[row - 1][0];
        // Another blank stands between: what comes before it is about that one.
        let joined = before
            .last()
            .is_none_or(|&nearer: &usize| nearer == token + 1);
        if !joined {
            break;
        }
        before.push(token);
        space = first.space_before(token);
        row -= 1;
    }
    (before, line_start)
}

/// A name for gap `at`, from the words beside it in the first text that has something there. `None`
/// when they do not name what is asked for: a word that merely stands before it is no question.
fn name_of(
    shared: &Shared,
    at: usize,
    sources: &[Source<'_>],
    values: &[&str],
    day: bool,
    words: &Words<'_>,
) -> Option<String> {
    let first = &sources[0];
    let (mut before, line_start) = words_before(shared, at, sources, values);
    let is_word = |i: usize| {
        first.tokens[i].kind == Kind::Word && first.word(i).chars().any(char::is_alphabetic)
    };
    // "Total: $40": the sign belongs to the amount.
    let signs = |i: &usize| {
        matches!(
            first.word(*i),
            "$" | "€" | "£" | "¥" | "\"" | "(" | "“" | "«"
        )
    };
    let signed = before.iter().take_while(|i| signs(i)).count();
    before.drain(..signed);
    let nearest = before.first().copied();
    // "Order number: 1042", "Order #1042".
    if nearest.is_some_and(|i| matches!(first.word(i), ":" | "#" | "：")) {
        let label: Vec<usize> = before
            .iter()
            .copied()
            .skip_while(|&i| !is_word(i))
            .take_while(|&i| is_word(i))
            .take(if nearest.is_some_and(|i| first.word(i) == "#") {
                1
            } else {
                3
            })
            .collect();
        if let (Some(&last), Some(&start)) = (label.first(), label.last()) {
            return Some(capital(first.slice(&(start..last + 1))));
        }
    }
    let capitals = values
        .iter()
        .all(|v| v.chars().next().is_none_or(char::is_uppercase));
    let short_words = values
        .iter()
        .all(|v| v.split_whitespace().count() <= 4 && !v.chars().any(|c| c.is_ascii_digit()));
    if let Some(i) = nearest.filter(|&i| is_word(i))
        && short_words
        && {
            let word = first.word(i).to_lowercase();
            GREETINGS.contains(&word.as_str()) || THANKS.contains(&word.as_str()) && capitals
        }
    {
        return Some(words.name.to_owned());
    }
    // A name alone on the last line, under "Kind regards,".
    if line_start
        && at == shared.0.len()
        && at > 0
        && short_words
        && first.word(shared.0[at - 1][0]) == ","
    {
        return Some(words.name.to_owned());
    }
    if day {
        return Some(words.date.to_owned());
    }
    let tells = |i: usize| {
        let word = first.word(i);
        is_word(i)
            && word.chars().count() >= 2
            && !EMPTY_WORDS.contains(&word.to_lowercase().as_str())
    };
    let after = shared.0.get(at).map(|row| row[0]);
    let numbers = values
        .iter()
        .all(|v| v.is_empty() || v.starts_with(|c: char| c.is_ascii_digit()));
    // "within 5 days".
    if numbers
        && let Some(i) = after.filter(|&i| {
            tells(i) && first.space_before(i) == " " && first.word(i).chars().count() >= 4
        })
    {
        return Some(capital(first.word(i)));
    }
    // "order 4417", "ref KLM", "your plan Basic"; "our team won" and "to pay" ask for no team and no "to".
    let code = |v: &&str| {
        v.chars().any(|c| c.is_ascii_digit())
            || v.chars().nth(1).is_some() && v.chars().all(char::is_uppercase)
    };
    let counted = values.iter().filter(|v| !v.is_empty()).all(code);
    let directs = |i: usize| DIRECTIONS.contains(&first.word(i).to_lowercase().as_str());
    let named = before
        .get(1)
        .is_some_and(|&i| DETERMINERS.contains(&first.word(i).to_lowercase().as_str()));
    if let Some(i) = nearest.filter(|&i| tells(i) && (counted || capitals && (named || directs(i))))
    {
        return Some(capital(first.word(i)));
    }
    None
}

/// `text` with its first letter in upper case, cut to the length of a name.
fn capital(text: &str) -> String {
    let mut chars = text.chars();
    let head = chars.next().map(char::to_uppercase);
    head.into_iter()
        .flatten()
        .chain(chars)
        .take(MAX_NAME_CHARS)
        .collect()
}

#[cfg(test)]
#[path = "learn_tests.rs"]
mod tests;
