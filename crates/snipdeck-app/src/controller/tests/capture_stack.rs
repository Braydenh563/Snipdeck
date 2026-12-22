//! Quick capture, stacks and paste next.

use super::*;

#[test]
fn quick_capture_saves_the_clipboard_text_at_the_top_of_the_shown_list() {
    let mut w = build(Opts {
        clipboard: Some("remember the milk"),
        ..Opts::default()
    });
    assert_eq!(w.ctl.on_hotkey(HotkeyAction::Capture), []);
    w.ctl.drain_paste();
    let view = w.ctl.view();
    assert_eq!(view.rows.len(), 5);
    assert_eq!(view.rows[0].title, "remember the milk");
    let toast = view.toast.expect("toast");
    assert_eq!(
        (toast.kind, toast.message),
        (
            ToastKind::Success,
            ToastMessage::Saved {
                list: "Replies".into()
            }
        )
    );
    // The list the Panel shows is the default: switch tabs and capture again.
    w.ctl.select_tab(1);
    w.ctl.on_hotkey(HotkeyAction::Capture);
    w.ctl.drain_paste();
    let view = w.ctl.view();
    assert_eq!(view.rows.len(), 2);
    assert_eq!(view.rows[0].title, "remember the milk");
    assert_eq!(
        view.toast.expect("toast").message,
        ToastMessage::SavedAgain {
            list: "Links".into(),
            was_in: "Replies".into()
        },
        "the same text is already in Replies: saved, and said so"
    );
    // Other text is a plain save.
    w.ctl.services.clipboard.written.push(
        snipdeck_platform::payload::Payload::new(vec![Data::Text("something else".into())])
            .expect("payload"),
    );
    w.ctl.on_hotkey(HotkeyAction::Capture);
    w.ctl.drain_paste();
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::Saved {
            list: "Links".into()
        }
    );
}

#[test]
fn capture_hotkey_keeps_formatting() {
    use snipdeck_core::FormatKind as K;
    let mut w = build(Opts {
        clipboard: Some("some bold text"),
        ..Opts::default()
    });
    w.ctl.services.clipboard.held_html = Some("some <b>bold</b> text".into());
    w.ctl.services.clipboard.held_rtf = Some(b"{\\rtf1 some bold text}".to_vec());
    w.ctl.on_hotkey(HotkeyAction::Capture);
    w.ctl.drain_paste();
    let id = w.ctl.view().rows[0].id;
    let kinds: Vec<K> = w
        .ctl
        .store
        .formats(id)
        .expect("formats")
        .iter()
        .map(snipdeck_core::Format::kind)
        .collect();
    assert_eq!(kinds, [K::Text, K::Html, K::Rtf]);
}

#[test]
fn quick_capture_with_nothing_on_the_clipboard_saves_nothing() {
    let mut w = world();
    w.ctl.on_hotkey(HotkeyAction::Capture);
    w.ctl.drain_paste();
    assert_eq!(w.ctl.view().rows.len(), 4);
    let toast = w.ctl.view().toast.expect("toast");
    assert_eq!(
        (toast.kind, toast.message),
        (ToastKind::Neutral, ToastMessage::NothingToCapture)
    );
}

#[test]
fn quick_capture_leaves_out_a_copy_that_asks_to_be_left_out() {
    let mut w = build(Opts {
        clipboard: Some("hunter2"),
        ..Opts::default()
    });
    w.ctl.services.clipboard.held_excluded = true;
    w.ctl.on_hotkey(HotkeyAction::Capture);
    w.ctl.drain_paste();
    assert_eq!(w.ctl.view().rows.len(), 4);
    let toast = w.ctl.view().toast.expect("toast");
    assert_eq!(
        (toast.kind, toast.message),
        (ToastKind::Neutral, ToastMessage::NothingToCapture)
    );
}

#[test]
fn quick_capture_without_any_list_says_so() {
    let now = at("2026-10-17T09:00:00Z");
    let mut store = Store::open_in_memory().expect("store");
    let board = Board::new(Name::new("Empty").expect("n"), now);
    store.insert_board(&board, Placement::Last).expect("board");
    let mut clipboard = FakeClipboard::default();
    clipboard.written.push(
        snipdeck_platform::payload::Payload::new(vec![Data::Text("x".into())]).expect("payload"),
    );
    let mut ctl = Controller::new(
        store,
        Services {
            clipboard,
            keyboard: FakeKeyboard::default(),
            timing: FakeTiming::default(),
        },
        Box::new(FakeTargets::new(None)),
        Box::new(FixedClock::new(now)),
        Settings::default(),
    )
    .expect("controller");
    ctl.on_hotkey(HotkeyAction::Capture);
    assert_eq!(
        ctl.view().toast.expect("toast").message,
        ToastMessage::NoListToSave
    );
}

