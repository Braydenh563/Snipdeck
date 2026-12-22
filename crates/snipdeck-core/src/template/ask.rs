//! Turns part of an item's text into a question asked at each use: "Hi Sarah" with "Sarah"
//! selected becomes `Hi {field:Name}`, so nobody has to know the placeholder syntax.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation as _;

use super::{calc, escape, escape_arg, prompt_key, split_unescaped, unescape};

/// The placeholders that ask something and so own a name.
const ASKING: [&str; 7] = [
    "field",
    "multiline",
    "number",
    "choice",
    "choose",
    "pickdate",
    "optional",
];

/// The text after a part of it became a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// The template.
    pub text: String,
    /// Where the question written for the selection is, in bytes of `text`.
    pub at: Range<usize>,
}

/// Why a part of the text cannot become a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskError {
    /// Nothing is selected, or only blank space.
    Nothing,
    /// The selection touches a `{placeholder}`, or one half of a doubled brace.
    InPlaceholder,
    /// The question has no name.
    NoName,
    /// Another question of the template has this name.
    NameTaken,
}

/// The text cut into plain stretches and placeholder bodies.
struct Cut {
    plain: Vec<Range<usize>>,
    bodies: Vec<Range<usize>>,
    /// A brace has no partner. What follows one that is never closed is in neither list.
    broken: bool,
}

/// Cuts `text` as [`super::Template::parse`] does. Text that is not a template yet is plain from
/// end to end; so is nothing after a brace that is never closed.
fn cut(text: &str, is_template: bool) -> Cut {
    if !is_template {
        return Cut {
            plain: core::iter::once(0..text.len()).collect(),
            bodies: Vec::new(),
            broken: false,
        };
    }
    let bytes = text.as_bytes();
    let (mut plain, mut bodies) = (Vec::new(), Vec::new());
    let (mut from, mut i) = (0, 0);
    let mut broken = false;
    while let Some(&b) = bytes.get(i) {
        if !matches!(b, b'{' | b'}') {
            i += 1;
        } else if bytes.get(i + 1) == Some(&b) {
            i += 2;
        } else {
            plain.push(from..i);
            let open = i;
            i += 1;
            if b == b'{' {
                while let Some(&c) = bytes.get(i) {
                    match c {
                        b'\\' if bytes.get(i + 1).is_some_and(|n| b"\\|{}*".contains(n)) => {
                            i += 2;
                        }
                        b'}' => break,
                        b'{' => i = bytes.len(),
                        _ => i += 1,
                    }
                }
                if i >= bytes.len() {
                    return Cut {
                        plain,
                        bodies,
                        broken: true,
                    };
                }
                bodies.push(open + 1..i);
                i += 1;
            } else {
                broken = true;
            }
            from = i;
        }
    }
    plain.push(from..bytes.len());
    Cut {
        plain,
        bodies,
        broken,
    }
}

/// Whether `at` splits a `{{` or `}}` of the plain stretch that starts at `from`.
fn splits_a_pair(text: &str, from: usize, at: usize) -> bool {
    let bytes = text.as_bytes();
    let mut i = from;
    while i < at {
        i += if matches!(bytes.get(i), Some(b'{' | b'}')) {
            2
        } else {
            1
        };
    }
    i != at
}

/// `selection` without the blank space at its ends, if it is plain text of `text`.
fn target(
    text: &str,
    is_template: bool,
    selection: Range<usize>,
    cut: &Cut,
) -> Result<Range<usize>, AskError> {
    let picked = text.get(selection.clone()).ok_or(AskError::Nothing)?;
    let trimmed = picked.trim();
    if trimmed.is_empty() {
        return Err(AskError::Nothing);
    }
    let start = selection.start + (picked.len() - picked.trim_start().len());
    let sel = start..start + trimmed.len();
    let home = cut
        .plain
        .iter()
        .find(|p| p.start <= sel.start && sel.end <= p.end)
        .ok_or(AskError::InPlaceholder)?;
    if is_template
        && (splits_a_pair(text, home.start, sel.start) || splits_a_pair(text, home.start, sel.end))
    {
        return Err(AskError::InPlaceholder);
    }
    Ok(sel)
}

/// Whether `s` is one Han or kana sign. Chinese and Japanese put no space between words, so every
/// sign has word edges around it and one alone is mostly a part of a longer word.
fn is_one_cjk_sign(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(
        (chars.next(), chars.next()),
        (
            Some(
                '\u{3041}'..='\u{30ff}'
                | '\u{3400}'..='\u{9fff}'
                | '\u{f900}'..='\u{faff}'
                | '\u{20000}'..='\u{3ffff}',
            ),
            None,
        )
    )
}

