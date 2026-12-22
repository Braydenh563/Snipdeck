//! The answers given to the last few template forms, so the next form that asks for the same names can
//! offer them ("Use last answers"). In memory only: never written, gone when Snipdeck quits, and
//! forgotten when the library locks. The controller never hands over a sensitive template's form.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use snipdeck_core::{
    ItemId,
    template::{parse_pick_date, prompt_key, read_number},
};

use crate::fill::{Field, FieldKind, FillModel, write_day};

/// How many forms are remembered.
const MAX_FORMS: usize = 10;

/// The longest answer kept, in bytes: a pasted page is not an answer to give again.
const MAX_ANSWER_LEN: usize = 4096;

/// The name of a question as templates compare it, and whether it is a tick box: a box and a text question of
/// one name are two questions.
type QuestionKey = (String, bool);

/// The answers of one form.
struct Form {
    /// Its template, and those whose answers it took over with "Use last answers".
    sources: BTreeSet<ItemId>,
    /// A day is kept as `YYYY-MM-DD`.
    answers: BTreeMap<QuestionKey, String>,
}

/// The answers of the last few forms, the latest first. Each form stays whole: the name from one and
/// the order number from another never meet in one offer.
#[derive(Default)]
pub struct LastAnswers(VecDeque<Form>);

impl std::fmt::Debug for LastAnswers {
    /// The number of forms only: the answers are the user's text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("LastAnswers").field(&self.0.len()).finish()
    }
}

impl LastAnswers {
    /// Keeps the answers of `form`. A question in a section left out, and one that still holds what the
    /// template put there, was not answered.
    pub fn remember(&mut self, form: &FillModel) {
        if !form.keeps_answers() {
            return;
        }
        let answers: BTreeMap<_, _> = form
            .fields()
            .iter()
            .enumerate()
            .filter(|(i, field)| field.enabled && form.is_answered(*i))
            .filter_map(|(_, field)| Some((question_key(field), answer_of(field, form)?)))
            .collect();
        if answers.is_empty() {
            return;
        }
        self.0.push_front(Form {
            sources: form.sources().clone(),
            answers,
        });
        self.0.truncate(MAX_FORMS);
    }

    /// Forgets the answers given to the templates `keep` refuses, also in the forms they went on into.
    pub fn retain(&mut self, mut keep: impl FnMut(ItemId) -> bool) {
        self.0
            .retain(|form| form.sources.iter().all(|item| keep(*item)));
    }

    /// Forgets every answer.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// The latest form that can add something to `form`: the templates its answers were given to, and what it
    /// would put in each field.
    #[must_use]
    pub fn offer(&self, form: &FillModel) -> Option<(&BTreeSet<ItemId>, Vec<Option<String>>)> {
        self.0
            .iter()
            .map(|last| {
                let offer = form
                    .fields()
                    .iter()
                    .map(|field| {
                        let answer = last.answers.get(&question_key(field))?;
                        value_for(field, answer, form).filter(|v| *v != field.value)
                    })
                    .collect::<Vec<_>>();
                (&last.sources, offer)
            })
            .find(|(_, offer)| !form.fitting(offer).is_empty())
    }
}

/// Names are one question whatever their case, as in a template.
fn question_key(field: &Field) -> QuestionKey {
    (prompt_key(&field.label), field.kind == FieldKind::Toggle)
}

/// The answer in `field`, if it is one to keep.
fn answer_of(field: &Field, form: &FillModel) -> Option<String> {
    let value = &field.value;
    if value.trim().is_empty() || value.len() > MAX_ANSWER_LEN {
        return None;
    }
    match field.kind {
        FieldKind::Date => {
            parse_pick_date(value.trim(), form.locale().date).map(|day| day.to_string())
        }
        _ => Some(value.clone()),
    }
}

/// `answer` as `field` takes it; `None` when it does not fit there.
fn value_for(field: &Field, answer: &str, form: &FillModel) -> Option<String> {
    let fits = match field.kind {
        FieldKind::Date => {
            let order = form.locale().date;
            return parse_pick_date(answer.trim(), order).map(|day| write_day(order, day));
        }
        FieldKind::Text => !answer.contains(['\n', '\r']),
        FieldKind::Multiline | FieldKind::Toggle => true,
        FieldKind::Number => read_number(answer, &form.locale()).is_ok(),
        FieldKind::Choice => field.options.iter().any(|o| o == answer),
    };
    fits.then(|| answer.to_owned())
}

