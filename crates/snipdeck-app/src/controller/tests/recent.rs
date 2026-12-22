//! The Recent inbox through the controller: off until the first-run answer is Yes, off after a No, what a clipboard change does with
//! the opt-in, pause, and promoting to a list. The clock is the fixed one the other controller
//! tests use.

use super::*;
use crate::recent::{ClipboardObservation, DEFAULT_MAX_ENTRIES};

fn on() -> Settings {
    Settings {
        recent_history: true,
        no_history_apps: vec!["keepass.exe".to_owned()],
        ..Settings::default()
    }
}

/// A world whose user switched Recent off.
fn off_world() -> World {
    world_with(
        None,
        Settings {
            recent_history: false,
            ..Settings::default()
        },
    )
}

/// The inbox on, with key protection (the test provider stands in for DPAPI): the inbox is
/// sealed with the library key, so nothing is kept without one.
pub(super) fn recent_world() -> World {
    let mut w = world_with(None, on());
    w.ctl.set_key_provider(Box::new(
        snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
    ));
    w
}

pub(super) fn copied(text: &str) -> ClipboardObservation {
    ClipboardObservation {
        text: Some(text.to_owned()),
        source_app: Some("notepad.exe".to_owned()),
        ..ClipboardObservation::default()
    }
}

#[test]
fn nothing_is_kept_until_the_user_opts_in() {
    let mut w = world();
    w.ctl.on_clipboard_change(&copied("secret plan"));
    assert_eq!(w.ctl.recent_entries().len(), 0);
    assert_eq!(w.ctl.store().recent().expect("recent").len(), 0);
}

#[test]
fn with_the_opt_in_a_copy_is_kept_and_a_recopy_moves_to_the_top() {
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("one"));
    w.clock.set(at("2026-10-17T10:31:00Z"));
    w.ctl.on_clipboard_change(&copied("two"));
    w.clock.set(at("2026-10-17T10:32:00Z"));
    w.ctl.on_clipboard_change(&copied("one"));
    let texts: Vec<_> = w.ctl.recent_entries().into_iter().map(|e| e.text).collect();
    assert_eq!(texts, ["one", "two"]);
}

#[test]
fn pause_stops_collecting_until_resumed() {
    let mut w = recent_world();
    w.ctl.set_recent_paused(true);
    w.ctl.on_clipboard_change(&copied("while paused"));
    assert_eq!(w.ctl.recent_entries().len(), 0);
    w.ctl.set_recent_paused(false);
    w.ctl.on_clipboard_change(&copied("after"));
    assert_eq!(w.ctl.recent_entries().len(), 1);
}

#[test]
fn an_excluded_app_and_an_exclusion_format_are_never_kept() {
    let mut w = recent_world();
    let mut from_keepass = copied("hunter2");
    from_keepass.source_app = Some("KeePass.exe".to_owned());
    w.ctl.on_clipboard_change(&from_keepass);
    let mut flagged = copied("token");
    flagged.excluded_format = true;
    w.ctl.on_clipboard_change(&flagged);
    assert_eq!(w.ctl.recent_entries().len(), 0);
}

#[test]
fn switching_the_inbox_off_hides_what_was_kept() {
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("kept"));
    assert_eq!(w.ctl.recent_entries().len(), 1);
    w.ctl.update_settings(|s| s.recent_history = false);
    assert_eq!(w.ctl.recent_entries().len(), 0);
}

#[test]
fn an_entry_past_its_days_goes_at_the_next_prune_even_with_the_inbox_off() {
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("old"));
    w.ctl.update_settings(|s| s.recent_history = false);
    w.clock.set(at("2026-10-24T10:30:00Z"));
    w.ctl.prune_recent();
    assert_eq!(w.ctl.store().recent().expect("recent").len(), 1, "6 days");
    w.clock.set(at("2026-10-25T10:31:00Z"));
    w.ctl.prune_recent();
    assert_eq!(
        w.ctl.store().recent().expect("recent").len(),
        0,
        "past 7 days, with no new copy to trigger the pruning"
    );
}

#[test]
fn the_cap_holds_at_the_default() {
    let mut w = recent_world();
    for i in 0..=DEFAULT_MAX_ENTRIES {
        w.ctl.on_clipboard_change(&copied(&format!("t{i}")));
    }
    assert_eq!(w.ctl.recent_entries().len(), DEFAULT_MAX_ENTRIES);
}

#[test]
fn promoting_saves_an_item_at_the_top_of_the_list_and_keeps_the_entry() {
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("promote me"));
    let id = w.ctl.recent_entries()[0].id;
    let before = w.ctl.store().items(w.links_list).expect("items").len();
    w.ctl.recent_promote(id, w.links_list);
    let items = w.ctl.store().items(w.links_list).expect("items");
    assert_eq!(items.len(), before + 1);
    assert_eq!(items[0].preview, "promote me");
    assert_eq!(w.ctl.recent_entries().len(), 1);
}

