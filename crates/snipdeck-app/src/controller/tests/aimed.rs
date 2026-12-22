//! Keys go to the window the user aimed at or nowhere: every way to paste, the use that waits,
//! "Paste next" and the capture that borrows the clipboard.

use super::*;
use crate::{controller::FRONT_WAIT, main_window::Section};
use snipdeck_platform::{payload::Payload, pipeline::Error};
use snipdeck_store::TagRepo;

fn chat() -> Target {
    let mut chat = outlook();
    chat.app = "chat.exe".into();
    chat.window = 77;
    chat
}

/// Windows refuses to bring Outlook forward, and the chat stays in front.
fn stuck_behind_chat(w: &mut World) {
    w.ctl.on_target_changed();
    w.targets.refuse_refocus(true);
    let targets = w.targets.clone();
    targets.switch_after_reads(1, Some(chat()));
}

fn template(w: &mut World, text: &str) -> ItemId {
    let list = w.ctl.store.item(w.ids[0]).expect("item").list_id;
    add(&mut w.ctl.store, list, ItemKind::Template, "T", text)
}

fn keys_sent(w: &World) -> usize {
    w.ctl.services.keyboard.sent.len()
}

fn message(w: &World) -> Option<ToastMessage> {
    w.ctl.view().toast.map(|t| t.message)
}

const GONE: UseResult = UseResult::Done(UseOutcome::CopiedInstead(
    snipdeck_core::PasteFailure::TargetUnavailable,
));

fn copied_and_said_so(w: &World, what: &str) {
    assert_eq!(keys_sent(w), 0, "{what}: no key");
    assert_eq!(message(w), Some(ToastMessage::CopiedTargetGone), "{what}");
}

#[test]
fn a_target_that_cannot_come_forward_gets_a_copy_from_every_way_to_paste() {
    let mut w = world();
    stuck_behind_chat(&mut w);
    let item = w.ids[0];
    assert_eq!(w.ctl.use_item(item, UseMode::Paste), GONE);
    copied_and_said_so(&w, "item");
    assert_eq!(pasted(&w), ["first"], "the text is on the clipboard");

    for text in [
        "Ann{key:tab}Secret",
        "{key:tab}Ann{key:enter}",
        "A{cursor}B",
    ] {
        let mut w = world();
        let id = template(&mut w, text);
        stuck_behind_chat(&mut w);
        assert_eq!(w.ctl.use_item(id, UseMode::Paste), GONE, "{text}");
        copied_and_said_so(&w, text);
    }

    let mut w = world();
    stuck_behind_chat(&mut w);
    let smile = w.ctl.symbol_recents(None).first().cloned();
    let symbol = smile.unwrap_or_else(symbols::emoji);
    assert_eq!(w.ctl.use_symbol(&symbol, UseMode::Paste), GONE);
    copied_and_said_so(&w, "symbol");
}

#[test]
fn a_recent_copy_is_not_pasted_into_another_window_either() {
    let mut w = recent::recent_world_at_outlook();
    w.ctl.on_clipboard_change(&recent::copied("mine"));
    let id = w.ctl.recent_entries()[0].id;
    stuck_behind_chat(&mut w);
    assert_eq!(w.ctl.recent_use(id, UseMode::Paste), GONE);
    copied_and_said_so(&w, "recent");
}

// The everyday cases that must stay a paste.

#[test]
fn a_target_that_takes_a_moment_to_come_forward_is_still_pasted_into() {
    let mut w = world();
    w.targets.slow_refocus(5);
    let used = w.ctl.use_item(w.ids[0], UseMode::Paste);
    assert_eq!(used, UseResult::Done(UseOutcome::Pasted));
    assert_eq!(keys_sent(&w), 1);

    let mut w = world();
    w.targets.slow_refocus(10_000);
    assert_eq!(w.ctl.use_item(w.ids[0], UseMode::Paste), GONE);
    assert!(
        w.ctl.services.timing.now < FRONT_WAIT * 4,
        "the wait has an end"
    );
}

