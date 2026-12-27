//! The Panel's Styles editor (Symbols tab, Styles): a multi-line text whose selected part can be written in a
//! fancy style, with undo across those changes and find / replace over the whole text. No window here: the glue
//! hands in the text and selection the field has and applies the answers back.

use std::ops::Range;

use snipdeck_core::text_tools::{self, FindOpts};
use snipdeck_symbols::{FancyStyle, TextFormat, fancy_range, plain, unstyle};

/// The most states Undo keeps.
const UNDO_MAX: usize = 50;

/// The row after the 13 styles that writes the selection back as plain letters.
pub const PLAIN_ROW: usize = FancyStyle::ALL.len();

/// The first of the Formatted rows: one per [`TextFormat`], after the Plain row. They do not rewrite the text; they
/// paste or copy the selection (or all of it) as real formatting that keeps the receiving app's font.
pub const FIRST_FORMAT_ROW: usize = PLAIN_ROW + 1;

/// How many rows the Styles tab lists: the styles, Plain and the Formatted rows.
pub const ROW_COUNT: usize = FIRST_FORMAT_ROW + TextFormat::ALL.len();

/// The format Formatted row `row` writes; `None` for any other row.
#[must_use]
pub fn format_of_row(row: usize) -> Option<TextFormat> {
    TextFormat::ALL
        .get(row.checked_sub(FIRST_FORMAT_ROW)?)
        .copied()
}

/// The editor's text, the field's selection and the states Undo brings back.
#[derive(Debug, Default)]
pub struct StylesEditor {
    text: String,
    sel: Range<usize>,
    undo: Vec<(String, Range<usize>)>,
}

impl StylesEditor {
    /// The whole text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The selection as byte offsets (empty is a caret).
    #[must_use]
    pub fn selection(&self) -> Range<usize> {
        self.sel.clone()
    }

    /// The text was typed in the field. Typing forgets Undo (as the item editor's tools do).
    pub fn typed(&mut self, text: &str) {
        if self.text != text {
            text.clone_into(&mut self.text);
            self.undo.clear();
        }
        self.sel = self.clamp(self.sel.clone());
    }

    /// The field's selection (its two ends in either order, as byte offsets).
    pub fn select(&mut self, from: usize, to: usize) {
        self.sel = self.clamp(from.min(to)..from.max(to));
    }

    /// The text the style rows show: the selection, or all of it while nothing (or only blanks) is selected.
    #[must_use]
    pub fn preview(&self) -> &str {
        &self.text[self.target()]
    }

    /// What a Formatted row formats: the selection (or all the text), as the letters it was typed in. Any style
    /// the text has been given is taken off first, so bold text is not formatted bold on top of Unicode bold.
    #[must_use]
    pub fn format_text(&self) -> String {
        unstyle(self.preview())
    }

    /// What a style is written in: the selection, or all the text while nothing, or only blanks, is selected
    /// (a lone space selected is no part to restyle; the rows would have nothing to show).
    fn target(&self) -> Range<usize> {
        if self.text[self.sel.clone()].trim().is_empty() {
            0..self.text.len()
        } else {
            self.sel.clone()
        }
    }

    /// Write the selection (all of the text when nothing is selected) in row `row` of the list: a style of
    /// [`FancyStyle::ALL`], or [`PLAIN_ROW`] for plain letters. Returns the range to select afterwards: the part
    /// just written. `None` for a row that is not one, or when nothing changed.
    pub fn apply(&mut self, row: usize) -> Option<Range<usize>> {
        let style = if row == PLAIN_ROW {
            None
        } else {
            Some(*FancyStyle::ALL.get(row)?)
        };
        let range = self.target();
        let next = fancy_range(&self.text, range.clone(), style);
        if next == self.text {
            return None;
        }
        let end = next.len() - (self.text.len() - range.end);
        self.set(next, range.start..end);
        Some(self.sel.clone())
    }

    /// Whether a selection is what a style, a Formatted row or Reset works on (else it is all the text).
    #[must_use]
    pub fn has_selection(&self) -> bool {
        !self.text.is_empty() && self.target() != (0..self.text.len())
    }

    /// Whether [`reset`](Self::reset) would change anything: the selection (or all the text) has a style on it.
    #[must_use]
    pub fn can_reset(&self) -> bool {
        let part = self.preview();
        plain(part) != part
    }

