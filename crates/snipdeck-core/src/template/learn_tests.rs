//! Tests of [`super`]: what a few versions of one text become.

use std::collections::BTreeMap;

use proptest::prelude::*;

use super::{MAX_BLANKS, MAX_BYTES, Refusal, Words, learn, work_out};
use crate::{
    Timestamp,
    template::{Locale, RenderContext, TOGGLE_ON, Template},
};

const WORDS: Words<'_> = Words {
    name: "Name",
    date: "Date",
    blank: "Blank {}",
};

fn made(examples: &[&str]) -> String {
    learn(examples, &WORDS, Locale::default())
        .expect("a template")
        .text
}

fn refused(examples: &[&str]) -> Refusal {
    learn(examples, &WORDS, Locale::default()).expect_err("no template")
}

/// The template filled in with what example `k` has in each blank.
fn filled(examples: &[&str], k: usize) -> String {
    let (text, blanks) = work_out(examples, &WORDS, Locale::default()).expect("a template");
    let answers: BTreeMap<String, String> = blanks
        .iter()
        .map(|b| {
            let value = if b.placeholder.starts_with("{optional:") && !b.values[k].is_empty() {
                TOGGLE_ON
            } else {
                b.values[k]
            };
            (b.name.clone(), value.to_owned())
        })
        .collect();
    let now = Timestamp::from_second(1_790_000_000).expect("in range");
    Template::parse(&text)
        .expect("parses")
        .try_render(&RenderContext::new(now, &answers))
        .expect("renders")
        .text
}

#[test]
fn two_replies_become_one_template_with_a_blank_where_they_differ() {
    assert_eq!(
        made(&[
            "Hi Sarah,\n\nYour order #10442 has shipped and should arrive on Tuesday.\n\nKind regards,\nBray",
            "Hi Tom,\n\nYour order #10467 has shipped and should arrive on Friday.\n\nKind regards,\nBray",
        ]),
        "Hi {field:Name},\n\nYour order #{field:Order} has shipped and should arrive on {field:Blank 1}.\n\nKind regards,\nBray"
    );
}

#[test]
fn a_line_only_some_texts_have_is_a_tick_box_beside_a_blank_too() {
    // The line comes straight after a value, with nothing shared between them: the
    // number before it is known already.
    let after = [
        "Hi Ana, order 4417 is on its way.\nFollow it: https://example.com/4417\n\nBest, Sam",
        "Hi Ben, order 5133 is on its way.\nFollow it: https://example.com/5133\nPlease sign at the door.\n\nBest, Sam",
        "Hi Eve, order 6021 is on its way.\nFollow it: https://example.com/6021\n\nBest, Sam",
    ];
    assert_eq!(
        made(&after),
        "Hi {field:Name}, order {field:Order} is on its way.\nFollow it: https://example.com/{field:Order}{optional:Please sign at the door}\nPlease sign at the door.{/optional}\n\nBest, Sam"
    );
    for (k, text) in after.iter().enumerate() {
        assert_eq!(filled(&after, k), *text);
    }
    // And straight before one.
    let before = [
        "Parcel 4417 is here.\n4417 is its number, keep it safe.",
        "Parcel 5133 is here.\nBring your passport!\n5133 is its number, keep it safe.",
    ];
    assert_eq!(
        made(&before),
        "Parcel {field:Parcel} is here.{optional:Bring your passport}\nBring your passport!{/optional}\n{field:Parcel} is its number, keep it safe."
    );
    for (k, text) in before.iter().enumerate() {
        assert_eq!(filled(&before, k), *text);
    }
}

#[test]
fn a_value_that_comes_back_is_asked_for_once() {
    assert_eq!(
        made(&[
            "Hello Ana. We have booked the room for Ana today.",
            "Hello Ben. We have booked the room for Ben today.",
        ]),
        "Hello {field:Name}. We have booked the room for {field:Name} today."
    );
    assert_eq!(
        made(&[
            "Customer: Ana Silva\nHi Ana, thanks for waiting.\nRef ANA",
            "Customer: Ben Okoro\nHi Ben, thanks for waiting.\nRef BEN",
        ]),
        "Customer: {field:Customer}\nHi {value:Customer|firstword}, thanks for waiting.\nRef {field:Ref}"
    );
}