#[test]
fn a_changed_title_and_a_refusal_with_the_target_already_in_front_still_paste() {
    let mut w = world();
    let mut renamed = outlook();
    renamed.title = "* New message (saved)".into();
    w.targets.switch_after_reads(1, Some(renamed));
    w.targets.refuse_refocus(true);
    assert_eq!(
        w.ctl.use_item(w.ids[0], UseMode::Paste),
        UseResult::Done(UseOutcome::Pasted)
    );
}

#[test]
fn a_click_in_the_panel_still_pastes_into_the_target_behind_it() {
    let mut w = world();
    w.targets.set_own_foreground(true);
    assert_eq!(
        w.ctl.use_item(w.ids[0], UseMode::Paste),
        UseResult::Done(UseOutcome::Pasted)
    );
}

#[test]
fn a_dialog_the_user_is_in_is_the_target_itself() {
    let mut w = world();
    let mut dialog = outlook();
    dialog.window = 5;
    dialog.title = "Insert link".into();
    w.targets.set(Some(dialog));
    assert_eq!(
        w.ctl.use_item(w.ids[0], UseMode::Paste),
        UseResult::Done(UseOutcome::Pasted)
    );
}

#[test]
fn an_elevated_target_copies_with_its_own_reason() {
    let mut admin = outlook();
    admin.elevated = true;
    let mut w = world_with(Some(admin), Settings::new_install());
    w.ctl.use_item(w.ids[0], UseMode::Paste);
    assert_eq!(keys_sent(&w), 0);
    assert_ne!(message(&w), Some(ToastMessage::CopiedTargetGone));
}

#[test]
fn a_window_that_comes_forward_at_any_moment_of_a_use_gets_no_key() {
    let (mut pastes, mut copies) = (0, 0);
    for reads in 1..12 {
        let mut w = world();
        w.ctl.on_target_changed();
        w.targets.switch_after_reads(reads, Some(chat()));
        let used = w.ctl.use_item(w.ids[0], UseMode::Paste);
        if used == UseResult::Done(UseOutcome::Pasted) {
            pastes += 1;
        } else {
            assert_eq!(used, GONE, "{reads}");
            copied_and_said_so(&w, "switch");
            copies += 1;
        }
    }
    assert!(pastes > 0 && copies > 0, "{pastes} {copies}");
}

// A use that waits for the paste before it.

#[test]
fn a_waiting_use_finds_another_window_in_front_and_only_says_so() {
    let mut w = world();
    w.ctl.use_item(w.ids[0], UseMode::Paste);
    assert!(matches!(
        w.ctl.use_item(w.ids[1], UseMode::Paste),
        UseResult::Queued(_)
    ));
    w.targets.set(Some(chat()));
    let brought = w.targets.refocus_count();
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["first"], "nothing copied, nothing pasted");
    assert_eq!(keys_sent(&w), 1);
    assert_eq!(w.targets.refocus_count(), brought, "no window is pulled up");
    assert_eq!(message(&w), Some(ToastMessage::NotPastedWindowChanged));
    assert_eq!(uses(&w, w.ids[1]), 0);
}

#[test]
fn a_waiting_use_over_the_same_window_or_the_panel_pastes() {
    for own in [false, true] {
        let mut w = world();
        w.ctl.use_item(w.ids[0], UseMode::Paste);
        w.ctl.use_item(w.ids[1], UseMode::Paste);
        w.targets.set_own_foreground(own);
        w.ctl.drain_paste();
        assert_eq!(pasted(&w), ["first", "second"], "own: {own}");
        assert_eq!(keys_sent(&w), 2);
    }
}

#[test]
fn a_waiting_copy_needs_no_window() {
    let mut w = world();
    w.ctl.use_item(w.ids[0], UseMode::Paste);
    w.ctl.use_item(w.ids[1], UseMode::Copy);
    w.targets.set(Some(chat()));
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["first", "second"]);
    assert_eq!(keys_sent(&w), 1);
}

