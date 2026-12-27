//! Replaces a typed code in the text box itself, for an app that cannot be trusted with keys.
//!
//! Windows 11's Notepad loses keys that arrive together, and on a slow machine even a paste chord
//! that is held down: about one code in six was left without its text (measured 2026-12-26). Its
//! text box is a rich edit control that answers the classic edit messages, and through them the
//! code is selected and replaced without any key. This module is the part without Windows calls; `windows::edit_box` finds the control and sends the messages.

use std::hash::{DefaultHasher, Hash, Hasher};

/// The longest text to hand over by message, in bytes: the app is made to wait for it.
pub const MAX_TEXT: usize = 256 * 1024;

/// How many times the box is looked at for the text to replace.
pub const LOOKS: u32 = 30;

/// Which text must stand before the caret, without keeping that text (it may be an item's).
/// Case is ignored: a code can be typed in any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextMark {
    /// Its length in UTF-16 units, a line break as one, as a rich edit control counts.
    units: usize,
    hash: u64,
}

impl TextMark {
    /// A mark for `text`. `None` when it is empty, or one character over and over: with its last
    /// key still on the way to the app, the box could already seem to have all of it.
    #[must_use]
    pub fn of(text: &str) -> Option<Self> {
        let text = one_unit_breaks(text);
        (!text.is_empty() && !repeats_one(&text)).then(|| Self::new(&text))
    }

    /// A mark for `text` once a Backspace has taken its last character. `None` as in
    /// [`of`](Self::of), or when nothing is left.
    #[must_use]
    pub fn after_backspace(text: &str) -> Option<Self> {
        let text = one_unit_breaks(text);
        let (last, _) = text.char_indices().next_back()?;
        (last > 0 && !repeats_one(&text)).then(|| Self::new(&text[..last]))
    }

    fn new(text: &str) -> Self {
        Self {
            units: text.encode_utf16().count(),
            hash: hash_of(text),
        }
    }

    fn is(self, units: &[u16]) -> bool {
        units.len() == self.units
            && String::from_utf16(units)
                .is_ok_and(|text| hash_of(&one_unit_breaks(&text)) == self.hash)
    }
}

/// `text` with every line break as `\n`.
fn one_unit_breaks(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Whether `text` is two or more of the same character, in any case (as the marks compare).
fn repeats_one(text: &str) -> bool {
    let mut chars = text.chars().flat_map(char::to_lowercase);
    let first = chars.next();
    let mut rest = chars.peekable();
    rest.peek().is_some() && rest.all(|c| Some(c) == first)
}

fn hash_of(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        c.hash(&mut hasher);
    }
    hasher.finish()
}

/// The messages an edit control answers. Positions are UTF-16 units from the start of the text;
/// lines are the ones on screen. `None` or `false`: the control did not answer in time.
pub trait EditBox {
    /// The start and end of the selection.
    fn selection(&mut self) -> Option<(usize, usize)>;
    /// The line `position` is in.
    fn line_of(&mut self, position: usize) -> Option<usize>;
    /// Where `line` starts.
    fn line_start(&mut self, line: usize) -> Option<usize>;
    /// The first units of `line`, at most `count`.
    fn line(&mut self, line: usize, count: usize) -> Option<Vec<u16>>;
    /// Selects `from..to`.
    fn select(&mut self, from: usize, to: usize) -> bool;
    /// Puts `text` in place of the selection, as one step of the app's undo.
    fn replace_selection(&mut self, text: &str) -> bool;
}

/// What [`replace_before_caret`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Replaced {
    /// The text is in place of the marked one.
    Yes,
    /// Nothing was touched: the marked text does not stand before the caret, or this is no such
    /// box.
    #[default]
    No,
    /// The box stopped answering in the middle, or the user's own keys came in between: nobody
    /// can say what stands there now.
    Unsure,
}

/// Replaces the text of `mark`, right before the caret, by `text`. Waits for that text (at most
/// [`LOOKS`] looks with `pause` between them): the message overtakes the keys the app has yet to
/// read, the last one of the code among them.
pub fn replace_before_caret(
    edit: &mut impl EditBox,
    mark: TextMark,
    text: &str,
    pause: &mut dyn FnMut(),
) -> Replaced {
    if text.len() > MAX_TEXT {
        return Replaced::No;
    }
    for look in 0..LOOKS {
        if look > 0 {
            pause();
        }
        let Some((start, caret)) = edit.selection() else {
            return Replaced::No;
        };
        let Some(from) = caret.checked_sub(mark.units).filter(|_| start == caret) else {
            continue;
        };
        let Some(before) = text_between(edit, from, caret) else {
            return Replaced::No;
        };
        if mark.is(&before) {
            // Looked at again: a key the user typed ahead may be read between two messages, and
            // `Ctrl+A` would have the whole document replaced. That leaves only the instant
            // between this look and the next message.
            let done = edit.select(from, caret)
                && edit.selection() == Some((from, caret))
                && edit.replace_selection(text);
            return if done {
                Replaced::Yes
            } else {
                Replaced::Unsure
            };
        }
    }
    Replaced::No
}