#[test]
fn delete_and_clear_remove_entries() {
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("a"));
    w.ctl.on_clipboard_change(&copied("b"));
    let first = w.ctl.recent_entries()[0].id;
    w.ctl.recent_delete(first);
    assert_eq!(w.ctl.recent_entries().len(), 1);
    assert_eq!(w.ctl.recent_clear(), 1);
    assert_eq!(w.ctl.recent_entries().len(), 0);
}

#[test]
fn the_listener_gate_follows_the_opt_in_and_the_pause() {
    use snipdeck_platform::clipboard_watch::WatchGate;
    let gate = WatchGate::new();
    let mut w = off_world();
    w.ctl.set_recent_gate(gate.clone());
    assert!(!gate.is_open(), "switched off: nothing is read");
    w.ctl.update_settings(|s| s.recent_history = true);
    assert!(gate.is_open());
    w.ctl.set_recent_paused(true);
    assert!(!gate.is_open());
    w.ctl.set_recent_paused(false);
    assert!(gate.is_open());
    w.ctl.update_settings(|s| s.recent_history = false);
    assert!(!gate.is_open());
}

#[test]
fn the_view_has_no_recent_part_until_the_opt_in() {
    let w = off_world();
    assert!(w.ctl.view().recent.is_none());
    let w = recent_world();
    let recent = w.ctl.view().recent.expect("on");
    assert!(!recent.open);
    assert_eq!(recent.rows.len(), 0);
}

#[test]
fn the_view_lists_entries_newest_first_with_the_lists_to_save_to() {
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("alpha"));
    w.clock.set(at("2026-10-17T10:35:00Z"));
    w.ctl.on_clipboard_change(&copied("beta"));
    w.clock.set(at("2026-10-17T10:40:00Z"));
    // A closed inbox lists nothing (and decrypts nothing); the clock tab opens it.
    let closed = w.ctl.view().recent.expect("on");
    assert!(closed.rows.is_empty() && closed.targets.is_empty());
    w.ctl.set_recent_open(true);
    let recent = w.ctl.view().recent.expect("on");
    let rows: Vec<_> = recent
        .rows
        .iter()
        .map(|r| (r.preview.as_str(), r.age_minutes))
        .collect();
    assert_eq!(rows, [("beta", 5), ("alpha", 10)]);
    assert_eq!(recent.rows[0].app, "Notepad");
    let targets: Vec<_> = recent.targets.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(targets, ["Replies", "Links"]);
}

#[test]
fn the_search_box_narrows_the_recent_list_and_rows_act_on_what_is_shown() {
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("alpha one"));
    w.ctl.on_clipboard_change(&copied("beta two"));
    w.ctl.set_query("beta");
    w.ctl.set_recent_open(true);
    let recent = w.ctl.view().recent.expect("on");
    assert_eq!(recent.rows.len(), 1);
    // Row 0 of the narrowed list is "beta two": saving it saves that text.
    w.ctl.recent_promote_to(recent.rows[0].id, 1);
    let items = w.ctl.store().items(w.links_list).expect("items");
    assert_eq!(items[0].preview, "beta two");
}

#[test]
fn clicking_an_entry_puts_its_text_on_the_clipboard_and_deleting_removes_it() {
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("copy me"));
    w.ctl.set_recent_open(true);
    let id = w.ctl.view().recent.expect("on").rows[0].id;
    w.ctl.recent_copy(id);
    let written = &w.ctl.services().clipboard.written;
    assert_eq!(written.len(), 1);
    w.ctl.recent_delete(id);
    assert_eq!(w.ctl.recent_entries().len(), 0);
    // An id that is gone does nothing.
    w.ctl.recent_copy(id);
    w.ctl.recent_delete(id);
    w.ctl.recent_promote_to(id, 0);
}

pub(super) fn recent_world_at_outlook() -> World {
    let mut w = world_with(Some(outlook()), on());
    w.ctl.set_key_provider(Box::new(
        snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
    ));
    w
}

#[test]
fn using_an_entry_pastes_it_into_the_target_and_shift_only_copies() {
    let mut w = recent_world_at_outlook();
    w.ctl.on_clipboard_change(&copied("paste me"));
    let id = w.ctl.recent_entries()[0].id;
    w.ctl.recent_use(id, UseMode::Paste);
    let services = w.ctl.services();
    assert_eq!(services.keyboard.sent.len(), 1, "Ctrl+V went out");
    assert!(
        services
            .clipboard
            .log
            .iter()
            .any(|l| l.starts_with("transient")),
        "written without the history markers: {:?}",
        services.clipboard.log
    );
    assert_eq!(services.clipboard.written.len(), 1);
    // Shift: copy only, no key.
    w.ctl.recent_use(id, UseMode::Copy);
    let services = w.ctl.services();
    assert_eq!(services.keyboard.sent.len(), 1, "no second paste");
    assert_eq!(services.clipboard.written.len(), 2);
    // A gone id does nothing.
    w.ctl.recent_delete(id);
    w.ctl.recent_use(id, UseMode::Paste);
    assert_eq!(w.ctl.services().keyboard.sent.len(), 1);
}