// Paste next.

fn stack(w: &mut World) {
    for n in 0..3 {
        w.ctl.toggle_stack_mark(w.ids[n]);
    }
}

fn next_title(w: &World) -> Option<String> {
    w.ctl.view().stack.map(|s| s.next_title)
}

#[test]
fn a_stack_stays_on_the_item_that_was_not_pasted() {
    let mut w = world();
    stack(&mut w);
    w.targets.refuse_refocus(true);
    // Outlook when the key is pressed, the chat by the time it would be pasted into.
    w.targets.switch_after_reads(2, Some(chat()));
    assert_eq!(w.ctl.paste_next(), Some(GONE));
    w.targets.refuse_refocus(false);
    w.targets.set(Some(outlook()));
    w.ctl.on_target_changed();
    w.ctl.paste_next();
    w.ctl.drain_paste();
    assert_eq!(keys_sent(&w), 1);
    assert_eq!(pasted(&w), ["first", "first"], "copied, then pasted");
    assert_eq!(next_title(&w).as_deref(), Some("Two"));
}

#[test]
fn a_stack_whose_waiting_item_found_another_window_offers_it_again() {
    let mut w = world();
    stack(&mut w);
    w.ctl.paste_next();
    w.ctl.paste_next();
    w.targets.set(Some(chat()));
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["first"]);
    w.targets.set(Some(outlook()));
    w.ctl.paste_next();
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["first", "second"], "not skipped");
}

#[test]
fn a_template_stopped_part_way_is_not_sent_again_from_its_start() {
    let mut stopped = 0;
    for reads in 1..24 {
        let mut w = world();
        let id = template(&mut w, "Ann{key:enter}Lee");
        w.ctl.toggle_stack_mark(id);
        w.ctl.toggle_stack_mark(w.ids[1]);
        w.targets.switch_after_reads(reads, Some(chat()));
        let used = w.ctl.paste_next();
        if used != Some(GONE) {
            continue;
        }
        let again = keys_sent(&w) == 0;
        stopped += usize::from(!again);
        let title = if again { "T" } else { "Two" };
        assert_eq!(next_title(&w).as_deref(), Some(title), "{reads}");
    }
    assert!(stopped > 0, "no switch came part-way");
}

#[test]
fn a_template_the_clipboard_stopped_part_way_is_not_sent_again_either() {
    for (writes, title) in [(0, "T"), (1, "Two")] {
        let mut w = world();
        let id = template(&mut w, "Ann{key:enter}Lee");
        w.ctl.toggle_stack_mark(id);
        w.ctl.toggle_stack_mark(w.ids[1]);
        w.ctl.services.clipboard.writes_left = Some(writes);
        assert_eq!(w.ctl.paste_next(), Some(UseResult::Failed));
        assert_eq!(keys_sent(&w) > 0, writes > 0);
        let said = if writes > 0 {
            ToastMessage::PastedPartly
        } else {
            ToastMessage::ClipboardBusy
        };
        assert_eq!(message(&w), Some(said));
        w.ctl.services.clipboard.writes_left = None;
        assert_eq!(next_title(&w).as_deref(), Some(title), "{writes}");
    }
}

#[test]
fn a_template_cut_off_part_way_leaves_no_secret_on_the_clipboard() {
    // The part's restore worked: the secret the user had copied is back, its clear still waits.
    // It failed: the sensitive part itself is still there, also when the clipboard is stuck.
    for (restored, stuck) in [(true, false), (false, false), (false, true)] {
        let mut w = world();
        let (secret, cut) = (w.ids[0], template(&mut w, "Ann{key:enter}Lee"));
        make_sensitive(&mut w, secret);
        make_sensitive(&mut w, cut);
        if restored {
            w.ctl.use_item(secret, UseMode::Copy);
        } else {
            w.ctl.services.clipboard.restore_result = Some(Err(Error::Clipboard("busy".into())));
        }
        w.ctl.services.clipboard.stuck = stuck;
        w.ctl.services.clipboard.writes_left = Some(1);
        assert_eq!(w.ctl.use_item(cut, UseMode::Paste), UseResult::Failed);
        assert_eq!(message(&w), Some(ToastMessage::PastedPartly));
        w.ctl.services.clipboard.stuck = false;
        w.ctl.services.clipboard.writes_left = None;
        assert!(w.ctl.services.clipboard.read_text().is_some());
        w.clock.set(at("2026-10-17T10:30:31Z"));
        w.ctl.clear_clipboard_if_due();
        let left = w.ctl.services.clipboard.read_text();
        assert_eq!(left, None, "{restored} {stuck}");
    }
}