#[test]
fn a_passage_only_some_have_is_a_tick_box() {
    assert_eq!(
        made(&[
            "The room is ready. Parking is free after six. See you soon.",
            "The room is ready. See you soon.",
        ]),
        "The room is ready.{optional:Parking is free after six} Parking is free after six.{/optional} See you soon."
    );
    // At the very start its space goes with it.
    assert_eq!(
        made(&[
            "Sorry for the delay. Your table is ready.",
            "Your table is ready."
        ]),
        "{optional:Sorry for the delay}Sorry for the delay. {/optional}Your table is ready."
    );
}

#[test]
fn days_become_a_date_in_the_way_they_are_written() {
    assert_eq!(
        made(&[
            "Invoice due 14 March 2026, thank you.",
            "Invoice due 2 April 2026, thank you."
        ]),
        "Invoice due {pickdate:Date|%-d %B %Y}, thank you."
    );
    assert_eq!(
        made(&[
            "Report of 2026-03-14 attached.",
            "Report of 2026-04-02 attached."
        ]),
        "Report of {pickdate:Date|%Y-%m-%d} attached."
    );
    assert_eq!(
        made(&[
            "Paid March 14, 2026 in full.",
            "Paid April 2, 2026 in full."
        ]),
        "Paid {pickdate:Date|%B %-d, %Y} in full."
    );
    // Two ways of writing it is not one format.
    assert_eq!(
        made(&[
            "Paid on 2026-03-14 in full.",
            "Paid on 2 April 2026 in full."
        ]),
        "Paid on {field:Blank 1} in full."
    );
}

#[test]
fn values_that_each_come_up_twice_are_a_choice() {
    assert_eq!(
        made(&[
            "Your parcel goes by standard post today.",
            "Your parcel goes by express post today.",
            "Your parcel goes by standard post today.",
            "Your parcel goes by express post today.",
        ]),
        "Your parcel goes by {choice:Blank 1|standard|express} post today."
    );
}

#[test]
fn a_blank_takes_its_name_from_the_words_beside_it() {
    assert_eq!(
        made(&[
            "Invoice number: A7\nTotal: $40.00",
            "Invoice number: B9\nTotal: $1,250.50"
        ]),
        "Invoice number: {field:Invoice number}\nTotal: ${field:Total}"
    );
    assert_eq!(
        made(&[
            "We reply within the 5 days you asked.",
            "We reply within the 14 days you asked."
        ]),
        "We reply within the {field:Days} days you asked."
    );
    assert_eq!(
        made(&[
            "Thank you.\n\nBest wishes,\nAna",
            "Thank you.\n\nBest wishes,\nBen Okoro"
        ]),
        "Thank you.\n\nBest wishes,\n{field:Name}"
    );
    // The same name for two different blanks gets a number.
    assert_eq!(
        made(&[
            "Fly from Perth to Rome and from Rome to Bonn.",
            "Fly from Oslo to Lima and from Lima to Kyiv."
        ]),
        "Fly from {field:From} to {field:To} and from {field:To} to {field:To 2}."
    );
}

#[test]
fn a_blank_some_leave_out_may_stay_empty_and_long_ones_get_a_big_box() {
    assert_eq!(
        made(&[
            "Hi Ana, all good here.",
            "Hi, all good here.",
            "Hi Ben, all good here."
        ]),
        "Hi{optional:Name?} {field:Name}{/optional}, all good here."
    );
    assert_eq!(
        made(&[
            "Meeting notes below for you:\nfirst thing\nsecond thing\nEnd of notes for today",
            "Meeting notes below for you:\nanother\nEnd of notes for today",
        ]),
        "Meeting notes below for you:\n{multiline:Blank 1}\nEnd of notes for today"
    );
}

#[test]
fn a_rewritten_sentence_is_one_blank_and_not_splinters() {
    let text = made(&[
        "Dear team, the server was restarted at noon because of a memory leak in the cache. Regards, IT support desk",
        "Dear team, we moved every mailbox to a new host and nobody lost any mail at all. Regards, IT support desk",
    ]);
    assert_eq!(text, "Dear team, {field:Blank 1}. Regards, IT support desk");
}

#[test]
fn braces_and_bars_in_the_texts_stay_text() {
    let examples = [
        "let x = { a: 1 } | f({alpha});",
        "let x = { a: 1 } | f({beta|2});",
    ];
    let text = made(&examples);
    assert!(text.contains("{{ a: 1 }}"), "{text}");
    for (k, example) in examples.iter().enumerate() {
        assert_eq!(filled(&examples, k), *example);
    }
    let passage = ["Use {this|that} now. Bye for today.", "Bye for today."];
    assert_eq!(filled(&passage, 0), passage[0]);
    assert_eq!(filled(&passage, 1), passage[1]);
}