    /// Take every style off the selection (all of the text when nothing is selected): the Plain row as a button.
    /// One Undo step. Returns the range to select afterwards; `None` when nothing changed.
    pub fn reset(&mut self) -> Option<Range<usize>> {
        self.apply(PLAIN_ROW)
    }

    /// Bring back the text before the last change; returns it and where the selection was.
    pub fn undo(&mut self) -> Option<Range<usize>> {
        let (text, sel) = self.undo.pop()?;
        self.text = text;
        self.sel = self.clamp(sel);
        Some(self.sel.clone())
    }

    /// Whether Undo has a state to bring back.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// How many times `needle` is in the text.
    #[must_use]
    pub fn count(&self, needle: &str, opts: FindOpts) -> usize {
        text_tools::count_matches(&self.text, needle, opts)
    }

    /// Which match (1 first) starts at the selection start; 0 when none does.
    #[must_use]
    pub fn position(&self, needle: &str, opts: FindOpts) -> usize {
        text_tools::find_all(&self.text, needle, opts)
            .iter()
            .position(|m| m.start == self.sel.start)
            .map_or(0, |i| i + 1)
    }

    /// The next (or previous) match after (before) the selection, wrapping; it becomes the selection.
    pub fn step(&mut self, needle: &str, opts: FindOpts, forward: bool) -> Option<Range<usize>> {
        let found = text_tools::find_all(&self.text, needle, opts);
        let hit = if forward {
            found
                .iter()
                .find(|m| m.start >= self.sel.end)
                .or(found.first())
        } else {
            found
                .iter()
                .rev()
                .find(|m| m.end <= self.sel.start)
                .or(found.last())
        }?
        .clone();
        self.sel = hit;
        Some(self.sel.clone())
    }

    /// Replace the match at the selection start or after it (wrapping), then select the next one. Whether the text changed.
    pub fn replace_one(&mut self, needle: &str, with: &str, opts: FindOpts) -> bool {
        let Some((next, end)) =
            text_tools::replace_one(&self.text, needle, with, opts, self.sel.start)
        else {
            return false;
        };
        if next == self.text {
            return false;
        }
        self.set(next, end..end);
        self.step(needle, opts, true);
        true
    }

    /// Replace every match. Whether the text changed.
    pub fn replace_all(&mut self, needle: &str, with: &str, opts: FindOpts) -> bool {
        let (next, n) = text_tools::replace_all(&self.text, needle, with, opts);
        if n == 0 || next == self.text {
            return false;
        }
        let end = self.sel.end.min(next.len());
        self.set(next, end..end);
        true
    }

    /// The whole text in plain letters, for Copy of "what you typed".
    #[must_use]
    pub fn plain_text(&self) -> String {
        plain(&self.text)
    }

    fn set(&mut self, text: String, sel: Range<usize>) {
        if self.undo.len() == UNDO_MAX {
            self.undo.remove(0);
        }
        self.undo
            .push((std::mem::replace(&mut self.text, text), self.sel.clone()));
        self.sel = self.clamp(sel);
    }