/// `sel` and every other place of the plain text that holds the same whole words, in order. A
/// selection that starts or ends inside a word stands alone: "an" must not find "Dan".
fn places(text: &str, sel: &Range<usize>, cut: &Cut) -> Vec<Range<usize>> {
    let edges: Vec<usize> = text
        .split_word_bound_indices()
        .map(|(i, _)| i)
        .chain([text.len()])
        .collect();
    let whole = |r: &Range<usize>| {
        edges.binary_search(&r.start).is_ok() && edges.binary_search(&r.end).is_ok()
    };
    let needle = &text[sel.clone()];
    if !whole(sel) || is_one_cjk_sign(needle) {
        return vec![sel.clone()];
    }
    let mut out = Vec::new();
    for p in &cut.plain {
        // Around the selection, so an overlapping match never takes its place.
        let stretches = if p.start <= sel.start && sel.end <= p.end {
            [p.start..sel.start, sel.end..p.end]
        } else {
            [p.clone(), p.end..p.end]
        };
        for s in stretches {
            out.extend(
                text[s.clone()]
                    .match_indices(needle)
                    .map(|(i, m)| s.start + i..s.start + i + m.len())
                    .filter(|r| whole(r)),
            );
        }
    }
    out.push(sel.clone());
    out.sort_by_key(|r| r.start);
    out
}

/// The keyword of every placeholder that starts with a name, and where that name is in `text`.
fn names<'a>(text: &'a str, cut: &'a Cut) -> impl Iterator<Item = (&'a str, Range<usize>)> {
    cut.bodies.iter().filter_map(|body| {
        let (key, arg) = text[body.clone()].split_once(':')?;
        let key = key.trim();
        if key != "value" && !ASKING.contains(&key) {
            return None;
        }
        let name = split_unescaped(arg).first().copied().unwrap_or_default();
        let from = body.end - arg.len();
        Some((key, from..from + name.len()))
    })
}

/// [`prompt_key`] of a name as it is written in a placeholder.
fn name_key(written: &str) -> String {
    prompt_key(&unescape(written.trim()))
}

/// Whether `text`, cut as `cut`, asks a question with this [`prompt_key`].
fn asks(text: &str, cut: &Cut, key: &str) -> bool {
    names(text, cut).any(|(kind, at)| ASKING.contains(&kind) && name_key(&text[at]) == key)
}

/// For each of `questions`, whether the template `text` asks it. `None` while a brace of `text`
/// has no partner, as in the middle of typing a placeholder: what is around it cannot be told.
#[must_use]
pub fn asked_among(text: &str, questions: &[String]) -> Option<Vec<bool>> {
    let cut = cut(text, true);
    let ask = |name: &String| asks(text, &cut, &prompt_key(name));
    (!cut.broken).then(|| questions.iter().map(ask).collect())
}

/// The template `text` with its question `old` called `new`, wherever it is asked or shown again.
/// The tick box "Old?" that [`super::learn`] puts around a question some texts leave out goes with
/// it, and so do sums (`{calc:…}`); a name with a mark that a sum cannot hold leaves the sum as it is.
///
/// # Errors
///
/// [`AskError::NoName`] or [`AskError::NameTaken`] for a `new` that cannot be used, and
/// [`AskError::Nothing`] when `text` asks no `old`.
pub fn rename_question(text: &str, old: &str, new: &str) -> Result<String, AskError> {
    let cut = cut(text, true);
    let (old, new) = (prompt_key(old), new.trim());
    if !asks(text, &cut, &old) {
        return Err(AskError::Nothing);
    }
    if new.is_empty() {
        return Err(AskError::NoName);
    }
    let (old_box, new_box) = (format!("{old}?"), format!("{new}?"));
    let boxed =
        names(text, &cut).any(|(key, at)| key == "optional" && name_key(&text[at]) == old_box);
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    for (key, at) in names(text, &cut) {
        let here = name_key(&text[at.clone()]);
        let name = if here == old {
            new
        } else if here == old_box && matches!(key, "optional" | "value") {
            &new_box
        } else if ASKING.contains(&key)
            && (here == prompt_key(new) || boxed && here == prompt_key(&new_box))
        {
            return Err(AskError::NameTaken);
        } else {
            continue;
        };
        edits.push((at, escape_arg(name)));
    }
    for body in &cut.bodies {
        if let Some((key, arg)) = text[body.clone()].split_once(':')
            && key.trim() == "calc"
        {
            let sum = split_unescaped(arg).first().copied().unwrap_or_default();
            let from = body.end - arg.len();
            if let Some(renamed) = calc::rename(sum, &old, new) {
                edits.push((from..from + sum.len(), renamed));
            }
        }
    }
    edits.sort_by_key(|(at, _)| at.start);
    let mut out = String::with_capacity(text.len() + new.len());
    let mut done = 0;
    for (at, written) in edits {
        out.push_str(&text[done..at.start]);
        out.push_str(&written);
        done = at.end;
    }
    out.push_str(&text[done..]);
    Ok(out)
}