#[test]
fn a_secret_picture_a_cut_off_template_put_back_is_cleared() {
    // No text to compare: only the number, which moved with the put-back, finds it again.
    let mut w = world();
    let (secret, cut) = (w.ids[0], template(&mut w, "Ann{key:enter}Lee"));
    make_sensitive(&mut w, secret);
    w.ctl.use_item(secret, UseMode::Copy);
    w.ctl.services.clipboard.written =
        vec![Payload::new(vec![Data::Png(vec![1, 2, 3])]).expect("picture")];
    w.ctl.services.clipboard.writes_left = Some(1);
    assert_eq!(w.ctl.use_item(cut, UseMode::Paste), UseResult::Failed);
    w.ctl.services.clipboard.writes_left = None;
    assert!(w.ctl.services.clipboard.current().is_some(), "it is back");
    w.clock.set(at("2026-10-17T10:30:31Z"));
    w.ctl.clear_clipboard_if_due();
    assert!(w.ctl.services.clipboard.current().is_none());
}

/// Nothing is on the clipboard once the clear is due, and the clear did it.
fn assert_cleared(w: &mut World, why: &str) {
    assert!(
        w.ctl.services.clipboard.read_text().is_some(),
        "{why}: nothing to clear"
    );
    w.clock.set(at("2026-10-17T10:30:31Z"));
    w.ctl.clear_clipboard_if_due();
    assert_eq!(w.ctl.services.clipboard.read_text(), None, "{why}");
}

#[test]
fn a_secret_part_that_could_not_make_way_is_not_brought_back_by_the_next_part() {
    // The clipboard held something that cannot be kept whole; the first part stays on it.
    let mut w = world();
    let id = template(&mut w, "Ann{key:enter}Lee");
    make_sensitive(&mut w, id);
    w.ctl.services.clipboard.partial_snapshots = 1;
    w.ctl.use_item(id, UseMode::Paste);
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["Ann", "Lee"]);
    assert_cleared(&mut w, "the second part");
}

#[test]
fn only_a_sensitive_part_that_stays_keeps_the_next_part_from_putting_back() {
    // After an ordinary one the user may have copied something meanwhile: that is kept aside.
    for (sensitive, snapshots) in [(true, 1), (false, 2)] {
        let mut w = world();
        let id = template(&mut w, "Ann{key:enter}Lee");
        if sensitive {
            make_sensitive(&mut w, id);
        }
        w.ctl.services.clipboard.partial_snapshots = 1;
        w.ctl.use_item(id, UseMode::Paste);
        w.ctl.drain_paste();
        let log = &w.ctl.services.clipboard.log;
        let taken = log.iter().filter(|l| *l == "snapshot").count();
        assert_eq!(taken, snapshots, "{sensitive}");
    }
}

#[test]
fn a_part_left_on_a_stuck_clipboard_is_cleared_beside_an_earlier_secret() {
    let mut w = world();
    let first = w.ids[0];
    make_sensitive(&mut w, first);
    w.ctl.use_item(first, UseMode::Copy);
    let id = template(&mut w, "Ann{key:enter}Lee");
    make_sensitive(&mut w, id);
    // The first part cannot make way for the copy; the clipboard hangs at the second.
    w.ctl.services.clipboard.partial_snapshots = 1;
    w.ctl.services.clipboard.writes_left = Some(1);
    w.ctl.services.clipboard.stuck = true;
    assert_eq!(w.ctl.use_item(id, UseMode::Paste), UseResult::Failed);
    // Which of the two is there cannot be told: both wait.
    assert_eq!(w.ctl.clipboard_clears.len(), 2);
    w.ctl.services.clipboard.stuck = false;
    w.ctl.services.clipboard.writes_left = None;
    assert_cleared(&mut w, "the part");
}

