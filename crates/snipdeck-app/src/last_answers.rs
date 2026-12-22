//! The answers typed into the last few template fill forms, so the next form that asks for the same
//! names can offer them ("Use last answers"). Only in memory: gone when Snipdeck quits or locks, and
//! the controller never remembers a sensitive template's form.

use std::collections::VecDeque;

use snipdeck_core::{
    ItemId,
    template::{TOGGLE_ON, parse_number, parse_pick_date, prompt_key},
};

use crate::fill::{Field, FieldKind, FillModel, write_day};

/// How many forms are remembered.
const MAX_FORMS: usize = 10;

/// How many characters of one value the offer shows, so that a long one does not hide the others.
const MAX_SHOWN: usize = 24;

/// One answer of a form. No `Debug`: what was typed must not reach a log.
struct Answer {
    /// The prompt's name as templates compare them ([`prompt_key`]).
    name: String,
    kind: FieldKind,
    /// What was typed or chosen; a day as `YYYY-MM-DD`.
    value: String,
}

/// The answers of the last few forms, the latest first. Each form stays whole: the name of one and
/// the order number of another never meet in one offer.
#[derive(Default)]
pub struct LastAnswers {
    forms: VecDeque<Form>,
}

/// One remembered form.
struct Form {
    /// Its template, and those its answers came from through an earlier "Use last answers".
    sources: Vec<ItemId>,
    answers: Vec<Answer>,
}

/// What an earlier form would put in another.
#[derive(Clone, Default)]
pub(crate) struct Offer {
    /// The value for each field, in field order; empty when there is nothing to offer.
    pub(crate) values: Vec<Option<String>>,
    /// The templates it comes from.
    pub(crate) sources: Vec<ItemId>,
}

/// No `Debug` of the values: what was typed must not reach a log.
impl std::fmt::Debug for Offer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Offer")
            .field("sources", &self.sources)
            .finish_non_exhaustive()
    }
}

impl LastAnswers {
    /// Remembers what `form` holds, unless nothing in it was changed from how it opened or it was open
    /// across a lock.
    pub fn remember(&mut self, form: &FillModel) {
        if !form.is_changed() || form.was_locked() {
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
        self.forms.push_front(Form {
            sources: form.sources(),
            answers,
        });
        self.forms.truncate(MAX_FORMS);
    }

    /// Forgets everything (the lock).
    pub fn forget(&mut self) {
        self.forms.clear();
    }

    /// Keeps only the forms whose templates all pass `keep` (one marked sensitive since is dropped).
    pub fn retain(&mut self, keep: impl Fn(ItemId) -> bool) {
        self.forms.retain(|f| f.sources.iter().all(|s| keep(*s)));
    }

    /// What the latest form that can add something to `form` would put in each of its fields. A field that
    /// would still be switched off (inside an unticked section) counts for nothing.
    #[must_use]
    pub(crate) fn offer(&self, form: &FillModel) -> Offer {
        self.forms
            .iter()
            .map(|earlier| {
                let mut values: Vec<Option<String>> = form
                    .fields()
                    .iter()
                    .map(|field| {
                        let name = prompt_key(&field.label);
                        let answer = earlier.answers.iter().find(|a| a.name == name)?;
                        value_for(field, answer, form).filter(|v| *v != field.value)
                    })
                    .collect();
                let filled = form.filled_with(&values);
                for (value, field) in values.iter_mut().zip(filled.fields()) {
                    if !field.enabled {
                        *value = None;
                    }
                }
                Offer {
                    values,
                    sources: earlier.sources.clone(),
                }
            })
            .find(|offer| offer.values.iter().any(Option::is_some))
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
        name: prompt_key(&field.label),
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
            Some(write_day(order, day))
        }
        FieldKind::Choice => field.options.contains(value).then(|| value.clone()),
        FieldKind::Number => parse_number(value).map(|_| value.clone()),
        FieldKind::Text => (!value.contains(['\n', '\r'])).then(|| value.clone()),
        FieldKind::Multiline => Some(value.clone()),
    }
}

