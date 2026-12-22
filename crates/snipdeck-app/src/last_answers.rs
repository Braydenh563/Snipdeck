//! The answers typed into the last few template fill forms, so the next form that asks for the same
//! names can offer them ("Use last answers"). Only in memory: gone when Snipdeck quits or locks, and
//! the controller never remembers a sensitive template's form.

use std::collections::VecDeque;

use snipdeck_core::template::{TOGGLE_ON, parse_number, parse_pick_date};

use crate::fill::{Field, FieldKind, FillModel};

/// How many forms are remembered.
const MAX_FORMS: usize = 10;

/// One answer of a form.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Answer {
    /// The prompt's name, folded: names are compared without regard to case.
    name: String,
    kind: FieldKind,
    /// What was typed or chosen; a day as `YYYY-MM-DD`.
    value: String,
}

/// The answers of the last few forms, the latest first. Each form stays whole: the name of one and
/// the order number of another never meet in one offer.
#[derive(Debug, Default)]
pub struct LastAnswers {
    forms: VecDeque<Vec<Answer>>,
}

impl LastAnswers {
    /// Remembers what `form` holds, unless nothing in it was changed from how it opened.
    pub fn remember(&mut self, form: &FillModel) {
        if !form.is_changed() {
            return;
        }
        let answers: Vec<Answer> = form
            .fields()
            .iter()
            .filter(|f| f.enabled)
            .filter_map(|f| answer_of(f, form))
            .collect();
        if answers.is_empty() {
            return;
        }
        self.forms.push_front(answers);
        self.forms.truncate(MAX_FORMS);
    }

    /// Forgets everything (the lock).
    pub fn forget(&mut self) {
        self.forms.clear();
    }

    /// What the latest form that can add something to `form` would put in each of its fields.
    #[must_use]
    pub fn offer(&self, form: &FillModel) -> Vec<Option<String>> {
        self.forms
            .iter()
            .map(|answers| {
                form.fields()
                    .iter()
                    .map(|field| {
                        let name = field.label.to_lowercase();
                        let answer = answers.iter().find(|a| a.name == name)?;
                        value_for(field, answer, form).filter(|v| *v != field.value)
                    })
                    .collect::<Vec<_>>()
            })
            .find(|offer| offer.iter().any(Option::is_some))
            .unwrap_or_default()
    }
}

/// The answer in `field`; `None` when it is empty or not a real day.
fn answer_of(field: &Field, form: &FillModel) -> Option<Answer> {
    let value = match field.kind {
        FieldKind::Date => parse_pick_date(field.value.trim(), form.locale().date)?.to_string(),
        FieldKind::Toggle | FieldKind::Choice => field.value.clone(),
        FieldKind::Text | FieldKind::Multiline | FieldKind::Number => {
            Some(&field.value).filter(|v| !v.trim().is_empty())?.clone()
        }
    };
    Some(Answer {
        name: field.label.to_lowercase(),
        kind: field.kind,
        value,
    })
}

/// `answer` as `field` takes it; `None` when it does not fit there.
fn value_for(field: &Field, answer: &Answer, form: &FillModel) -> Option<String> {
    let value = &answer.value;
    match field.kind {
        FieldKind::Toggle => (answer.kind == FieldKind::Toggle).then(|| value.clone()),
        _ if answer.kind == FieldKind::Toggle => None,
        FieldKind::Date => {
            let order = form.locale().date;
            let day = parse_pick_date(value.trim(), order)?;
            Some(order.write(day.year(), day.month(), day.day()))
        }
        FieldKind::Choice => field.options.contains(value).then(|| value.clone()),
        FieldKind::Number => parse_number(value).map(|_| value.clone()),
        FieldKind::Text => (!value.contains('\n')).then(|| value.clone()),
        FieldKind::Multiline => Some(value.clone()),
    }
}

/// How `field` reads in the offer: its value, or the name of a box that is ticked.
pub(crate) fn words_of(field: &Field) -> Option<String> {
    if field.kind == FieldKind::Toggle {
        return (field.value == TOGGLE_ON).then(|| field.label.clone());
    }
    let line = field.value.split_whitespace().collect::<Vec<_>>().join(" ");
    (!line.is_empty()).then_some(line)
}

#[cfg(test)]
mod tests {
    use snipdeck_core::{
        ItemId, UseMode,
        template::{Locale, Template},
    };

    use super::*;

    fn form_in(src: &str, tag: &str) -> FillModel {
        FillModel::new(
            ItemId::generate(),
            UseMode::Paste,
            "Reply".into(),
            Template::parse(src).expect("template"),
            Locale::for_tag(tag),
        )
    }

    fn filled(src: &str, values: &[&str]) -> FillModel {
        let mut form = form_in(src, "en");
        form.set_values(&values.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>());
        form
    }

    fn after(forms: &[(&str, &[&str])]) -> LastAnswers {
        let mut last = LastAnswers::default();
        for (src, values) in forms {
            last.remember(&filled(src, values));
        }
        last
    }