#[test]
fn a_recent_use_closes_the_panel_like_an_item_use_and_a_gone_entry_does_not() {
    let mut w = recent_world_at_outlook();
    w.ctl.update_settings(|s| s.panel_hide_after_use = true);
    super::tray::with_tray(&mut w);
    w.ctl.set_on_top(false);
    w.ctl.on_hotkey(HotkeyAction::TogglePanel);
    w.ctl.on_hotkey(HotkeyAction::TogglePanel);
    assert!(w.ctl.visible());
    w.ctl.on_clipboard_change(&copied("close after me"));
    let id = w.ctl.recent_entries()[0].id;
    let used = w.ctl.recent_use(id, UseMode::Paste);
    assert_eq!(used, UseResult::Done(snipdeck_core::UseOutcome::Pasted));
    assert_eq!(w.ctl.after_use(&used), [Effect::HidePanel]);
    w.ctl.recent_delete(id);
    let gone = w.ctl.recent_use(id, UseMode::Paste);
    assert_eq!(gone, UseResult::Failed);
    assert_eq!(w.ctl.after_use(&gone), Vec::new());
}

#[test]
fn using_an_entry_with_no_target_copies_it() {
    let mut w = recent_world();
    w.targets.set(None);
    w.ctl.on_clipboard_change(&copied("no target"));
    let id = w.ctl.recent_entries()[0].id;
    w.ctl.recent_use(id, UseMode::Paste);
    assert_eq!(
        w.ctl.services().keyboard.sent,
        Vec::<Vec<snipdeck_platform::keys::KeyEvent>>::new()
    );
    assert_eq!(w.ctl.services().clipboard.written.len(), 1);
}

#[test]
fn actions_follow_the_entry_id_when_the_list_shifts_under_an_open_menu() {
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("original"));
    w.ctl.set_recent_open(true);
    let id = w.ctl.view().recent.expect("on").rows[0].id;
    // The menu is open on "original"; a new copy pushes it down a row.
    w.ctl.on_clipboard_change(&copied("newcomer"));
    let rows = w.ctl.view().recent.expect("on").rows;
    assert_eq!(rows[1].id, id, "the entry moved");
    w.ctl.recent_delete(id);
    let left: Vec<_> = w
        .ctl
        .recent_entries()
        .iter()
        .map(|e| e.text.clone())
        .collect();
    assert_eq!(left, ["newcomer"], "Remove hit the original entry");
}

#[test]
fn the_clock_tab_cannot_open_while_history_is_off() {
    let mut w = off_world();
    w.ctl.set_recent_open(true);
    w.ctl.update_settings(|s| s.recent_history = true);
    assert!(!w.ctl.view().recent.expect("on").open);
}

#[test]
fn the_main_window_lists_the_entries_and_counts_them() {
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("alpha one"));
    w.clock.set(at("2026-10-17T10:35:00Z"));
    w.ctl.on_clipboard_change(&copied("beta two"));
    w.clock.set(at("2026-10-17T10:40:00Z"));
    // The count is real in every section; the rows only in the Recent section.
    let screen = w.ctl.main_screen();
    assert_eq!(screen.counts.recent, 2);
    assert_eq!(screen.recent_rows.len(), 0);
    w.ctl.main_open(crate::main_window::Section::Recent);
    let screen = w.ctl.main_screen();
    let rows: Vec<_> = screen
        .recent_rows
        .iter()
        .map(|r| (r.preview.as_str(), r.app.as_str(), r.age_minutes))
        .collect();
    assert_eq!(
        rows,
        [("beta two", "Notepad", 5), ("alpha one", "Notepad", 10)]
    );
    let targets: Vec<_> = screen
        .recent_targets
        .iter()
        .map(|t| t.label.as_str())
        .collect();
    assert_eq!(targets, ["Replies", "Links"]);
}

#[test]
fn ctrl_z_after_a_delete_in_recent_takes_back_no_older_change() {
    use crate::main_window::Section;
    let pinned = |w: &World| w.ctl.store().item(w.ids[0]).expect("item").pinned;
    let toast = |w: &World| w.ctl.toast.as_ref().expect("toast").toast.message.clone();
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("alpha one"));
    w.ctl.on_clipboard_change(&copied("beta two"));
    w.ctl.pin(&[w.ids[0]]);
    w.ctl.main_open(Section::Recent);
    let id = w.ctl.recent_entries()[0].id;
    w.ctl.recent_delete(id);
    for _ in 0..2 {
        w.ctl.main_undo_key();
        assert!(pinned(&w), "nothing older is undone, however often");
        assert_eq!(toast(&w), ToastMessage::RecentDeleteKept);
    }
    // Recent is not open in the Panel, and the Undo button names what it takes back.
    w.ctl.panel_undo_key();
    assert!(!pinned(&w));

    // The same in the Panel, for "Clear".
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("alpha one"));
    w.ctl.pin(&[w.ids[0]]);
    w.ctl.set_recent_open(true);
    w.ctl.recent_clear();
    w.ctl.panel_undo_key();
    assert!(pinned(&w));
    w.ctl.undo_named();
    assert!(!pinned(&w));
}