#[test]
fn a_secret_whose_copy_failed_after_the_window_changed_is_cleared() {
    let mut left = 0;
    for reads in 1..24 {
        let mut w = world();
        let id = template(&mut w, "Ann{key:enter}Lee");
        make_sensitive(&mut w, id);
        w.targets.switch_after_reads(reads, Some(chat()));
        // The first part is written; the copy of the rest finds the clipboard busy.
        w.ctl.services.clipboard.writes_left = Some(1);
        let used = w.ctl.use_item(id, UseMode::Paste);
        if used != UseResult::Failed || w.ctl.services.clipboard.read_text().is_none() {
            continue;
        }
        left += usize::from(keys_sent(&w) == 0);
        w.ctl.services.clipboard.writes_left = None;
        assert_cleared(&mut w, &format!("{reads}"));
    }
    assert!(left > 0, "no switch came before the first keys");
}

#[test]
fn what_became_of_a_paste_is_said_over_the_other_app() {
    for message in [
        ToastMessage::NotPastedWindowChanged,
        ToastMessage::CopiedTargetGone,
        ToastMessage::CopiedPartlySent,
        ToastMessage::ClipboardNotPutBack,
        ToastMessage::PastedPartly,
    ] {
        assert!(message.lands_elsewhere(), "{message:?}");
    }
}

#[test]
fn a_colour_moves_the_stack_on_only_when_it_was_pasted_or_cannot_be() {
    for (elevated, title) in [(false, "One"), (true, "Two")] {
        let mut w = world();
        stack(&mut w);
        // "Paste next" offers the item and cannot bring Outlook forward.
        w.targets.refuse_refocus(true);
        w.targets.set_own_foreground(true);
        assert_eq!(w.ctl.paste_next(), Some(GONE));
        let mut target = outlook();
        target.elevated = elevated;
        w.targets.set(Some(target));
        let (id, red) = (
            w.ids[0],
            snipdeck_colour::Rgba8 {
                r: 255,
                g: 0,
                b: 0,
                a: 255,
            },
        );
        w.ctl
            .use_colour_item(id, red, snipdeck_colour::Format::Hex, UseMode::Paste);
        assert_eq!(keys_sent(&w), 0);
        assert_eq!(next_title(&w).as_deref(), Some(title), "{elevated}");
    }
}

#[test]
fn quick_presses_paste_each_item_once_and_in_order() {
    let mut w = world();
    stack(&mut w);
    for _ in 0..3 {
        w.ctl.paste_next();
    }
    w.ctl.drain_paste();
    assert_eq!(pasted(&w), ["first", "second", "third"]);
    assert_eq!(keys_sent(&w), 3);
}

#[test]
fn a_stack_walks_on_through_an_elevated_target_that_only_takes_copies() {
    let mut admin = outlook();
    admin.elevated = true;
    let mut w = world_with(Some(admin), Settings::new_install());
    stack(&mut w);
    w.ctl.paste_next();
    w.ctl.paste_next();
    assert_eq!(pasted(&w), ["first", "second"]);
}

