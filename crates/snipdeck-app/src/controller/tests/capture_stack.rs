//! Quick capture, stacks and paste next.

use super::*;

#[test]
fn quick_capture_saves_the_clipboard_text_at_the_top_of_the_shown_list() {
    let mut w = build(Opts {
        clipboard: Some("remember the milk"),
        ..Opts::default()
    });
    assert_eq!(w.ctl.on_hotkey(HotkeyAction::Capture), []);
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
    w.ctl.start_stack();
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
    assert_eq!((stack.count, stack.running), (2, false));

    w.ctl.start_stack();
    let stack = w.ctl.view().stack.expect("running");
    assert_eq!(
        (stack.running, stack.position, stack.next_title.as_str()),
        (true, 0, "Three")
    );

    w.ctl.paste_next();
    assert_eq!(w.ctl.view().stack.expect("running").position, 1);
    w.ctl.paste_next();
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
fn ending_a_stack_forgets_the_marks_and_paste_next_goes_back_to_the_list() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[2]);
    w.ctl.start_stack();
    w.ctl.end_stack();
    assert_eq!(w.ctl.view().stack, None);
    w.ctl.paste_next();
    assert_eq!(pasted(&w), ["first"]);
}

#[test]
fn starting_a_stack_needs_marks() {
    let mut w = world();
    w.ctl.start_stack();
    assert_eq!(w.ctl.view().stack, None, "nothing marked, nothing starts");

    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.start_stack();
    assert!(w.ctl.view().stack.expect("running").running);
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
fn the_panel_menu_paste_stack_row_starts_and_ends_the_stack() {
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
    assert!(w.ctl.view().stack.expect("running").running);
    assert_eq!(w.ctl.view().app_menu, None, "the menu closes");
    w.ctl.open_app_menu();
    w.ctl.choose_app_menu(row);
    assert_eq!(w.ctl.view().stack, None, "a second choice ends it");
}

#[test]
fn marking_while_a_stack_runs_says_why_it_is_ignored() {
    let mut w = world();
    w.ctl.toggle_stack_mark(w.ids[0]);
    w.ctl.start_stack();
    assert!(w.ctl.view().toast.is_none());
    w.ctl.toggle_stack_mark(w.ids[1]);
    assert_eq!(
        w.ctl.view().toast.map(|t| t.message),
        Some(ToastMessage::StackRunning)
    );
    assert_eq!(w.ctl.view().stack.expect("running").count, 1);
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
    let view = w.ctl.view();
    assert_eq!(view.rows[0].title, "chosen words", "the selection, not the clipboard");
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
fn quick_capture_with_nothing_selected_or_copied_says_so() {
    let mut w = world();
    w.ctl.on_hotkey(HotkeyAction::Capture);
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
    assert!(
        w.ctl.services.keyboard.sent.is_empty(),
        "Ctrl+C would interrupt a console"
    );
    assert_eq!(w.ctl.view().rows[0].title, "kept");
}