#[test]
fn the_palette_paste_next_command_walks_the_stack_like_the_hotkey() {
    use crate::commands::Command;
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[2]);
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.run_command(Command::PasteNext, 0);
    w.ctl.run_command(Command::PasteNext, 0);
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["third", "first"]);
}

#[test]
fn a_marked_stack_is_pasted_in_the_order_it_was_marked_and_then_ends() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[2]);
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.toggle_stack_mark(w.ids[1]);
    w.ctl.toggle_stack_mark(w.ids[1]);
    let stack = w.ctl.view().stack.expect("marks show");
    assert_eq!(
        (
            stack.count,
            stack.running,
            stack.position,
            stack.next_title.as_str()
        ),
        (2, false, 0, "Three"),
        "the marks are the stack: no Start step, the first paste is the third item"
    );

    w.ctl.paste_next();
    let stack = w.ctl.view().stack.expect("running");
    assert_eq!((stack.running, stack.position), (true, 1));
    // The second press comes inside the first paste's restore window: it waits its turn.
    w.ctl.paste_next();
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["third", "first"]);

    assert_eq!(w.ctl.paste_next(), None);
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::PasteNextFinished
    );
    assert_eq!(
        w.ctl.view().stack,
        None,
        "finishing the queue ends the stack"
    );
}

#[test]
fn an_item_trashed_from_the_stack_is_skipped_not_offered_for_ever() {
    let mut w = world();
    for n in 0..3 {
        w.ctl.toggle_stack_mark(w.ids[n]);
    }
    w.ctl.trash_items(&[w.ids[1]]);
    assert_eq!(
        w.ctl.view().stack.expect("stack").count,
        2,
        "the trashed mark leaves the stack"
    );
    w.ctl.paste_next();
    w.ctl.paste_next();
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["first", "third"]);
    assert_eq!(w.ctl.paste_next(), None);
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::PasteNextFinished
    );
}

#[test]
fn an_item_trashed_while_the_stack_runs_keeps_the_position() {
    let mut w = world();
    for n in 0..3 {
        w.ctl.toggle_stack_mark(w.ids[n]);
    }
    w.ctl.paste_next();
    w.ctl.drain_paste();
    // The one pasted and the one next both go.
    w.ctl.trash_items(&[w.ids[0], w.ids[1]]);
    let stack = w.ctl.view().stack.expect("stack");
    assert_eq!((stack.count, stack.position), (1, 0));
    w.ctl.paste_next();
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["first", "third"]);
}

#[test]
fn a_stack_whose_every_item_is_gone_ends() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.trash_items(&[w.ids[0]]);
    assert_eq!(w.ctl.view().stack, None);
}

#[test]
fn an_item_deleted_for_good_is_skipped_by_the_walk_of_a_list() {
    let mut w = world();
    w.ctl.paste_next();
    w.ctl.drain_paste();
    // The next one of the list's run is purged behind the queue's back.
    w.ctl.trash_items(&[w.ids[1]]);
    w.ctl.paste_next();
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["first", "third"]);
}

#[test]
fn ending_a_stack_forgets_the_marks_and_paste_next_goes_back_to_the_list() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[2]);
    w.ctl.end_stack();
    assert_eq!(w.ctl.view().stack, None);
    w.ctl.paste_next();
    assert_eq!(pasted(&w), ["first"]);
}

#[test]
fn with_nothing_marked_paste_next_keeps_walking_the_list() {
    let mut w = world();
    assert_eq!(w.ctl.view().stack, None);
    w.ctl.paste_next();
    w.ctl.paste_next();
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["first", "second"]);
    assert_eq!(w.ctl.view().stack, None, "the list walk shows no stack bar");
}

#[test]
fn marks_are_pasted_before_the_list_and_unmarking_the_last_goes_back_to_it() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[2]);
    w.ctl.paste_next();
    assert_eq!(pasted(&w), ["third"]);
    w.ctl.end_stack();
    w.ctl.toggle_stack_mark(w.ids[1]);
    w.ctl.toggle_stack_mark(w.ids[1]);
    assert_eq!(w.ctl.view().stack, None);
    w.ctl.paste_next();
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["third", "first"]);
}

#[test]
fn marking_more_before_the_first_paste_changes_what_comes_next() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[2]);
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.toggle_stack_mark(w.ids[1]);
    let stack = w.ctl.view().stack.expect("marks");
    assert_eq!(stack.count, 3);
    w.ctl.paste_next();
    w.ctl.paste_next();
    w.ctl.paste_next();
    assert_eq!(pasted(&w), ["third", "first", "second"]);
}

#[test]
fn the_item_menu_marks_and_unmarks_for_the_stack() {
    let mut w = world();
    let id = w.ids[0];
    assert!(
        w.ctl
            .item_menu_entries(id)
            .contains(&ItemMenuEntry::Stack { marked: false })
    );
    w.ctl.toggle_stack_mark(id);
    assert!(
        w.ctl
            .item_menu_entries(id)
            .contains(&ItemMenuEntry::Stack { marked: true })
    );
}