#[test]
fn a_script_without_spaces_is_compared_by_character() {
    assert_eq!(
        made(&[
            "田中様、ご注文ありがとうございます。",
            "佐藤様、ご注文ありがとうございます。"
        ]),
        "{field:Blank 1}様、ご注文ありがとうございます。"
    );
}

#[test]
fn texts_that_are_not_versions_of_one_are_refused() {
    assert_eq!(refused(&["Hello there"]), Refusal::TooFew);
    assert_eq!(refused(&["Hello there", "  \n"]), Refusal::TooFew);
    assert_eq!(refused(&["Hello  there", "Hello there"]), Refusal::Same);
    assert_eq!(
        refused(&[
            "The wifi code is on the fridge.",
            "git rebase --onto main old new"
        ]),
        Refusal::TooDifferent
    );
    let many = |c: char| {
        (0..=MAX_BLANKS)
            .map(|i| format!("row{i} label {c}{i} "))
            .collect::<Vec<_>>()
            .concat()
    };
    assert_eq!(refused(&[&many('a'), &many('b')]), Refusal::TooDifferent);
    let long = |c: char| {
        (0..3000)
            .map(|i| format!("{c}{i} "))
            .collect::<Vec<_>>()
            .concat()
    };
    assert_eq!(refused(&[&long('a'), &long('b')]), Refusal::TooLong);
    // Many texts count together, so a whole list selected by mistake does not hold the window up.
    let some = |n: usize| {
        (0..500)
            .map(|i| format!("w{n}x{i} "))
            .collect::<Vec<_>>()
            .concat()
    };
    let texts: Vec<String> = (0..60).map(some).collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    assert_eq!(refused(&texts), Refusal::TooLong);
}

#[test]
fn what_some_leave_out_goes_with_its_space() {
    let sets: [&[&str]; 5] = [
        &[
            "Hi Ana, all good here.",
            "Hi, all good here.",
            "Hi Ben, all good here.",
        ],
        &[
            "Due 2026-01-02 at noon",
            "Due at noon",
            "Due 2026-01-03 at noon",
        ],
        &[
            "Ana your order is in",
            "your order is in",
            "Ben your order is in",
        ],
        &["See you there, Ana", "See you there,", "See you there, Ben"],
        // The same name again, left out again.
        &[
            "Hi Ana, all good here. Bye now Ana.",
            "Hi, all good here. Bye now.",
            "Hi Ben, all good here. Bye now Ben.",
        ],
    ];
    for set in sets {
        for (k, text) in set.iter().enumerate() {
            assert_eq!(filled(set, k), *text);
        }
    }
    assert_eq!(
        made(sets[1]),
        "Due{optional:Date?} {pickdate:Date|%Y-%m-%d}{/optional} at noon"
    );
}

#[test]
fn names_the_form_takes_for_one_stay_two() {
    let set = [
        "Our order goes out now. Straße closed. All is fine here with us.",
        "Our order goes out now. All is fine here with us. STRASSE closed.",
    ];
    for (k, text) in set.iter().enumerate() {
        assert_eq!(filled(&set, k), *text);
    }
}

#[test]
fn a_day_the_form_does_not_take_is_text() {
    let set = [
        "Valid until 9999-12-31 for you",
        "Valid until 2026-01-05 for you",
    ];
    assert!(made(&set).contains("{field:"), "{}", made(&set));
    assert_eq!(filled(&set, 0), set[0]);
}

#[test]
fn one_value_in_many_places_is_one_blank() {
    let lines = |name: &str| {
        (0..MAX_BLANKS + 5)
            .map(|i| format!("Row {i} belongs to {name} today.\n"))
            .collect::<Vec<_>>()
            .concat()
    };
    let learned = learn(&[&lines("Ana"), &lines("Ben")], &WORDS, Locale::default());
    assert_eq!(learned.expect("a template").questions.len(), 1);
}

#[test]
fn a_whole_file_is_refused_before_it_is_read() {
    let file = "word ".repeat(MAX_BYTES / 5);
    assert_eq!(refused(&[&file, "word"]), Refusal::TooLong);
}

/// Words, marks and braces, so shared runs, gaps and escapes all come up.
fn piece() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "Hi", "Ana", "Ben", "the", "order", "is", "ready", ",", ".", ":", "{", "}", "|", "\\", "*",
        "42", "7", "\n", "é", "様", "14:05", "don't",
    ])
}