#[test]
fn paste_next_with_a_form_open_brings_the_form_forward_as_it_is() {
    let mut w = world();
    let id = template(&mut w, "Dear {field:Name}");
    w.ctl.toggle_stack_mark(id);
    w.ctl.toggle_stack_mark(w.ids[1]);
    assert_eq!(w.ctl.paste_next(), Some(UseResult::NeedsAnswers));
    w.ctl.fill_changed(0, "Ann");
    let before = w.ctl.view().fill.expect("form");
    assert_eq!(w.ctl.paste_next(), None);
    let after = w.ctl.view().fill.expect("the form is still open");
    assert_eq!(after.seq, before.seq, "the same form");
    assert_ne!(after.raised, before.raised, "asked to come forward");
    assert_eq!(
        w.ctl
            .fill()
            .expect("form")
            .answers()
            .into_values()
            .collect::<Vec<_>>(),
        ["Ann"]
    );
    assert_eq!(pasted(&w), Vec::<String>::new());
}

// Capture.

#[test]
fn a_capture_puts_the_clipboard_back_once_the_other_program_lets_go() {
    let mut w = build(Opts {
        clipboard: Some("old clipboard"),
        ..Opts::default()
    });
    w.ctl.services.clipboard.copy_arrives = Some((2, "chosen words".into()));
    w.ctl.services.clipboard.restore_forced_result = Some(Err(Error::Clipboard("busy".into())));
    w.ctl.on_hotkey(HotkeyAction::Capture);
    for _ in 0..40 {
        w.ctl.paste_tick();
        w.ctl.grab_tick();
        w.ctl.services.timing.sleep(Duration::from_millis(10));
    }
    assert!(w.ctl.grab_pending(), "the old clipboard is still held");
    w.ctl.services.clipboard.restore_forced_result = None;
    w.ctl.drain_paste();
    assert_eq!(w.ctl.view().rows[0].title, "chosen words");
    assert_eq!(
        w.ctl
            .services
            .clipboard
            .current()
            .map(|p| p.data()[0].clone()),
        Some(Data::Text("old clipboard".into()))
    );
}

#[test]
fn a_clipboard_that_never_comes_free_is_given_up_and_said() {
    let mut w = build(Opts {
        clipboard: Some("old clipboard"),
        ..Opts::default()
    });
    w.ctl.services.clipboard.copy_arrives = Some((2, "chosen words".into()));
    w.ctl.services.clipboard.restore_forced_result = Some(Err(Error::Clipboard("busy".into())));
    w.ctl.on_hotkey(HotkeyAction::Capture);
    w.ctl.drain_paste();
    // It waits behind "Saved to Replies", the old text kept as an item.
    assert_eq!(w.ctl.view().rows[0].title, "old clipboard");
    assert!(
        w.ctl
            .toast_queue
            .iter()
            .any(|t| t.message == ToastMessage::ClipboardNotPutBack)
    );
}

#[test]
fn a_capture_sends_its_copy_key_to_no_other_window() {
    use snipdeck_platform::keys::Modifiers;
    let mut w = build(Opts {
        clipboard: Some("kept"),
        ..Opts::default()
    });
    // The hotkey is still held down while the user is already in the chat.
    w.ctl.services.keyboard.held_script = vec![
        Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        3
    ];
    w.ctl.on_hotkey(HotkeyAction::Capture);
    w.targets.set(Some(chat()));
    w.ctl.drain_paste();
    assert_eq!(keys_sent(&w), 0);
    assert_eq!(w.ctl.view().rows[0].title, "kept");
}

// An edit while an import is being written.

#[test]
fn an_edit_refused_by_a_running_import_names_the_import() {
    type Edit = fn(&mut World);
    let edits: [(&str, Edit); 3] = [
        ("move", |w| w.ctl.panel_move_selected(1)),
        ("pin", |w| w.ctl.pin_row(0)),
        ("tag rename", |w| {
            let _ = w.ctl.main_rename_tag(0, "other");
        }),
    ];
    for (what, edit) in edits {
        let mut w = world();
        let tag = snipdeck_core::Tag::new(Name::new("work").expect("name"));
        w.ctl.store.insert_tag(&tag).expect("tag");
        w.ctl.main_open(Section::All);
        w.ctl.store.pause_writes(true);
        edit(&mut w);
        assert_eq!(message(&w), Some(ToastMessage::ArchiveBusy), "{what}");
    }
}