#[test]
fn paste_next_walks_the_shown_list_then_says_it_is_done_and_starts_again() {
    let mut w = world();
    for _ in 0..3 {
        assert_eq!(w.ctl.on_hotkey(HotkeyAction::PasteNext), []);
    }
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["first", "second", "third"]);
    assert_eq!(uses(&w, w.ids[2]), 1);

    // The fourth is a template: the form opens, and answering it moves the run on.
    assert_eq!(w.ctl.paste_next(), Some(UseResult::NeedsAnswers));
    assert!(w.ctl.view().fill.is_some());
    assert_eq!(
        w.ctl.submit_fill(&["Sam".to_owned()]),
        UseResult::Done(UseOutcome::Pasted)
    );
    assert_eq!(pasted(&w).last().map(String::as_str), Some("Hi Sam"));

    assert_eq!(w.ctl.paste_next(), None);
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::PasteNextFinished
    );
    w.ctl.drain_paste();
    assert_eq!(
        w.ctl.paste_next(),
        Some(UseResult::Done(UseOutcome::Pasted))
    );
    assert_eq!(pasted(&w).last().map(String::as_str), Some("first"));
}

#[test]
fn paste_next_prefers_the_pinned_strip_and_reads_the_target_when_pressed() {
    let mut w = build(Opts {
        pinned: vec![1, 4],
        ..Opts::default()
    });
    // The window in front now is not the one the controller last heard about.
    w.targets.set(None);
    w.ctl.on_hotkey(HotkeyAction::PasteNext);
    assert!(
        w.ctl.services().keyboard.sent.is_empty(),
        "no Target now, so it is copied, not pasted"
    );
    w.targets.set(Some(outlook()));
    w.ctl.on_hotkey(HotkeyAction::PasteNext);
    assert_eq!(pasted(&w), ["second", "https://example.com"]);
    assert_eq!(w.ctl.services().keyboard.sent.len(), 1);
    w.ctl.drain_paste();
    assert_eq!(w.ctl.paste_next(), None);
}

#[test]
fn a_clipboard_that_is_busy_fails_the_paste_and_counts_nothing() {
    let mut w = build(Opts {
        clipboard_busy: true,
        ..Opts::default()
    });
    assert_eq!(w.ctl.paste_next(), Some(UseResult::Failed));
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::ClipboardBusy
    );
    assert_eq!(uses(&w, w.ids[0]), 0);
}

#[test]
fn the_panel_menu_paste_stack_row_ends_the_stack() {
    let row = APP_MENU
        .iter()
        .position(|e| *e == AppMenuEntry::PasteStack)
        .expect("in menu");
    let mut w = world();
    assert_eq!(
        w.ctl.view().stack,
        None,
        "nothing marked: the row is disabled"
    );
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.open_app_menu();
    w.ctl.choose_app_menu(row);
    assert_eq!(w.ctl.view().stack, None, "the row ends it");
    assert_eq!(w.ctl.view().app_menu, None, "the menu closes");
}

#[test]
fn marking_after_the_first_paste_says_why_it_is_ignored() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.toggle_stack_mark(w.ids[1]);
    w.ctl.paste_next();
    w.ctl.toggle_stack_mark(w.ids[2]);
    assert_eq!(
        w.ctl.view().toast.map(|t| t.message),
        Some(ToastMessage::StackRunning)
    );
    assert_eq!(w.ctl.view().stack.expect("running").count, 2);
}

fn stack_world(chord: &str) -> World {
    let mut settings = Settings {
        panel_pinned: true,
        ..Settings::new_install()
    };
    settings.hotkeys.paste_next = chord.into();
    world_with(Some(outlook()), settings)
}

#[test]
fn the_stack_bar_carries_the_paste_next_chord_the_user_set() {
    let mut w = stack_world("Ctrl+Shift+U");
    w.ctl.toggle_stack_mark(w.ids[0]);
    let stack = w.ctl.view().stack.expect("marked");
    assert_eq!(
        (stack.chord.as_str(), stack.chord_failed),
        ("Ctrl+Shift+U", false)
    );
    let mut w = stack_world("  Ctrl+Alt+J ");
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.paste_next();
    assert_eq!(
        w.ctl.view().stack.expect("running").chord,
        "Ctrl+Alt+J",
        "the configured chord, trimmed, before and after the first paste"
    );
}

#[test]
fn a_switched_off_paste_next_leaves_the_bar_chord_empty() {
    let mut w = stack_world("");
    w.ctl.toggle_stack_mark(w.ids[0]);
    let stack = w.ctl.view().stack.expect("marked");
    assert_eq!((stack.chord.as_str(), stack.chord_failed), ("", false));
}