/// The units at `from..to`, read line by line from the last one back.
fn text_between(edit: &mut impl EditBox, from: usize, to: usize) -> Option<Vec<u16>> {
    let mut lines = Vec::new();
    let mut end = to;
    let mut line = edit.line_of(to)?;
    loop {
        let start = edit.line_start(line)?;
        let count = end.checked_sub(start)?;
        let mut units = if count == 0 {
            Vec::new()
        } else {
            edit.line(line, count)?
        };
        // Less than the box says it has: it changed in between, or counts otherwise.
        if units.len() != count {
            return None;
        }
        if start <= from {
            units.drain(..from - start);
            lines.push(units);
            break;
        }
        lines.push(units);
        end = start;
        line = line.checked_sub(1)?;
    }
    lines.reverse();
    Some(lines.concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box whose lines wrap after `width` units; `late` keys arrive one after each look.
    struct Paper {
        text: Vec<u16>,
        selected: (usize, usize),
        width: usize,
        late: Vec<u16>,
        answers: bool,
        takes: bool,
        /// The user's `Ctrl+A` is read right after the code was selected.
        all_selected_meanwhile: bool,
    }

    impl Paper {
        fn new(text: &str) -> Self {
            let text: Vec<u16> = text.encode_utf16().collect();
            Self {
                selected: (text.len(), text.len()),
                text,
                width: 1000,
                late: Vec::new(),
                answers: true,
                takes: true,
                all_selected_meanwhile: false,
            }
        }

        fn starts(&self) -> Vec<usize> {
            let mut starts = vec![0];
            let mut from = 0;
            for (i, &unit) in self.text.iter().enumerate() {
                if unit == u16::from(b'\r') || i + 1 - from == self.width {
                    from = i + 1;
                    starts.push(from);
                }
            }
            starts
        }

        fn read(&self) -> String {
            String::from_utf16(&self.text).expect("text")
        }
    }

    impl EditBox for Paper {
        fn selection(&mut self) -> Option<(usize, usize)> {
            let selected = self.selected;
            if !self.late.is_empty() {
                let key = self.late.remove(0);
                self.text.insert(selected.1, key);
                self.selected = (selected.1 + 1, selected.1 + 1);
            }
            self.answers.then_some(selected)
        }
        fn line_of(&mut self, position: usize) -> Option<usize> {
            self.starts().iter().rposition(|&s| s <= position)
        }
        fn line_start(&mut self, line: usize) -> Option<usize> {
            self.starts().get(line).copied()
        }
        fn line(&mut self, line: usize, count: usize) -> Option<Vec<u16>> {
            let starts = self.starts();
            let end = starts.get(line + 1).copied().unwrap_or(self.text.len());
            let all = &self.text[starts[line]..end];
            Some(all[..count.min(all.len())].to_vec())
        }
        fn select(&mut self, from: usize, to: usize) -> bool {
            self.selected = if self.all_selected_meanwhile {
                (0, self.text.len())
            } else {
                (from, to)
            };
            true
        }
        fn replace_selection(&mut self, text: &str) -> bool {
            if !self.takes {
                return false;
            }
            let units: Vec<u16> = text.encode_utf16().collect();
            let (from, to) = self.selected;
            self.selected = (from + units.len(), from + units.len());
            self.text.splice(from..to, units);
            true
        }
    }

    /// Replaces the text of `mark` in `paper`; also says how many pauses that took.
    fn replace(paper: &mut Paper, mark: Option<TextMark>, text: &str) -> (Replaced, usize) {
        let mut pauses = 0;
        let mark = mark.expect("a mark");
        let done = replace_before_caret(paper, mark, text, &mut || pauses += 1);
        (done, pauses)
    }

    #[test]
    fn the_code_before_the_caret_is_replaced_at_once() {
        let mut paper = Paper::new("word ;rc and more");
        paper.selected = (8, 8);
        assert_eq!(
            replace(&mut paper, TextMark::of(";rc"), "Text"),
            (Replaced::Yes, 0)
        );
        assert_eq!(paper.read(), "word Text and more");
        assert_eq!(paper.selected, (9, 9), "the caret is after the text");
    }

    #[test]
    fn the_last_keys_of_the_code_are_waited_for() {
        let mut paper = Paper::new("word ;");
        paper.late = "rc".encode_utf16().collect();
        assert_eq!(
            replace(&mut paper, TextMark::of(";rc"), "Text"),
            (Replaced::Yes, 2)
        );
        assert_eq!(paper.read(), "word Text");
    }

    #[test]
    fn a_code_typed_in_another_case_is_the_same_code() {
        let mut paper = Paper::new(";Rc");
        let (done, _) = replace(&mut paper, TextMark::of(";rC"), "Text");
        assert_eq!(done, Replaced::Yes);
        assert_eq!(paper.read(), "Text");
    }

    #[test]
    fn other_text_is_left_alone() {
        for text in ["word ;rx", ";r", "", "word ;rc "] {
            let mut paper = Paper::new(text);
            let looks = usize::try_from(LOOKS).expect("small");
            assert_eq!(
                replace(&mut paper, TextMark::of(";rc"), "Text"),
                (Replaced::No, looks - 1),
                "{text:?}"
            );
            assert_eq!(paper.read(), text);
        }
    }

    #[test]
    fn a_selection_is_left_alone() {
        let mut paper = Paper::new("word ;rc");
        paper.selected = (4, 8);
        let (done, _) = replace(&mut paper, TextMark::of(";rc"), "Text");
        assert_eq!((done, paper.selected), (Replaced::No, (4, 8)));
    }

    #[test]
    fn text_over_several_lines_is_found() {
        // Broken by the user's line breaks and by the window's width, with a character of two units.
        for width in [1000, 4, 1] {
            let mut paper = Paper::new("before one\rtwo \u{1F600} thre");
            paper.width = width;
            let mark = TextMark::after_backspace("one\r\ntwo \u{1F600} three");
            let (done, _) = replace(&mut paper, mark, ";rc");
            assert_eq!(done, Replaced::Yes, "width {width}");
            assert_eq!(paper.read(), "before ;rc", "width {width}");
        }
    }

    #[test]
    fn an_undo_waits_for_the_backspace_that_asked_for_it() {
        // Not read yet by the app: the text is still whole.
        let mut paper = Paper::new("word Text");
        let (done, _) = replace(&mut paper, TextMark::after_backspace("Text"), ";rc");
        assert_eq!(done, Replaced::No);
    }

    #[test]
    fn a_text_that_could_be_mistaken_has_no_mark() {
        assert_eq!(TextMark::of(""), None);
        assert_eq!(TextMark::of(";;"), None);
        assert_eq!(TextMark::after_backspace(""), None);
        assert_eq!(TextMark::after_backspace("a"), None);
        assert_eq!(TextMark::after_backspace("aaa"), None);
        // The marks do not tell the cases apart.
        assert_eq!(TextMark::after_backspace("Aaa"), None);
        assert_eq!(TextMark::of("xX"), None);
        assert!(TextMark::of(";").is_some());
        assert!(TextMark::after_backspace("aab").is_some());
    }

    #[test]
    fn a_box_that_does_not_answer_is_not_waited_for() {
        let mut paper = Paper::new(";rc");
        paper.answers = false;
        assert_eq!(
            replace(&mut paper, TextMark::of(";rc"), "Text"),
            (Replaced::No, 0)
        );
    }

    #[test]
    fn a_box_that_stops_answering_with_the_code_selected_is_unsure() {
        let mut paper = Paper::new(";rc");
        paper.takes = false;
        let (done, _) = replace(&mut paper, TextMark::of(";rc"), "Text");
        assert_eq!(done, Replaced::Unsure);
    }

    #[test]
    fn a_key_of_the_users_that_moves_the_selection_stops_the_replacement() {
        let mut paper = Paper::new("a whole letter ;rc");
        paper.all_selected_meanwhile = true;
        let (done, _) = replace(&mut paper, TextMark::of(";rc"), "Text");
        assert_eq!(done, Replaced::Unsure);
        assert_eq!(paper.read(), "a whole letter ;rc");
    }

    #[test]
    fn a_very_long_text_goes_the_other_way() {
        let mut paper = Paper::new(";rc");
        let long = "x".repeat(MAX_TEXT + 1);
        assert_eq!(
            replace(&mut paper, TextMark::of(";rc"), &long),
            (Replaced::No, 0)
        );
    }
}