/// How `field` reads in the offer: its name and value, or the name of a box that is ticked.
pub(crate) fn words_of(field: &Field) -> Option<String> {
    if field.kind == FieldKind::Toggle {
        return (field.value == TOGGLE_ON).then(|| field.label.clone());
    }
    let line = field.value.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() {
        return None;
    }
    let mut shown: String = line.chars().take(MAX_SHOWN).collect();
    if shown.len() < line.len() {
        shown = format!("{}…", shown.trim_end());
    }
    Some(format!("{}: {shown}", field.label))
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
        assert_eq!(form.last_words(), ["order: 5120", "NAME: Ana"]);
        assert!(form.can_use_last());
        form.use_last();
        assert_eq!(values(&form), ["5120", "", "Ana"]);
        assert!(!form.can_use_last(), "nothing is left to fill");
        assert_eq!(
            form.last_words(),
            ["order: 5120", "NAME: Ana"],
            "the words stay"
        );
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
        assert_eq!(form.last_words(), ["Name: Ana"]);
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
        assert_eq!(form.last_words(), ["Size: M", "Gift", "Card: Enjoy"]);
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
        assert_eq!(offered(&last), ["Name: Ana"]);
        last.forget();
        assert!(offered(&last).is_empty());
    }

    #[test]
    fn an_answer_for_a_field_that_stays_off_neither_hides_an_older_form_nor_keeps_the_button_on() {
        let src = "{field:Name}{optional:Gift}{field:Card}{/optional}";
        let last = after(&[("{field:Name}", &["Ana"]), ("{field:Card}", &["Enjoy"])]);
        let mut form = form_in(src, "en").with_last(&last);
        assert_eq!(form.last_words(), ["Name: Ana"]);
        form.set_value(0, "Ben");
        assert!(!form.can_use_last());
    }

    #[test]
    fn names_match_the_way_templates_match_them() {
        let last = after(&[("{field:STRASSE}", &["Am Markt 1"])]);
        let form = form_in("{field:Straße}", "en").with_last(&last);
        assert_eq!(form.last_words(), ["Straße: Am Markt 1"]);
    }

    #[test]
    fn a_day_keeps_its_century_and_a_lone_return_is_no_single_line() {
        let last = after(&[("{pickdate:Day}{multiline:Note}", &["1985-03-04", "a\rb"])]);
        for tag in [
            "en", "en-US", "en-GB", "de", "fr", "es", "pt-BR", "ja", "zh-Hans",
        ] {
            let mut form = form_in("{pickdate:Day}{field:Note}", tag).with_last(&last);
            form.use_last();
            assert_eq!(form.date_parts(0), Some((1985, 3, 4)), "{tag}");
            assert_eq!(values(&form)[1], "", "{tag}");
        }
        let mut form = FillModel::new(
            ItemId::generate(),
            UseMode::Paste,
            "Reply".into(),
            Template::parse("{pickdate:Day}").expect("template"),
            Locale::for_tag("en").with_regional(Some("dd/MM/yy"), None),
        )
        .with_last(&last);
        form.use_last();
        assert_eq!(form.date_parts(0), Some((1985, 3, 4)), "a two-digit year");
    }

    #[test]
    fn a_long_value_is_shown_short_and_filled_whole() {
        let long = "Alexandria Penelope Worthington-Featherstonehaugh";
        let last = after(&[("{field:Name} {field:Order}", &[long, "5120"])]);
        let mut form = form_in("{field:Name} {field:Order}", "en").with_last(&last);
        assert_eq!(
            form.last_words(),
            ["Name: Alexandria Penelope Wort…", "Order: 5120"]
        );
        form.use_last();
        assert_eq!(values(&form)[0], long);
    }

    #[test]
    fn a_form_open_across_a_lock_is_not_remembered() {
        let mut last = LastAnswers::default();
        let mut form = filled("{field:Name}", &["Ana"]);
        form.forget_last();
        last.remember(&form);
        assert!(last.forms.is_empty());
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