    fn values(form: &FillModel) -> Vec<&str> {
        form.fields().iter().map(|f| f.value.as_str()).collect()
    }

    #[test]
    fn the_same_names_in_another_template_get_the_last_answers() {
        let last = after(&[("{field:Name} {field:Order}", &["Ana", "5120"])]);
        let mut form = form_in("{field:order}, {field:City}, {field:NAME}", "en").with_last(&last);
        assert_eq!(form.last_words(), ["5120", "Ana"]);
        assert!(form.can_use_last());
        form.use_last();
        assert_eq!(values(&form), ["5120", "", "Ana"]);
        assert!(!form.can_use_last(), "nothing is left to fill");
        assert_eq!(form.last_words(), ["5120", "Ana"], "the words stay");
    }

    #[test]
    fn answers_of_two_forms_never_mix() {
        let last = after(&[
            ("{field:Name} {field:Order}", &["Ana", "5120"]),
            ("{field:Name}", &["Ben"]),
        ]);
        let mut form = form_in("{field:Name} {field:Order}", "en").with_last(&last);
        form.use_last();
        assert_eq!(values(&form), ["Ben", ""]);
    }

    #[test]
    fn an_older_form_is_offered_when_the_latest_has_none_of_the_names() {
        let last = after(&[("{field:Name}", &["Ana"]), ("{field:Room}", &["4"])]);
        let form = form_in("{field:Name}", "en").with_last(&last);
        assert_eq!(form.last_words(), ["Ana"]);
    }

    #[test]
    fn what_was_typed_into_this_form_is_kept() {
        let last = after(&[("{field:Name} {field:Order}", &["Ana", "5120"])]);
        let mut form = form_in("{field:Name} {field:Order}", "en").with_last(&last);
        form.set_value(1, "77");
        form.use_last();
        assert_eq!(values(&form), ["Ana", "77"]);
    }

    #[test]
    fn nothing_is_offered_that_does_not_fit_or_changes_nothing() {
        let last = after(&[(
            "{field:Size}{field:Qty}{multiline:Note}{optional:Gift}g{/optional}{field:Same|x}",
            &["XL", "many", "a\nb", TOGGLE_ON, "x"],
        )]);
        for src in [
            "{choice:Size|S|M}",
            "{number:Qty}",
            "{field:Note}",
            "{field:Gift}",
            "{field:Same|x}",
            "{pickdate:Qty}",
            "{field:Other}",
            "no question",
        ] {
            let form = form_in(src, "en").with_last(&last);
            assert!(form.last_words().is_empty(), "{src}");
            assert!(!form.can_use_last(), "{src}");
        }
    }

    #[test]
    fn a_tick_box_brings_the_answers_inside_it() {
        let src = "{choice:Size|S|M}{optional:Gift}{field:Card}{/optional}";
        let last = after(&[(src, &["M", TOGGLE_ON, "Enjoy"])]);
        let mut form = form_in(src, "en").with_last(&last);
        assert_eq!(form.last_words(), ["M", "Gift", "Enjoy"]);
        form.use_last();
        assert_eq!(values(&form), ["M", TOGGLE_ON, "Enjoy"]);
        assert_eq!(form.fields()[0].choice_index, 1);
        assert!(form.fields()[2].enabled);
    }

    #[test]
    fn an_answer_behind_an_unticked_box_is_not_remembered() {
        let last = after(&[(
            "{field:Name}{optional:Gift}{field:Card}{/optional}",
            &["Ana", "", "Enjoy"],
        )]);
        let form = form_in("{field:Card}", "en").with_last(&last);
        assert!(form.last_words().is_empty());
    }

    #[test]
    fn a_day_is_written_the_way_the_form_reads_it() {
        let last = after(&[("{pickdate:Day}", &["2026-03-04"])]);
        let mut form = form_in("{pickdate:Day}", "de").with_last(&last);
        form.use_last();
        assert_eq!(form.date_parts(0), Some((2026, 3, 4)));
        assert_eq!(values(&form), ["04.03.2026"]);
    }

    #[test]
    fn a_form_left_as_it_opened_is_not_remembered_and_a_lock_forgets() {
        let mut last = after(&[("{field:Name}", &["Ana"]), ("{field:Name|Sam}", &["Sam"])]);
        let offered = |last: &LastAnswers| {
            form_in("{field:Name}", "en")
                .with_last(last)
                .last_words()
                .to_vec()
        };
        assert_eq!(offered(&last), ["Ana"]);
        last.forget();
        assert!(offered(&last).is_empty());
    }

    #[test]
    fn only_the_last_few_forms_are_kept() {
        let mut last = after(&[("{field:Old}", &["x"])]);
        for _ in 0..MAX_FORMS {
            last.remember(&filled("{field:New}", &["y"]));
        }
        let form = form_in("{field:Old}", "en").with_last(&last);
        assert!(form.last_words().is_empty());
    }
}