#[test]
fn a_paste_next_chord_that_did_not_register_is_flagged_on_the_bar() {
    let mut w = stack_world("Ctrl+Shift+U");
    w.ctl.report_hotkey_problems(&[crate::host::HotkeyProblem {
        action: HotkeyAction::PasteNext,
        chord: "Ctrl+Shift+U".into(),
        failure: crate::host::HotkeyFailure::InUse,
    }]);
    w.ctl.toggle_stack_mark(w.ids[0]);
    let stack = w.ctl.view().stack.expect("marked");
    assert_eq!(
        (stack.chord.as_str(), stack.chord_failed),
        ("Ctrl+Shift+U", true)
    );
    w.ctl.report_hotkey_problems(&[]);
    assert!(!w.ctl.view().stack.expect("marked").chord_failed);
}

#[test]
fn the_first_mark_of_a_session_says_which_key_pastes_the_next_item() {
    let mut w = stack_world("Ctrl+Alt+J");
    let toast = {
        w.ctl.toggle_stack_mark(w.ids[0]);
        w.ctl.view().toast.expect("the hint")
    };
    assert_eq!(
        (toast.kind, toast.message),
        (
            ToastKind::Neutral,
            ToastMessage::StackMarked {
                chord: Some("Ctrl+Alt+J".into())
            }
        )
    );
    let seq = toast.seq;
    w.ctl.toggle_stack_mark(w.ids[1]);
    w.ctl.end_stack();
    w.ctl.toggle_stack_mark(w.ids[1]);
    assert_eq!(
        w.ctl.view().toast.map(|t| t.seq),
        Some(seq),
        "later marks of the session are quiet"
    );
}

#[test]
fn the_first_mark_toast_without_a_chord_points_at_settings() {
    let mut w = stack_world("");
    w.ctl.toggle_stack_mark(w.ids[0]);
    assert_eq!(
        w.ctl.view().toast.map(|t| t.message),
        Some(ToastMessage::StackMarked { chord: None })
    );
}

#[test]
fn the_paste_next_hotkey_pastes_the_marked_head_with_the_panel_hidden() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[2]);
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.hide();
    assert!(!w.ctl.visible(), "the Panel is out of the way");
    w.ctl.on_hotkey(HotkeyAction::PasteNext);
    w.ctl.drain_paste();
    w.ctl.on_hotkey(HotkeyAction::PasteNext);
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["third", "first"]);
    assert_eq!(w.ctl.view().stack.expect("two of two").position, 2);
}

#[test]
fn the_paste_next_hotkey_ignores_an_open_search_when_a_stack_is_marked() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[2]);
    w.ctl.set_query("second");
    w.ctl.on_hotkey(HotkeyAction::PasteNext);
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["third"], "the stack, not the filtered list");
}

#[test]
fn the_paste_next_hotkey_with_nothing_marked_walks_the_list() {
    let mut w = world();
    w.ctl.hide();
    w.ctl.on_hotkey(HotkeyAction::PasteNext);
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["first"]);
    assert_eq!(w.ctl.view().stack, None);
}

#[test]
fn quick_capture_saves_the_selection_and_puts_the_clipboard_back() {
    use snipdeck_platform::keys::Key;
    let mut w = build(Opts {
        clipboard: Some("old clipboard"),
        ..Opts::default()
    });
    w.ctl.services.clipboard.copy_arrives = Some((2, "chosen words".into()));
    w.ctl.on_hotkey(HotkeyAction::Capture);
    w.ctl.drain_paste();
    let view = w.ctl.view();
    assert_eq!(
        view.rows[0].title, "chosen words",
        "the selection, not the clipboard"
    );
    let toast = view.toast.expect("toast");
    assert_eq!(
        (toast.kind, toast.message.clone()),
        (
            ToastKind::Success,
            ToastMessage::Saved {
                list: "Replies".into()
            }
        )
    );
    assert!(toast.undo, "the toast offers Undo");
    let log = &w.ctl.services.clipboard.log;
    assert_eq!(log.first().map(String::as_str), Some("snapshot"));
    assert_eq!(log.last().map(String::as_str), Some("restore_forced"));
    let sent = &w.ctl.services.keyboard.sent;
    assert_eq!(sent.len(), 1);
    assert!(sent[0].iter().any(|e| e.key == Key::C && e.down));
}

#[test]
fn quick_capture_without_a_selection_falls_back_to_the_clipboard() {
    let mut w = build(Opts {
        clipboard: Some("remember the milk"),
        ..Opts::default()
    });
    w.ctl.on_hotkey(HotkeyAction::Capture);
    w.ctl.drain_paste();
    let view = w.ctl.view();
    assert_eq!(view.rows[0].title, "remember the milk");
    let toast = view.toast.expect("toast");
    assert_eq!(
        toast.message,
        ToastMessage::Saved {
            list: "Replies".into()
        }
    );
    assert!(toast.undo);
    assert_eq!(
        w.ctl.services.clipboard.log.last().map(String::as_str),
        Some("restore_forced"),
        "the copy that found nothing still left the clipboard as it was"
    );
}