proptest! {
    /// Filled in with one example's own values the template is that example again.
    #[test]
    fn every_example_comes_back(
        head in prop::collection::vec(piece(), 1..8),
        middles in prop::collection::vec(prop::collection::vec(piece(), 0..5), 2..5),
        tail in prop::collection::vec(piece(), 1..8),
    ) {
        let texts: Vec<String> = middles
            .iter()
            .map(|m| [&head[..], &m[..], &tail[..]].concat().join(" "))
            .collect();
        let examples: Vec<&str> = texts.iter().map(String::as_str).collect();
        if learn(&examples, &WORDS, Locale::default()).is_ok() {
            // Answers are trimmed of nothing, but the wording of shared spaces is the first text's.
            let squeeze = |s: &str| s.split_whitespace().collect::<Vec<_>>().concat();
            let kept: Vec<&str> = examples.iter().copied().filter(|t| !t.trim().is_empty()).collect();
            // With the same spaces everywhere it is the same to the letter.
            let even = !texts.iter().any(|t| t.contains('\n'));
            for (k, example) in kept.iter().enumerate() {
                let filled = filled(&kept, k);
                if even {
                    prop_assert_eq!(&filled, example);
                }
                prop_assert_eq!(squeeze(&filled), squeeze(example));
            }
        }
    }
}

#[test]
fn the_title_is_what_the_first_telling_line_starts_with() {
    for (text, title) in [
        (
            "Hi {field:Name},\n\nThank you for your order {field:Order}. It left.",
            "Thank you for your order",
        ),
        ("Re: your lease, {field:Name}", "Re: your lease"),
        ("Hi {field:Name},", ""),
        ("{field:Name} is here", ""),
        ("Order {field:Order}", ""),
        (
            "ご注文ありがとうございます。{field:Name}",
            "ご注文ありがとうございます",
        ),
        ("", ""),
    ] {
        assert_eq!(super::title_of(text), title, "{text}");
    }
    let long = super::title_of(&"word ".repeat(40));
    assert!(long.chars().count() <= super::MAX_TITLE, "{long}");
}

#[test]
fn a_word_that_is_no_question_gives_no_name() {
    assert_eq!(
        made(&[
            "Thanks Anna, see you Friday then.",
            "Thanks Tom, see you tomorrow then."
        ]),
        "Thanks {field:Name}, see you {field:Blank 1} then."
    );
    assert_eq!(
        made(&[
            "Thanks again for coming, it lasted well into Monday.",
            "Thanks kindly for coming, it lasted well into June."
        ]),
        "Thanks {field:Blank 1} for coming, it lasted well into {field:Blank 2}."
    );
    // A thing with its own name, and a number, are asked for by the word before.
    assert_eq!(
        made(&[
            "You chose your plan Basic with invoice 88.",
            "You chose your plan Large with invoice 91."
        ]),
        "You chose your plan {field:Plan} with invoice {field:Invoice}."
    );
}

#[test]
fn the_questions_come_with_what_the_texts_have_there() {
    let learned = learn(
        &[
            "Hi Ana, all good here.",
            "Hi, all good here.",
            "Hi Ben, all good here. Please sign at the door!",
            "Hi Ana, all good here.",
        ],
        &WORDS,
        Locale::default(),
    )
    .expect("a template");
    let shown: Vec<(&str, Vec<&str>)> = learned
        .questions
        .iter()
        .map(|q| {
            let examples = q.examples.iter().map(String::as_str).collect();
            (q.name.as_str(), examples)
        })
        .collect();
    // The tick box around the name ("Name?") is no question of its own.
    assert_eq!(
        shown,
        [
            ("Name", vec!["Ana", "Ben"]),
            ("Please sign at the door", vec!["Please sign at the door!"]),
        ]
    );
}

#[test]
fn an_example_is_short_and_on_one_line() {
    assert_eq!(super::example_of("one\n  two"), "one two");
    let long = super::example_of(&"word ".repeat(5000));
    assert!(long.chars().count() <= super::MAX_EXAMPLE_CHARS, "{long}");
    assert!(long.ends_with('…'), "{long}");
}

#[test]
fn a_word_before_a_verb_is_no_name() {
    for texts in [
        [
            "I would like to pay the invoice today.",
            "I would like to cancel the invoice today.",
        ],
        ["Our team won the match.", "Our team lost the match."],
        ["The repair costs 45.", "The repair costs 52."],
    ] {
        let text = made(&texts);
        assert!(text.contains("{field:Blank 1}"), "{text}");
    }
}