    /// `r` inside the text and on character edges.
    fn clamp(&self, r: Range<usize>) -> Range<usize> {
        let edge = |mut i: usize, up: bool| {
            i = i.min(self.text.len());
            while !self.text.is_char_boundary(i) {
                if up {
                    i += 1;
                } else {
                    i -= 1;
                }
            }
            i
        };
        edge(r.start, false)..edge(r.end, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use snipdeck_symbols::fancy;

    const CASE: FindOpts = FindOpts {
        match_case: true,
        whole_word: false,
        regex: false,
    };

    fn editor(text: &str, from: usize, to: usize) -> StylesEditor {
        let mut e = StylesEditor::default();
        e.typed(text);
        e.select(from, to);
        e
    }

    #[test]
    fn reset_takes_the_style_off_the_selection_or_all_the_text_and_undo_brings_it_back() {
        let mut e = StylesEditor::default();
        e.typed("Hello World");
        assert!(!e.can_reset(), "plain text has nothing to reset");
        assert!(!e.has_selection());
        assert_eq!(e.reset(), None);
        // Bold on all of it, then Reset with only "World" selected: that part alone is plain again.
        e.apply(0).expect("bold");
        let bold = e.text().to_owned();
        let world = bold.find(&fancy("World", FancyStyle::Bold)).expect("there");
        e.select(world, bold.len());
        assert!(e.has_selection() && e.can_reset());
        let sel = e.reset().expect("changed");
        assert_eq!(
            e.text(),
            format!("{} World", fancy("Hello", FancyStyle::Bold))
        );
        assert_eq!(&e.text()[sel], "World", "the reset part stays selected");
        assert!(!e.can_reset(), "the selection is plain now");
        // No selection: Reset takes it off everything.
        let end = e.text().len();
        e.select(end, end);
        assert!(!e.has_selection() && e.can_reset());
        e.reset().expect("changed");
        assert_eq!(e.text(), "Hello World");
        // Each Reset was one Undo step.
        e.undo().expect("first");
        assert_eq!(
            e.text(),
            format!("{} World", fancy("Hello", FancyStyle::Bold))
        );
        e.undo().expect("second");
        assert_eq!(e.text(), bold);
    }

    #[test]
    fn a_style_changes_only_the_selected_part_and_keeps_it_selected() {
        let mut e = editor("one two three", 4, 7);
        let sel = e.apply(0).expect("bold");
        assert_eq!(e.text(), "one 𝐭𝐰𝐨 three");
        assert_eq!(&e.text()[sel.clone()], "𝐭𝐰𝐨");
        assert_eq!(e.selection(), sel);
    }

    #[test]
    fn no_selection_styles_all_the_text_and_selects_it() {
        let mut e = editor("a\nb", 1, 1);
        e.apply(0);
        assert_eq!(e.text(), "𝐚\n𝐛");
        assert_eq!(e.selection(), 0..e.text().len());
    }

    #[test]
    fn restyling_converts_instead_of_stacking_and_plain_round_trips() {
        let mut e = editor("Hello", 0, 5);
        e.apply(0);
        e.select(0, e.text().len());
        e.apply(3);
        assert_eq!(
            e.text(),
            fancy_range("Hello", 0..5, Some(FancyStyle::ALL[3]))
        );
        e.select(0, e.text().len());
        e.apply(PLAIN_ROW);
        assert_eq!(e.text(), "Hello");
    }

    #[test]
    fn the_preview_is_the_selection_or_all() {
        assert_eq!(editor("abc def", 4, 7).preview(), "def");
        assert_eq!(editor("abc def", 2, 2).preview(), "abc def");
        // Either end first, and a cut character moves out to its edges.
        assert_eq!(editor("abc def", 7, 4).preview(), "def");
        assert_eq!(editor("é!", 1, 3).preview(), "é!");
    }

    #[test]
    fn undo_steps_back_through_every_application_and_typing_forgets_it() {
        let mut e = editor("abc", 0, 3);
        e.apply(0);
        e.select(0, e.text().len());
        e.apply(1);
        assert!(e.undo().is_some());
        assert_eq!(e.text(), "𝐚𝐛𝐜");
        assert!(e.undo().is_some());
        assert_eq!(e.text(), "abc");
        assert!(e.undo().is_none());
        e.select(0, 3);
        e.apply(0);
        e.typed("abc!");
        assert!(!e.can_undo());
    }

    #[test]
    fn a_row_that_is_not_one_or_changes_nothing_is_ignored() {
        let mut e = editor("123 !!", 0, 6);
        assert!(e.apply(99).is_none());
        e.apply(PLAIN_ROW);
        assert!(!e.can_undo());
    }

    #[test]
    fn find_steps_wrap_and_replace_one_goes_on_down_the_text() {
        let mut e = editor("cat dog\ncat", 0, 0);
        assert_eq!(e.count("cat", CASE), 2);
        assert_eq!(e.step("cat", CASE, true), Some(0..3));
        assert_eq!(e.position("cat", CASE), 1);
        assert_eq!(e.step("cat", CASE, true), Some(8..11));
        assert_eq!(e.step("cat", CASE, true), Some(0..3));
        assert_eq!(e.step("cat", CASE, false), Some(8..11));
        e.select(0, 3);
        assert!(e.replace_one("cat", "bird", CASE));
        assert_eq!(e.text(), "bird dog\ncat");
        assert_eq!(e.selection(), 9..12);
        assert!(e.undo().is_some());
        assert_eq!(e.text(), "cat dog\ncat");
    }

    #[test]
    fn replace_all_changes_every_match_once_and_can_be_undone() {
        let mut e = editor("a-b-c", 0, 0);
        assert!(e.replace_all("-", " ", CASE));
        assert_eq!(e.text(), "a b c");
        assert!(!e.replace_all("-", " ", CASE));
        e.undo();
        assert_eq!(e.text(), "a-b-c");
    }

    #[test]
    fn finding_works_on_styled_text_too() {
        let mut e = editor("hi", 0, 2);
        e.apply(0);
        assert_eq!(e.count("𝐡", CASE), 1);
        assert!(e.replace_all("𝐡", "H", CASE));
        assert_eq!(e.text(), "H𝐢");
    }

    #[test]
    fn a_selection_of_only_blanks_previews_and_styles_all_the_text() {
        let mut e = editor("hello world", 5, 6);
        assert_eq!(e.preview(), "hello world");
        e.apply(0).expect("bold");
        assert_eq!(e.text(), "𝐡𝐞𝐥𝐥𝐨 𝐰𝐨𝐫𝐥𝐝");
    }

    // ---- Fold: a styled text never feeds the other previews -------------------------------------------------------

    #[test]
    fn the_previews_are_the_same_from_a_styled_and_from_a_plain_text() {
        let plain_rows = crate::symbols_panel::build_styles("Hello World 42").1;
        for style in 0..FancyStyle::ALL.len() {
            let mut e = editor("Hello World 42", 0, 0);
            e.apply(style);
            // Circled, fullwidth and small-caps letters are ordinary text to the fold (a user may have typed
            // them); the Plain row takes them off first.
            if matches!(
                FancyStyle::ALL[style],
                FancyStyle::Circled | FancyStyle::Fullwidth | FancyStyle::SmallCaps
            ) {
                e.apply(PLAIN_ROW);
            }
            let rows = crate::symbols_panel::build_styles(e.preview()).1;
            // Every row but the Plain one starts from the plain text, whatever the editor holds.
            assert_eq!(
                rows[..PLAIN_ROW],
                plain_rows[..PLAIN_ROW],
                "after style {style}"
            );
            assert_eq!(
                rows[PLAIN_ROW..],
                plain_rows[PLAIN_ROW..],
                "after style {style}"
            );
        }
    }

    #[test]
    fn bold_applied_to_bold_text_stays_bold() {
        let mut e = editor("Hello", 0, 5);
        e.apply(0);
        let once = e.text().to_owned();
        e.select(0, e.text().len());
        assert_eq!(e.apply(0), None, "nothing changes");
        assert_eq!(e.text(), once);
    }

    #[test]
    fn a_decorated_text_is_restyled_without_its_marks() {
        let mut e = editor("H\u{332}i\u{332}", 0, 0);
        e.apply(0);
        assert_eq!(e.text(), "𝐇𝐢");
    }

    // ---- The Formatted rows ---------------------------------------------------------------------------------------

    #[test]
    fn the_formatted_rows_follow_the_plain_row_in_the_formats_order() {
        assert_eq!(FIRST_FORMAT_ROW, PLAIN_ROW + 1);
        assert_eq!(format_of_row(PLAIN_ROW), None);
        for (i, f) in TextFormat::ALL.into_iter().enumerate() {
            assert_eq!(format_of_row(FIRST_FORMAT_ROW + i), Some(f));
        }
        assert_eq!(
            format_of_row(FIRST_FORMAT_ROW + TextFormat::ALL.len()),
            None
        );
        assert_eq!(ROW_COUNT, FIRST_FORMAT_ROW + TextFormat::ALL.len());
    }

    #[test]
    fn a_formatted_row_takes_the_selection_as_plain_text_and_applying_it_changes_nothing() {
        let mut e = editor("one two three", 4, 7);
        e.apply(0);
        let sel = e.selection();
        assert_eq!(e.format_text(), "two", "the selection, unstyled");
        assert_eq!(e.apply(FIRST_FORMAT_ROW), None);
        assert_eq!(e.selection(), sel);
        e.select(0, 0);
        assert_eq!(e.format_text(), "one two three", "no selection: all of it");
    }
}