#[test]
fn a_grab_that_found_nothing_selected_says_it_changed_while_its_grace_goes_on() {
    let mut w = build(Opts {
        clipboard: Some("remember the milk"),
        ..Opts::default()
    });
    w.ctl.on_hotkey(HotkeyAction::Capture);
    let mut changed_at_tick = None;
    for tick in 0..400 {
        if !w.ctl.paste_pending() {
            break;
        }
        let _ = w.ctl.paste_timer_next();
        if w.ctl.take_tick_changed() {
            changed_at_tick = Some((tick, w.ctl.paste_pending()));
            break;
        }
        w.ctl.services.timing.sleep(crate::controller::PASTE_TICK);
    }
    let (_, still_going) = changed_at_tick.expect("the grab's end is reported");
    assert!(
        still_going,
        "the saved note shows now, while the chain waits out its grace"
    );
    assert_eq!(w.ctl.view().rows[0].title, "remember the milk");
}

#[test]
fn quick_capture_with_nothing_selected_or_copied_says_so() {
    let mut w = world();
    w.ctl.on_hotkey(HotkeyAction::Capture);
    w.ctl.drain_paste();
    assert_eq!(w.ctl.view().rows.len(), 4);
    let toast = w.ctl.view().toast.expect("toast");
    assert_eq!(
        (toast.kind, toast.message),
        (ToastKind::Neutral, ToastMessage::NothingToCapture)
    );
}

#[test]
fn quick_capture_does_not_press_copy_in_a_console() {
    let mut w = build(Opts {
        target: Some(Target {
            app: "WindowsTerminal.exe".into(),
            ..outlook()
        }),
        clipboard: Some("kept"),
        ..Opts::default()
    });
    w.ctl.on_hotkey(HotkeyAction::Capture);
    w.ctl.drain_paste();
    assert!(
        w.ctl.services.keyboard.sent.is_empty(),
        "Ctrl+C would interrupt a console"
    );
    assert_eq!(w.ctl.view().rows[0].title, "kept");
}

fn back_steps_the_stack_back_so_the_last_item_is_pasted_again() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.toggle_stack_mark(w.ids[1]);
    w.ctl.toggle_stack_mark(w.ids[2]);
    w.ctl.paste_next();
    w.ctl.paste_next();
    assert_eq!(w.ctl.view().stack.expect("two pasted").position, 2);

    w.ctl.paste_back();
    let stack = w.ctl.view().stack.expect("one pasted");
    assert_eq!((stack.position, stack.next_title.as_str()), (1, "Two"));
    w.ctl.paste_next();
    assert_eq!(
        pasted(&w),
        ["first", "second", "second"],
        "back re-pastes the item pasted last"
    );
    assert_eq!(w.ctl.view().stack.expect("two pasted").position, 2);
}

#[test]
fn back_and_restart_at_the_first_item_say_so_and_change_nothing() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.toggle_stack_mark(w.ids[1]);
    w.ctl.paste_back();
    assert_eq!(
        w.ctl.view().toast.map(|t| t.message),
        Some(ToastMessage::PasteNextAtStart)
    );
    w.ctl.paste_restart();
    assert_eq!(
        w.ctl.view().toast.map(|t| t.message),
        Some(ToastMessage::PasteNextAtStart)
    );
    let stack = w.ctl.view().stack.expect("still marked");
    assert_eq!((stack.count, stack.position), (2, 0));
}

#[test]
fn restart_starts_over_and_lets_the_stack_be_marked_again() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.toggle_stack_mark(w.ids[1]);
    w.ctl.paste_next();
    w.ctl.paste_next();
    w.ctl.paste_restart();
    let stack = w.ctl.view().stack.expect("marks stay");
    assert_eq!(
        (
            stack.count,
            stack.running,
            stack.position,
            stack.next_title.as_str()
        ),
        (2, false, 0, "One")
    );
    w.ctl.toggle_stack_mark(w.ids[2]);
    assert_eq!(
        w.ctl.view().stack.expect("marked again").count,
        3,
        "nothing is pasted any more, so marking works"
    );
    w.ctl.paste_next();
    assert_eq!(pasted(&w), ["first", "second", "first"]);
}

#[test]
fn back_after_the_last_item_pastes_it_again_instead_of_finishing() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.toggle_stack_mark(w.ids[1]);
    w.ctl.paste_next();
    w.ctl.paste_next();
    w.ctl.paste_back();
    w.ctl.paste_next();
    assert_eq!(pasted(&w), ["first", "second", "second"]);
    assert!(w.ctl.view().stack.is_some(), "the stack is still there");
}

