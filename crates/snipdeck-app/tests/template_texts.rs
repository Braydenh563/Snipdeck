//! What is wrong with a template is worded by the UI crate's `TemplateTexts` global, so the
//! editor's save error and the preview card follow the selected language (M5 of the audit).
//! One process for this file (the testing platform is process-wide).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use snipdeck_app::{
    item_editor::{EditorProblem, TemplateProblem},
    wording::{editor_problem_text, template_problem_text},
};
use snipdeck_core::template::{SnippetProblem as P, TemplateErrorKind as K, UnitHint};
use snipdeck_ui::PanelWindow;

#[path = "support/mod.rs"]
mod support;
use support::on_ui_thread;

/// One sample of every kind. The match has no wildcard, so a new `TemplateErrorKind` stops this
/// file compiling until it is listed (and so tested).
#[allow(
    clippy::too_many_lines,
    reason = "a table with one sample per kind of error"
)]
fn samples() -> Vec<K> {
    let all = vec![
        K::UnmatchedClose,
        K::Unterminated,
        K::EmptyPlaceholder,
        K::UnclosedSection,
        K::NestedSection,
        K::UnmatchedSectionEnd,
        K::EmptyName,
        K::NoOptions { choose: false },
        K::EmptyOption,
        K::DuplicateOption { option: "a".into() },
        K::TooManyParts,
        K::DuplicateCursor,
        K::TrailingPercent,
        K::Unknown {
            found: "dat".into(),
            suggestion: Some("date"),
        },
        K::Unknown {
            found: "zzz".into(),
            suggestion: None,
        },
        K::UnexpectedArgument {
            placeholder: "date",
        },
        K::MissingArgument {
            placeholder: "datetime",
        },
        K::ConflictingPrompt { name: "N".into() },
        K::TooManyPrompts { max: 20 },
        K::BadOffset,
        K::UnknownOffsetUnit {
            found: "m".into(),
            hint: UnitHint::MonthOrMinute,
        },
        K::UnknownOffsetUnit {
            found: "x".into(),
            hint: UnitHint::AnyUnit,
        },
        K::OffsetOutOfRange {
            unit: "d",
            max: 36_500,
        },
        K::TooManyOffsets { max: 8 },
        K::UnknownFormatSpecifier { specifier: 'q' },
        K::TwoStartOptions,
        K::UnknownKey {
            found: "space".into(),
        },
        K::CursorBeforeKey,
        K::BadClipboardPosition { max: 25 },
        K::UnknownTransform {
            found: "shout".into(),
        },
        K::BadCalc,
        K::CalcUnknownName { name: "Qty".into() },
        K::ValueUnknownName { name: "Qty".into() },
        K::Snippet {
            name: "Sig".into(),
            problem: P::NotFound,
        },
        K::Snippet {
            name: "Sig".into(),
            problem: P::Ambiguous,
        },
        K::Snippet {
            name: "Sig".into(),
            problem: P::Unusable,
        },
        K::Snippet {
            name: "Sig".into(),
            problem: P::Cycle,
        },
        K::Snippet {
            name: "Sig".into(),
            problem: P::TooMuch,
        },
        K::Snippet {
            name: "Sig".into(),
            problem: P::Unavailable,
        },
        K::InSnippet {
            name: "Sig".into(),
            error: Box::new(K::BadCalc),
        },
        // Last: the checks below find samples by their place.
        K::NoOptions { choose: true },
    ];
    for kind in &all {
        match kind {
            K::UnmatchedClose
            | K::Unterminated
            | K::EmptyPlaceholder
            | K::UnclosedSection
            | K::NestedSection
            | K::UnmatchedSectionEnd
            | K::EmptyName
            | K::NoOptions { .. }
            | K::EmptyOption
            | K::DuplicateOption { .. }
            | K::TooManyParts
            | K::DuplicateCursor
            | K::TrailingPercent
            | K::Unknown { .. }
            | K::UnexpectedArgument { .. }
            | K::MissingArgument { .. }
            | K::ConflictingPrompt { .. }
            | K::TooManyPrompts { .. }
            | K::BadOffset
            | K::UnknownOffsetUnit { .. }
            | K::OffsetOutOfRange { .. }
            | K::TooManyOffsets { .. }
            | K::UnknownFormatSpecifier { .. }
            | K::TwoStartOptions
            | K::UnknownKey { .. }
            | K::CursorBeforeKey
            | K::BadClipboardPosition { .. }
            | K::UnknownTransform { .. }
            | K::BadCalc
            | K::CalcUnknownName { .. }
            | K::ValueUnknownName { .. }
            | K::Snippet { .. }
            | K::InSnippet { .. } => {}
        }
    }
    all
}