#[cfg(test)]
mod tests {
    use snipdeck_core::{
        UseMode,
        template::{Locale, TOGGLE_ON, Template},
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

    /// What a form with `src` offers, by field.
    fn offered(last: &LastAnswers, src: &str) -> Vec<(usize, String)> {
        form_in(src, "en").with_last(last).last_answers()
    }

    fn found(at: &[(usize, &str)]) -> Vec<(usize, String)> {
        at.iter().map(|(i, v)| (*i, (*v).to_owned())).collect()
    }

    #[test]
    fn the_same_question_in_another_template_is_offered_its_last_answer_whatever_the_case() {
        let last = after(&[("{field:Customer} {field:Order}", &["Sarah", "1042"])]);
        assert_eq!(
            offered(&last, "{field:order} {field:Reason} {field:customer|you}"),
            found(&[(0, "1042"), (2, "Sarah")])
        );
    }

    #[test]
    fn answers_of_two_forms_never_mix() {
        let last = after(&[
            ("{field:Name} {field:Order}", &["Ana", "5120"]),
            ("{field:Name}", &["Ben"]),
        ]);
        let mut form = form_in("{field:Name} {field:Order}", "en").with_last(&last);
        assert_eq!(form.last_answers(), found(&[(0, "Ben")]));
        form.set_value(0, "Ben");
        assert_eq!(form.last_answers(), [], "nor on a second press");
    }

    #[test]
    fn an_older_form_is_offered_when_the_latest_has_none_of_the_names() {
        let last = after(&[("{field:Name}", &["Ana"]), ("{field:Room}", &["4"])]);
        assert_eq!(offered(&last, "{field:Name}"), found(&[(0, "Ana")]));
    }

    #[test]
    fn what_the_user_typed_or_already_has_is_left_alone() {
        let last = after(&[("{field:A} {field:B}", &["one", "two"])]);
        let mut next = form_in("{field:A} {field:B|two}", "en").with_last(&last);
        assert_eq!(next.last_answers(), found(&[(0, "one")]));
        next.set_value(0, "mine");
        assert_eq!(next.last_answers(), []);
    }

    #[test]
    fn a_choice_the_user_made_is_kept_also_when_the_template_had_made_the_same() {
        let src = "{choice:Size|S|M}{optional:Gift}g{/optional}{field:Name}";
        let last = after(&[(src, &["M", TOGGLE_ON, "Ana"])]);
        let mut form = form_in(src, "en").with_last(&last);
        form.set_value(0, "S");
        form.set_value(1, TOGGLE_ON);
        form.set_value(1, "");
        form.set_value(2, "B");
        form.set_value(2, "");
        assert_eq!(form.last_answers(), found(&[(2, "Ana")]), "emptied is open");
    }

    #[test]
    fn a_box_emptied_of_what_the_template_put_there_is_open() {
        let last = after(&[("{field:Name}", &["Ana"])]);
        let mut form = form_in("{field:Name|Sam}", "en").with_last(&last);
        form.set_value(0, "");
        assert_eq!(form.last_answers(), found(&[(0, "Ana")]));
    }

    #[test]
    fn an_answer_that_does_not_fit_is_not_offered() {
        let last = after(&[(
            "{field:Size}{field:Qty}{multiline:Note}{optional:Gift}g{/optional}{field:Same}",
            &["XL", "many", "a\nb", TOGGLE_ON, "x"],
        )]);
        for src in [
            "{choice:Size|S|M}",
            "{number:Qty}",
            "{field:Note}",
            "{field:Gift}",
            "{optional:Size}s{/optional}",
            "{field:Same|x}",
            "{pickdate:Qty}",
            "{field:Other}",
            "no question",
        ] {
            assert_eq!(offered(&last, src), [], "{src}");
        }
        assert_eq!(offered(&last, "{choice:Size|S|XL}"), found(&[(0, "XL")]));
    }

    #[test]
    fn a_tick_box_brings_the_answers_inside_it_and_a_section_left_out_none() {
        let src = "{choice:Size|S|M}{optional:Gift}{field:Card}{/optional}";
        let ticked = after(&[(src, &["M", TOGGLE_ON, "Enjoy"])]);
        assert_eq!(
            offered(&ticked, src),
            found(&[(0, "M"), (1, TOGGLE_ON), (2, "Enjoy")])
        );
        // "Card" is answered, but its section stays left out here.
        assert_eq!(
            offered(&ticked, "{optional:Extra}{field:Card}{/optional}"),
            []
        );
        let left_out = after(&[(src, &["M", "", "Enjoy"])]);
        assert_eq!(offered(&left_out, "{field:Card}"), []);
    }

    #[test]
    fn a_day_is_written_the_way_the_form_reads_it() {
        let last = after(&[("{pickdate:Day}", &["2026-03-04"])]);
        let form = form_in("{pickdate:Day}", "de").with_last(&last);
        assert_eq!(form.last_answers(), found(&[(0, "04.03.2026")]));
    }

    /// The form refuses a number it cannot read for sure, so it is not offered either.
    #[test]
    fn a_number_is_offered_only_where_the_users_format_reads_it() {
        let numbers = |typed: &str, tag: &str| {
            let last = after(&[("{field:Qty}", &[typed])]);
            form_in("{number:Qty}", tag).with_last(&last).last_answers()
        };
        assert_eq!(numbers("1.5", "en"), found(&[(0, "1.5")]));
        assert_eq!(numbers("1,000", "en"), found(&[(0, "1,000")]));
        assert_eq!(numbers("1 000", "fr"), found(&[(0, "1 000")]));
        assert_eq!(numbers("1.000", "fr"), []);
        assert_eq!(numbers("1000,000", "en"), []);
    }

    #[test]
    fn a_default_left_alone_an_empty_answer_and_a_long_one_are_not_kept() {
        let long = "x".repeat(MAX_ANSWER_LEN + 1);
        let last = after(&[
            ("{field:Name}", &["Ana"]),
            ("{field:Name|Sam}", &["Sam"]),
            ("{field:Name|Sam}", &[""]),
            ("{field:Name}", &[&long]),
        ]);
        assert_eq!(offered(&last, "{field:Name}"), found(&[(0, "Ana")]));
        assert_eq!(format!("{last:?}"), "LastAnswers(1)", "no text in a log");
    }

    #[test]
    fn an_answer_for_a_field_that_stays_off_does_not_hide_an_older_form() {
        let src = "{field:Name}{optional:Gift}{field:Card}{/optional}";
        let last = after(&[("{field:Name}", &["Ana"]), ("{field:Card}", &["Enjoy"])]);
        assert_eq!(offered(&last, src), found(&[(0, "Ana")]));
    }

    #[test]
    fn names_match_the_way_templates_match_them() {
        let last = after(&[("{field:STRASSE}", &["Am Markt 1"])]);
        assert_eq!(
            offered(&last, "{field:Straße}"),
            found(&[(0, "Am Markt 1")])
        );
    }

    #[test]
    fn a_day_keeps_its_century_and_a_lone_return_is_no_single_line() {
        let last = after(&[("{pickdate:Day}{multiline:Note}", &["1985-03-04", "a\rb"])]);
        for tag in [
            "en", "en-US", "en-GB", "de", "fr", "es", "pt-BR", "ja", "zh-Hans",
        ] {
            let mut form = form_in("{pickdate:Day}{field:Note}", tag).with_last(&last);
            assert_eq!(form.use_last_answers().len(), 1, "{tag}");
            assert_eq!(form.date_parts(0), Some((1985, 3, 4)), "{tag}");
        }
    }

    #[test]
    fn only_the_last_few_forms_are_kept() {
        let mut last = after(&[("{field:Old}", &["x"])]);
        for _ in 0..MAX_FORMS {
            last.remember(&filled("{field:New}", &["y"]));
        }
        assert_eq!(offered(&last, "{field:Old}"), []);
    }

    #[test]
    fn a_refused_template_and_a_form_open_over_a_lock_leave_no_answers() {
        let (a, mut b) = (filled("{field:A}", &["one"]), filled("{field:B}", &["two"]));
        let mut last = LastAnswers::default();
        last.remember(&b);
        last.remember(&a);
        last.retain(|item| item != a.item());
        assert_eq!(offered(&last, "{field:A}"), []);
        assert_eq!(offered(&last, "{field:B}"), found(&[(0, "two")]));
        last.clear();
        b.forget_answers();
        last.remember(&b);
        assert_eq!(offered(&last, "{field:B}"), []);
    }
}