#[test]
fn ctrl_z_in_recent_still_takes_back_a_step_made_after_the_delete() {
    let pinned = |w: &World| w.ctl.store().item(w.ids[0]).expect("item").pinned;
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("alpha one"));
    w.ctl.on_clipboard_change(&copied("beta two"));
    w.ctl.main_open(crate::main_window::Section::Recent);
    let ids: Vec<i64> = w.ctl.recent_entries().iter().map(|e| e.id).collect();
    w.ctl.recent_delete(ids[0]);
    w.ctl.pin(&[w.ids[0]]);
    w.ctl.main_undo_key();
    assert!(!pinned(&w), "the pin is the last thing done");
    // So is a redo after another delete.
    w.ctl.recent_delete(ids[1]);
    w.ctl.redo();
    assert!(pinned(&w));
    w.ctl.main_undo_key();
    assert!(!pinned(&w), "the redo is the last thing done");
}

#[test]
fn the_main_window_search_narrows_recent_and_rows_act_on_what_is_shown() {
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("alpha one"));
    w.ctl.on_clipboard_change(&copied("beta two"));
    w.ctl.main_open(crate::main_window::Section::Recent);
    w.ctl.main_set_query("beta");
    let screen = w.ctl.main_screen();
    assert_eq!(screen.recent_rows.len(), 1);
    // The count stays the whole inbox.
    assert_eq!(screen.counts.recent, 2);
    let id = screen.recent_rows[0].id;
    w.ctl.recent_promote_to(id, 1);
    let items = w.ctl.store().items(w.links_list).expect("items");
    assert_eq!(items[0].preview, "beta two");
    w.ctl.recent_copy(id);
    assert_eq!(w.ctl.services().clipboard.written.len(), 1);
    w.ctl.recent_delete(id);
    assert_eq!(w.ctl.recent_entries().len(), 1);
    // An unknown id or target does nothing.
    w.ctl.recent_copy(id);
    w.ctl.recent_delete(id);
    w.ctl.recent_promote_to(id, 0);
    let other = w.ctl.recent_entries()[0].id;
    w.ctl.recent_promote_to(other, 99);
    assert_eq!(w.ctl.recent_entries().len(), 1);
}

#[test]
fn the_main_window_clear_empties_recent_and_off_shows_nothing() {
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("one"));
    w.ctl.main_open(crate::main_window::Section::Recent);
    assert_eq!(w.ctl.recent_clear(), 1);
    let screen = w.ctl.main_screen();
    assert_eq!(screen.counts.recent, 0);
    assert!(screen.recent_rows.is_empty() && screen.recent_on);
    w.ctl.on_clipboard_change(&copied("two"));
    w.ctl.update_settings(|s| s.recent_history = false);
    let screen = w.ctl.main_screen();
    assert_eq!((screen.counts.recent, screen.recent_rows.len()), (0, 0));
    assert!(!screen.recent_on);
}

#[test]
fn the_tray_menu_is_told_when_history_is_on_and_when_it_is_paused() {
    use std::{cell::RefCell, rc::Rc};
    let seen: Rc<RefCell<Vec<(bool, bool)>>> = Rc::default();
    let mut w = off_world();
    w.ctl.set_tray_history_sink({
        let seen = Rc::clone(&seen);
        move |available, paused| seen.borrow_mut().push((available, paused))
    });
    // Told at once: switched off, so no entry.
    assert_eq!(seen.borrow().last(), Some(&(false, false)));
    w.ctl.update_settings(|s| s.recent_history = true);
    assert_eq!(seen.borrow().last(), Some(&(true, false)));
    // The tray's own toggle pauses collecting and the sink hears the new state.
    assert_eq!(
        w.ctl
            .on_tray(snipdeck_platform::tray::TrayEvent::HistoryPaused(true))
            .len(),
        0
    );
    assert!(w.ctl.recent_paused());
    assert_eq!(seen.borrow().last(), Some(&(true, true)));
    w.ctl.on_clipboard_change(&copied("while paused"));
    assert_eq!(w.ctl.recent_entries().len(), 0);
    w.ctl
        .on_tray(snipdeck_platform::tray::TrayEvent::HistoryPaused(false));
    assert_eq!(seen.borrow().last(), Some(&(true, false)));
    // Turning the inbox off takes the entry away.
    w.ctl.update_settings(|s| s.recent_history = false);
    assert_eq!(seen.borrow().last(), Some(&(false, false)));
}

