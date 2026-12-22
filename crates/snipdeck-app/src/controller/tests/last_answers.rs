//! "Use last answers": a template's form offers what the form before it was given.

use super::use_paste::{make_sensitive, passer_by};
use super::*;
use snipdeck_core::{ItemKind, UseMode};

/// Two templates that ask for the same name, and their ids.
fn two_templates() -> (World, ItemId, ItemId) {
    let mut w = world();
    let list = w.ctl.model.list().expect("list").id;
    let mut new =
        |title: &str, text: &str| add(&mut w.ctl.store, list, ItemKind::Template, title, text);
    let sent = new(
        "Sent",
        "Hi {field:Name}, order {field:Order} is on its way.",
    );
    let late = new(
        "Late",
        "Sorry {field:name}, {field:Order} is late by {field:Days} days.",
    );
    (w, sent, late)
}

fn offered(w: &World) -> Vec<String> {
    w.ctl.side_view().fill.expect("a form").last_words
}

fn answers(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

#[test]
fn a_second_template_takes_the_answers_of_the_first() {
    let (mut w, sent, late) = two_templates();
    w.ctl.use_item(sent, UseMode::Copy);
    assert!(offered(&w).is_empty(), "nothing to offer yet");
    w.ctl.submit_fill(&answers(&["Ana", "5120"]));
    w.ctl.use_item(late, UseMode::Copy);
    assert_eq!(offered(&w), ["name: Ana", "Order: 5120"]);
    assert_eq!(w.ctl.fill_use_last(), Some(2), "on to the one still empty");
    let form = w.ctl.side_view().fill.expect("a form");
    assert_eq!(form.preview, "Sorry Ana, 5120 is late by  days.");
    assert!(!form.can_use_last);
}

#[test]
fn a_form_left_to_look_something_up_offers_what_was_typed() {
    let (mut w, sent, _) = two_templates();
    w.ctl.use_item(sent, UseMode::Paste);
    w.ctl.fill_changed(0, "Ana");
    w.targets.set(Some(passer_by()));
    w.ctl.on_foreground_changed();
    assert!(w.ctl.fill().is_none(), "dismissed like any popup");
    w.ctl.use_item(sent, UseMode::Paste);
    assert_eq!(offered(&w), ["Name: Ana"]);
}

#[test]
fn a_sensitive_template_leaves_no_answers_behind() {
    let (mut w, sent, late) = two_templates();
    make_sensitive(&mut w, sent);
    w.ctl.use_item(sent, UseMode::Copy);
    w.ctl.submit_fill(&answers(&["Ana", "5120"]));
    w.ctl.use_item(late, UseMode::Copy);
    assert!(offered(&w).is_empty());
}

#[test]
fn locking_forgets_the_answers_even_in_an_open_form() {
    let (mut w, sent, late) = two_templates();
    w.ctl.use_item(sent, UseMode::Copy);
    w.ctl.submit_fill(&answers(&["Ana", "5120"]));
    w.ctl.use_item(late, UseMode::Copy);
    w.ctl.lock.set = true;
    w.ctl.lock_now();
    assert!(offered(&w).is_empty());
    w.ctl.fill_use_last();
    assert_eq!(w.ctl.fill().expect("still open").fields()[0].value, "");
    w.ctl.use_item(late, UseMode::Copy);
    assert!(offered(&w).is_empty());
}

#[test]
fn a_form_that_another_takes_the_place_of_offers_what_was_typed() {
    let (mut w, sent, late) = two_templates();
    w.ctl.use_item(sent, UseMode::Copy);
    w.ctl.fill_changed(0, "Ana");
    w.ctl.use_item(late, UseMode::Copy);
    assert_eq!(offered(&w), ["name: Ana"]);
}

#[test]
fn the_picker_that_replaces_a_form_keeps_its_answers_and_esc_does_not() {
    let (mut w, sent, _) = two_templates();
    w.ctl.use_item(sent, UseMode::Copy);
    w.ctl.fill_changed(0, "Ana");
    w.ctl.cancel_fill();
    w.ctl.use_item(sent, UseMode::Copy);
    assert!(offered(&w).is_empty(), "Esc gives the answers up");
    w.ctl.fill_changed(0, "Ben");
    w.ctl.open_picker();
    w.ctl.use_item(sent, UseMode::Copy);
    assert_eq!(offered(&w), ["Name: Ben"]);
}

#[test]
fn answers_typed_before_a_lock_are_not_offered_after_it() {
    let (mut w, sent, late) = two_templates();
    w.ctl.use_item(sent, UseMode::Copy);
    w.ctl.fill_changed(0, "Ana");
    w.ctl.lock.set = true;
    w.ctl.lock_now();
    assert!(w.ctl.fill().is_some(), "an ordinary form stays open");
    w.ctl.use_item(late, UseMode::Copy);
    assert!(offered(&w).is_empty());
}

#[test]
fn marking_the_template_sensitive_drops_what_its_form_was_given() {
    let (mut w, sent, late) = two_templates();
    w.ctl.use_item(sent, UseMode::Copy);
    w.ctl.submit_fill(&answers(&["Ana", "5120"]));
    make_sensitive(&mut w, sent);
    w.ctl.use_item(late, UseMode::Copy);
    assert!(offered(&w).is_empty());
}

/// The answers went on into another template's form, and into the offer of one that is open.
#[test]
fn answers_of_a_template_marked_sensitive_are_dropped_wherever_they_went() {
    let (mut w, sent, late) = two_templates();
    w.ctl.use_item(sent, UseMode::Copy);
    w.ctl.submit_fill(&answers(&["Ana", "5120"]));
    w.ctl.use_item(late, UseMode::Copy);
    w.ctl.fill_use_last();
    w.ctl.submit_fill(&answers(&["Ana", "5120", "3"]));
    w.ctl.use_item(late, UseMode::Copy);
    assert_eq!(offered(&w), ["name: Ana", "Order: 5120", "Days: 3"]);
    make_sensitive(&mut w, sent);
    assert_eq!(w.ctl.fill_use_last(), None);
    assert_eq!(w.ctl.fill().expect("open").fields()[0].value, "");
    assert!(offered(&w).is_empty(), "the open form");
    w.ctl.use_item(late, UseMode::Copy);
    assert!(offered(&w).is_empty(), "the next one");
}

#[test]
fn the_keyboard_never_goes_to_a_box_that_is_off() {
    let (mut w, sent, _) = two_templates();
    let list = w.ctl.model.list().expect("list").id;
    let text = "{field:Name}{optional:Gift}{field:Card}{/optional}";
    let gift = add(&mut w.ctl.store, list, ItemKind::Template, "Gift", text);
    w.ctl.use_item(sent, UseMode::Copy);
    w.ctl.submit_fill(&answers(&["Ana", "5120"]));
    w.ctl.use_item(gift, UseMode::Copy);
    assert_eq!(w.ctl.fill_use_last(), Some(1), "the tick box, not Card");
}
