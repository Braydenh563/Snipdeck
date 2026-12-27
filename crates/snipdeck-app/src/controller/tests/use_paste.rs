//! Using an item: pasting, copying, the clipboard clear timer and the template fill form.

use super::*;

#[test]
fn the_view_shows_the_board_the_rows_and_where_a_click_goes() {
    let w = world();
    let view = w.ctl.view();
    assert_eq!(view.board_name, "Work");
    assert_eq!(view.tabs.len(), 2);
    assert_eq!(view.current_tab, 0);
    assert_eq!(view.rows.len(), 4);
    assert_eq!(view.rows[0].number, 1);
    assert_eq!(
        view.footer,
        Footer::PastesInto {
            app: "Outlook".into(),
            title: "New message".into()
        }
    );
    assert_eq!(view.use_label, UseLabel::Paste);
    assert!(view.on_top && !view.dark && view.toast.is_none() && view.board_menu.is_none());
}

#[test]
fn the_target_changing_updates_the_footer() {
    let mut w = world();
    w.targets.set(None);
    w.ctl.on_target_changed();
    let view = w.ctl.view();
    assert_eq!(view.footer, Footer::Copies);
    assert_eq!(view.use_label, UseLabel::Copy);
}

/// The owner's Windows playtest (items 10 and 11): a click "only copies" and says the app
/// cannot take text, though the caret is in it. The Target is told to the Panel only when the
/// foreground *window* changes; a click into the text of the window already in front (or a
/// probe made before the app had set its focus) left the Panel deciding on an old answer.
#[test]
fn a_click_decides_on_the_target_as_it_is_now_not_as_it_was_last_told() {
    let mut w = world_with(
        Some(Target {
            focus: Focus::None,
            ..outlook()
        }),
        Settings::default(),
    );
    assert_eq!(w.ctl.view().use_label, UseLabel::Copy);
    // The user clicks into the message body: same window, so nothing is told to the Panel.
    w.targets.set(Some(outlook()));
    let result = w.ctl.activate_row(1, UseMode::Paste);
    assert_eq!(result, UseResult::Done(UseOutcome::Pasted));
    assert_eq!(w.ctl.view().use_label, UseLabel::Paste);
}

#[test]
fn a_click_copies_when_the_focus_has_left_the_text_since_the_target_was_last_told() {
    let mut w = world();
    w.targets.set(Some(Target {
        focus: Focus::None,
        ..outlook()
    }));
    let result = w.ctl.activate_row(1, UseMode::Paste);
    assert_eq!(
        result,
        UseResult::Done(UseOutcome::CopiedInstead(
            snipdeck_core::PasteFailure::TargetUnavailable
        ))
    );
    assert_eq!(w.ctl.services().keyboard.sent.len(), 0, "no paste key sent");
}

/// The window that came to the front while one of ours closed: not where the user was.
pub(super) fn passer_by() -> Target {
    Target {
        app: "explorer.exe".into(),
        focus: Focus::None,
        ..outlook()
    }
}

#[test]
fn a_use_from_the_picker_goes_to_the_target_it_opened_over() {
    let mut w = world();
    w.ctl.open_picker();
    let item = w.ctl.picker_take(0).expect("a row");
    w.targets.set(Some(passer_by()));
    assert_eq!(
        w.ctl.use_item(item, UseMode::Paste),
        UseResult::Done(UseOutcome::Pasted)
    );
    assert_eq!(w.ctl.model().target(), Some(&outlook()));
}

#[test]
fn a_filled_form_goes_to_the_target_it_opened_over() {
    let mut w = world();
    let list = w.ctl.model.list().expect("list").id;
    let id = add(
        &mut w.ctl.store,
        list,
        ItemKind::Template,
        "Greeting",
        "hello {field:Name}",
    );
    assert_eq!(w.ctl.use_item(id, UseMode::Paste), UseResult::NeedsAnswers);
    w.targets.set(Some(passer_by()));
    assert_eq!(
        w.ctl.submit_fill(&["Ada".to_owned()]),
        UseResult::Done(UseOutcome::Pasted)
    );
    assert_eq!(w.ctl.model().target(), Some(&outlook()));
}

#[test]
fn a_copy_leaves_the_target_as_it_was() {
    let mut w = world();
    w.targets.set(Some(passer_by()));
    assert_eq!(
        w.ctl.activate_row(1, UseMode::Copy),
        UseResult::Done(UseOutcome::Copied)
    );
    assert_eq!(w.ctl.model().target(), Some(&outlook()));
}

#[test]
fn the_pointer_coming_onto_the_panel_reads_the_target_again() {
    let mut w = world_with(
        Some(Target {
            focus: Focus::None,
            ..outlook()
        }),
        Settings::default(),
    );
    w.targets.set(Some(outlook()));
    let _ = w.ctl.panel_hover(true);
    assert_eq!(w.ctl.view().use_label, UseLabel::Paste);
    let probes = w.targets.probe_count();
    let _ = w.ctl.panel_hover(false);
    assert_eq!(w.targets.probe_count(), probes, "leaving reads nothing");
}

#[test]
fn activating_a_row_pastes_it_counts_the_use_and_toasts() {
    let mut w = world();
    let result = w.ctl.activate_row(1, UseMode::Paste);
    assert_eq!(result, UseResult::Done(UseOutcome::Pasted));
    let services = w.ctl.services();
    assert_eq!(
        services.clipboard.written[0].data(),
        [Data::Text("second".into())]
    );
    assert_eq!(
        services.keyboard.sent.len(),
        1,
        "one batch of key events: {:?}",
        services.keyboard.sent
    );
    assert!(
        services.keyboard.sent[0].contains(&KeyEvent {
            key: Key::V,
            down: true
        }),
        "Ctrl+V was injected"
    );
    assert!(services.timing.slept.contains(&REFOCUS_WAIT));
    assert_eq!(w.targets.refocus_count(), 1);
    w.ctl.drain_paste();
    assert_eq!(uses(&w, w.ids[1]), 1);
    assert_eq!(
        w.ctl.store().item(w.ids[1]).expect("item").last_used_at,
        Some(w.clock.now())
    );
    let toast = w.ctl.view().toast.expect("toast");
    assert_eq!(toast.kind, ToastKind::Success);
    assert_eq!(
        toast.message,
        ToastMessage::Pasted {
            item: "Two".into(),
            app: "Outlook".into()
        },
        "the toast names the item (blind test 2 M14)"
    );
}

#[test]
fn a_template_fills_clipboard_from_what_the_user_copied() {
    let mut w = build(Opts {
        clipboard: Some("from the clipboard"),
        ..Opts::default()
    });
    let list = w.ctl.model.list().expect("list").id;
    let id = add(
        &mut w.ctl.store,
        list,
        ItemKind::Template,
        "Echo",
        "Got: {clipboard}",
    );
    assert_eq!(
        w.ctl.use_item(id, UseMode::Copy),
        UseResult::Done(UseOutcome::Copied)
    );
    assert_eq!(
        w.ctl.services.clipboard.read_text().as_deref(),
        Some("Got: from the clipboard")
    );
}

pub(super) fn make_sensitive(w: &mut World, id: ItemId) {
    let mut item = w.ctl.store.item(id).expect("item");
    item.sensitive = true;
    item.preview.clear();
    w.ctl.store.update_item(&item, None).expect("update");
}

#[test]
fn the_item_menu_offers_paste_as_and_pastes_the_chosen_transform() {
    use snipdeck_core::template::transform::Transform;
    let mut w = world();
    w.ctl.open_item_menu(0, false);
    let entries = w.ctl.view().item_menu.expect("menu");
    let at = entries
        .iter()
        .position(|e| *e == ItemMenuEntry::PasteAs)
        .expect("a Paste as row");
    assert_eq!(entries[at - 1], ItemMenuEntry::Copy, "right after Copy");
    // The row opens the choices in the menu's place; nothing is pasted yet.
    w.ctl.choose_item_menu(at);
    let view = w.ctl.view();
    assert!(view.item_menu.is_none());
    let choices = view.choose_menu.expect("choices");
    let labels: Vec<_> = choices.entries.iter().map(|e| e.label.clone()).collect();
    let want: Vec<_> = Transform::ALL
        .iter()
        .map(|t| ChooseLabel::Transform(*t))
        .collect();
    assert_eq!(labels, want);
    assert_eq!(w.ctl.services.clipboard.written.len(), 0);
    // Row 1 is UPPERCASE.
    w.ctl.choose_item_menu(1);
    assert_eq!(
        w.ctl.services.clipboard.written[0].data(),
        [Data::Text("FIRST".into())]
    );
    assert!(w.ctl.view().choose_menu.is_none());
}

#[test]
fn a_template_with_questions_asks_first_then_pastes_as_the_transform() {
    use snipdeck_core::template::transform::Transform;
    let mut w = world();
    let list = w.ctl.model.list().expect("list").id;
    let id = add(
        &mut w.ctl.store,
        list,
        ItemKind::Template,
        "Greeting",
        "hello {field:Name}",
    );
    assert_eq!(
        w.ctl.use_item_as(id, Transform::Title),
        UseResult::NeedsAnswers
    );
    assert_eq!(w.ctl.services.clipboard.written.len(), 0);
    assert_eq!(
        w.ctl.submit_fill(&["ada lovelace".to_owned()]),
        UseResult::Done(UseOutcome::Pasted)
    );
    assert_eq!(
        w.ctl.services.clipboard.written[0].data(),
        [Data::Text("Hello Ada Lovelace".into())]
    );
}

// Blind test 2, H1: the "Pasted into" toast belongs to the end of a template paste, not to the form opening.
#[test]
fn a_template_paste_toasts_when_it_is_sent_not_when_the_form_opens() {
    let mut w = world();
    let list = w.ctl.model.list().expect("list").id;
    let id = add(
        &mut w.ctl.store,
        list,
        ItemKind::Template,
        "Greeting",
        "hello {field:Name}",
    );
    assert_eq!(w.ctl.use_item(id, UseMode::Paste), UseResult::NeedsAnswers);
    assert!(
        w.ctl.view().toast.is_none(),
        "no toast while the form is open"
    );
    assert_eq!(
        w.ctl.submit_fill(&["Ada".to_owned()]),
        UseResult::Done(UseOutcome::Pasted)
    );
    w.ctl.drain_paste();
    assert!(
        matches!(
            w.ctl.view().toast.map(|t| t.message),
            Some(crate::toast::ToastMessage::Pasted { .. })
        ),
        "the paste says so once it is sent"
    );
}

#[test]
fn a_template_field_a_choice_and_a_date_offset_all_go_through_the_transform() {
    use snipdeck_core::template::transform::Transform;
    let mut w = world();
    let list = w.ctl.model.list().expect("list").id;
    let id = add(
        &mut w.ctl.store,
        list,
        ItemKind::Template,
        "Ticket",
        "{field:Subject} {choice:Tone|Warm|Firm} {date+1d:%Y-%m-%d}",
    );
    assert_eq!(
        w.ctl.use_item_as(id, Transform::Slug),
        UseResult::NeedsAnswers
    );
    assert_eq!(
        w.ctl
            .submit_fill(&["Café Menu".to_owned(), "Firm".to_owned()]),
        UseResult::Done(UseOutcome::Pasted)
    );
    // The clock is frozen at the fixture's day; the transform sees the rendered text.
    let Data::Text(text) = &w.ctl.services.clipboard.written[0].data()[0] else {
        panic!("plain text")
    };
    assert!(text.starts_with("café-menu-firm-"), "{text:?}");
    assert!(!text.contains(' ') && !text.contains('{'), "{text:?}");
}

#[test]
fn paste_as_on_a_sensitive_item_stays_private() {
    use snipdeck_core::template::transform::Transform;
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.use_item_as(id, Transform::Upper);
    let written = &w.ctl.services.clipboard.written[0];
    assert!(written.is_private());
    assert_eq!(written.data(), [Data::Text("FIRST".into())]);
}