#[test]
fn a_copy_is_kept_sealed_and_nothing_is_kept_without_key_protection() {
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("sealed"));
    assert!(
        w.ctl.store().key_ring_exists().expect("ring"),
        "made on the first copy"
    );
    assert_eq!(w.ctl.recent_entries().len(), 1);

    // No key protection on the machine: nothing is written in plain text.
    let mut bare = world_with(None, on());
    bare.ctl.on_clipboard_change(&copied("unsealed"));
    assert_eq!(bare.ctl.recent_entries().len(), 0);
    assert_eq!(bare.ctl.store().recent().expect("recent").len(), 0);
}

/// A small RGBA PNG of one colour.
fn png_of(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    writer
        .write_image_data(&vec![90; (width * height * 4) as usize])
        .expect("data");
    writer.finish().expect("finish");
    out
}

#[test]
fn using_a_rich_entry_writes_text_html_rtf() {
    use snipdeck_platform::payload::Data;
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&ClipboardObservation {
        html: Some("<b>bold</b>".to_owned()),
        rtf: Some(b"{\\rtf1 bold}".to_vec()),
        ..copied("bold")
    });
    let id = w.ctl.recent_entries()[0].id;
    w.ctl.recent_use(id, UseMode::Copy);
    let written = &w.ctl.services().clipboard.written;
    assert_eq!(written.len(), 1);
    assert_eq!(
        written[0].data(),
        [
            Data::Text("bold".to_owned()),
            Data::Html("<b>bold</b>".to_owned()),
            Data::Rtf(b"{\\rtf1 bold}".to_vec()),
        ]
    );
}

#[test]
fn pasting_a_rich_entry_as_plain_text_writes_the_text_alone() {
    use snipdeck_platform::payload::Data;
    let mut w = recent_world_at_outlook();
    w.ctl.on_clipboard_change(&ClipboardObservation {
        html: Some("<b>bold</b>".to_owned()),
        rtf: Some(b"{\\rtf1 bold}".to_vec()),
        ..copied("bold")
    });
    let id = w.ctl.recent_entries()[0].id;
    w.ctl.recent_use(id, UseMode::PastePlain);
    let services = w.ctl.services();
    assert_eq!(services.keyboard.sent.len(), 1, "Ctrl+V went out");
    assert!(
        services
            .clipboard
            .written
            .iter()
            .all(|p| p.data() == [Data::Text("bold".to_owned())]),
        "no HTML or RTF was pasted"
    );
}

#[test]
fn promoting_an_image_makes_an_image_item() {
    use snipdeck_platform::payload::Data;
    let mut w = recent_world();
    let png = png_of(12, 8);
    w.ctl.on_clipboard_change(&ClipboardObservation {
        image: Some(png.clone()),
        source_app: Some("snippingtool.exe".to_owned()),
        ..ClipboardObservation::default()
    });
    let entries = w.ctl.recent_entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].kind, snipdeck_store::RecentKind::Image);
    let before = w.ctl.store().items(w.links_list).expect("items").len();
    w.ctl.recent_promote(entries[0].id, w.links_list);
    let items = w.ctl.store().items(w.links_list).expect("items");
    assert_eq!(items.len(), before + 1);
    assert_eq!(items[0].kind, snipdeck_core::ItemKind::Image);
    assert_eq!(w.ctl.recent_entries().len(), 1, "the entry stays");
    // Using it puts the same PNG back.
    w.ctl.recent_copy(entries[0].id);
    assert_eq!(
        w.ctl.services().clipboard.written[0].data(),
        [Data::Png(png)]
    );
}

#[test]
fn a_moved_file_says_so() {
    let dir = tempfile::tempdir().expect("dir");
    let kept = dir.path().join("kept.txt");
    std::fs::write(&kept, b"still here").expect("write");
    let gone = dir.path().join("gone.txt");
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&ClipboardObservation {
        files: vec![gone.to_string_lossy().into_owned()],
        source_app: Some("explorer.exe".to_owned()),
        ..ClipboardObservation::default()
    });
    let id = w.ctl.recent_entries()[0].id;
    assert_eq!(w.ctl.recent_use(id, UseMode::Copy), UseResult::Failed);
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::FileMoved
    );
    assert_eq!(w.ctl.services().clipboard.written.len(), 0);
    let before = w.ctl.store().items(w.links_list).expect("items").len();
    w.ctl.recent_promote(id, w.links_list);
    assert_eq!(
        w.ctl.store().items(w.links_list).expect("items").len(),
        before
    );
    // A file that is still there is read now and saved as a File item.
    w.ctl.on_clipboard_change(&ClipboardObservation {
        files: vec![kept.to_string_lossy().into_owned()],
        source_app: Some("explorer.exe".to_owned()),
        ..ClipboardObservation::default()
    });
    let id = w.ctl.recent_entries()[0].id;
    w.ctl.recent_promote(id, w.links_list);
    let items = w.ctl.store().items(w.links_list).expect("items");
    assert_eq!(items.len(), before + 1);
    assert_eq!(items[0].kind, snipdeck_core::ItemKind::File);
}