/// How many places of `text` hold the same words as `selection`, itself included.
///
/// # Errors
///
/// [`AskError::Nothing`] or [`AskError::InPlaceholder`]: `selection` cannot become a question.
pub fn ask_places(
    text: &str,
    is_template: bool,
    selection: Range<usize>,
) -> Result<usize, AskError> {
    let cut = cut(text, is_template);
    let sel = target(text, is_template, selection, &cut)?;
    Ok(places(text, &sel, &cut).len())
}

/// Makes `selection` of `text` a question called `name`. It starts empty, so that one person's
/// name is never sent to the next by a single Enter; with `fill_in` the selected text is its first
/// answer. With `everywhere` the other places that hold the same words take the answer too. Text
/// that is not a template yet has its own braces doubled, so it still reads the same.
///
/// # Errors
///
/// See [`AskError`].
pub fn ask_for(
    text: &str,
    is_template: bool,
    selection: Range<usize>,
    name: &str,
    everywhere: bool,
    fill_in: bool,
) -> Result<Asked, AskError> {
    let cut = cut(text, is_template);
    let sel = target(text, is_template, selection, &cut)?;
    let name = name.trim();
    if name.is_empty() {
        return Err(AskError::NoName);
    }
    let taken = asks(text, &cut, &prompt_key(name));
    if taken {
        return Err(AskError::NameTaken);
    }
    let picked = &text[sel.clone()];
    let answer = if is_template {
        picked.replace("{{", "{").replace("}}", "}")
    } else {
        picked.to_owned()
    };
    let keyword = if answer.contains('\n') {
        "multiline"
    } else {
        "field"
    };
    let name = escape_arg(name);
    let later = format!("{{{keyword}:{name}}}");
    let first = if fill_in {
        format!("{{{keyword}:{name}|{}}}", escape_arg(&answer))
    } else {
        later.clone()
    };
    let keep = |s: &str| if is_template { s.to_owned() } else { escape(s) };

    let hits = if everywhere {
        places(text, &sel, &cut)
    } else {
        vec![sel.clone()]
    };
    let mut out = String::with_capacity(text.len() + first.len());
    let (mut done, mut at) = (0, 0..0);
    for (n, hit) in hits.iter().enumerate() {
        out.push_str(&keep(&text[done..hit.start]));
        let start = out.len();
        out.push_str(if n == 0 { &first } else { &later });
        if *hit == sel {
            at = start..out.len();
        }
        done = hit.end;
    }
    out.push_str(&keep(&text[done..]));
    Ok(Asked { text: out, at })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use proptest::prelude::*;

    use super::*;
    use crate::Timestamp;
    use crate::template::{RenderContext, Template};

    fn sel(text: &str, part: &str) -> Range<usize> {
        let at = text.find(part).unwrap();
        at..at + part.len()
    }

    fn ask(text: &str, template: bool, part: &str, name: &str) -> Result<String, AskError> {
        ask_for(text, template, sel(text, part), name, true, true).map(|a| a.text)
    }

    #[test]
    fn a_blank_made_from_selected_words_gets_no_answer_of_its_own() {
        let made = |text: &str, part: &str| {
            ask_for(text, false, sel(text, part), "Name", true, false)
                .unwrap()
                .text
        };
        assert_eq!(
            made("Hi Priya, Priya.", "Priya"),
            "Hi {field:Name}, {field:Name}."
        );
        assert_eq!(
            made("To:\nA St\nB Town", "A St\nB Town"),
            "To:\n{multiline:Name}"
        );
    }

    #[test]
    fn a_question_is_renamed_wherever_its_answer_is_used() {
        let text = "Hi {field:Name}, {{Name}} {value:name|upper} {choice: Plan |a|Name} Name";
        assert_eq!(
            rename_question(text, "Name", " Customer ").unwrap(),
            "Hi {field:Customer}, {{Name}} {value:Customer|upper} {choice: Plan |a|Name} Name"
        );
        // Its own name in other letters is no clash; a bar or a brace in it is kept as text.
        assert_eq!(
            rename_question("{field:Name}", "Name", "NAME").unwrap(),
            "{field:NAME}"
        );
        let odd = rename_question("{field:Name}", "Name", "a|b}").unwrap();
        assert_eq!(Template::parse(&odd).unwrap().prompts()[0].name, "a|b}");
        assert_eq!(
            rename_question(&odd, "a|b}", "Name").unwrap(),
            "{field:Name}"
        );
    }

    #[test]
    fn the_tick_box_of_a_question_is_renamed_with_it() {
        assert_eq!(
            rename_question(
                "Hi{optional:Name?} {field:Name}{/optional}, bye.",
                "Name",
                "Customer"
            )
            .unwrap(),
            "Hi{optional:Customer?} {field:Customer}{/optional}, bye."
        );
    }

    #[test]
    fn a_sum_reads_the_renamed_question() {
        let text = "{number:Order} {calc:2*Order + \"order\" - Orders|2} {calc:Order*}";
        assert_eq!(
            rename_question(text, "Order", "Parcel").unwrap(),
            "{number:Parcel} {calc:2*Parcel + Parcel - Orders|2} {calc:Parcel*}"
        );
        let spaced = rename_question("{number:Order}{calc:Order*2}", "Order", "Order no.").unwrap();
        assert_eq!(spaced, "{number:Order no.}{calc:\"Order no.\"*2}");
        Template::parse(&spaced).unwrap();
        // No quoting can hold this one.
        assert_eq!(
            rename_question("{number:A}{calc:A*2}", "A", "5\"").unwrap(),
            "{number:5\"}{calc:A*2}"
        );
    }

    #[test]
    fn a_text_in_the_middle_of_typing_a_placeholder_does_not_tell_what_it_asks() {
        let names = ["order".to_owned(), "Town".to_owned()];
        let asked = |text| asked_among(text, &names);
        assert_eq!(asked("{field:Order}"), Some(vec![true, false]));
        assert_eq!(asked("{{ {number:Order} }}"), Some(vec![true, false]));
        // A "{" typed right before a placeholder reads as "{{" until its "}" is there.
        assert_eq!(asked("{{field:Order}"), None);
        assert_eq!(asked("Hi { {field:Order}"), None);
        assert_eq!(asked("{field:Order}, {da"), None);
    }

    #[test]
    fn a_question_cannot_take_no_name_or_the_name_of_another() {
        let text = "{field:Name} {number:Order}";
        assert_eq!(rename_question(text, "Name", "  "), Err(AskError::NoName));
        assert_eq!(
            rename_question(text, "Name", "order"),
            Err(AskError::NameTaken)
        );
        assert_eq!(
            rename_question(text, "Town", "City"),
            Err(AskError::Nothing)
        );
        assert_eq!(
            rename_question("{optional:A?}{field:A}{/optional}{field:B?}", "A", "B"),
            Err(AskError::NameTaken)
        );
    }

    #[test]
    fn filled_in_to_start_with_the_words_are_the_first_answer() {
        assert_eq!(
            ask("Hi Sarah, thanks.", false, "Sarah", "Name").unwrap(),
            "Hi {field:Name|Sarah}, thanks."
        );
    }

    #[test]
    fn every_whole_word_match_takes_the_answer_and_a_part_of_a_word_does_not() {
        let text = "Ann wrote to Anna. Ann, bye.";
        assert_eq!(ask_places(text, false, 0..3), Ok(2));
        assert_eq!(
            ask(text, false, "Ann", "Who").unwrap(),
            "{field:Who|Ann} wrote to Anna. {field:Who}, bye."
        );
        // Chosen inside a word: only that place.
        assert_eq!(ask_places("an Dan an", false, 4..6), Ok(1));
    }

    #[test]
    fn only_the_selected_place_changes_when_asked_so_and_it_is_the_one_reported() {
        let text = "Ann and Ann";
        let one = ask_for(text, false, 8..11, "Who", false, true).unwrap();
        assert_eq!(one.text, "Ann and {field:Who|Ann}");
        let all = ask_for(text, false, 8..11, "Who", true, true).unwrap();
        assert_eq!(all.text, "{field:Who|Ann} and {field:Who}");
        assert_eq!(&all.text[all.at], "{field:Who}");
    }

    #[test]
    fn blank_space_at_the_ends_of_the_selection_stays_in_the_text() {
        let text = "Hi Sarah and";
        assert_eq!(
            ask_for(text, false, 2..9, "Name", true, true).unwrap().text,
            "Hi {field:Name|Sarah} and"
        );
        assert_eq!(
            ask_for(text, false, 2..3, "Name", true, true),
            Err(AskError::Nothing)
        );
        assert_eq!(
            ask_for(text, false, 3..3, "Name", true, true),
            Err(AskError::Nothing)
        );
    }

    #[test]
    fn several_lines_ask_for_several_lines() {
        assert_eq!(
            ask("To:\nA St\nB Town\nEnd", false, "A St\nB Town", "Address").unwrap(),
            "To:\n{multiline:Address|A St\nB Town}\nEnd"
        );
    }

    #[test]
    fn a_template_keeps_its_placeholders_and_only_its_plain_text_can_be_asked_for() {
        let text = "Hi {field:Name|Sarah}, Sarah on {date} {{x}}";
        let plain = text.rfind("Sarah").unwrap();
        assert_eq!(
            ask_for(text, true, plain..plain + 5, "Other", true, true)
                .unwrap()
                .text,
            "Hi {field:Name|Sarah}, {field:Other|Sarah} on {date} {{x}}"
        );
        assert_eq!(ask(text, true, "Name", "Q"), Err(AskError::InPlaceholder));
        assert_eq!(
            ask(text, true, "on {date}", "Q"),
            Err(AskError::InPlaceholder)
        );
        // Half of a doubled brace is no text of its own.
        assert_eq!(
            ask(text, true, "{x", "Q").unwrap_err(),
            AskError::InPlaceholder
        );
        assert_eq!(
            ask(text, true, "{{x}}", "Q").unwrap(),
            "Hi {field:Name|Sarah}, Sarah on {date} {field:Q|\\{x\\}}"
        );
        // After a brace that is never closed nothing is known to be plain.
        assert_eq!(
            ask("a {date b", true, "b", "Q"),
            Err(AskError::InPlaceholder)
        );
    }

    #[test]
    fn a_name_is_needed_and_must_be_new() {
        let text = "Hi {field: Name |x}, Bob";
        assert_eq!(ask(text, true, "Bob", "NAME"), Err(AskError::NameTaken));
        assert_eq!(ask(text, true, "Bob", "  "), Err(AskError::NoName));
        // `{value:Name}` and `{snippet:Name}` own no name.
        assert!(ask("{snippet:Sig} Bob", true, "Bob", "Sig").is_ok());
    }

    #[test]
    fn japanese_finds_the_same_word_with_no_spaces_round_it() {
        let text = "田中様、田中です";
        assert_eq!(ask_places(text, false, 0.."田中".len()), Ok(2));
        // One sign alone is mostly a part of other words.
        assert_eq!(ask_places("中様と中心", false, 0.."中".len()), Ok(1));
    }

    proptest! {
        /// Whatever is selected, the template parses and, with its first answer, pastes exactly
        /// the text it was made from.
        #[test]
        fn the_new_template_pastes_the_same_text(
            text in "[a-c{}|\\\\* \n\u{e9}\u{7530}]{0,24}",
            a in any::<prop::sample::Index>(),
            b in any::<prop::sample::Index>(),
            name in "[a-c{}|*\\\\:]{1,6}",
            everywhere in any::<bool>(),
            fill_in in any::<bool>(),
        ) {
            let ends: Vec<usize> = text.char_indices().map(|(i, _)| i).chain([text.len()]).collect();
            let (a, b) = (ends[a.index(ends.len())], ends[b.index(ends.len())]);
            let picked = text[a.min(b)..a.max(b)].trim().to_owned();
            let Ok(asked) = ask_for(&text, false, a.min(b)..a.max(b), &name, everywhere, fill_in)
            else {
                return Ok(());
            };
            let t = Template::parse(&asked.text).unwrap();
            prop_assert_eq!(t.prompts().len(), 1);
            // Filled in to start with, it needs no answer; else the selected words are the answer.
            let mut answers = BTreeMap::new();
            if !fill_in {
                answers.insert(t.prompts()[0].name.clone(), picked);
            }
            let out = t.render(&RenderContext::new(Timestamp::UNIX_EPOCH, &answers));
            prop_assert_eq!(out.text, text);
            prop_assert_eq!(asked.text[asked.at].chars().next(), Some('{'));
        }
    }
}
