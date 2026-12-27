//! "Use last answers": a template's form offers what an earlier form was given.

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
    let form = w.ctl.side_view().fill.expect("a form");
    form.last_answers.into_iter().map(|(_, v)| v).collect()
}

fn submit(w: &mut World, id: ItemId, words: &[&str]) {
    w.ctl.use_item(id, UseMode::Copy);
    let words: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
    w.ctl.submit_fill(&words);
}

/// Types a name in the form of `id`, then goes to another app.
fn type_and_leave(w: &mut World, id: ItemId) {
    w.ctl.use_item(id, UseMode::Paste);
    w.ctl.fill_changed(0, "Ana");
    w.targets.set(Some(passer_by()));
    w.ctl.on_foreground_changed();
    assert!(w.ctl.fill().is_none(), "dismissed like any popup");
}

#[test]
fn a_second_template_takes_the_answers_of_the_first() {
    let (mut w, sent, late) = two_templates();
    submit(&mut w, sent, &["Ana", "5120"]);
    w.ctl.use_item(late, UseMode::Copy);
    assert_eq!(offered(&w), ["Ana", "5120"]);
    w.ctl.use_last_answers();
    let form = w.ctl.side_view().fill.expect("a form");
    assert_eq!(form.preview, "Sorry Ana, 5120 is late by ‹Days› days.");
    assert_eq!(form.last_answers, []);
}

#[test]
fn a_form_left_to_look_something_up_offers_what_was_typed() {
    let (mut w, sent, _) = two_templates();
    type_and_leave(&mut w, sent);
    w.ctl.use_item(sent, UseMode::Paste);
    assert_eq!(offered(&w), ["Ana"]);
}

#[test]
fn a_form_that_another_or_the_picker_takes_the_place_of_offers_what_was_typed() {
    let (mut w, sent, late) = two_templates();
    w.ctl.use_item(sent, UseMode::Copy);
    w.ctl.fill_changed(0, "Ana");
    w.ctl.use_item(late, UseMode::Copy);
    assert_eq!(offered(&w), ["Ana"]);
    w.ctl.fill_changed(0, "Ben");
    w.ctl.open_picker();
    w.ctl.use_item(sent, UseMode::Copy);
    assert_eq!(offered(&w), ["Ben"]);
}

#[test]
fn a_cancelled_form_leaves_no_answers_behind() {
    let (mut w, sent, _) = two_templates();
    w.ctl.use_item(sent, UseMode::Copy);
    w.ctl.fill_changed(0, "Ana");
    w.ctl.cancel_fill();
    w.ctl.use_item(sent, UseMode::Copy);
    assert_eq!(offered(&w), [""; 0]);
}

#[test]
fn a_sensitive_template_leaves_no_answers_behind_sent_left_or_replaced() {
    let (mut w, sent, late) = two_templates();
    make_sensitive(&mut w, sent);
    submit(&mut w, sent, &["Ana", "5120"]);
    w.ctl.use_item(late, UseMode::Copy);
    assert_eq!(offered(&w), [""; 0], "sent");
    w.ctl.cancel_fill();
    w.ctl.use_item(sent, UseMode::Copy);
    w.ctl.fill_changed(0, "Ana");
    w.ctl.use_item(late, UseMode::Copy);
    assert_eq!(offered(&w), [""; 0], "replaced");
    w.ctl.cancel_fill();
    type_and_leave(&mut w, sent);
    w.ctl.use_item(late, UseMode::Copy);
    assert_eq!(offered(&w), [""; 0], "left");
}

#[test]
fn a_template_made_sensitive_later_takes_its_answers_away() {
    let (mut w, sent, late) = two_templates();
    type_and_leave(&mut w, sent);
    make_sensitive(&mut w, sent);
    w.ctl.use_item(late, UseMode::Copy);
    assert_eq!(offered(&w), [""; 0]);
}

#[test]
fn answers_do_not_come_back_when_the_template_does() {
    let (mut w, sent, late) = two_templates();
    submit(&mut w, sent, &["Ana", "5120"]);
    make_sensitive(&mut w, sent);
    w.ctl.refresh_panel().expect("refresh");
    let mut item = w.ctl.store.item(sent).expect("item");
    item.sensitive = false;
    w.ctl.store.update_item(&item, None).expect("update");
    w.ctl.refresh_panel().expect("refresh");
    w.ctl.use_item(late, UseMode::Copy);
    assert_eq!(offered(&w), [""; 0]);
}

#[test]
fn an_open_form_stops_offering_once_the_template_is_deleted_or_made_sensitive() {
    for delete in [false, true] {
        let (mut w, sent, late) = two_templates();
        submit(&mut w, sent, &["Ana", "5120"]);
        w.ctl.use_item(late, UseMode::Copy);
        assert_eq!(offered(&w), ["Ana", "5120"]);
        if delete {
            w.ctl
                .store
                .trash(snipdeck_store::Trashable::Item(sent), w.clock.now())
                .expect("trash");
        } else {
            make_sensitive(&mut w, sent);
        }
        assert_eq!(offered(&w), [""; 0], "deleted: {delete}");
        assert_eq!(w.ctl.use_last_answers(), []);
    }
}

/// The answers went on into another template's form.
#[test]
fn answers_of_a_template_made_sensitive_are_dropped_wherever_they_went() {
    let (mut w, sent, late) = two_templates();
    submit(&mut w, sent, &["Ana", "5120"]);
    w.ctl.use_item(late, UseMode::Copy);
    w.ctl.use_last_answers();
    w.ctl.submit_fill(&["Ana", "5120", "3"].map(str::to_owned));
    w.ctl.use_item(late, UseMode::Copy);
    assert_eq!(offered(&w), ["Ana", "5120", "3"]);
    make_sensitive(&mut w, sent);
    assert_eq!(offered(&w), [""; 0], "the open form");
    w.ctl.use_item(late, UseMode::Copy);
    assert_eq!(offered(&w), [""; 0], "the next one");
}

#[test]
fn the_keyboard_never_goes_to_a_box_that_is_off() {
    let (mut w, sent, _) = two_templates();
    let list = w.ctl.model.list().expect("list").id;
    let text = "{field:Name}{optional:Gift}{field:Card}{/optional}";
    let gift = add(&mut w.ctl.store, list, ItemKind::Template, "Gift", text);
    submit(&mut w, sent, &["Ana", "5120"]);
    w.ctl.use_item(gift, UseMode::Copy);
    w.ctl.use_last_answers();
    let next = w.ctl.fill().expect("a form").next_open();
    assert_eq!(next, Some(1), "the tick box, not Card");
}

#[test]
fn a_lock_forgets_the_answers_also_those_of_a_form_open_over_it() {
    let (mut w, sent, late) = two_templates();
    submit(&mut w, sent, &["Ana", "5120"]);
    w.ctl.use_item(late, UseMode::Copy);
    w.ctl.fill_changed(2, "3");
    w.ctl.lock.set = true;
    w.ctl.lock_now();
    assert_eq!(offered(&w), [""; 0], "the open form offers nothing");
    w.ctl.use_last_answers();
    assert_eq!(w.ctl.fill().expect("still open").fields()[0].value, "");
    // Replaced, and left for another app: what was typed before the lock is not kept.
    w.ctl.use_item(late, UseMode::Copy);
    assert_eq!(offered(&w), [""; 0], "replaced");
    w.ctl.fill_changed(2, "4");
    w.ctl.lock_now();
    w.targets.set(Some(passer_by()));
    w.ctl.on_foreground_changed();
    w.ctl.use_item(late, UseMode::Copy);
    assert_eq!(offered(&w), [""; 0], "left");
}