#[test]
fn some_missing_files_still_paste_the_rest_and_say_so() {
    use snipdeck_platform::payload::Data;
    let dir = tempfile::tempdir().expect("dir");
    let kept = dir.path().join("kept.txt");
    std::fs::write(&kept, b"still here").expect("write");
    let gone = dir.path().join("gone.txt");
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&ClipboardObservation {
        files: vec![
            gone.to_string_lossy().into_owned(),
            kept.to_string_lossy().into_owned(),
        ],
        source_app: Some("explorer.exe".to_owned()),
        ..ClipboardObservation::default()
    });
    let id = w.ctl.recent_entries()[0].id;
    assert!(matches!(
        w.ctl.recent_use(id, UseMode::Copy),
        UseResult::Done(_)
    ));
    let written = &w.ctl.services().clipboard.written;
    assert_eq!(written.len(), 1);
    let Data::Files(files) = &written[0].data()[0] else {
        panic!("{:?}", written[0]);
    };
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].name, "kept.txt");
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::FileMoved
    );
    // Saving does the same: the file that exists is saved, and the toast still says one is gone.
    let before = w.ctl.store().items(w.links_list).expect("items").len();
    w.ctl.recent_promote(id, w.links_list);
    assert_eq!(
        w.ctl.store().items(w.links_list).expect("items").len(),
        before + 1
    );
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::FileMoved
    );
}

// ---- The first-run question (Store policy 10.5: nothing is kept until Yes) ------------------

/// A world as a new install starts: unanswered, with the key provider the inbox needs.
fn new_install_world() -> World {
    let mut w = world_with(None, Settings::new_install());
    w.ctl.set_key_provider(Box::new(
        snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
    ));
    w
}

/// What the next start reads back from the saved file.
fn restarted(w: &World) -> Settings {
    Settings::from_json(&w.ctl.settings().to_json())
}

#[test]
fn a_new_install_asks_and_keeps_nothing_before_the_answer() {
    use snipdeck_platform::clipboard_watch::WatchGate;
    let mut w = new_install_world();
    let gate = WatchGate::new();
    w.ctl.set_recent_gate(gate.clone());
    assert!(w.ctl.recent_question_due());
    assert!(!w.ctl.recent_enabled());
    assert!(!gate.is_open(), "the listener stays closed");
    w.ctl.on_clipboard_change(&copied("before the answer"));
    assert_eq!(w.ctl.store().recent().expect("recent").len(), 0);
    assert!(w.ctl.view().recent_question, "the Panel shows the question");
}

#[test]
fn the_question_waits_while_the_welcome_tour_is_on_screen_and_is_not_asked_after_it() {
    let mut w = new_install_world();
    w.ctl.show_welcome_tour();
    assert!(!w.ctl.recent_question_due());
    w.ctl.tour_skip();
    assert!(
        !w.ctl.recent_question_due(),
        "leaving the tour answers the question"
    );
}