#[test]
fn a_copied_sensitive_item_leaves_the_clipboard_after_thirty_seconds() {
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.activate_row(0, UseMode::Copy);
    assert_eq!(w.ctl.clipboard_clear_wait(), Some(Duration::from_secs(30)));
    w.clock.set(at("2026-10-17T10:30:29Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(
        w.ctl.services.clipboard.read_text().as_deref(),
        Some("first"),
        "not yet"
    );
    w.clock.set(at("2026-10-17T10:30:30Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(w.ctl.services.clipboard.read_text(), None);
    assert_eq!(w.ctl.clipboard_clear_wait(), None);
}

#[test]
fn quitting_clears_a_pending_sensitive_copy_at_once() {
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.activate_row(0, UseMode::Copy);
    w.clock.set(at("2026-10-17T10:30:01Z"));
    w.ctl.clear_pending_clipboard_now();
    assert_eq!(
        w.ctl.services.clipboard.read_text(),
        None,
        "cleared before its time"
    );
    assert_eq!(w.ctl.clipboard_clear_wait(), None);
}

#[test]
fn quitting_leaves_a_clipboard_the_user_copied_over_alone() {
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.activate_row(0, UseMode::Copy);
    w.ctl.services.clipboard.written.clear();
    w.ctl.services.clipboard.written.push(
        snipdeck_platform::payload::Payload::new(vec![snipdeck_platform::payload::Data::Png(
            vec![1, 2, 3],
        )])
        .expect("payload"),
    );
    w.ctl.services.clipboard.sequence += 1; // someone else wrote it
    w.ctl.clear_pending_clipboard_now();
    assert_eq!(w.ctl.services.clipboard.written.len(), 1, "left alone");
}

#[test]
fn a_sensitive_copy_is_still_cleared_after_another_item_was_pasted_over_it() {
    let mut w = world();
    let (secret, other) = (w.ids[0], w.ids[1]);
    make_sensitive(&mut w, secret);
    w.ctl.activate_row(0, UseMode::Copy);
    assert!(w.ctl.clipboard_clear_wait().is_some(), "armed by the copy");
    // Within the timer window another item is pasted: the pipeline snapshots the clipboard (the
    // secret), pastes, and puts the secret back under a new sequence number.
    w.clock.set(at("2026-10-17T10:30:10Z"));
    assert_eq!(
        w.ctl.use_item(other, UseMode::Paste),
        UseResult::Done(UseOutcome::Pasted)
    );
    // The paste is over: until then the clipboard is borrowed, and a clear waits.
    w.ctl.drain_paste();
    // The restore is Windows-only; model its effect: the secret is back under a new sequence.
    let held = w.ctl.services.clipboard.written[0].clone();
    w.ctl.services.clipboard.written.clear();
    w.ctl.services.clipboard.written.push(held);
    w.ctl.services.clipboard.sequence += 1;
    assert!(
        w.ctl.services.clipboard.read_text().is_some(),
        "the secret was put back"
    );
    w.clock.set(at("2026-10-17T10:30:31Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(
        w.ctl.services.clipboard.read_text(),
        None,
        "the restored secret does not outlive the timer"
    );
}

#[test]
fn the_clipboard_clear_time_is_the_setting_and_never_zero() {
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.update_settings(|s| s.clipboard_clear_secs = 10);
    w.ctl.activate_row(0, UseMode::Copy);
    assert_eq!(w.ctl.clipboard_clear_wait(), Some(Duration::from_secs(10)));
    w.clock.set(at("2026-10-17T10:30:10Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(w.ctl.services.clipboard.read_text(), None);

    // 0 ("never") is not a choice any more: a sensitive copy always clears.
    w.ctl.update_settings(|s| s.clipboard_clear_secs = 0);
    w.ctl.activate_row(0, UseMode::Copy);
    assert!(
        w.ctl.clipboard_clear_wait().is_some(),
        "a sensitive copy always clears"
    );
}

#[test]
fn copying_from_a_sensitive_field_carries_the_markers_and_clears() {
    let mut w = world();
    assert!(w.ctl.copy_private_selection("pass\u{e9}word", 6, 0));
    let written = w.ctl.services.clipboard.written.last().expect("written");
    assert!(written.is_private(), "the markers ride along");
    assert_eq!(
        w.ctl.services.clipboard.read_text().as_deref(),
        Some("pass\u{e9}")
    );
    assert_eq!(w.ctl.clipboard_clear_wait(), Some(Duration::from_secs(30)));
    w.clock.set(at("2026-10-17T10:30:30Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(w.ctl.services.clipboard.read_text(), None);
}

#[test]
fn cutting_from_a_sensitive_field_returns_the_rest_and_an_empty_selection_copies_nothing() {
    let mut w = world();
    assert_eq!(
        w.ctl.cut_private_selection("hunter2", 1, 4).as_deref(),
        Some("her2")
    );
    assert_eq!(w.ctl.services.clipboard.read_text().as_deref(), Some("unt"));
    let before = w.ctl.services.clipboard.written.len();
    assert!(!w.ctl.copy_private_selection("hunter2", 3, 3));
    assert_eq!(w.ctl.cut_private_selection("hunter2", 3, 3), None);
    // Not on a character boundary: nothing is copied.
    assert!(!w.ctl.copy_private_selection("\u{e9}x", 0, 1));
    assert_eq!(w.ctl.services.clipboard.written.len(), before);
}

#[test]
fn locking_clears_a_pending_sensitive_copy_at_once() {
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.activate_row(0, UseMode::Copy);
    assert!(w.ctl.services.clipboard.read_text().is_some());
    w.ctl.lock.set = true;
    w.clock.set(at("2026-10-17T10:30:01Z"));
    w.ctl.lock_now();
    assert_eq!(
        w.ctl.services.clipboard.read_text(),
        None,
        "the secret does not outlive the lock"
    );
    assert_eq!(w.ctl.clipboard_clear_wait(), None);
}

#[test]
fn a_sensitive_paste_whose_restore_failed_still_arms_the_clear_timer() {
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.services.clipboard.fail_snapshot = true;
    // The key is out: the result is the provisional "pasted"; the restore comes on the tick.
    assert_eq!(
        w.ctl.activate_row(0, UseMode::Paste),
        UseResult::Done(UseOutcome::Pasted)
    );
    w.ctl.drain_paste();
    assert_eq!(w.ctl.clipboard_clear_wait(), Some(Duration::from_secs(30)));
    w.clock.set(at("2026-10-17T10:30:30Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(w.ctl.services.clipboard.read_text(), None);
}

#[test]
fn a_partial_restore_leaves_the_users_restored_text_alone_when_the_timer_fires() {
    use snipdeck_platform::payload::{Data, Payload};
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.services.clipboard.restore_result = Some(Err(
        snipdeck_platform::pipeline::Error::Clipboard("one format failed".into()),
    ));
    // The key is out: the result is the provisional "pasted"; the restore comes on the tick.
    assert_eq!(
        w.ctl.activate_row(0, UseMode::Paste),
        UseResult::Done(UseOutcome::Pasted)
    );
    w.ctl.drain_paste();
    // The restore put the user's text back before one other format failed: the clipboard now
    // holds their text under a newer sequence number.
    w.ctl.services.clipboard.written.clear();
    w.ctl
        .services
        .clipboard
        .written
        .push(Payload::new(vec![Data::Text("the user's own text".into())]).expect("payload"));
    w.ctl.services.clipboard.sequence += 1;
    w.clock.set(at("2026-10-17T10:30:31Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(
        w.ctl.services.clipboard.read_text().as_deref(),
        Some("the user's own text"),
        "only what Snipdeck put there is ever cleared"
    );
}

#[test]
fn a_sensitive_paste_that_restored_the_clipboard_arms_no_timer() {
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    assert_eq!(
        w.ctl.activate_row(0, UseMode::Paste),
        UseResult::Done(UseOutcome::Pasted)
    );
    assert_eq!(w.ctl.clipboard_clear_wait(), None);
}

#[test]
fn the_timer_empties_a_clipboard_with_no_text_if_nothing_changed_since_our_write() {
    use snipdeck_platform::payload::{Data, Payload};
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.activate_row(0, UseMode::Copy);
    // The clipboard now holds an image only (no text): the digest cannot match.
    w.ctl.services.clipboard.written.clear();
    w.ctl
        .services
        .clipboard
        .written
        .push(Payload::new(vec![Data::Png(vec![1, 2, 3])]).expect("payload"));
    let sequence = w.ctl.services.clipboard.sequence;
    w.ctl.clipboard_clears.last_mut().expect("armed").sequence = Some(sequence);
    w.clock.set(at("2026-10-17T10:30:30Z"));
    w.ctl.clear_clipboard_if_due();
    assert!(w.ctl.services.clipboard.written.is_empty(), "cleared");
}

#[test]
fn the_timer_leaves_a_clipboard_that_changed_since_our_write() {
    use snipdeck_platform::payload::{Data, Payload};
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.activate_row(0, UseMode::Copy);
    w.ctl.services.clipboard.written.clear();
    w.ctl
        .services
        .clipboard
        .written
        .push(Payload::new(vec![Data::Png(vec![1, 2, 3])]).expect("payload"));
    w.ctl.services.clipboard.sequence += 1; // someone else wrote it
    w.clock.set(at("2026-10-17T10:30:30Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(w.ctl.services.clipboard.written.len(), 1, "left alone");
}

#[test]
fn a_newer_copy_is_not_cleared_with_the_sensitive_one() {
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.activate_row(0, UseMode::Copy);
    w.ctl.activate_row(1, UseMode::Copy);
    w.clock.set(at("2026-10-17T10:31:00Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(
        w.ctl.services.clipboard.read_text().as_deref(),
        Some("second")
    );
}

#[test]
fn copy_only_leaves_the_item_on_the_clipboard_and_sends_no_keys() {
    let mut w = world();
    let result = w.ctl.activate_row(0, UseMode::Copy);
    assert_eq!(result, UseResult::Done(UseOutcome::Copied));
    assert_eq!(
        w.ctl.services().keyboard.sent,
        Vec::<Vec<snipdeck_platform::keys::KeyEvent>>::new()
    );
    assert_eq!(w.ctl.services().clipboard.log, ["persistent:1"]);
    assert_eq!(
        w.targets.refocus_count(),
        0,
        "a copy never touches the Target"
    );
    assert_eq!(uses(&w, w.ids[0]), 1);
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::Copied
    );
}

#[test]
fn quick_use_pastes_the_nth_row() {
    let mut w = world();
    assert_eq!(w.ctl.quick_use(3), UseResult::Done(UseOutcome::Pasted));
    w.ctl.drain_paste();
    assert_eq!(uses(&w, w.ids[2]), 1);
    assert_eq!(w.ctl.quick_use(9), UseResult::Failed, "no ninth row");
    assert_eq!(uses(&w, w.ids[0]), 0);
}

#[test]
fn with_no_target_a_click_copies_and_says_so() {
    let mut w = world_with(None, Settings::default());
    assert_eq!(w.ctl.view().footer, Footer::Copies);
    assert_eq!(
        w.ctl.activate_row(0, UseMode::Paste),
        UseResult::Done(UseOutcome::Copied)
    );
    assert_eq!(
        w.ctl.services().keyboard.sent,
        Vec::<Vec<snipdeck_platform::keys::KeyEvent>>::new()
    );
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::Copied
    );
}

#[test]
fn an_app_the_user_excluded_is_copied_into_not_pasted() {
    let settings = Settings {
        no_paste_apps: vec!["outlook.exe".into()],
        ..Settings::default()
    };
    let mut w = world_with(Some(outlook()), settings);
    assert_eq!(w.ctl.view().footer, Footer::Copies);
    w.ctl.activate_row(0, UseMode::Paste);
    assert_eq!(
        w.ctl.services().keyboard.sent,
        Vec::<Vec<snipdeck_platform::keys::KeyEvent>>::new()
    );
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::CopiedExcluded {
            app: "Outlook".into()
        }
    );
}

#[test]
fn a_failed_clipboard_is_a_danger_toast_and_not_counted() {
    let mut w = world();
    w.ctl.services.clipboard.fail_write = true;
    assert_eq!(w.ctl.activate_row(0, UseMode::Paste), UseResult::Failed);
    assert_eq!(uses(&w, w.ids[0]), 0);
    let toast = w.ctl.view().toast.expect("toast");
    assert_eq!(
        (toast.kind, toast.message),
        (ToastKind::Danger, ToastMessage::ClipboardBusy)
    );
}

#[test]
fn a_row_that_does_not_exist_is_ignored() {
    let mut w = world();
    assert_eq!(w.ctl.activate_row(40, UseMode::Paste), UseResult::Failed);
    assert_eq!(w.ctl.activate_pinned(0, UseMode::Paste), UseResult::Failed);
    assert!(w.ctl.view().toast.is_none());
}

#[test]
fn a_template_with_prompts_opens_the_fill_form_then_pastes_with_the_answers() {
    let mut w = world();
    let greeting = w.ids[3];
    assert_eq!(
        w.ctl.activate_row(3, UseMode::Paste),
        UseResult::NeedsAnswers
    );
    let view = w.ctl.view();
    let form = view.fill.expect("the form is open");
    assert_eq!(form.title, "Greeting");
    assert_eq!(form.fields.len(), 1);
    assert_eq!(form.fields[0].label, "Name");
    assert!(form.fields[0].required);
    assert_eq!(form.preview, "Hi \u{2039}Name\u{203a}");
    assert_eq!(view.toast, None, "the form is the answer, not a toast");
    assert_eq!(uses(&w, greeting), 0);
    assert!(
        w.ctl.services().clipboard.log.is_empty(),
        "nothing touched the clipboard"
    );

    w.ctl.fill_changed(0, "Sam");
    assert_eq!(w.ctl.view().fill.expect("form").preview, "Hi Sam");
    assert_eq!(
        w.ctl.submit_fill(&["Sam".to_owned()]),
        UseResult::Done(UseOutcome::Pasted)
    );
    assert!(w.ctl.fill().is_none() && w.ctl.view().fill.is_none());
    assert_eq!(
        w.ctl.services().clipboard.written[0].data(),
        [Data::Text("Hi Sam".into())]
    );
    w.ctl.drain_paste();
    assert_eq!(uses(&w, greeting), 1);
}

#[test]
fn a_required_field_left_empty_keeps_the_form_open_and_pastes_nothing() {
    let mut w = world();
    w.ctl.activate_row(3, UseMode::Paste);
    assert_eq!(
        w.ctl.submit_fill(&["  ".to_owned()]),
        UseResult::NeedsAnswers
    );
    assert!(w.ctl.view().fill.is_some());
    assert_eq!(w.ctl.services().clipboard.log, Vec::<String>::new());
    assert_eq!(uses(&w, w.ids[3]), 0);
    // Fixing it works.
    assert_eq!(
        w.ctl.submit_fill(&["Ada".to_owned()]),
        UseResult::Done(UseOutcome::Pasted)
    );
}

#[test]
fn copying_a_template_asks_the_same_questions_and_copies() {
    let mut w = world();
    w.ctl.activate_row(3, UseMode::Copy);
    assert_eq!(
        w.ctl.submit_fill(&["Sam".to_owned()]),
        UseResult::Done(UseOutcome::Copied)
    );
    assert_eq!(w.ctl.services().keyboard.sent, Vec::<Vec<KeyEvent>>::new());
}

#[test]
fn cancelling_the_form_forgets_it_and_hands_the_focus_back_once() {
    let mut w = world();
    w.ctl.activate_row(3, UseMode::Paste);
    let refocused = w.targets.refocus_count();
    w.ctl.cancel_fill();
    assert!(w.ctl.view().fill.is_none());
    assert_eq!(w.targets.refocus_count(), refocused + 1);
    w.ctl.cancel_fill();
    assert_eq!(w.targets.refocus_count(), refocused + 1, "nothing was open");
    assert_eq!(
        w.ctl.submit_fill(&["Sam".to_owned()]),
        UseResult::NeedsAnswers
    );
    assert_eq!(uses(&w, w.ids[3]), 0);
}

#[test]
fn every_form_that_opens_is_a_new_one_for_the_window() {
    let mut w = world();
    w.ctl.activate_row(3, UseMode::Paste);
    let first = w.ctl.view().fill.expect("form").seq;
    w.ctl.fill_changed(0, "typed");
    assert_eq!(w.ctl.view().fill.expect("form").seq, first, "same form");
    w.ctl.cancel_fill();
    w.ctl.activate_row(3, UseMode::Paste);
    assert_ne!(w.ctl.view().fill.expect("form").seq, first);
    assert_eq!(w.ctl.view().fill.expect("form").fields[0].value, "");
}

#[test]
fn a_program_rule_in_settings_decides_the_paste_key() {
    use crate::settings::{ProgramPaste, ProgramRule};
    use snipdeck_platform::keys::Modifier;
    let wt = Target {
        app: "wt.exe".into(),
        title: "PowerShell".into(),
        elevated: false,
        window: 0,
        focus: Focus::Caret,
    };
    let rule = || ProgramRule {
        exe: "wt.exe".into(),
        paste: ProgramPaste::CtrlShiftV,
        later: std::collections::BTreeMap::default(),
    };
    let shift_down = KeyEvent {
        key: Key::Modifier(Modifier::Shift),
        down: true,
    };

    // A rule changed while running (Settings > Programs).
    let mut w = world_with(Some(wt.clone()), Settings::default());
    w.ctl.activate_row(0, UseMode::Paste);
    w.ctl.drain_paste();
    assert!(
        !w.ctl.services().keyboard.sent[0].contains(&shift_down),
        "Ctrl+V by default: {:?}",
        w.ctl.services().keyboard.sent
    );
    w.ctl.update_settings(|s| s.programs.push(rule()));
    w.ctl.activate_row(0, UseMode::Paste);
    w.ctl.drain_paste();
    let sent = &w.ctl.services().keyboard.sent;
    assert!(
        sent[1].contains(&shift_down),
        "Ctrl+Shift+V after the rule: {sent:?}"
    );

    // A rule already in the settings file at start.
    let mut settings = Settings::default();
    settings.programs.push(rule());
    let mut w = world_with(Some(wt), settings);
    w.ctl.activate_row(0, UseMode::Paste);
    assert!(w.ctl.services().keyboard.sent[0].contains(&shift_down));
}

#[test]
fn a_template_reads_the_clipboard_only_when_it_says_clipboard() {
    let mut w = build(Opts {
        clipboard: Some("private"),
        ..Opts::default()
    });
    let list = w.ctl.model.list().expect("list").id;
    let plain = add(
        &mut w.ctl.store,
        list,
        ItemKind::Template,
        "Plain",
        "Hello {cursor}",
    );
    let echo = add(
        &mut w.ctl.store,
        list,
        ItemKind::Template,
        "Echo",
        "Got: {clipboard}",
    );
    let before = w.ctl.services.clipboard.text_reads;
    w.ctl.use_item(plain, UseMode::Copy);
    assert_eq!(
        w.ctl.services.clipboard.text_reads, before,
        "no {{clipboard}}, no read"
    );
    w.ctl.use_item(echo, UseMode::Copy);
    assert_eq!(w.ctl.services.clipboard.text_reads, before + 1);
}

#[test]
fn a_busy_clipboard_is_tried_again_until_the_secret_is_gone() {
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.activate_row(0, UseMode::Copy);
    w.ctl.services.clipboard.clear_busy = 2;
    w.clock.set(at("2026-10-17T10:30:30Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(
        w.ctl.services.clipboard.written.len(),
        1,
        "busy: still there"
    );
    assert_eq!(
        w.ctl.clipboard_clear_wait(),
        Some(CLIPBOARD_CLEAR_RETRY),
        "re-armed, not dropped"
    );
    w.clock.set(at("2026-10-17T10:30:31Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(w.ctl.services.clipboard.written.len(), 1, "busy again");
    w.clock.set(at("2026-10-17T10:30:32Z"));
    w.ctl.clear_clipboard_if_due();
    assert!(w.ctl.services.clipboard.written.is_empty(), "cleared");
    assert_eq!(w.ctl.clipboard_clear_wait(), None, "done");
}

#[test]
fn a_clear_at_the_lock_that_finds_the_clipboard_busy_is_tried_again() {
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.activate_row(0, UseMode::Copy);
    w.ctl.services.clipboard.clear_busy = 1;
    // What the lock does.
    w.ctl.clear_pending_clipboard_now();
    assert_eq!(w.ctl.clipboard_clear_wait(), Some(CLIPBOARD_CLEAR_RETRY));
    w.clock.set(at("2026-10-17T10:30:01Z"));
    w.ctl.clear_clipboard_if_due();
    assert!(w.ctl.services.clipboard.written.is_empty(), "cleared");
}

#[test]
fn a_clear_that_cannot_read_the_clipboard_is_tried_again() {
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.activate_row(0, UseMode::Copy);
    // A picture, so only the number can tell; and that cannot be read.
    w.ctl.clipboard_clears.last_mut().expect("armed").digest = None;
    w.ctl.services.clipboard.stuck = true;
    w.clock.set(at("2026-10-17T10:30:30Z"));
    w.ctl.clear_clipboard_if_due();
    assert!(w.ctl.services.clipboard.read_text().is_some());
    w.ctl.services.clipboard.stuck = false;
    w.clock.set(at("2026-10-17T10:30:31Z"));
    w.ctl.clear_clipboard_if_due();
    assert!(w.ctl.services.clipboard.written.is_empty(), "cleared");
}

#[test]
fn a_clipboard_that_stays_busy_is_given_up_on() {
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.activate_row(0, UseMode::Copy);
    w.ctl.services.clipboard.clear_busy = u32::MAX;
    let mut now = at("2026-10-17T10:30:30Z");
    for _ in 0..CLIPBOARD_CLEAR_ATTEMPTS {
        w.clock.set(now);
        w.ctl.clear_clipboard_if_due();
        now = now.checked_add(Duration::from_secs(1)).expect("later");
    }
    assert_eq!(w.ctl.clipboard_clear_wait(), None, "no timer left running");
}

#[test]
fn the_clear_compares_with_the_sequence_at_our_write_not_at_the_arming() {
    use snipdeck_platform::payload::{Data, Payload};
    let mut w = world();
    let id = w.ids[0];
    make_sensitive(&mut w, id);
    w.ctl.activate_row(0, UseMode::Copy);
    let at_write = w.ctl.services.clipboard.write_sequence;
    // Something else copied after our write and before the timer was armed would move the
    // current number; the pending clear keeps the number from our write.
    assert_eq!(
        w.ctl.clipboard_clears.last().expect("armed").sequence,
        at_write
    );
    w.ctl.services.clipboard.written.clear();
    w.ctl
        .services
        .clipboard
        .written
        .push(Payload::new(vec![Data::Png(vec![9])]).expect("payload"));
    w.ctl.services.clipboard.sequence += 1;
    w.clock.set(at("2026-10-17T10:30:30Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(w.ctl.services.clipboard.written.len(), 1, "left alone");
}

#[test]
fn a_first_paste_whose_write_is_not_on_the_clipboard_injects_nothing_and_says_so() {
    let mut w = world();
    w.ctl.services.clipboard.never_confirm = true;
    assert_eq!(w.ctl.activate_row(0, UseMode::Paste), UseResult::Failed);
    assert!(
        w.ctl.services().keyboard.sent.is_empty(),
        "no Ctrl+V with stale clipboard content: {:?}",
        w.ctl.services().keyboard.sent
    );
    assert_eq!(uses(&w, w.ids[0]), 0, "not counted as a use");
    let toast = w.ctl.view().toast.expect("toast");
    assert_eq!(
        (toast.kind, toast.message),
        (ToastKind::Danger, ToastMessage::ClipboardBusy)
    );
}

#[test]
fn a_write_that_lands_late_still_pastes_the_right_item() {
    let mut w = world();
    w.ctl.services.clipboard.unconfirmed_polls = 4;
    assert_eq!(
        w.ctl.activate_row(1, UseMode::Paste),
        UseResult::Done(UseOutcome::Pasted)
    );
    assert_eq!(
        w.ctl.services().clipboard.written[0].data(),
        [Data::Text("second".into())]
    );
    assert_eq!(w.ctl.services().keyboard.sent.len(), 1);
}

// ---- Hide after use -------------------------------------------------------------------------

/// A world whose Panel is unpinned (a pinned one stays) and has been shown by the hotkey.
fn unpinned_and_shown() -> World {
    let mut w = build(Opts {
        pinned: Vec::new(),
        ..Opts::default()
    });
    super::tray::with_tray(&mut w);
    w.ctl.set_on_top(false);
    w.ctl.on_hotkey(HotkeyAction::TogglePanel);
    w.ctl.on_hotkey(HotkeyAction::TogglePanel);
    assert!(w.ctl.visible());
    w
}

#[test]
fn an_unpinned_panel_hides_after_a_paste_or_a_copy() {
    for mode in [UseMode::Paste, UseMode::Copy] {
        let mut w = unpinned_and_shown();
        let used = w.ctl.activate_row(0, mode);
        assert!(matches!(used, UseResult::Done(_)));
        assert_eq!(w.ctl.after_use(&used), [Effect::HidePanel], "{mode:?}");
        assert!(!w.ctl.visible());
    }
}

#[test]
fn a_pinned_panel_stays_after_a_use() {
    let mut w = unpinned_and_shown();
    w.ctl.set_on_top(true);
    let used = w.ctl.activate_row(0, UseMode::Paste);
    assert_eq!(w.ctl.after_use(&used), Vec::new());
    assert!(w.ctl.visible());
}

#[test]
fn the_setting_off_keeps_the_panel_open_and_a_failed_use_never_hides() {
    let settings = Settings {
        panel_hide_after_use: false,
        ..Settings::default()
    };
    let mut w = world_with(Some(outlook()), settings);
    w.ctl.set_on_top(false);
    let used = w.ctl.activate_row(0, UseMode::Paste);
    assert_eq!(w.ctl.after_use(&used), Vec::new());

    let mut w = unpinned_and_shown();
    assert_eq!(w.ctl.after_use(&UseResult::Failed), Vec::new());
    assert_eq!(w.ctl.after_use(&UseResult::NeedsAnswers), Vec::new());
    assert!(w.ctl.visible());
}

// ---- Typed-trigger expansion (slice 5b) --------------------------------------------------------

use crate::typing_worker::Typed;
use crate::usecase::Retype;
use snipdeck_core::{CaseMode, CaseShape, Fired, Trigger, TriggerEnd, TriggerOptions};
use snipdeck_store::TriggerRepo;

/// A world where typing expansion is on and item `n` has the trigger `code`.
fn typing_world(n: usize, code: &str) -> World {
    let mut w = world();
    w.ctl.update_settings(|s| s.expand_triggers = true);
    let trigger = Trigger::new(code).expect("trigger");
    w.ctl
        .store
        .set_trigger(w.ids[n], Some(&trigger))
        .expect("set trigger");
    w
}

/// What typing `text` makes the matcher fire.
fn typed(w: &World, text: &str) -> Fired {
    let mut matcher = w.ctl.trigger_matcher();
    text.chars()
        .find_map(|c| matcher.feed(c))
        .expect("the trigger fires")
}

fn backspaces_sent(w: &mut World) -> Vec<Vec<KeyEvent>> {
    w.ctl.services().keyboard.sent.clone()
}

#[test]
fn a_typed_trigger_backspaces_then_pastes() {
    let mut w = typing_world(1, ";two");
    let fired = typed(&w, ";two");
    assert_eq!((fired.item, fired.chars), (w.ids[1], 4));
    let out = w
        .ctl
        .expand_typed(&Typed::new(fired.clone(), false, || true));
    assert_eq!(
        out,
        TypedOutcome::Expanded(UseResult::Done(UseOutcome::Pasted))
    );
    let sent = backspaces_sent(&mut w);
    assert_eq!(sent.len(), 2, "the paste key follows the Backspaces");
    assert_eq!(
        sent[0],
        snipdeck_platform::keys::backspaces(4),
        "erased first"
    );
    assert!(
        sent[1].contains(&KeyEvent {
            key: Key::V,
            down: true
        }),
        "then the normal paste"
    );
    assert_eq!(
        w.ctl.services().clipboard.written[0].data(),
        [Data::Text("second".into())]
    );
    w.ctl.drain_paste();
    assert_eq!(uses(&w, w.ids[1]), 1);
}

#[test]
fn typing_on_right_after_the_backspaces_still_gets_the_text() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    // How often the worker is asked for a use nobody types into; the last time is after the erase.
    let use_it = |stale_from: usize| {
        let mut w = typing_world(1, ";two");
        let fired = typed(&w, ";two");
        let asked = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&asked);
        let typed = Typed::new(fired, false, move || {
            count.fetch_add(1, Ordering::SeqCst) < stale_from
        });
        let out = w.ctl.expand_typed(&typed);
        (
            out,
            backspaces_sent(&mut w).len(),
            asked.load(Ordering::SeqCst),
        )
    };
    let pasted = TypedOutcome::Expanded(UseResult::Done(UseOutcome::Pasted));
    let (out, sent, asked) = use_it(usize::MAX);
    assert_eq!((out, sent), (pasted.clone(), 2));
    let (out, sent, _) = use_it(asked - 1);
    assert_eq!((out, sent), (pasted.clone(), 2), "the code is gone: paste");
    let (out, sent, _) = use_it(asked - 2);
    assert_ne!(out, pasted);
    assert_eq!(sent, 0, "typed on before the erase: nothing is touched");
}

#[test]
fn a_delimiter_trigger_that_adapts_to_case_types_the_text_back_with_the_delimiter() {
    let mut w = world();
    w.ctl.update_settings(|s| s.expand_triggers = true);
    let trigger = Trigger::new("tw")
        .expect("trigger")
        .with_options(TriggerOptions {
            end: TriggerEnd::Delimiter,
            case: CaseMode::Adapt,
        });
    w.ctl
        .store
        .set_trigger(w.ids[1], Some(&trigger))
        .expect("set trigger");
    let fired = typed(&w, "TW ");
    assert_eq!(fired.shape, CaseShape::Upper);
    assert_eq!(fired.delimiter, Some(' '));
    let out = w
        .ctl
        .expand_typed(&Typed::new(fired.clone(), false, || true));
    assert_eq!(
        out,
        TypedOutcome::Expanded(UseResult::Done(UseOutcome::Pasted))
    );
    let sent = backspaces_sent(&mut w);
    assert!(
        sent[0].starts_with(&snipdeck_platform::keys::backspaces(3)),
        "the code and the delimiter are erased"
    );
    assert_eq!(
        w.ctl.services().clipboard.written[0].data(),
        [Data::Text("SECOND ".into())],
        "adapted to the capitals typed, with the delimiter put back"
    );
}

#[test]
fn a_trigger_counts_graphemes_not_characters() {
    let mut w = typing_world(1, ";e\u{301}");
    let fired = typed(&w, ";e\u{301}");
    assert_eq!(fired.chars, 2);
    w.ctl
        .expand_typed(&Typed::new(fired.clone(), false, || true));
    assert!(backspaces_sent(&mut w)[0].starts_with(&snipdeck_platform::keys::backspaces(2)));
}

#[test]
fn never_paste_app_does_not_expand() {
    let mut w = typing_world(1, ";two");
    w.ctl.update_settings(|s| {
        s.programs = vec![crate::settings::ProgramRule {
            exe: "outlook.exe".into(),
            paste: crate::settings::ProgramPaste::Never,
            later: std::collections::BTreeMap::default(),
        }];
    });
    let fired = typed(&w, ";two");
    assert_eq!(
        w.ctl
            .expand_typed(&Typed::new(fired.clone(), false, || true)),
        TypedOutcome::Skipped
    );
    assert_eq!(
        backspaces_sent(&mut w),
        Vec::<Vec<KeyEvent>>::new(),
        "nothing was typed into the app"
    );
    assert_eq!(uses(&w, w.ids[1]), 0);
}

#[test]
fn password_box_does_not_expand() {
    let mut w = typing_world(1, ";two");
    let fired = typed(&w, ";two");
    assert_eq!(
        w.ctl
            .expand_typed(&Typed::new(fired.clone(), true, || true)),
        TypedOutcome::Skipped
    );
    assert_eq!(backspaces_sent(&mut w), Vec::<Vec<KeyEvent>>::new());
    assert_eq!(uses(&w, w.ids[1]), 0);
}

#[test]
fn sensitive_item_never_expands() {
    let mut w = typing_world(1, ";two");
    let fired = typed(&w, ";two");
    let id = w.ids[1];
    make_sensitive(&mut w, id);
    assert_eq!(
        w.ctl
            .expand_typed(&Typed::new(fired.clone(), false, || true)),
        TypedOutcome::Skipped
    );
    assert_eq!(backspaces_sent(&mut w), Vec::<Vec<KeyEvent>>::new());
    let mut matcher = w.ctl.trigger_matcher();
    assert!(
        ";two".chars().all(|c| matcher.feed(c).is_none()),
        "and the matcher does not hold it"
    );
}

#[test]
fn no_expansion_without_a_paste_target_or_while_snipdeck_is_in_front() {
    let mut w = typing_world(1, ";two");
    let fired = typed(&w, ";two");
    for focus in [OwnFocus::Main, OwnFocus::Other] {
        w.ctl.set_own_focus(focus);
        assert_eq!(
            w.ctl
                .expand_typed(&Typed::new(fired.clone(), false, || true)),
            TypedOutcome::Skipped,
            "{focus:?} has the focus"
        );
    }
    w.ctl.set_own_focus(OwnFocus::Elsewhere);
    w.targets.set(None);
    assert_eq!(
        w.ctl
            .expand_typed(&Typed::new(fired.clone(), false, || true)),
        TypedOutcome::Skipped
    );
    let mut elevated = outlook();
    elevated.elevated = true;
    w.targets.set(Some(elevated));
    assert_eq!(
        w.ctl
            .expand_typed(&Typed::new(fired.clone(), false, || true)),
        TypedOutcome::Skipped
    );
    assert_eq!(backspaces_sent(&mut w), Vec::<Vec<KeyEvent>>::new());
}

#[test]
fn an_item_trashed_since_the_matcher_was_built_does_not_expand() {
    let mut w = typing_world(1, ";two");
    let fired = typed(&w, ";two");
    w.ctl
        .store
        .trash(snipdeck_store::Trashable::Item(w.ids[1]), w.clock.now())
        .expect("trash");
    assert_eq!(
        w.ctl
            .expand_typed(&Typed::new(fired.clone(), false, || true)),
        TypedOutcome::Skipped
    );
    assert_eq!(backspaces_sent(&mut w), Vec::<Vec<KeyEvent>>::new());
}

#[test]
fn off_by_default_installs_no_hook() {
    let mut w = world();
    let typing = crate::host::FakeTyping::default();
    w.ctl.set_typing(Box::new(typing.clone()));
    assert!(!w.ctl.settings().expand_triggers);
    assert_eq!(typing.enabled_history(), vec![false], "told: off");
    // A trigger exists but the feature is off: still no hook, and a stray event does nothing.
    let trigger = Trigger::new(";two").expect("trigger");
    w.ctl
        .store
        .set_trigger(w.ids[1], Some(&trigger))
        .expect("set");
    let mut matcher = w.ctl.trigger_matcher();
    let fired = ";two".chars().find_map(|c| matcher.feed(c)).expect("fires");
    assert_eq!(
        w.ctl
            .expand_typed(&Typed::new(fired.clone(), false, || true)),
        TypedOutcome::Skipped
    );
    assert!(!typing.ever_enabled());
    w.ctl.update_settings(|s| s.expand_triggers = true);
    assert_eq!(typing.enabled_history().last(), Some(&true));
    w.ctl.update_settings(|s| s.expand_triggers = false);
    assert_eq!(typing.enabled_history().last(), Some(&false));
}

#[test]
fn a_wake_or_an_unlock_puts_the_running_hook_back() {
    let mut w = world();
    w.ctl.session_resumed();
    let typing = crate::host::FakeTyping::default();
    w.ctl.set_typing(Box::new(typing.clone()));
    w.ctl.session_resumed();
    assert_eq!(typing.rearmed(), 0, "no hook while the feature is off");
    w.ctl.update_settings(|s| s.expand_triggers = true);
    w.ctl.session_resumed();
    assert_eq!(typing.rearmed(), 1);
}

#[test]
fn a_hook_that_cannot_start_says_so() {
    let mut w = world();
    let typing = crate::host::FakeTyping::default();
    w.ctl.set_typing(Box::new(typing.clone()));
    typing.fail_start(true);
    w.ctl.update_settings(|s| s.expand_triggers = true);
    let toast = w.ctl.view().toast.expect("a message");
    assert_eq!(toast.kind, ToastKind::Danger);
    assert_eq!(toast.message, ToastMessage::TypingUnavailable);
    assert_eq!(typing.enabled_history().last(), Some(&true), "it was tried");
}

#[test]
fn a_prompted_trigger_opens_the_fill_form_and_erases_only_once_it_is_confirmed() {
    let mut w = typing_world(3, ";hi");
    let fired = typed(&w, ";hi");
    let out = w
        .ctl
        .expand_typed(&Typed::new(fired.clone(), false, || true));
    assert_eq!(out, TypedOutcome::Expanded(UseResult::NeedsAnswers));
    assert!(w.ctl.fill().is_some());
    assert_eq!(
        backspaces_sent(&mut w),
        Vec::<Vec<KeyEvent>>::new(),
        "the typed code stays until the form is confirmed"
    );
    assert_eq!(
        uses(&w, w.ids[3]),
        0,
        "not used until the form is submitted"
    );
    w.ctl.submit_fill(&["Sam".to_owned()]);
    let sent = backspaces_sent(&mut w);
    assert_eq!(sent.len(), 2, "erase, then paste");
    assert_eq!(sent[0], snipdeck_platform::keys::backspaces(3));
    w.ctl.drain_paste();
    assert_eq!(uses(&w, w.ids[3]), 1);
}

#[test]
fn a_cancelled_fill_form_erases_nothing_and_later_fills_do_not_erase() {
    let mut w = typing_world(3, ";hi");
    let fired = typed(&w, ";hi");
    w.ctl.expand_typed(&Typed::new(fired, false, || true));
    w.ctl.cancel_fill();
    assert_eq!(backspaces_sent(&mut w), Vec::<Vec<KeyEvent>>::new());
    // The same template used by hand afterwards must not erase what the user never typed.
    assert_eq!(
        w.ctl.use_item(w.ids[3], UseMode::Paste),
        UseResult::NeedsAnswers
    );
    w.ctl.submit_fill(&["Sam".to_owned()]);
    let sent = backspaces_sent(&mut w);
    assert_eq!(sent.len(), 1);
    assert!(!sent[0].starts_with(&snipdeck_platform::keys::backspaces(1)));
}

#[test]
fn a_fill_form_confirmed_in_another_app_erases_nothing() {
    let mut w = typing_world(3, ";hi");
    let fired = typed(&w, ";hi");
    w.ctl.expand_typed(&Typed::new(fired, false, || true));
    let mut elsewhere = outlook();
    elsewhere.app = "other.exe".into();
    w.targets.set(Some(elsewhere));
    w.ctl.submit_fill(&["Sam".to_owned()]);
    for batch in backspaces_sent(&mut w) {
        assert!(!batch.starts_with(&snipdeck_platform::keys::backspaces(1)));
    }
}

#[test]
fn a_fill_form_confirmed_in_another_window_of_the_same_app_erases_nothing() {
    let mut w = typing_world(3, ";hi");
    let mut here = outlook();
    here.window = 0x10;
    w.targets.set(Some(here.clone()));
    let fired = typed(&w, ";hi");
    w.ctl.expand_typed(&Typed::new(fired, false, || true));
    // The same program, another document: the typed code is not there to erase.
    here.window = 0x20;
    w.targets.set(Some(here));
    w.ctl.submit_fill(&["Sam".to_owned()]);
    for batch in backspaces_sent(&mut w) {
        assert!(!batch.starts_with(&snipdeck_platform::keys::backspaces(1)));
    }
}

#[test]
fn a_key_after_the_fire_erases_nothing() {
    let mut w = typing_world(1, ";two");
    let fired = typed(&w, ";two");
    let out = w.ctl.expand_typed(&Typed::new(fired, false, || false));
    assert_eq!(out, TypedOutcome::Skipped);
    assert_eq!(backspaces_sent(&mut w), Vec::<Vec<KeyEvent>>::new());
    assert_eq!(uses(&w, w.ids[1]), 0);
}

#[test]
fn a_key_typed_while_the_clipboard_is_confirmed_sends_nothing() {
    let mut w = typing_world(1, ";two");
    let fired = typed(&w, ";two");
    // Current when the controller first asks, stale by the time the keys are about to go out.
    let asked = std::sync::atomic::AtomicUsize::new(0);
    let typed = Typed::new(fired, false, move || {
        asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0
    });
    let out = w.ctl.expand_typed(&typed);
    assert_eq!(out, TypedOutcome::Skipped);
    assert_eq!(backspaces_sent(&mut w), Vec::<Vec<KeyEvent>>::new());
    assert_eq!(uses(&w, w.ids[1]), 0, "not counted");
}

#[test]
fn another_window_in_front_before_the_keys_go_out_sends_nothing() {
    let mut w = typing_world(1, ";two");
    let fired = typed(&w, ";two");
    // The user switches window during the clipboard check: the flag is raised on the second ask.
    let raised = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut other = outlook();
    other.app = "other.exe".into();
    w.targets.switch_when(std::sync::Arc::clone(&raised), other);
    let asked = std::sync::atomic::AtomicUsize::new(0);
    let typed = Typed::new(fired, false, move || {
        if asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst) > 0 {
            raised.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        true
    });
    assert_eq!(w.ctl.expand_typed(&typed), TypedOutcome::Skipped);
    assert_eq!(backspaces_sent(&mut w), Vec::<Vec<KeyEvent>>::new());
}

// Audit A2-14: a template with key stops is sent piece by piece, about half a second each. A
// window that comes forward meanwhile gets none of what is left: not the next piece, not a key.
// The switch is tried at every read of the Target, so the test does not depend on how many
// reads come before the first send.
#[test]
fn a_window_that_comes_forward_mid_template_gets_no_later_piece_or_key() {
    let mut stopped_after_first_piece = false;
    for reads in 0..32 {
        let mut w = world();
        let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
        let id = add(
            &mut w.ctl.store,
            list,
            ItemKind::Template,
            "Login",
            "Ann{key:tab}Secret{key:enter}Done",
        );
        let mut chat = outlook();
        chat.app = "chat.exe".into();
        chat.window = 77;
        w.targets.switch_after_reads(reads, Some(chat));
        w.ctl.use_item(id, UseMode::Paste);
        let texts: Vec<String> = w
            .ctl
            .services
            .clipboard
            .written
            .iter()
            .filter_map(|p| match p.data().first() {
                Some(Data::Text(t)) => Some(t.clone()),
                _ => None,
            })
            .collect();
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let keys: Vec<Key> = w
            .ctl
            .services
            .keyboard
            .sent
            .iter()
            .flatten()
            .filter(|e| e.down && matches!(e.key, Key::Tab | Key::Enter))
            .map(|e| e.key)
            .collect();
        let whole = texts == ["Ann", "Secret", "Done"] && keys == [Key::Tab, Key::Enter];
        let before_tab = texts == ["Ann", "SecretDone"] && keys.is_empty();
        let before_secret = texts == ["Ann", "SecretDone"] && keys == [Key::Tab];
        let before_enter = texts == ["Ann", "Secret", "Done"] && keys == [Key::Tab];
        // The window changed while a piece was being put on the clipboard: that piece and all
        // after it are left there, and the keys after it are not sent.
        let sent = |n: &[&str], k: &[Key]| texts == n && keys == k;
        let mid_first = sent(&["AnnSecretDone"], &[]) || sent(&["Ann", "AnnSecretDone"], &[]);
        let mid_secret = sent(&["Ann", "Secret", "SecretDone"], &[Key::Tab]);
        let mid_done = sent(&["Ann", "Secret", "Done", "Done"], &[Key::Tab, Key::Enter]);
        assert!(
            whole
                || before_tab
                || before_secret
                || before_enter
                || mid_first
                || mid_secret
                || mid_done,
            "switch after {reads} reads: {texts:?} {keys:?}"
        );
        if before_tab {
            stopped_after_first_piece = true;
            assert!(
                matches!(
                    w.ctl.view().toast.map(|t| t.message),
                    Some(crate::toast::ToastMessage::CopiedTargetGone)
                ),
                "the user is told the rest was copied"
            );
        }
    }
    assert!(
        stopped_after_first_piece,
        "no switch stopped the template after its first piece"
    );
}

#[test]
fn a_failed_clipboard_erases_nothing() {
    let mut w = typing_world(1, ";two");
    let fired = typed(&w, ";two");
    w.ctl.services.clipboard.fail_write = true;
    w.ctl.expand_typed(&Typed::new(fired, false, || true));
    assert_eq!(backspaces_sent(&mut w), Vec::<Vec<KeyEvent>>::new());
    assert_eq!(uses(&w, w.ids[1]), 0);
}

#[test]
fn a_trigger_changed_since_the_fire_does_not_expand() {
    let mut w = typing_world(1, ";two");
    let fired = typed(&w, ";two");
    let other = Trigger::new(";zzz").expect("trigger");
    w.ctl
        .store
        .set_trigger(w.ids[1], Some(&other))
        .expect("set");
    let out = w.ctl.expand_typed(&Typed::new(fired, false, || true));
    assert_eq!(out, TypedOutcome::Skipped);
    assert_eq!(backspaces_sent(&mut w), Vec::<Vec<KeyEvent>>::new());
}

#[test]
fn an_unpinned_panel_that_is_shown_does_not_stop_an_expansion_in_another_app() {
    let mut w = typing_world(1, ";two");
    let fired = typed(&w, ";two");
    w.ctl.on_top = false;
    w.ctl.show();
    assert_eq!(w.ctl.own_focus, OwnFocus::Elsewhere);
    let out = w.ctl.expand_typed(&Typed::new(fired, false, || true));
    assert_eq!(
        out,
        TypedOutcome::Expanded(UseResult::Done(UseOutcome::Pasted))
    );
}

// ---- Suggest as you type (slice 6) ----------------------------------------------------------

use crate::controller::HintOutcome;
use snipdeck_platform::route::ScreenRect;

const CARET: ScreenRect = ScreenRect {
    x: 400,
    y: 300,
    w: 2,
    h: 18,
};

/// Suggestions on (expansion off), item 1 has the trigger `code`, and the Target has a caret.
fn suggest_world(code: &str) -> (World, crate::host::FakeTyping) {
    let mut w = world();
    let typing = crate::host::FakeTyping::default();
    w.ctl.set_typing(Box::new(typing.clone()));
    w.ctl.update_settings(|s| s.suggest_triggers = true);
    let trigger = Trigger::new(code).expect("trigger");
    w.ctl
        .store
        .set_trigger(w.ids[1], Some(&trigger))
        .expect("set trigger");
    w.targets.set_caret(Some(CARET));
    (w, typing)
}

/// What the worker would hand over once `chars` characters of the code are typed.
fn suggestion(w: &World, code: &str, chars: usize, password: bool) -> Typed {
    let fired = Fired {
        item: w.ids[1],
        trigger: Trigger::new(code).expect("trigger"),
        chars,
        delimiter: None,
        shape: CaseShape::AsIs,
    };
    Typed::new(fired, password, || true)
}

#[test]
fn suggestions_alone_install_the_hook_and_hand_over_the_candidates() {
    let (mut w, typing) = suggest_world(";two");
    assert!(!w.ctl.settings().expand_triggers);
    assert_eq!(typing.enabled_history().last(), Some(&true), "hook is on");
    let _ = w.ctl.refresh_panel();
    let candidates = typing.candidates();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].item, w.ids[1]);
    w.ctl.update_settings(|s| s.suggest_triggers = false);
    assert_eq!(
        typing.enabled_history().last(),
        Some(&false),
        "and off again"
    );
    assert_eq!(backspaces_sent(&mut w), Vec::<Vec<KeyEvent>>::new());
}

#[test]
fn with_only_suggestions_on_a_complete_trigger_never_expands() {
    let (mut w, _) = suggest_world(";two");
    assert!(!w.ctl.settings().expand_triggers);
    let typed = suggestion(&w, ";two", 4, false);
    assert_eq!(w.ctl.expand_typed(&typed), TypedOutcome::Skipped);
    assert_eq!(backspaces_sent(&mut w), Vec::<Vec<KeyEvent>>::new());
}

#[test]
fn tab_inserts_and_backspaces_the_prefix() {
    let (mut w, _) = suggest_world(";two");
    let typed = suggestion(&w, ";two", 2, false);
    let out = w.ctl.accept_suggested(&typed);
    assert_eq!(
        out,
        TypedOutcome::Expanded(UseResult::Done(UseOutcome::Pasted))
    );
    let sent = backspaces_sent(&mut w);
    assert_eq!(sent.len(), 2, "erase, then paste");
    assert_eq!(sent[0], snipdeck_platform::keys::backspaces(2));
    assert!(sent[1].contains(&KeyEvent {
        key: Key::V,
        down: true
    }));
    w.ctl.drain_paste();
    assert_eq!(uses(&w, w.ids[1]), 1);
}

#[test]
fn accepting_needs_the_suggestion_setting_and_the_same_gates() {
    let (mut w, _) = suggest_world(";two");
    let typed = suggestion(&w, ";two", 2, false);
    w.ctl.update_settings(|s| s.suggest_triggers = false);
    assert_eq!(w.ctl.accept_suggested(&typed), TypedOutcome::Skipped);
    w.ctl.update_settings(|s| s.suggest_triggers = true);
    // A password box, a changed trigger and a stale key all stop it.
    let in_password = suggestion(&w, ";two", 2, true);
    assert_eq!(w.ctl.accept_suggested(&in_password), TypedOutcome::Skipped);
    let stale = Typed::new(typed.fired.clone(), false, || false);
    assert_eq!(w.ctl.accept_suggested(&stale), TypedOutcome::Skipped);
    let other = Trigger::new(";zzz").expect("trigger");
    w.ctl
        .store
        .set_trigger(w.ids[1], Some(&other))
        .expect("set");
    assert_eq!(w.ctl.accept_suggested(&typed), TypedOutcome::Skipped);
    assert_eq!(backspaces_sent(&mut w), Vec::<Vec<KeyEvent>>::new());
}

#[test]
fn the_hint_names_the_item_at_the_caret() {
    let (mut w, _) = suggest_world(";two");
    let typed = suggestion(&w, ";two", 2, false);
    assert_eq!(
        w.ctl.suggest_typed(&typed),
        HintOutcome::Show {
            title: "Two".into(),
            caret: CARET
        }
    );
}

#[test]
fn the_hint_names_an_untitled_template_without_its_placeholder_syntax() {
    let (mut w, _) = suggest_world(";two");
    let mut item = w.ctl.store.item(w.ids[1]).expect("item");
    item.kind = ItemKind::Template;
    item.title.clear();
    item.preview = "Hi {field:Name}".to_owned();
    w.ctl.store.update_item(&item, None).expect("update");
    let typed = suggestion(&w, ";two", 2, false);
    assert_eq!(
        w.ctl.suggest_typed(&typed),
        HintOutcome::Show {
            title: "Hi …".into(),
            caret: CARET
        }
    );
}

#[test]
fn no_caret_no_hint() {
    let (mut w, _) = suggest_world(";two");
    w.targets.set_caret(None);
    let typed = suggestion(&w, ";two", 2, false);
    assert_eq!(w.ctl.suggest_typed(&typed), HintOutcome::Hide);
}

#[test]
fn no_hint_in_a_password_box_when_off_or_with_snipdeck_in_front() {
    let (mut w, _) = suggest_world(";two");
    let typed = suggestion(&w, ";two", 2, false);
    assert_eq!(
        w.ctl.suggest_typed(&suggestion(&w, ";two", 2, true)),
        HintOutcome::Hide
    );
    w.ctl.set_own_focus(OwnFocus::Other);
    assert_eq!(w.ctl.suggest_typed(&typed), HintOutcome::Hide);
    w.ctl.set_own_focus(OwnFocus::Elsewhere);
    let mut elevated = outlook();
    elevated.elevated = true;
    w.targets.set(Some(elevated));
    assert_eq!(w.ctl.suggest_typed(&typed), HintOutcome::Hide);
    w.targets.set(Some(outlook()));
    w.ctl.update_settings(|s| s.suggest_triggers = false);
    assert_eq!(w.ctl.suggest_typed(&typed), HintOutcome::Hide);
}

#[test]
fn sensitive_items_are_never_suggested() {
    let (mut w, typing) = suggest_world(";two");
    let typed = suggestion(&w, ";two", 2, false);
    let id = w.ids[1];
    make_sensitive(&mut w, id);
    assert_eq!(w.ctl.suggest_typed(&typed), HintOutcome::Hide);
    assert_eq!(w.ctl.accept_suggested(&typed), TypedOutcome::Skipped);
    // And it is not among the candidates the worker matches prefixes against.
    let _ = w.ctl.refresh_panel();
    w.ctl.update_settings(|s| s.suggest_triggers = false);
    w.ctl.update_settings(|s| s.suggest_triggers = true);
    assert_eq!(typing.candidates(), Vec::new());
}

#[test]
fn the_ui_thread_arms_the_hint_flag_only_for_a_hint_it_shows() {
    let (mut w, typing) = suggest_world(";two");
    assert_eq!(
        typing.hint_up_history(),
        Vec::<u64>::new(),
        "nothing armed by itself"
    );
    w.ctl.hint_up(3);
    w.ctl.hint_down(3);
    w.ctl.hint_down(9);
    assert_eq!(typing.hint_up_history(), vec![3]);
    assert_eq!(typing.hint_history(), vec![3, 9]);
}

#[test]
fn a_skipped_expansion_is_reported_back_so_the_next_trigger_gets_its_boundary() {
    let mut w = typing_world(1, ";two");
    let typing = crate::host::FakeTyping::default();
    w.ctl.set_typing(Box::new(typing.clone()));
    let fired = typed(&w, ";two");
    // A Snipdeck window is in use: nothing is typed.
    w.ctl.set_own_focus(OwnFocus::Other);
    let out = w
        .ctl
        .expand_typed(&Typed::new(fired.clone(), false, || true));
    assert_eq!(out, TypedOutcome::Skipped);
    assert_eq!(typing.not_expanded_history(), vec![fired.clone()]);
    // An expansion that goes out is not reported.
    w.ctl.set_own_focus(OwnFocus::Elsewhere);
    let out = w.ctl.expand_typed(&Typed::new(fired, false, || true));
    assert!(matches!(out, TypedOutcome::Expanded(_)));
    assert_eq!(typing.not_expanded_history().len(), 1);
}

#[test]
fn a_window_that_is_no_longer_in_front_stops_an_expansion_and_a_hint() {
    let mut w = typing_world(1, ";two");
    let fired = typed(&w, ";two");
    let front = std::sync::Arc::new(std::sync::atomic::AtomicIsize::new(5));
    let seen = std::sync::Arc::clone(&front);
    let at_fire: crate::typing_worker::Foreground =
        std::sync::Arc::new(move || seen.load(std::sync::atomic::Ordering::SeqCst));
    let typed_in = |fired: Fired| Typed::new(fired, false, || true).in_window(5, at_fire.clone());
    // Another window (same app, a second Notepad) came to the front after the trigger.
    front.store(6, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        w.ctl.expand_typed(&typed_in(fired.clone())),
        TypedOutcome::Skipped
    );
    assert!(backspaces_sent(&mut w).is_empty(), "nothing was typed");
    front.store(5, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        w.ctl.expand_typed(&typed_in(fired)),
        TypedOutcome::Expanded(_)
    ));
}

fn tab_batch() -> Vec<KeyEvent> {
    [true, false]
        .map(|down| KeyEvent {
            key: snipdeck_platform::keys::Key::Tab,
            down,
        })
        .to_vec()
}

#[test]
fn a_swallowed_tab_that_cannot_insert_is_given_back_exactly_once() {
    let (mut w, _typing) = suggest_world(";two");
    w.ctl.update_settings(|s| s.suggest_triggers = true);
    let typed = suggestion(&w, ";two", 2, false);
    // A Snipdeck window is in use: the insertion is skipped, the Tab must not be lost.
    w.ctl.set_own_focus(OwnFocus::Other);
    assert_eq!(w.ctl.accept_hinted(&typed, true), TypedOutcome::Skipped);
    assert_eq!(backspaces_sent(&mut w), vec![tab_batch()]);
}

#[test]
fn a_swallowed_tab_given_back_is_a_plain_tab_whatever_is_held() {
    use snipdeck_platform::keys::{Modifier, Modifiers};
    let (mut w, _typing) = suggest_world(";two");
    let typed = suggestion(&w, ";two", 2, false);
    // Ctrl went down between the Tab and its replay: Ctrl+Tab would switch the target's tab.
    let held = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    w.ctl.services.keyboard.held = held;
    assert_eq!(w.ctl.accept_hinted(&typed, false), TypedOutcome::Skipped);
    let sent = backspaces_sent(&mut w);
    assert_eq!(
        sent,
        vec![snipdeck_platform::keys::unmodified(held, tab_batch())]
    );
    assert!(sent[0].len() > 2, "Ctrl is let go first");
}

#[test]
fn a_swallowed_tab_does_not_end_alt_tab() {
    use snipdeck_platform::keys::Modifiers;
    let (mut w, _typing) = suggest_world(";two");
    let typed = suggestion(&w, ";two", 2, false);
    w.ctl.services.keyboard.held = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    assert_eq!(w.ctl.accept_hinted(&typed, false), TypedOutcome::Skipped);
    assert_eq!(backspaces_sent(&mut w), Vec::<Vec<KeyEvent>>::new());
}

#[test]
fn a_swallowed_tab_is_not_given_to_another_window() {
    let (mut w, _typing) = suggest_world(";two");
    let typed = suggestion(&w, ";two", 2, false).in_window(5, std::sync::Arc::new(|| 6));
    assert_eq!(w.ctl.accept_hinted(&typed, false), TypedOutcome::Skipped);
    assert_eq!(backspaces_sent(&mut w), Vec::<Vec<KeyEvent>>::new());
}

#[test]
fn a_swallowed_tab_for_a_hint_not_on_screen_is_given_back_exactly_once() {
    let (mut w, _typing) = suggest_world(";two");
    let typed = suggestion(&w, ";two", 2, false);
    assert_eq!(w.ctl.accept_hinted(&typed, false), TypedOutcome::Skipped);
    assert_eq!(backspaces_sent(&mut w), vec![tab_batch()]);
}

#[test]
fn a_tab_that_inserts_is_not_given_back() {
    let (mut w, _typing) = suggest_world(";two");
    let typed = suggestion(&w, ";two", 2, false);
    let out = w.ctl.accept_hinted(&typed, true);
    assert!(matches!(out, TypedOutcome::Expanded(_)));
    assert!(
        !backspaces_sent(&mut w).contains(&tab_batch()),
        "no Tab after an insertion"
    );
}

#[test]
fn a_hint_from_another_worker_generation_is_stale() {
    let (w, typing) = suggest_world(";two");
    typing.set_generation(3);
    assert!(!w.ctl.hint_is_stale(3 << 32 | 1));
    assert!(w.ctl.hint_is_stale(2 << 32 | 1), "an older worker");
    assert!(
        w.ctl.hint_is_stale(4 << 32 | 1),
        "a newer one is not the running one either"
    );
}

#[test]
fn quitting_deletes_the_files_a_sensitive_files_item_left_in_the_temp_folder() {
    let mut w = world();
    let id = w.ids[0];
    // An ordinary item pasted leaves nothing to forget.
    w.ctl.activate_row(0, UseMode::Paste);
    w.ctl.clear_pending_clipboard_now();
    assert_eq!(w.ctl.services.clipboard.pasted_files_forgotten, 0);
    // A sensitive Files item pasted does; the quit asks for them to go, once.
    let mut item = w.ctl.store.item(id).expect("item");
    item.sensitive = true;
    item.kind = snipdeck_core::ItemKind::File;
    item.preview.clear();
    w.ctl.store.update_item(&item, None).expect("update");
    w.ctl.activate_row(0, UseMode::Paste);
    w.ctl.clear_pending_clipboard_now();
    assert_eq!(w.ctl.services.clipboard.pasted_files_forgotten, 1);
    w.ctl.clear_pending_clipboard_now();
    assert_eq!(w.ctl.services.clipboard.pasted_files_forgotten, 1, "once");
    assert_eq!(
        w.ctl.services.clipboard.pasted_files_forgotten_waited, 1,
        "the quit waits for the deletion"
    );
}

#[test]
fn a_quit_after_the_timer_deleted_the_paste_files_waits_for_that_deletion() {
    let mut w = world();
    let id = w.ids[0];
    let mut item = w.ctl.store.item(id).expect("item");
    item.sensitive = true;
    item.kind = snipdeck_core::ItemKind::File;
    item.preview.clear();
    w.ctl.store.update_item(&item, None).expect("update");
    w.ctl.activate_row(0, UseMode::Paste);
    w.ctl.drain_paste();
    // The timer starts the background deletion, and no files are listed any more.
    w.clock.set(at("2026-10-17T10:30:30Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(w.ctl.services.clipboard.pasted_files_forgotten, 1);
    assert_eq!(w.ctl.services.clipboard.pasted_files_forgotten_waited, 0);
    // The quit still joins it: the process would end under a deletion in flight.
    w.ctl.clear_pending_clipboard_now();
    assert_eq!(w.ctl.services.clipboard.pasted_files_forgotten_waited, 1);
    w.ctl.clear_pending_clipboard_now();
    assert_eq!(
        w.ctl.services.clipboard.pasted_files_forgotten_waited, 1,
        "once"
    );
}

#[test]
fn a_sensitive_files_paste_deletes_its_temp_files_on_the_clear_timer_without_a_lock() {
    let mut w = world();
    let id = w.ids[0];
    let mut item = w.ctl.store.item(id).expect("item");
    item.sensitive = true;
    item.kind = snipdeck_core::ItemKind::File;
    item.preview.clear();
    w.ctl.store.update_item(&item, None).expect("update");
    w.ctl.activate_row(0, UseMode::Paste);
    // The timer the host arms covers the files even though the clipboard needs no clear.
    w.ctl.drain_paste();
    assert_eq!(w.ctl.clipboard_clear_wait(), Some(Duration::from_secs(30)));
    w.clock.set(at("2026-10-17T10:30:29Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(
        w.ctl.services.clipboard.pasted_files_forgotten, 0,
        "not yet"
    );
    w.clock.set(at("2026-10-17T10:30:30Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(w.ctl.services.clipboard.pasted_files_forgotten, 1);
    assert_eq!(
        w.ctl.services.clipboard.pasted_files_forgotten_waited, 0,
        "the timer's deletion runs in the background"
    );
    assert_eq!(w.ctl.clipboard_clear_wait(), None, "no timer left");
}

/// Makes the first item a sensitive Files item.
fn make_sensitive_files(w: &mut World) {
    let mut item = w.ctl.store.item(w.ids[0]).expect("item");
    item.sensitive = true;
    item.kind = snipdeck_core::ItemKind::File;
    item.preview.clear();
    w.ctl.store.update_item(&item, None).expect("update");
}

#[test]
fn a_called_off_sensitive_files_paste_still_deletes_its_temp_files_on_the_timer() {
    use crate::controller::use_ctl::Erasing;
    let mut w = world();
    let id = w.ids[0];
    make_sensitive_files(&mut w);
    // The user typed on after the trigger: the paste is called off after the files were written.
    let stale = || false;
    let result = w.ctl.run_use_erasing(
        id,
        UseMode::Paste,
        std::collections::BTreeMap::new(),
        None,
        Some(Erasing {
            chars: 2,
            mark: None,
            app: Some("OUTLOOK.EXE".into()),
            window: 0,
            fresh: Some(&stale),
            retype: Retype::default(),
        }),
    );
    assert_eq!(result, UseResult::Cancelled);
    assert_eq!(w.ctl.clipboard_clear_wait(), Some(Duration::from_secs(30)));
    w.clock.set(at("2026-10-17T10:30:30Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(w.ctl.services.clipboard.pasted_files_forgotten, 1);
}

#[test]
fn a_sensitive_files_paste_that_is_not_confirmed_still_deletes_its_temp_files() {
    let mut w = world();
    make_sensitive_files(&mut w);
    w.ctl.services.clipboard.never_confirm = true;
    assert_eq!(w.ctl.activate_row(0, UseMode::Paste), UseResult::Failed);
    w.clock.set(at("2026-10-17T10:30:30Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(w.ctl.services.clipboard.pasted_files_forgotten, 1);
}

#[test]
fn a_later_use_does_not_postpone_the_temp_file_delete() {
    let mut w = world();
    make_sensitive_files(&mut w);
    w.ctl.activate_row(0, UseMode::Paste);
    w.ctl.drain_paste();
    assert_eq!(w.ctl.clipboard_clear_wait(), Some(Duration::from_secs(30)));
    w.clock.set(at("2026-10-17T10:30:20Z"));
    w.ctl.activate_row(0, UseMode::Paste);
    assert_eq!(
        w.ctl.clipboard_clear_wait(),
        Some(Duration::from_secs(10)),
        "still due 30 s after the first paste"
    );
    w.clock.set(at("2026-10-17T10:30:30Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(w.ctl.services.clipboard.pasted_files_forgotten, 1);
}

#[test]
fn a_second_copy_of_a_sensitive_files_item_keeps_its_files_until_its_own_clear() {
    let mut w = world();
    make_sensitive_files(&mut w);
    w.ctl.activate_row(0, UseMode::Copy);
    w.clock.set(at("2026-10-17T10:30:29Z"));
    w.ctl.activate_row(0, UseMode::Copy);
    w.clock.set(at("2026-10-17T10:30:30Z"));
    w.ctl.clear_clipboard_if_due();
    let clipboard = &w.ctl.services.clipboard;
    assert_eq!(clipboard.pasted_files_made, 2);
    assert_eq!(
        clipboard.pasted_files_gone, 1,
        "the files of the second copy are still on the clipboard"
    );
    assert_eq!(w.ctl.clipboard_clear_wait(), Some(Duration::from_secs(29)));
    w.clock.set(at("2026-10-17T10:30:59Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(w.ctl.services.clipboard.pasted_files_gone, 2);
    assert_eq!(w.ctl.clipboard_clear_wait(), None);
}

#[test]
fn the_lock_and_the_quit_delete_the_files_of_every_sensitive_copy() {
    let mut w = world();
    make_sensitive_files(&mut w);
    w.ctl.activate_row(0, UseMode::Copy);
    w.clock.set(at("2026-10-17T10:30:20Z"));
    w.ctl.activate_row(0, UseMode::Copy);
    w.ctl.clear_pending_clipboard_now();
    assert_eq!(w.ctl.services.clipboard.pasted_files_gone, 2);
    assert_eq!(w.ctl.clipboard_clear_wait(), None);
}

/// A world where a sensitive item was copied at 10:30:00 (cleared at 10:30:30); `image` leaves
/// an item with no text on the clipboard, which only the sequence number can find again.
fn world_with_a_secret_copied(image: bool) -> World {
    use snipdeck_platform::payload::{Data, Payload};
    let mut w = world();
    let secret = w.ids[0];
    make_sensitive(&mut w, secret);
    w.ctl.activate_row(0, UseMode::Copy);
    if image {
        let clipboard = &mut w.ctl.services.clipboard;
        clipboard.written = vec![Payload::new(vec![Data::Png(vec![1, 2, 3])]).expect("payload")];
    }
    w
}

/// The time the secret of [`world_with_a_secret_copied`] goes, and a little later.
fn clear_after(w: &mut World, time: &str) {
    w.clock.set(at(time));
    w.ctl.clear_clipboard_if_due();
}

#[test]
fn a_secret_a_paste_put_back_is_cleared_at_its_time() {
    for image in [false, true] {
        let mut w = world_with_a_secret_copied(image);
        for _ in 0..2 {
            w.ctl.activate_row(1, UseMode::Paste);
            w.ctl.drain_paste();
        }
        assert!(w.ctl.services.clipboard.current().is_some(), "it is back");
        clear_after(&mut w, "2026-10-17T10:30:30Z");
        assert!(
            w.ctl.services.clipboard.current().is_none(),
            "image: {image}"
        );
        assert_eq!(w.ctl.clipboard_clear_wait(), None);
    }
}

#[test]
fn a_clear_that_falls_due_during_a_paste_waits_for_the_clipboard_to_come_back() {
    for image in [false, true] {
        let mut w = world_with_a_secret_copied(image);
        w.ctl.activate_row(1, UseMode::Paste);
        assert!(w.ctl.paste_pending());
        // Longer than all the tries at a busy clipboard take: waiting uses up none of them.
        for tenths in 0..=9 {
            clear_after(&mut w, &format!("2026-10-17T10:30:3{tenths}Z"));
        }
        assert!(
            w.ctl.clipboard_clear_wait().expect("still armed") > Duration::ZERO,
            "the timer does not spin"
        );
        w.ctl.drain_paste();
        clear_after(&mut w, "2026-10-17T10:30:40Z");
        assert!(
            w.ctl.services.clipboard.current().is_none(),
            "image: {image}"
        );
        assert_eq!(w.ctl.clipboard_clear_wait(), None);
    }
}

#[test]
fn a_clear_that_falls_due_during_a_grab_waits_for_the_clipboard_to_come_back() {
    for image in [false, true] {
        let mut w = world_with_a_secret_copied(image);
        w.ctl.services.clipboard.copy_arrives = Some((2, "chosen words".into()));
        w.ctl.on_hotkey(HotkeyAction::Capture);
        clear_after(&mut w, "2026-10-17T10:30:30Z");
        w.ctl.drain_paste();
        clear_after(&mut w, "2026-10-17T10:30:31Z");
        assert!(
            w.ctl.services.clipboard.current().is_none(),
            "image: {image}"
        );
    }
}

#[test]
fn what_the_user_copied_during_a_paste_is_not_cleared_for_the_secret_before_it() {
    use snipdeck_platform::payload::{Data, Payload};
    let mut w = world_with_a_secret_copied(true);
    w.ctl.activate_row(1, UseMode::Paste);
    // The user copies a picture before the restore, which then leaves the clipboard alone.
    let clipboard = &mut w.ctl.services.clipboard;
    clipboard
        .written
        .push(Payload::new(vec![Data::Png(vec![9])]).expect("payload"));
    clipboard.sequence += 1;
    clipboard.restore_result = Some(Ok(false));
    w.ctl.drain_paste();
    clear_after(&mut w, "2026-10-17T10:30:31Z");
    assert!(
        w.ctl.services.clipboard.current().is_some(),
        "the user's picture stays"
    );
}

#[test]
fn quitting_during_a_paste_clears_the_secret_that_comes_back() {
    for image in [false, true] {
        let mut w = world_with_a_secret_copied(image);
        w.ctl.activate_row(1, UseMode::Paste);
        w.ctl.clear_pending_clipboard_now();
        assert!(
            w.ctl.services.clipboard.current().is_none(),
            "image: {image}"
        );
    }
}

#[test]
fn a_paste_returns_at_once_and_its_tail_finishes_on_the_tick() {
    use snipdeck_platform::pipeline::RESTORE_DELAY;
    let mut w = world();
    let result = w.ctl.activate_row(1, UseMode::Paste);
    assert_eq!(result, UseResult::Done(UseOutcome::Pasted));
    assert!(w.ctl.paste_pending(), "the key is out, the tail waits");
    assert_eq!(uses(&w, w.ids[1]), 0, "not counted before it ends");
    assert!(
        matches!(
            w.ctl.view().toast.expect("toast").message,
            ToastMessage::Pasted { .. }
        ),
        "the toast goes up when the key is out (blind test 3 H1); a failed restore replaces it at the end"
    );
    // Ticks without the time passing change nothing and never sleep.
    let slept = w.ctl.services().timing.slept.clone();
    w.ctl.paste_tick();
    assert!(w.ctl.paste_pending());
    assert_eq!(w.ctl.services().timing.slept, slept, "a tick never sleeps");
    // The Target has the restore delay to read the item; only then does a tick restore the
    // clipboard and finish.
    w.ctl.services.timing.now += RESTORE_DELAY.saturating_sub(std::time::Duration::from_millis(1));
    w.ctl.paste_tick();
    assert!(w.ctl.paste_pending(), "still reading");
    w.ctl.services.timing.now += std::time::Duration::from_millis(1);
    w.ctl.paste_tick();
    assert!(!w.ctl.paste_pending());
    assert_eq!(uses(&w, w.ids[1]), 1);
    assert!(matches!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::Pasted { .. }
    ));
}

#[test]
fn the_next_use_finishes_an_earlier_tail_first() {
    let mut w = world();
    w.ctl.activate_row(0, UseMode::Paste);
    assert!(w.ctl.paste_pending());
    w.ctl.activate_row(1, UseMode::Paste);
    w.ctl.drain_paste();
    // The first paste ended (counted, restored) before the second one wrote anything.
    assert_eq!(uses(&w, w.ids[0]), 1);
    let log = w.ctl.services().clipboard.log.clone();
    let first_restore = log
        .iter()
        .position(|l| l.starts_with("restore"))
        .expect("restore");
    let second_write = log
        .iter()
        .rposition(|l| l.starts_with("transient"))
        .expect("write");
    assert!(first_restore < second_write, "{log:?}");
    assert_eq!(uses(&w, w.ids[1]), 1);
    assert!(!w.ctl.paste_pending());
}

// Audit 5 perf 4: a second use inside the first paste's restore window used to sleep on the UI
// thread until it ended. It is queued now and starts on the tick that ends the first paste.
#[test]
fn a_use_inside_the_restore_window_is_queued_and_starts_when_the_first_paste_ends() {
    use snipdeck_platform::pipeline::RESTORE_DELAY;
    let mut w = world();
    w.ctl.activate_row(0, UseMode::Paste);
    assert!(w.ctl.paste_pending());
    let slept = w.ctl.services().timing.slept.clone();
    assert_eq!(
        w.ctl.activate_row(1, UseMode::Paste),
        UseResult::Queued(UseMode::Paste)
    );
    assert_eq!(
        w.ctl.services().timing.slept,
        slept,
        "the UI thread did not sleep"
    );
    assert_eq!(w.ctl.services().clipboard.written.len(), 1, "one write");
    assert_eq!(uses(&w, w.ids[0]), 0);
    assert!(w.ctl.paste_pending());
    // The tick that ends the first paste starts the second.
    w.ctl.services.timing.now += RESTORE_DELAY;
    w.ctl.paste_tick();
    assert_eq!(uses(&w, w.ids[0]), 1);
    assert!(
        w.ctl.paste_pending(),
        "the second paste waits for its target"
    );
    let texts: Vec<_> = w
        .ctl
        .services()
        .clipboard
        .written
        .iter()
        .map(|p| p.data()[0].clone())
        .collect();
    assert_eq!(texts.len(), 2, "both went out, in order: {texts:?}");
    w.ctl.services.timing.now += RESTORE_DELAY;
    w.ctl.paste_tick();
    assert_eq!(uses(&w, w.ids[1]), 1);
    assert!(!w.ctl.paste_pending());
}

// An item trashed while its use waited is not pasted when the wait ends.
#[test]
fn a_queued_use_of_an_item_deleted_meanwhile_is_dropped() {
    let mut w = world();
    w.ctl.activate_row(0, UseMode::Paste);
    assert_eq!(
        w.ctl.activate_row(1, UseMode::Paste),
        UseResult::Queued(UseMode::Paste)
    );
    w.ctl
        .store
        .trash(snipdeck_store::Trashable::Item(w.ids[1]), w.clock.now())
        .expect("trash");
    w.ctl.drain_paste();
    assert_eq!(uses(&w, w.ids[0]), 1);
    assert!(!w.ctl.paste_pending());
    // Run, it would have said the item is gone.
    assert!(
        w.ctl
            .view()
            .toast
            .is_none_or(|t| t.kind != ToastKind::Danger),
        "no error for a use that was dropped"
    );
}

// Only one use waits: a third inside the window waits out the others as before, never lost.
#[test]
fn a_third_use_inside_the_window_waits_instead_of_being_lost() {
    let mut w = world();
    w.ctl.activate_row(0, UseMode::Paste);
    assert_eq!(
        w.ctl.activate_row(1, UseMode::Paste),
        UseResult::Queued(UseMode::Paste)
    );
    assert_eq!(
        w.ctl.activate_row(2, UseMode::Paste),
        UseResult::Done(UseOutcome::Pasted)
    );
    w.ctl.drain_paste();
    assert_eq!(
        [uses(&w, w.ids[0]), uses(&w, w.ids[1]), uses(&w, w.ids[2])],
        [1, 1, 1]
    );
}

// Blind test 3 H1: the toast named the previous paste, and the first paste got none, because it
// waited for the Target to take the data.
#[test]
fn the_toast_names_the_paste_that_just_went_out_not_the_one_before() {
    let mut w = world();
    w.ctl.activate_row(0, UseMode::Paste);
    assert!(
        w.ctl.paste_pending(),
        "the restore delay has not passed yet"
    );
    let first = w.ctl.view().toast.expect("a toast for the first paste");
    let ToastMessage::Pasted { item, .. } = first.message else {
        panic!("{:?}", first.message)
    };
    assert_eq!(item, w.ctl.store().item(w.ids[0]).expect("item").title);
}

// Blind test 3 H3: an unpinned Panel hides after a paste, and the toast must still be up
// (the floating toast window shows it once the Panel is gone).
#[test]
fn an_unpinned_paste_hides_the_panel_and_the_toast_is_still_up() {
    let mut w = world();
    w.ctl.update_settings(|s| s.panel_hide_after_use = true);
    super::tray::with_tray(&mut w);
    w.ctl.set_on_top(false);
    w.ctl.on_hotkey(HotkeyAction::TogglePanel);
    w.ctl.on_hotkey(HotkeyAction::TogglePanel);
    assert!(w.ctl.visible());
    let used = w.ctl.activate_row(0, UseMode::Paste);
    assert_eq!(w.ctl.after_use(&used), [Effect::HidePanel]);
    assert!(!w.ctl.visible());
    let toast = w.ctl.view().toast.expect("the toast outlives the Panel");
    assert!(matches!(toast.message, ToastMessage::Pasted { .. }));
}

#[test]
fn a_skipped_trigger_records_its_reason_for_troubleshoot() {
    use crate::controller::SkipReason;
    let mut w = typing_world(1, ";two");
    assert_eq!(w.ctl.last_skipped_trigger(), None, "nothing skipped yet");
    let fired = typed(&w, ";two");
    w.ctl
        .expand_typed(&Typed::new(fired.clone(), true, || true));
    assert_eq!(
        w.ctl.last_skipped_trigger(),
        Some(SkipReason::PasswordField)
    );
    w.ctl.set_own_focus(OwnFocus::Other);
    w.ctl
        .expand_typed(&Typed::new(fired.clone(), false, || true));
    assert_eq!(
        w.ctl.last_skipped_trigger(),
        Some(SkipReason::SnipdeckWindow)
    );
    w.ctl.set_own_focus(OwnFocus::Elsewhere);
    w.ctl
        .expand_typed(&Typed::new(fired.clone(), false, || false));
    assert_eq!(w.ctl.last_skipped_trigger(), Some(SkipReason::KeyTyped));
    let id = w.ids[1];
    make_sensitive(&mut w, id);
    w.ctl.expand_typed(&Typed::new(fired, false, || true));
    assert_eq!(w.ctl.last_skipped_trigger(), Some(SkipReason::ItemChanged));
}

#[test]
fn a_feature_that_is_off_explains_nothing() {
    let mut w = typing_world(1, ";two");
    w.ctl.update_settings(|s| s.expand_triggers = false);
    let fired = typed(&w, ";two");
    w.ctl.expand_typed(&Typed::new(fired, false, || true));
    assert_eq!(w.ctl.last_skipped_trigger(), None);
}

#[test]
fn quitting_settles_a_paste_still_waiting_for_its_target() {
    let mut w = world();
    w.ctl.activate_row(1, UseMode::Paste);
    assert!(w.ctl.paste_pending(), "the key is out, the tail waits");
    w.ctl.clear_pending_clipboard_now();
    assert!(!w.ctl.paste_pending(), "the quit ran the paste to its end");
    assert_eq!(uses(&w, w.ids[1]), 1);
}

#[test]
fn locking_settles_a_paste_still_waiting_for_its_target() {
    let mut w = world();
    w.ctl.lock.set = true;
    w.ctl.activate_row(1, UseMode::Paste);
    assert!(w.ctl.paste_pending());
    w.ctl.lock_now();
    assert!(
        !w.ctl.paste_pending(),
        "the clipboard is put back before the key goes"
    );
    assert_eq!(uses(&w, w.ids[1]), 1);
}

#[test]
fn a_paste_that_starts_asks_the_host_to_poll_it_wherever_it_started() {
    let mut w = world();
    let asked = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    let seen = std::rc::Rc::clone(&asked);
    w.ctl
        .set_on_paste_waiting(std::rc::Rc::new(move || seen.set(seen.get() + 1)));
    w.ctl.activate_row(1, UseMode::Paste);
    assert_eq!(asked.get(), 1, "asked once, when the paste began waiting");
    // A copy waits for nothing.
    w.ctl.drain_paste();
    w.ctl.activate_row(1, UseMode::Copy);
    assert_eq!(asked.get(), 1);
    // The Picker's path starts a paste too.
    w.ctl.drain_paste();
    let id = w.ids[0];
    w.ctl.use_item(id, UseMode::Paste);
    assert_eq!(asked.get(), 2);
}

// Windows 11's Notepad loses one of several Backspaces that arrive together (measured 2026-12-26): the first
// character of a typed code stayed in front of the item. A selection deleted with one Backspace is never lost.
#[test]
fn in_notepad_the_code_and_the_expansion_are_selected_and_deleted() {
    let mut w = typing_world(1, ";two");
    let mut notepad = outlook();
    notepad.app = "Notepad.exe".into();
    w.targets.set(Some(notepad));
    let fired = typed(&w, ";two");
    w.ctl
        .expand_typed(&Typed::new(fired.clone(), false, || true));
    let select = |chars| {
        snipdeck_platform::keys::Erase {
            chars,
            select: true,
            mark: None,
        }
        .events(false)
    };
    assert_eq!(backspaces_sent(&mut w)[0], select(4), "the code");
    w.ctl.drain_paste();
    w.ctl.services_mut().keyboard.sent.clear();
    assert!(w.ctl.undo_expansion(&Typed::new(fired, false, || true)));
    assert_eq!(backspaces_sent(&mut w)[0], select(5), "\"second\" less one");
}

// On a slow machine Notepad loses keys whatever is done (a paste in six, measured 2026-12-26): its text box is asked to
// replace the code, and the expansion on an undo, itself.
#[test]
fn notepads_own_box_replaces_the_code_and_the_expansion() {
    let mut w = typing_world(1, ";two");
    let mut notepad = outlook();
    notepad.app = "Notepad.exe".into();
    w.targets.set(Some(notepad));
    w.ctl.services_mut().keyboard.replaced = Replaced::Yes;
    let mut fired = typed(&w, ";two");
    fired.delimiter = Some(' ');
    w.ctl
        .expand_typed(&Typed::new(fired.clone(), false, || true));
    w.ctl.drain_paste();
    assert!(w.ctl.undo_expansion(&Typed::new(fired, false, || true)));
    w.ctl.drain_paste();
    let keyboard = &w.ctl.services_mut().keyboard;
    let mark = |text| TextMark::of(text).expect("a mark");
    assert_eq!(
        keyboard.replacements,
        [
            (mark(";two "), "second ".to_owned()),
            (mark("second"), ";two".to_owned()),
        ]
    );
    assert_eq!(keyboard.sent, [] as [Vec<KeyEvent>; 0]);
}

#[test]
fn an_expansion_that_runs_right_to_left_is_taken_back_with_backspaces_in_notepad() {
    let mut w = typing_world(1, ";two");
    let hebrew = Format::Text(Content::Inline(
        Inline::new("\u{5e9}\u{5dc}\u{5d5}\u{5dd} abc".as_bytes().to_vec()).expect("inline"),
    ));
    let item = w.ctl.store.item(w.ids[1]).expect("item");
    w.ctl
        .store
        .update_item(&item, Some(&Formats::new(vec![hebrew]).expect("formats")))
        .expect("update");
    let mut notepad = outlook();
    notepad.app = "notepad.exe".into();
    w.targets.set(Some(notepad));
    let fired = typed(&w, ";two");
    w.ctl
        .expand_typed(&Typed::new(fired.clone(), false, || true));
    w.ctl.drain_paste();
    w.ctl.services_mut().keyboard.sent.clear();
    assert!(w.ctl.undo_expansion(&Typed::new(fired, false, || true)));
    assert_eq!(
        backspaces_sent(&mut w)[0],
        snipdeck_platform::keys::backspaces(7)
    );
}

#[test]
fn backspace_right_after_an_expansion_types_the_code_back() {
    let mut w = typing_world(1, ";two");
    w.clock.set(at("2026-10-17T10:30:00Z"));
    let fired = typed(&w, ";two");
    w.ctl
        .expand_typed(&Typed::new(fired.clone(), false, || true));
    w.ctl.drain_paste();
    w.ctl.services_mut().keyboard.sent.clear();
    w.ctl.services_mut().clipboard.written.clear();
    w.clock.set(at("2026-10-17T10:30:05Z"));
    assert!(
        w.ctl
            .undo_expansion(&Typed::new(fired.clone(), false, || true))
    );
    let sent = backspaces_sent(&mut w);
    assert_eq!(sent.len(), 2, "erase, then paste");
    // "second" is 6 characters; the user's own Backspace took one.
    assert_eq!(sent[0], snipdeck_platform::keys::backspaces(5));
    assert_eq!(
        w.ctl.services().clipboard.written[0].data(),
        [Data::Text(";two".into())],
        "the code comes back"
    );
    // Once only.
    assert!(!w.ctl.undo_expansion(&Typed::new(fired, false, || true)));
}

#[test]
fn an_undo_that_erased_but_could_not_type_the_code_says_so() {
    let mut w = typing_world(1, ";two");
    w.clock.set(at("2026-10-17T10:30:00Z"));
    let fired = typed(&w, ";two");
    w.ctl
        .expand_typed(&Typed::new(fired.clone(), false, || true));
    w.ctl.drain_paste();
    // The Backspaces go out, the paste key does not.
    w.ctl.services_mut().keyboard.sends_left = Some(1);
    assert!(!w.ctl.undo_expansion(&Typed::new(fired, false, || true)));
    assert_eq!(
        w.ctl.view().toast.map(|t| t.message),
        Some(ToastMessage::CopiedPartlySent)
    );
}

#[test]
fn the_undo_is_for_a_fresh_expansion_of_the_same_item_in_the_same_conditions() {
    let undo = |wait: &str, on: bool, password: bool, other: bool| {
        let mut w = typing_world(1, ";two");
        w.clock.set(at("2026-10-17T10:30:00Z"));
        let fired = typed(&w, ";two");
        w.ctl
            .expand_typed(&Typed::new(fired.clone(), false, || true));
        w.ctl.drain_paste();
        w.clock.set(at(wait));
        w.ctl.update_settings(|s| s.expand_triggers = on);
        let mut asked = fired;
        if other {
            asked.item = w.ids[2];
        }
        w.ctl.undo_expansion(&Typed::new(asked, password, || true))
    };
    assert!(undo("2026-10-17T10:30:08Z", true, false, false), "in time");
    assert!(!undo("2026-10-17T10:30:09Z", true, false, false), "late");
    assert!(!undo("2026-10-17T10:30:01Z", false, false, false), "off");
    assert!(!undo("2026-10-17T10:30:01Z", true, true, false), "password");
    assert!(
        !undo("2026-10-17T10:30:01Z", true, false, true),
        "other item"
    );
}

#[test]
fn a_key_since_the_expansion_takes_the_undo_away() {
    let mut w = typing_world(1, ";two");
    let fired = typed(&w, ";two");
    w.ctl
        .expand_typed(&Typed::new(fired.clone(), false, || true));
    w.ctl.drain_paste();
    w.ctl.services_mut().keyboard.sent.clear();
    assert!(!w.ctl.undo_expansion(&Typed::new(fired, false, || false)));
    assert_eq!(backspaces_sent(&mut w), Vec::<Vec<KeyEvent>>::new());
}

#[test]
fn the_undo_of_an_expansion_waits_for_the_paste_still_restoring_the_clipboard() {
    let mut w = typing_world(1, ";two");
    w.clock.set(at("2026-10-17T10:30:00Z"));
    let fired = typed(&w, ";two");
    w.ctl
        .expand_typed(&Typed::new(fired.clone(), false, || true));
    assert!(
        w.ctl.paste_pending(),
        "the expansion's restore is still to come"
    );
    w.clock.set(at("2026-10-17T10:30:05Z"));
    assert!(w.ctl.undo_expansion(&Typed::new(fired, false, || true)));
    assert!(
        super::capture_stack::restore_came_between_two_writes(&w),
        "{:?}",
        w.ctl.services().clipboard.log
    );
}

/// Blind round 7, L5: Details kept "Used: Never" after a paste (a use does not reload the cached library).
#[test]
fn details_counts_a_paste_at_once() {
    let mut w = world_with(
        Some(outlook()),
        Settings {
            main_detail_open: true,
            ..Settings::default()
        },
    );
    w.ctl
        .main_select(0, crate::main_window::SelectMode::Replace);
    let before = w.ctl.main_screen().detail.expect("details");
    assert_eq!((before.use_count, before.last_used.as_str()), (0, ""));
    let _ = w.ctl.main_action(crate::controller::MainAction::Use, 0);
    w.ctl.drain_paste();
    let after = w.ctl.main_screen().detail.expect("details");
    assert_eq!(after.use_count, 1);
    assert!(!after.last_used.is_empty(), "Used: Never");
}