/// The parser marks code with backticks; the app shows it in curly quotes.
fn curly(s: &str) -> String {
    let mut open = true;
    s.chars()
        .map(|c| {
            if c == '`' {
                let q = if open { '“' } else { '”' };
                open = !open;
                q
            } else {
                c
            }
        })
        .collect()
}

#[test]
fn every_template_problem_has_words_in_english_and_follows_the_translation() {
    on_ui_thread(|| {
        let ui = PanelWindow::new().expect("window");
        let english: Vec<String> = samples()
            .into_iter()
            .map(|kind| template_problem_text(&ui, &TemplateProblem::Parse(kind)))
            .collect();
        for (kind, text) in samples().iter().zip(&english) {
            assert!(!text.is_empty(), "{kind:?}");
            assert!(
                !text.ends_with('.'),
                "the sentence around it adds the stop: {text}"
            );
            if !matches!(kind, K::Unknown { .. }) {
                assert_eq!(
                    *text,
                    curly(&kind.to_string()),
                    "the English is the parser's own words"
                );
            }
        }
        assert!(
            english[13].contains("did you mean “{date}”?"),
            "{}",
            english[13]
        );
        // A plain word that is no placeholder is most likely a value to ask for: say how to write that (H7).
        let name = template_problem_text(
            &ui,
            &TemplateProblem::Parse(K::Unknown {
                found: "name".into(),
                suggestion: None,
            }),
        );
        assert!(name.contains("did you mean “{field:name}”?"), "{name}");
        let odd = template_problem_text(
            &ui,
            &TemplateProblem::Parse(K::Unknown {
                found: "a|b".into(),
                suggestion: None,
            }),
        );
        assert!(!odd.contains("did you mean"), "{odd}");
        assert_eq!(
            template_problem_text(&ui, &TemplateProblem::Sensitive),
            "a placeholder is not valid"
        );

        slint::select_bundled_translation("de").expect("de is bundled");
        for (kind, said) in samples().iter().zip(&english) {
            let text = template_problem_text(&ui, &TemplateProblem::Parse(kind.clone()));
            assert_ne!(&text, said, "{kind:?} stays English in German: {text}");
            assert!(!text.contains(&kind.to_string()), "{text}");
        }
        let wrapped = editor_problem_text(
            &ui,
            &EditorProblem::Template(TemplateProblem::Parse(K::EmptyOption)),
        );
        assert!(
            !wrapped.contains("template can’t be read") && !wrapped.contains("is empty"),
            "no English sentence is left: {wrapped}"
        );
        slint::select_bundled_translation("").expect("back to the source language");
    });
}

/// Low #19: in a template of several lines the problem says which line it is on; a one-line template needs no number.
#[test]
fn a_problem_in_a_longer_template_names_its_line() {
    use snipdeck_app::item_editor::check_template;
    use snipdeck_core::template::NoSnippets;
    on_ui_thread(|| {
        let ui = PanelWindow::new().expect("window");
        let said = |text: &str| {
            let problem = check_template(text, &NoSnippets).expect_err("a bad template");
            editor_problem_text(&ui, &problem)
        };
        let multi = said("first line\nsecond {nope} line\nthird");
        assert!(multi.contains("(line 2)"), "{multi}");
        let third = said("a\n\n{field:}");
        assert!(third.contains("(line 3)"), "{third}");
        let single = said("one {nope} line");
        assert!(!single.contains("(line "), "{single}");
    });
}