#[test]
fn an_old_file_that_never_recorded_an_answer_is_asked_and_keeps_nothing() {
    let old = Settings::from_json(r#"{"recent_history":true}"#);
    let mut w = world_with(None, old);
    w.ctl.set_key_provider(Box::new(
        snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
    ));
    assert!(w.ctl.recent_question_due());
    w.ctl.on_clipboard_change(&copied("an upgrade, unanswered"));
    assert_eq!(w.ctl.store().recent().expect("recent").len(), 0);
}

#[test]
fn yes_keeps_copies_is_saved_and_is_not_asked_again() {
    let mut w = new_install_world();
    w.ctl.set_recent_history(true);
    assert!(!w.ctl.recent_question_due());
    w.ctl.on_clipboard_change(&copied("after yes"));
    assert_eq!(w.ctl.recent_entries().len(), 1);
    let next_start = restarted(&w);
    assert!(next_start.recent_history && next_start.recent_history_asked);
}

#[test]
fn no_never_keeps_copies_is_saved_and_is_not_asked_again() {
    let mut w = new_install_world();
    w.ctl.set_recent_history(false);
    assert!(!w.ctl.recent_question_due());
    w.ctl.on_clipboard_change(&copied("after no"));
    assert_eq!(w.ctl.store().recent().expect("recent").len(), 0);
    let next_start = restarted(&w);
    assert!(!next_start.recent_history && next_start.recent_history_asked);
    let w2 = world_with(None, next_start);
    assert!(!w2.ctl.recent_question_due(), "no prompt on the next start");
}

#[test]
fn the_settings_switch_still_turns_the_inbox_on_and_off() {
    let mut w = new_install_world();
    w.ctl.set_recent_history(false);
    w.ctl.set_recent_history(true);
    w.ctl.on_clipboard_change(&copied("switched on"));
    assert_eq!(w.ctl.recent_entries().len(), 1);
    w.ctl.set_recent_history(false);
    assert_eq!(w.ctl.recent_entries().len(), 0);
    assert!(!w.ctl.recent_question_due());
}

// ---- Privacy limits: pause, size and age settings, switching off ----------------------------

#[test]
fn pause_history_survives_a_restart_until_the_user_resumes() {
    use snipdeck_platform::clipboard_watch::WatchGate;
    let mut w = recent_world();
    w.ctl.set_recent_paused(true);
    let next_start = restarted(&w);
    assert!(next_start.recent_paused, "saved with the settings");
    let mut w2 = world_with(None, next_start);
    w2.ctl.set_key_provider(Box::new(
        snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
    ));
    let gate = WatchGate::new();
    w2.ctl.set_recent_gate(gate.clone());
    assert!(w2.ctl.recent_paused());
    assert!(!gate.is_open(), "still paused after the restart");
    w2.ctl.on_clipboard_change(&copied("after the restart"));
    assert_eq!(w2.ctl.store().recent().expect("recent").len(), 0);
    w2.ctl.set_recent_paused(false);
    assert!(!restarted(&w2).recent_paused);
}

#[test]
fn the_entry_cap_and_the_days_are_the_settings() {
    let mut w = recent_world();
    w.ctl.update_settings(|s| s.recent_max_entries = 10);
    for i in 0..12 {
        w.ctl.on_clipboard_change(&copied(&format!("t{i}")));
    }
    assert_eq!(w.ctl.recent_entries().len(), 10);
    w.ctl.update_settings(|s| s.recent_max_days = 2);
    // 2 days (and a minute) after the last copy at the fixed clock.
    w.clock.set(at("2026-10-19T10:31:00Z"));
    w.ctl.prune_recent();
    assert_eq!(w.ctl.store().recent().expect("recent").len(), 0);
}

#[test]
fn an_entry_past_its_age_is_not_listed_even_before_any_prune() {
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("old"));
    w.clock.set(at("2026-10-25T10:29:00Z"));
    w.ctl.on_clipboard_change(&copied("fresh"));
    // Past 7 days for "old" only; no prune has run.
    w.clock.set(at("2026-10-25T10:31:00Z"));
    let texts: Vec<_> = w.ctl.recent_entries().into_iter().map(|e| e.text).collect();
    assert_eq!(texts, ["fresh"]);
    assert_eq!(w.ctl.main_recent_rows().len(), 1);
}

#[test]
fn switching_the_inbox_off_clears_it_by_default_and_keeping_is_the_explicit_choice() {
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("one"));
    w.ctl.set_recent_history(false);
    assert_eq!(w.ctl.store().recent().expect("recent").len(), 0, "cleared");
    w.ctl.set_recent_history(true);
    assert_eq!(w.ctl.recent_entries().len(), 0, "nothing comes back");

    w.ctl.on_clipboard_change(&copied("two"));
    w.ctl.set_recent_history_off_keeping_entries();
    assert!(!w.ctl.recent_enabled());
    assert_eq!(
        w.ctl.store().recent().expect("recent").len(),
        1,
        "kept on request"
    );
    assert_eq!(w.ctl.recent_entries().len(), 0, "and hidden");
}

#[test]
fn a_recent_text_can_be_saved_as_a_sensitive_item_sealed_and_without_a_preview() {
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&copied("a token worth hiding"));
    let id = w.ctl.recent_entries()[0].id;
    w.ctl.recent_promote_sensitive(id, w.links_list);
    let items = w.ctl.store().items(w.links_list).expect("items");
    assert!(items[0].sensitive, "saved as Sensitive");
    assert!(items[0].preview.is_empty(), "no plain preview");
    assert_eq!(
        crate::usecase::item_text(w.ctl.store(), items[0].id)
            .expect("text")
            .as_deref(),
        Some("a token worth hiding")
    );
    assert_eq!(w.ctl.recent_entries().len(), 1, "the entry stays");
    // The plain way is unchanged.
    w.ctl.recent_promote(id, w.links_list);
    assert!(!w.ctl.store().items(w.links_list).expect("items")[0].sensitive);
}