#[test]
fn the_back_and_restart_hotkeys_do_the_same_with_the_panel_hidden() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.toggle_stack_mark(w.ids[1]);
    w.ctl.toggle_stack_mark(w.ids[2]);
    w.ctl.hide();
    w.ctl.on_hotkey(HotkeyAction::PasteNext);
    w.ctl.drain_paste();
    w.ctl.on_hotkey(HotkeyAction::PasteNext);
    w.ctl.drain_paste();
    w.ctl.on_hotkey(HotkeyAction::PasteBack);
    assert_eq!(w.ctl.view().stack.expect("stack").position, 1);
    w.ctl.on_hotkey(HotkeyAction::PasteRestart);
    assert_eq!(w.ctl.view().stack.expect("stack").position, 0);
}

#[test]
fn the_bar_carries_the_back_and_restart_chords_when_they_are_set() {
    let mut settings = Settings {
        panel_pinned: true,
        ..Settings::new_install()
    };
    let mut w = world_with(Some(outlook()), settings.clone());
    w.ctl.toggle_stack_mark(w.ids[0]);
    let stack = w.ctl.view().stack.expect("marked");
    assert_eq!(
        (stack.back_chord.as_str(), stack.restart_chord.as_str()),
        ("", ""),
        "both are off on a new install"
    );
    settings.hotkeys.paste_back = " Ctrl+Shift+B ".into();
    settings.hotkeys.paste_restart = "Ctrl+Shift+R".into();
    let mut w = world_with(Some(outlook()), settings);
    w.ctl.toggle_stack_mark(w.ids[0]);
    let stack = w.ctl.view().stack.expect("marked");
    assert_eq!(
        (stack.back_chord.as_str(), stack.restart_chord.as_str()),
        ("Ctrl+Shift+B", "Ctrl+Shift+R")
    );
}

/// Audit 5 M13: the bar's "Paste next" button hid the Panel after every item on a new install.
#[test]
fn the_stack_bars_paste_next_hides_the_panel_only_when_the_walk_is_over() {
    let mut w = world_with(Some(outlook()), Settings::new_install());
    super::tray::with_tray(&mut w);
    w.ctl.visible = true;
    for id in [w.ids[0], w.ids[1], w.ids[2]] {
        w.ctl.toggle_stack_mark(id);
    }
    for _ in 0..2 {
        assert_eq!(
            w.ctl.stack_next_clicked(),
            Vec::new(),
            "the Panel stays while items are left"
        );
        w.ctl.drain_paste();
    }
    let effects = w.ctl.stack_next_clicked();
    w.ctl.drain_paste();
    assert!(
        !effects.is_empty(),
        "the last item of the walk gets the Panel out of the way: {effects:?}"
    );
}

#[test]
fn quick_capture_in_front_of_snipdeck_itself_sends_no_copy_and_saves_the_clipboard() {
    let mut w = build(Opts {
        clipboard: Some("kept"),
        ..Opts::default()
    });
    w.targets.set_own_foreground(true);
    w.ctl.services.clipboard.copy_arrives = Some((2, "chosen words".into()));
    w.ctl.on_hotkey(HotkeyAction::Capture);
    w.ctl.drain_paste();
    assert!(
        w.ctl.services.keyboard.sent.is_empty(),
        "Ctrl+C in Snipdeck's own window would copy nothing"
    );
    assert_eq!(w.ctl.view().rows[0].title, "kept");
}

#[test]
fn quick_capture_while_a_paste_tail_is_pending_saves_what_the_user_had_copied() {
    let mut w = build(Opts {
        clipboard: Some("old clipboard"),
        ..Opts::default()
    });
    w.ctl.use_item(w.ids[0], UseMode::Paste);
    // The paste's own text is still on the clipboard until the tail restores it.
    w.ctl.on_hotkey(HotkeyAction::Capture);
    w.ctl.drain_paste();
    assert_eq!(
        w.ctl.view().rows[0].title,
        "old clipboard",
        "the pasted text is never taken for the user's clipboard"
    );
    assert_eq!(
        w.ctl
            .services
            .clipboard
            .current()
            .map(|p| p.data()[0].clone()),
        Some(Data::Text("old clipboard".into())),
        "and the clipboard ends as the user had it"
    );
}

#[test]
fn quick_capture_leaves_out_a_selection_that_asks_to_be_left_out() {
    let mut w = world();
    w.ctl.services.clipboard.copy_arrives = Some((2, "hunter2".into()));
    w.ctl.services.clipboard.arrival_excluded = true;
    w.ctl.on_hotkey(HotkeyAction::Capture);
    w.ctl.drain_paste();
    assert_eq!(w.ctl.view().rows.len(), 4, "nothing was saved");
    let toast = w.ctl.view().toast.expect("toast");
    assert_eq!(toast.message, ToastMessage::NothingToCapture);
}