/// audit-4 recent 10: a Recent row follows the Panel's click settings like an item row does.
#[test]
fn a_recent_row_follows_the_click_settings() {
    use crate::controller::ClickKind;
    use crate::settings::{PanelClick, PanelEnter};
    let mut w = recent_world_at_outlook();
    w.ctl.on_clipboard_change(&copied("paste me"));
    let id = w.ctl.recent_entries()[0].id;
    let counts = |w: &World| {
        let s = w.ctl.services();
        (s.clipboard.written.len(), s.keyboard.sent.len())
    };
    // The default: one click pastes; the second press of a double click is not a second use.
    w.ctl.recent_click(id, ClickKind::Click);
    assert_eq!(counts(&w), (1, 1));
    w.ctl.recent_click(id, ClickKind::DoubleClick);
    assert_eq!(counts(&w), (1, 1));
    // "Double click uses": one click only selects.
    w.ctl
        .update_settings(|s| s.panel_click = PanelClick::Double);
    assert_eq!(w.ctl.recent_click(id, ClickKind::Click), Vec::new());
    assert_eq!(counts(&w), (1, 1));
    w.ctl.recent_click(id, ClickKind::DoubleClick);
    assert_eq!(counts(&w), (2, 2));
    // Enter set to copy: copies, sends no key.
    w.ctl.update_settings(|s| s.panel_enter = PanelEnter::Copy);
    w.ctl.recent_click(id, ClickKind::Enter);
    assert_eq!(counts(&w), (3, 2));
    // A middle click pins or opens an item; a clipboard entry is neither, so nothing happens.
    assert_eq!(w.ctl.recent_click(id, ClickKind::Middle), Vec::new());
    assert_eq!(counts(&w), (3, 2));
}

#[test]
fn a_recent_paste_waits_for_the_paste_still_restoring_the_clipboard() {
    let mut w = recent_world_at_outlook();
    w.ctl.on_clipboard_change(&copied("paste me"));
    let id = w.ctl.recent_entries()[0].id;
    w.ctl.use_item(w.ids[0], UseMode::Paste);
    assert!(
        w.ctl.paste_pending(),
        "the first paste's restore is still to come"
    );
    w.ctl.recent_use(id, UseMode::Paste);
    assert!(
        super::capture_stack::restore_came_between_two_writes(&w),
        "{:?}",
        w.ctl.services().clipboard.log
    );
}

/// A picture copied after "Erase library" is shown as itself, not as the erased library's picture
/// that had the same entry number.
#[test]
fn a_picture_copied_after_an_erase_does_not_show_the_erased_one() {
    let dir = tempfile::tempdir().expect("dir");
    let mut w = recent_world();
    let copy = |width, height| ClipboardObservation {
        image: Some(png_of(width, height)),
        source_app: Some("snippingtool.exe".to_owned()),
        ..ClipboardObservation::default()
    };
    let shown = |w: &World| {
        let entries = w.ctl.recent_entries();
        assert_eq!(entries.len(), 1, "one entry");
        let size = crate::binding::recent_thumb(entries[0].id, entries[0].thumb.as_deref()).size();
        (size.width, size.height)
    };
    w.ctl.on_clipboard_change(&copy(12, 8));
    assert_eq!(shown(&w), (12, 8));
    assert!(w.ctl.erase_library(dir.path(), true));
    w.ctl.on_clipboard_change(&copy(5, 9));
    assert_eq!(shown(&w), (5, 9), "the new picture's own thumbnail");
}

/// The same after "Rebuild from backup", which opens a fresh library too.
#[test]
fn a_picture_copied_after_a_rebuild_does_not_show_the_damaged_librarys() {
    use crate::controller::{ArchiveEnd, Begun};
    let dir = tempfile::tempdir().expect("dir");
    let mut w = recent_world();
    let copy = |width, height| ClipboardObservation {
        image: Some(png_of(width, height)),
        source_app: Some("snippingtool.exe".to_owned()),
        ..ClipboardObservation::default()
    };
    let shown = |w: &World| {
        let entries = w.ctl.recent_entries();
        assert_eq!(entries.len(), 1, "one entry");
        let size = crate::binding::recent_thumb(entries[0].id, entries[0].thumb.as_deref()).size();
        (size.width, size.height)
    };
    // An erase leaves the test's library on disk, where it can be backed up and rebuilt.
    assert!(w.ctl.erase_library(dir.path(), true));
    let Begun::Job(job) = w.ctl.begin_backup_now(dir.path()) else {
        panic!("a backup of a library on disk");
    };
    let _ = w.ctl.finish_archive(job.run());
    let backups = snipdeck_portable::backup::backups_dir(dir.path());
    let backup = snipdeck_portable::backup::list_backups(&backups).expect("list")[0]
        .path
        .clone();
    w.ctl.on_clipboard_change(&copy(12, 8));
    assert_eq!(shown(&w), (12, 8));
    let Begun::Job(mut job) = w.ctl.begin_rebuild_from_backup(dir.path(), &backup) else {
        panic!("a rebuild of a library on disk");
    };
    loop {
        match w.ctl.finish_archive(job.run()) {
            ArchiveEnd::Again(next) => job = next,
            ArchiveEnd::Rebuilt(done) => break assert!(done),
            _ => panic!("another end"),
        }
    }
    w.ctl.on_clipboard_change(&copy(5, 9));
    assert_eq!(shown(&w), (5, 9), "the new picture's own thumbnail");
}