#[test]
fn quick_capture_saves_a_text_that_looks_like_a_secret_as_sensitive() {
    let mut w = world();
    w.ctl.set_key_provider(Box::new(
        snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
    ));
    let token = format!("ghp_{}", "a1B2c3D4e5".repeat(4));
    w.ctl.services.clipboard.copy_arrives = Some((2, token));
    w.ctl.on_hotkey(HotkeyAction::Capture);
    w.ctl.drain_paste();
    let id = w.ctl.view().rows[0].id;
    let item = w.ctl.store().item(id).expect("item");
    assert!(item.sensitive, "a token is sealed");
    assert!(item.preview.is_empty(), "with no plain preview");
}

#[test]
fn an_item_pasted_and_restored_leaves_the_users_clipboard_capturable_and_unmarked() {
    let mut w = build(Opts {
        clipboard: Some("user text"),
        ..Opts::default()
    });
    w.ctl.use_item(w.ids[0], UseMode::Paste);
    w.ctl.drain_paste();
    assert!(
        !w.ctl.services.clipboard.content_excluded(),
        "our restore does not stamp the user's copy as private"
    );
    assert!(w.ctl.capture_clipboard());
    assert_eq!(w.ctl.view().rows[0].title, "user text");
}

#[test]
fn a_users_excluded_copy_stays_excluded_after_a_paste_restores_it() {
    let mut w = build(Opts {
        clipboard: Some("hunter2"),
        ..Opts::default()
    });
    w.ctl.services.clipboard.held_excluded = true;
    w.ctl.use_item(w.ids[0], UseMode::Paste);
    w.ctl.drain_paste();
    assert!(
        w.ctl.services.clipboard.content_excluded(),
        "a password manager's copy is still left out of Recent and capture"
    );
    assert!(!w.ctl.capture_clipboard(), "nothing to capture");
    assert_eq!(w.ctl.view().rows.len(), 4);
}

#[test]
fn quick_capture_of_a_secret_with_no_key_to_seal_it_saves_nothing_and_says_why() {
    let mut w = world();
    let token = format!("ghp_{}", "a1B2c3D4e5".repeat(4));
    w.ctl.services.clipboard.copy_arrives = Some((2, token));
    w.ctl.on_hotkey(HotkeyAction::Capture);
    w.ctl.drain_paste();
    assert_eq!(
        w.ctl.view().rows.len(),
        4,
        "a secret is never saved in the clear"
    );
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::LooksSecret
    );
}

/// One way to save a text.
type Save = fn(&mut World, &str);

#[test]
fn every_capture_that_asks_nothing_seals_a_secret_or_saves_nothing() {
    let token = format!("ghp_{}", "a1B2c3D4e5".repeat(4));
    let ways: [(&str, Save); 2] = [
        ("Main's Save from clipboard", |w, text| {
            w.ctl.services.clipboard.copy_arrives = Some((0, text.to_owned()));
            w.ctl.quick_capture_main();
        }),
        ("a drop on the Panel", |w, text| w.ctl.panel_drop_text(text)),
    ];
    let all = |w: &World| -> Vec<Item> {
        let store = w.ctl.store();
        let boards = store.boards().expect("boards");
        let lists = boards
            .iter()
            .flat_map(|b| store.lists(b.id).expect("lists"));
        lists
            .flat_map(|l| store.items(l.id).expect("items"))
            .collect()
    };
    for (way, save) in ways {
        let mut w = super::recent::recent_world();
        let before = all(&w);
        save(&mut w, &token);
        let made: Vec<_> = all(&w)
            .into_iter()
            .filter(|i| before.iter().all(|b| b.id != i.id))
            .collect();
        assert_eq!(made.len(), 1, "{way}");
        assert!(made[0].sensitive, "{way}: sealed");
        assert!(!made[0].title.as_str().contains("ghp_"), "{way}: no title");

        // Nothing can seal it: it is not saved, and the toast says why.
        let mut w = world();
        let before = all(&w).len();
        save(&mut w, &token);
        assert_eq!(all(&w).len(), before, "{way}: never in the clear");
        assert_eq!(
            w.ctl.view().toast.expect("toast").message,
            ToastMessage::LooksSecret,
            "{way}"
        );
        assert!(!w.ctl.unlock_prompt_open(), "{way}: no lock to open");

        // Locked behind the master password: the toast says that, and the unlock window opens.
        let mut w = super::undo_lock::with_keys(world());
        super::undo_lock::set_password(&mut w);
        w.ctl.lock_now();
        save(&mut w, &token);
        assert_eq!(all(&w).len(), before, "{way}: never in the clear");
        assert_eq!(
            w.ctl.view().toast.expect("toast").message,
            ToastMessage::LooksSecretLocked,
            "{way}"
        );
        assert!(w.ctl.unlock_prompt_open(), "{way}: the unlock window");
    }
}

/// "Save to…" stands beside "Save as Sensitive…", so the user chose: the text stays readable.
#[test]
fn save_to_in_recent_keeps_the_plain_choice_even_for_a_secret() {
    let token = format!("ghp_{}", "a1B2c3D4e5".repeat(4));
    let mut w = super::recent::recent_world();
    w.ctl.on_clipboard_change(&super::recent::copied(&token));
    let id = w.ctl.recent_entries()[0].id;
    let list = w.links_list;
    let before = w.ctl.store().items(list).expect("items").len();
    w.ctl.recent_promote(id, list);
    let items = w.ctl.store().items(list).expect("items");
    assert_eq!(items.len(), before + 1);
    assert!(!items[0].sensitive, "as the row says");
    w.ctl.recent_promote_sensitive(id, list);
    let items = w.ctl.store().items(list).expect("items");
    assert!(items[0].sensitive, "the other row");
}

/// Whether the clipboard log shows the first write's restore before the second write: a use that
/// starts while a paste is still restoring waits for it (audit 5 M10).
pub(super) fn restore_came_between_two_writes(w: &World) -> bool {
    let log = &w.ctl.services().clipboard.log;
    let writes: Vec<usize> = log
        .iter()
        .enumerate()
        .filter(|(_, l)| l.starts_with("transient") || l.starts_with("persistent"))
        .map(|(i, _)| i)
        .collect();
    writes.len() >= 2
        && log[writes[0]..writes[1]]
            .iter()
            .any(|l| l.starts_with("restore"))
}

#[test]
fn clearing_the_stack_says_so_and_undo_brings_back_the_marks_and_the_place() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[2]);
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.toggle_stack_mark(w.ids[1]);
    w.ctl.paste_next();
    w.ctl.drain_paste();
    w.ctl.clear_stack();
    assert_eq!(w.ctl.view().stack, None);
    assert_eq!(
        w.ctl.view().toast.map(|t| t.message),
        Some(ToastMessage::StackCleared)
    );
    w.ctl.toast_action();
    let stack = w.ctl.view().stack.expect("the stack is back");
    assert_eq!((stack.count, stack.position), (3, 1));
    w.ctl.paste_next();
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["third", "first"]);
}

// The Undo is offered with the toast, so the toast must not wait behind an error's guard.
#[test]
fn clearing_the_stack_under_an_error_toast_still_offers_a_working_undo() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.show_toast(Toast {
        kind: ToastKind::Danger,
        message: ToastMessage::NotSaved,
    });
    w.ctl.clear_stack();
    assert_eq!(
        w.ctl.view().toast.map(|t| t.message),
        Some(ToastMessage::StackCleared)
    );
    w.ctl.toast_action();
    assert_eq!(w.ctl.view().stack.map(|s| s.count), Some(1));
}

#[test]
fn clearing_when_nothing_is_marked_shows_nothing() {
    let mut w = world();
    w.ctl.clear_stack();
    assert_eq!(w.ctl.view().toast, None);
}

#[test]
fn a_newer_toast_takes_the_undo_of_a_cleared_stack_away() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.clear_stack();
    w.ctl.show_toast(neutral(ToastMessage::Copied));
    w.ctl.toast_action();
    assert_eq!(w.ctl.view().stack, None, "only its own toast undoes it");
}

#[test]
fn adding_to_the_stack_marks_without_unmarking_and_says_which_key_pastes() {
    let mut w = stack_world("Ctrl+Alt+J");
    w.ctl.add_to_stack(&[w.ids[1], w.ids[0]]);
    w.ctl.add_to_stack(&[w.ids[1]]);
    let stack = w.ctl.view().stack.expect("marks");
    assert_eq!(
        stack.items,
        [w.ids[1], w.ids[0]],
        "a second add keeps the mark"
    );
    assert_eq!(
        w.ctl.view().toast.map(|t| t.message),
        Some(ToastMessage::StackMarked {
            chord: Some("Ctrl+Alt+J".into())
        })
    );
    w.ctl.paste_next();
    w.ctl.add_to_stack(&[w.ids[2]]);
    assert_eq!(
        w.ctl.view().toast.map(|t| t.message),
        Some(ToastMessage::StackRunning),
        "a running stack takes no more"
    );
}

#[test]
fn an_untitled_item_is_named_by_the_start_of_its_text_in_the_bar() {
    let mut w = world();
    let mut item = w.ctl.store.item(w.ids[0]).expect("item");
    item.title = String::new();
    w.ctl.store.update_item(&item, None).expect("untitle");
    w.ctl.toggle_stack_mark(w.ids[0]);
    assert_eq!(w.ctl.view().stack.expect("marked").next_title, "first");
}
