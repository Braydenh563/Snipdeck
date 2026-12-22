//! Searching, tabs, the board menu, the toggle hotkey and the Picker.

use super::use_paste::make_sensitive;
use super::*;
use crate::controller::BoardMenuEntry;

#[test]
fn searching_filters_rows_across_lists_and_resets_the_selection() {
    let mut w = world();
    w.ctl.move_selection(2);
    assert_eq!(w.ctl.view().selected, 2);
    w.ctl.set_query("docs");
    let view = w.ctl.view();
    assert_eq!(view.query, "docs");
    assert_eq!(view.rows.len(), 1);
    assert_eq!(view.rows[0].id, w.ids[4]);
    assert_eq!(view.selected, 0);
}

#[test]
fn picking_a_tab_shows_that_list_and_ends_the_search() {
    let mut w = world();
    w.ctl.set_query("one");
    w.ctl.select_tab(1);
    let view = w.ctl.view();
    assert_eq!(view.current_tab, 1);
    assert_eq!(view.query, "");
    assert_eq!(view.rows.len(), 1);
    assert_eq!(view.rows[0].id, w.ids[4]);
    w.ctl.select_tab(9);
    assert_eq!(
        w.ctl.view().current_tab,
        1,
        "an unknown tab changes nothing"
    );
    assert_eq!(w.ctl.model().list().map(|l| l.id), Some(w.links_list));
}

#[test]
fn the_board_menu_lists_boards_and_choosing_one_closes_it() {
    let mut w = world();
    w.ctl.open_board_menu();
    assert_eq!(
        w.ctl.view().board_menu,
        Some(vec![
            BoardMenuEntry::Board {
                name: "Work".to_owned(),
                current: true,
                accent: None,
                icon: None,
            },
            BoardMenuEntry::Separator,
            BoardMenuEntry::New,
            BoardMenuEntry::Manage,
        ])
    );
    w.ctl.choose_board(0);
    assert_eq!(w.ctl.view().board_menu, None);
    w.ctl.open_board_menu();
    w.ctl.close_board_menu();
    assert_eq!(w.ctl.view().board_menu, None);
}

#[test]
fn the_toggle_hotkey_hides_and_shows_and_rereads_the_target_on_show() {
    let mut w = world();
    assert!(w.ctl.visible());
    assert_eq!(
        w.ctl.on_hotkey(HotkeyAction::TogglePanel),
        [Effect::HidePanel]
    );
    assert!(!w.ctl.visible());
    w.targets.set(None);
    assert_eq!(
        w.ctl.on_hotkey(HotkeyAction::TogglePanel),
        [Effect::ShowPanel]
    );
    assert!(w.ctl.visible());
    assert_eq!(
        w.ctl.view().footer,
        Footer::Copies,
        "the Target was read on show"
    );
}

fn picker_titles(w: &World) -> Vec<String> {
    w.ctl
        .view()
        .picker
        .expect("the Picker is open")
        .rows
        .into_iter()
        .map(|r| r.title)
        .collect()
}

pub(super) fn pasted(w: &World) -> Vec<String> {
    w.ctl
        .services()
        .clipboard
        .written
        .iter()
        .filter_map(|p| match &p.data()[0] {
            Data::Text(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_picker_hotkey_opens_the_picker_over_the_library_and_again_closes_it() {
    let mut w = world();
    assert!(w.ctl.view().picker.is_none());
    assert_eq!(w.ctl.on_hotkey(HotkeyAction::Picker), []);
    let picker = w.ctl.view().picker.expect("open");
    assert_eq!(picker.rows.len(), 5, "every item of every list");
    assert_eq!(
        (picker.scope, picker.query.as_str(), picker.selected),
        (Scope::All, "", 0)
    );
    assert_eq!(
        picker.footer,
        Footer::PastesInto {
            app: "Outlook".into(),
            title: "New message".into()
        }
    );
    assert!(w.ctl.visible(), "the Panel is not touched");
    assert_eq!(w.ctl.on_hotkey(HotkeyAction::Picker), []);
    assert!(w.ctl.view().picker.is_none());
}

#[test]
fn the_picker_searches_by_scope_and_moves_a_selection() {
    let mut w = build(Opts {
        pinned: vec![1, 4],
        ..Opts::default()
    });
    w.ctl.on_hotkey(HotkeyAction::Picker);
    w.ctl.picker_query("docs");
    assert_eq!(picker_titles(&w), ["Docs"]);
    w.ctl.picker_query("");
    w.ctl.picker_scope(Scope::Pinned);
    assert_eq!(picker_titles(&w), ["Two", "Docs"]);
    assert_eq!(w.ctl.view().picker.expect("open").scope, Scope::Pinned);
    w.ctl.picker_scope(Scope::Board);
    assert_eq!(
        picker_titles(&w).len(),
        5,
        "everything is on the Work board"
    );
    w.ctl.picker_move(2);
    assert_eq!(w.ctl.view().picker.expect("open").selected, 2);
    w.ctl.picker_query("o");
    assert_eq!(w.ctl.view().picker.expect("open").selected, 0);
    // With the Picker shut these are ignored.
    w.ctl.close_picker();
    w.ctl.picker_query("x");
    w.ctl.picker_scope(Scope::All);
    w.ctl.picker_move(1);
    assert!(w.ctl.view().picker.is_none());
}

/// What the Picker's binding does on Enter: take the row, then use the item.
fn pick_and_use(ctl: &mut Ctl, index: usize, mode: UseMode) -> UseResult {
    match ctl.picker_take(index) {
        Some(item) => ctl.use_item(item, mode),
        None => UseResult::Failed,
    }
}

#[test]
fn enter_in_the_picker_pastes_counts_the_use_and_closes_it() {
    let mut w = world();
    w.ctl.on_hotkey(HotkeyAction::Picker);
    w.ctl.picker_query("two");
    let refocused = w.targets.refocus_count();
    assert_eq!(
        pick_and_use(&mut w.ctl, 0, UseMode::Paste),
        UseResult::Done(UseOutcome::Pasted)
    );
    assert!(w.ctl.view().picker.is_none());
    assert_eq!(pasted(&w), ["second"]);
    w.ctl.drain_paste();
    assert_eq!(uses(&w, w.ids[1]), 1);
    assert_eq!(w.ctl.services().keyboard.sent.len(), 1, "Ctrl+V was sent");
    assert_eq!(w.targets.refocus_count(), refocused + 1);
    assert!(w.ctl.view().toast.is_some());
}

#[test]
fn shift_enter_in_the_picker_only_copies() {
    let mut w = world();
    w.ctl.on_hotkey(HotkeyAction::Picker);
    assert_eq!(
        pick_and_use(&mut w.ctl, 0, UseMode::Copy),
        UseResult::Done(UseOutcome::Copied)
    );
    assert_eq!(w.ctl.services().keyboard.sent, Vec::<Vec<KeyEvent>>::new());
    assert_eq!(pasted(&w), ["first"]);
}

#[test]
fn a_number_key_takes_the_nth_row_and_a_missing_row_leaves_the_picker_open() {
    let mut w = world();
    w.ctl.on_hotkey(HotkeyAction::Picker);
    assert_eq!(w.ctl.picker_take_number(10), None);
    assert_eq!(w.ctl.picker_take_number(0), None);
    assert!(w.ctl.view().picker.is_some());
    assert_eq!(
        pick_and_use(&mut w.ctl, 9, UseMode::Paste),
        UseResult::Failed
    );
    assert!(w.ctl.view().picker.is_some(), "no such row: still open");
    assert_eq!(w.ctl.picker_take_number(2), Some(w.ids[1]));
    assert!(w.ctl.view().picker.is_none());
    // The use itself is a separate call, after the host has hidden the window.
    assert_eq!(
        w.ctl.use_item(w.ids[1], UseMode::Paste),
        UseResult::Done(UseOutcome::Pasted)
    );
}

#[test]
fn a_template_chosen_in_the_picker_closes_it_and_opens_the_fill_form() {
    let mut w = world();
    w.ctl.on_hotkey(HotkeyAction::Picker);
    w.ctl.picker_query("greeting");
    assert_eq!(
        pick_and_use(&mut w.ctl, 0, UseMode::Paste),
        UseResult::NeedsAnswers
    );
    let view = w.ctl.view();
    assert!(view.picker.is_none());
    assert_eq!(view.fill.expect("form").title, "Greeting");
    // And the other way: summoning the Picker drops a form that was open.
    w.ctl.on_hotkey(HotkeyAction::Picker);
    assert!(w.ctl.view().fill.is_none() && w.ctl.view().picker.is_some());
    // PANEL-22: and it says so instead of dropping the form silently.
    assert_eq!(
        w.ctl.view().toast.map(|t| t.message),
        Some(crate::toast::ToastMessage::FormClosed)
    );
}

#[test]
fn escape_closes_the_picker_and_hands_the_focus_back_once() {
    let mut w = world();
    w.ctl.on_hotkey(HotkeyAction::Picker);
    let refocused = w.targets.refocus_count();
    w.ctl.close_picker();
    assert!(w.ctl.view().picker.is_none());
    assert_eq!(w.targets.refocus_count(), refocused + 1);
    w.ctl.close_picker();
    assert_eq!(w.targets.refocus_count(), refocused + 1);
    assert_eq!(uses(&w, w.ids[0]), 0);
}

#[test]
fn clicking_away_dismisses_the_picker_without_taking_the_focus_back() {
    let mut w = world();
    w.ctl.on_hotkey(HotkeyAction::Picker);
    let refocused = w.targets.refocus_count();
    w.ctl.dismiss_picker();
    assert!(w.ctl.view().picker.is_none());
    assert_eq!(
        w.targets.refocus_count(),
        refocused,
        "the window the user clicked keeps the focus"
    );
    // Nothing open: nothing to do, and still no refocus.
    w.ctl.dismiss_picker();
    assert_eq!(w.targets.refocus_count(), refocused);
    assert_eq!(uses(&w, w.ids[0]), 0);
}

#[test]
fn the_target_is_read_when_the_picker_opens_and_kept_while_it_is_open() {
    let mut w = world();
    // The user moved to a window with nothing to paste into; the controller has not heard.
    w.targets.set(None);
    assert!(matches!(w.ctl.view().footer, Footer::PastesInto { .. }));
    w.ctl.on_hotkey(HotkeyAction::Picker);
    assert_eq!(w.ctl.view().picker.expect("open").footer, Footer::Copies);

    // The Picker itself takes the foreground: that must not become the Target.
    w.targets.set(Some(outlook()));
    w.ctl.on_target_changed();
    assert_eq!(w.ctl.view().picker.expect("open").footer, Footer::Copies);
    w.ctl.close_picker();
    w.ctl.on_target_changed();
    assert!(matches!(w.ctl.view().footer, Footer::PastesInto { .. }));
}

#[test]
fn the_picker_closes_when_the_user_switches_to_another_app_and_does_not_steal_the_focus() {
    let mut w = world();
    w.ctl.open_picker();
    // The Picker taking the foreground itself leaves the Target as it was: it stays.
    w.ctl.on_foreground_changed();
    assert!(w.ctl.picker().is_some(), "same Target: still open");
    let refocused = w.targets.refocus_count();
    w.targets.set(Some(Target {
        app: "chrome.exe".into(),
        title: "Docs".into(),
        elevated: false,
        window: 0,
        focus: Focus::Caret,
    }));
    w.ctl.on_foreground_changed();
    assert!(w.ctl.picker().is_none(), "another app: closed");
    assert_eq!(
        w.targets.refocus_count(),
        refocused,
        "the focus is left where the user put it"
    );
}

// UX-26: holding Space on a sensitive Picker row reveals it, as in the Main window and the Panel.
#[test]
fn holding_space_in_the_picker_reveals_only_a_sensitive_row_and_closing_ends_it() {
    let mut w = world();
    let secret = w.ids[0];
    super::use_paste::make_sensitive(&mut w, secret);
    w.ctl.open_picker();
    let at = w
        .ctl
        .view()
        .picker
        .expect("open")
        .rows
        .iter()
        .position(|r| r.id == w.ids[0])
        .expect("the secret is a result");
    let other = usize::from(at == 0);
    assert_eq!(w.ctl.view().picker.expect("open").revealed, None);
    w.ctl.picker_reveal(other, true);
    assert_eq!(
        w.ctl.view().picker.expect("open").revealed,
        None,
        "a plain row never reveals"
    );
    w.ctl.picker_reveal(at, true);
    assert_eq!(w.ctl.view().picker.expect("open").revealed, Some(at));
    w.ctl.picker_reveal(at, false);
    assert_eq!(w.ctl.view().picker.expect("open").revealed, None);
    w.ctl.picker_reveal(at, true);
    w.ctl.close_picker();
    w.ctl.open_picker();
    assert_eq!(
        w.ctl.view().picker.expect("open").revealed,
        None,
        "a reopened Picker starts hidden"
    );
}

// A revealed sensitive Picker row carries the decrypted text (its stored preview is always empty).
#[test]
fn a_revealed_sensitive_picker_row_shows_the_text_and_a_lock_hides_it_again() {
    let mut w = world();
    let secret = w.ids[0];
    let text = usecase::item_text(&w.ctl.store, secret)
        .expect("text")
        .expect("some");
    make_sensitive(&mut w, secret);
    w.ctl.open_picker();
    let at = w
        .ctl
        .view()
        .picker
        .expect("open")
        .rows
        .iter()
        .position(|r| r.id == secret)
        .expect("the secret is a result");
    assert_eq!(w.ctl.view().picker.expect("open").rows[at].preview, "");
    w.ctl.picker_reveal(at, true);
    let view = w.ctl.view().picker.expect("open");
    assert_eq!(view.revealed, Some(at));
    assert_ne!(text, "", "the item has text to reveal");
    assert_eq!(
        view.rows[at].preview, text,
        "the revealed row shows the text"
    );
    w.ctl.lock.set = true;
    w.ctl.lock_now();
    assert_eq!(w.ctl.picker_revealed, None, "a lock ends the reveal");
}

#[test]
fn the_pickers_empty_state_opens_the_panel_and_closes_the_picker() {
    let mut w = world();
    w.ctl.open_picker();
    assert!(w.ctl.picker().is_some());
    w.ctl.picker_open_panel();
    assert!(w.ctl.picker().is_none());
    assert!(w.ctl.visible());
}

#[test]
fn the_picker_starts_on_the_scope_it_was_left_on_and_falls_back_without_a_list() {
    let mut w = world();
    w.ctl.on_hotkey(HotkeyAction::Picker);
    w.ctl.picker_scope(Scope::List);
    w.ctl.close_picker();
    w.ctl.on_hotkey(HotkeyAction::Picker);
    assert_eq!(w.ctl.view().picker.expect("open").scope, Scope::List);
    w.ctl.picker_scope(Scope::Pinned);
    w.ctl.close_picker();
    w.ctl.on_hotkey(HotkeyAction::Picker);
    assert_eq!(w.ctl.view().picker.expect("open").scope, Scope::Pinned);
}

#[test]
fn ctrl_p_in_the_picker_pins_and_unpins_the_row_and_keeps_the_search() {
    let mut w = world();
    w.ctl.on_hotkey(HotkeyAction::Picker);
    w.ctl.picker_query("o");
    let before = picker_titles(&w);
    let id = w.ctl.view().picker.expect("open").rows[1].id;
    w.ctl.picker_pin(1);
    assert!(w.ctl.store().item(id).expect("item").pinned);
    let view = w.ctl.view().picker.expect("still open");
    assert_eq!(view.query, "o", "the search stays");
    assert_eq!(view.selected, 0, "a pin does not move the cursor");
    w.ctl.picker_pin(1);
    assert!(!w.ctl.store().item(id).expect("item").pinned);
    assert_eq!(picker_titles(&w).len(), before.len());
    w.ctl.picker_pin(99);
}

#[test]
fn ctrl_d_in_the_picker_duplicates_the_row_and_the_list_shows_the_copy() {
    let mut w = world();
    w.ctl.on_hotkey(HotkeyAction::Picker);
    w.ctl.picker_scope(Scope::Board);
    let before = picker_titles(&w).len();
    w.ctl.picker_duplicate(0);
    assert_eq!(picker_titles(&w).len(), before + 1);
    w.ctl.picker_duplicate(99);
    assert_eq!(picker_titles(&w).len(), before + 1);
}

#[test]
fn delete_in_the_picker_trashes_the_row_with_an_undo_toast() {
    let mut w = world();
    w.ctl.on_hotkey(HotkeyAction::Picker);
    w.ctl.picker_scope(Scope::Board);
    let before = picker_titles(&w).len();
    w.ctl.picker_trash(0);
    assert_eq!(picker_titles(&w).len(), before - 1);
    assert!(w.ctl.view().toast.is_some(), "the Undo toast");
}

// Audit round 6, row 50: the Undo button of the toast is in the Panel, out of reach of the Picker's keyboard.
#[test]
fn ctrl_z_in_the_picker_brings_back_what_was_deleted_there() {
    let mut w = world();
    w.ctl.on_hotkey(HotkeyAction::Picker);
    w.ctl.picker_scope(Scope::Board);
    let before = picker_titles(&w);
    w.ctl.picker_trash(1);
    w.ctl.picker_trash(1);
    assert_eq!(picker_titles(&w).len(), before.len() - 2);
    w.ctl.picker_undo();
    assert_eq!(picker_titles(&w).len(), before.len() - 1);
    w.ctl.picker_undo();
    assert_eq!(picker_titles(&w), before, "both are back, in their places");
    w.ctl.picker_undo();
    assert_eq!(
        picker_titles(&w),
        before,
        "and then there is nothing left to take back"
    );
}

#[test]
fn ctrl_z_in_the_picker_leaves_a_step_made_before_it_opened() {
    let mut w = world();
    w.ctl.on_hotkey(HotkeyAction::Picker);
    w.ctl.picker_scope(Scope::Board);
    let all = picker_titles(&w).len();
    w.ctl.picker_trash(0);
    w.ctl.close_picker();
    w.ctl.on_hotkey(HotkeyAction::Picker);
    w.ctl.picker_undo();
    assert_eq!(
        picker_titles(&w).len(),
        all - 1,
        "that delete belongs to the last visit"
    );
    w.ctl.undo();
    w.ctl.close_picker();
    w.ctl.on_hotkey(HotkeyAction::Picker);
    assert_eq!(
        picker_titles(&w).len(),
        all,
        "the Panel's Undo still has it"
    );
}

#[test]
fn a_palette_the_panel_asked_for_acts_on_the_panel_row_not_on_mains_cursor() {
    let mut w = world();
    w.ctl.move_selection(2);
    let id = w.ctl.view().rows[2].id;
    assert_eq!(w.ctl.ask_commands(), [Effect::OpenCommands]);
    assert_eq!(
        w.ctl.palette_item_pinned(),
        None,
        "not until the palette opens"
    );
    w.ctl.palette_opened();
    assert_eq!(w.ctl.palette_item_pinned(), Some(false));
    w.ctl.run_command(crate::commands::Command::PinItem, 0);
    assert!(w.ctl.store().item(id).expect("item").pinned);
    assert_eq!(
        w.ctl.palette_item_pinned(),
        None,
        "the Panel's row serves one command"
    );
    // A palette opened in Main alone has no Panel row.
    w.ctl.palette_opened();
    assert_eq!(w.ctl.palette_item_pinned(), None);
}

#[test]
fn the_pickers_tag_scope_steps_through_tags_and_opens_on_the_last_one() {
    use snipdeck_core::{Name, Tag};
    use snipdeck_store::TagRepo;
    let mut w = world();
    let (alpha, beta) = (
        Tag::new(Name::new("alpha").expect("name")),
        Tag::new(Name::new("beta").expect("name")),
    );
    for tag in [&alpha, &beta] {
        w.ctl.store.insert_tag(tag).expect("tag");
    }
    for (id, tag) in [(w.ids[0], &alpha), (w.ids[1], &beta), (w.ids[2], &beta)] {
        let mut item = w.ctl.store.item(id).expect("item");
        item.tags.insert(tag.id);
        w.ctl.store.update_item(&item, None).expect("update");
    }
    w.ctl.open_picker();
    w.ctl.picker_scope(crate::picker::Scope::Tag);
    let view = w.ctl.view().picker.expect("open");
    assert_eq!((view.tag.as_str(), view.rows.len()), ("alpha", 1));
    // Stepping needs the Tag scope; a step elsewhere is ignored.
    w.ctl.picker_step_tag(1);
    let view = w.ctl.view().picker.expect("open");
    assert_eq!((view.tag.as_str(), view.rows.len()), ("beta", 2));
    // Closed and opened again, it is still on beta.
    w.ctl.close_picker();
    w.ctl.open_picker();
    let view = w.ctl.view().picker.expect("open");
    assert_eq!(view.scope, crate::picker::Scope::Tag);
    assert_eq!((view.tag.as_str(), view.rows.len()), ("beta", 2));
    w.ctl.picker_scope(crate::picker::Scope::All);
    w.ctl.picker_step_tag(1);
    assert_eq!(
        w.ctl.view().picker.expect("open").tag,
        "beta",
        "no step outside the tag scope"
    );
}

#[test]
fn the_picker_preview_shows_the_whole_text_of_the_selected_row_and_never_a_secret() {
    let mut w = world();
    let long = "line one\n".repeat(200);
    let list = w.links_list;
    let long_id = add(&mut w.ctl.store, list, ItemKind::Text, "Long note", &long);
    w.ctl.open_picker();
    assert!(
        w.ctl.view().picker.expect("picker").detail.is_none(),
        "closed until asked"
    );
    w.ctl.picker_query("Long note");
    w.ctl.picker_toggle_detail();
    let detail = w
        .ctl
        .view()
        .picker
        .expect("picker")
        .detail
        .expect("the preview is open");
    assert!(!detail.hidden);
    assert!(
        detail.text.starts_with("line one\nline one") && detail.text.chars().count() > 200,
        "more than the 200-character list preview: {}",
        detail.text.chars().count()
    );
    assert!(detail.text.ends_with('…'), "a very long text is cut short");
    // A short text is shown whole, and the preview follows the selection.
    w.ctl.picker_query("Two");
    let detail = w.ctl.view().picker.expect("picker").detail.expect("open");
    assert_eq!(detail.text, "second");
    // A sensitive item shows nothing of itself.
    w.ctl.close_picker();
    make_sensitive(&mut w, long_id);
    w.ctl.open_picker();
    w.ctl.picker_query("Long note");
    let detail = w.ctl.view().picker.expect("picker").detail.expect("open");
    assert!(detail.hidden && detail.text.is_empty());
    // A search that finds nothing keeps the pane open and empty: the window does not change height.
    w.ctl.picker_query("no such thing anywhere");
    let detail = w.ctl.view().picker.expect("picker").detail.expect("open");
    assert!(!detail.hidden && detail.text.is_empty());
    // Asking again closes it; it stays as it was left for the next summon.
    w.ctl.picker_toggle_detail();
    assert!(w.ctl.view().picker.expect("picker").detail.is_none());
}

#[test]
fn the_small_windows_view_equals_the_matching_fields_of_the_whole_view() {
    let mut w = world();
    let same = |w: &World| {
        let (side, whole) = (w.ctl.side_view(), w.ctl.view());
        assert_eq!(side.picker, whole.picker);
        assert_eq!(side.fill, whole.fill);
        assert_eq!(side.toast, whole.toast);
        assert_eq!(side.footer, whole.footer);
        assert_eq!(
            (
                side.dark,
                side.high_contrast,
                side.accent,
                side.reduced_motion
            ),
            (
                whole.dark,
                whole.high_contrast,
                whole.accent,
                whole.reduced_motion
            )
        );
        whole
    };
    assert!(same(&w).picker.is_none());
    assert_eq!(w.ctl.on_hotkey(HotkeyAction::Picker), []);
    assert!(same(&w).picker.is_some(), "an open Picker is in both");
}

// A revealed secret is cut like every other preview: leading blank lines do not leave the one-line row empty.
#[test]
fn a_revealed_secret_that_starts_with_a_newline_shows_its_first_text() {
    use snipdeck_core::{Content, Format, Formats, Inline};
    let mut w = world();
    let id = w.ids[0];
    let body = Inline::new(b"\n\n  hunter2".to_vec()).expect("inline");
    let formats = Formats::new(vec![Format::Text(Content::Inline(body))]).expect("formats");
    let mut item = w.ctl.store.item(id).expect("item");
    item.sensitive = true;
    item.preview.clear();
    w.ctl
        .store
        .update_item(&item, Some(&formats))
        .expect("update");
    w.ctl.open_picker();
    let at = w
        .ctl
        .view()
        .picker
        .expect("open")
        .rows
        .iter()
        .position(|r| r.id == id)
        .expect("the secret is a result");
    w.ctl.picker_reveal(at, true);
    assert_eq!(
        w.ctl.view().picker.expect("open").rows[at].preview,
        "hunter2"
    );
}

fn program(app: &str) -> Target {
    Target {
        app: app.into(),
        title: "Untitled".into(),
        elevated: false,
        window: 0,
        focus: Focus::Caret,
    }
}

/// What the Picker lists with nothing typed, opened over `app`.
fn picker_order(w: &mut World, app: &str) -> Vec<ItemId> {
    w.targets.set(Some(program(app)));
    w.ctl.open_picker();
    let ids = w
        .ctl
        .picker()
        .expect("open")
        .rows()
        .iter()
        .map(|r| r.id)
        .collect();
    w.ctl.close_picker();
    ids
}

fn paste_in(w: &mut World, app: &str, item: ItemId, minute: u32) {
    w.clock.set(at(&format!("2026-10-17T10:{minute:02}:00Z")));
    w.targets.set(Some(program(app)));
    w.ctl.on_target_changed();
    w.ctl.use_item(item, UseMode::Paste);
    // The earlier clipboard goes back before the next paste.
    w.ctl.services.timing.now += std::time::Duration::from_secs(1);
    w.ctl.paste_tick();
}

#[test]
fn the_picker_lists_first_what_was_used_in_the_program_it_opened_over() {
    let mut w = world();
    let (mail, code) = (w.ids[0], w.ids[1]);
    paste_in(&mut w, "OUTLOOK.EXE", mail, 1);
    paste_in(&mut w, "code.exe", code, 2);
    // Used last anywhere is `code`; in Outlook it is `mail`.
    assert_eq!(picker_order(&mut w, "outlook.exe")[..2], [mail, code]);
    assert_eq!(picker_order(&mut w, "code.exe")[..2], [code, mail]);
    // A program nothing was used in: used last first, as before.
    assert_eq!(picker_order(&mut w, "notepad.exe")[..2], [code, mail]);
}

#[test]
fn switching_it_off_goes_back_to_used_last_and_forgets_the_programs() {
    let mut w = world();
    let (mail, code) = (w.ids[0], w.ids[1]);
    paste_in(&mut w, "outlook.exe", mail, 1);
    paste_in(&mut w, "code.exe", code, 2);
    w.ctl.update_settings(|s| s.picker_app_first = false);
    assert_eq!(w.ctl.settings().picker_app_uses.len(), 0);
    assert_eq!(picker_order(&mut w, "outlook.exe")[..2], [code, mail]);
    // And nothing new is kept.
    paste_in(&mut w, "outlook.exe", mail, 3);
    assert_eq!(w.ctl.settings().picker_app_uses.len(), 0);
}

#[test]
fn a_copy_that_was_asked_for_is_not_counted_for_the_program_in_front() {
    let mut w = world();
    let item = w.ids[0];
    w.targets.set(Some(program("outlook.exe")));
    w.ctl.on_target_changed();
    w.ctl.use_item(item, UseMode::Copy);
    assert_eq!(w.ctl.settings().picker_app_uses.len(), 0);
}

#[test]
fn the_recent_scope_keeps_history_order_and_the_others_start_with_this_program() {
    let mut w = world();
    let (mail, code) = (w.ids[0], w.ids[1]);
    paste_in(&mut w, "outlook.exe", mail, 1);
    paste_in(&mut w, "code.exe", code, 2);
    w.targets.set(Some(program("outlook.exe")));
    w.ctl.open_picker();
    let order = |w: &World| -> Vec<ItemId> {
        w.ctl
            .picker()
            .expect("open")
            .rows()
            .iter()
            .map(|r| r.id)
            .collect()
    };
    w.ctl.picker_scope(Scope::Recent);
    assert_eq!(order(&w)[..2], [code, mail]);
    w.ctl.picker_scope(Scope::Board);
    assert_eq!(order(&w)[..2], [mail, code]);
    // An item key reads the library again: the program's items stay first.
    w.ctl.picker_scope(Scope::All);
    w.ctl.picker_pin(1);
    assert_eq!(order(&w)[..2], [mail, code]);
}

#[test]
fn what_is_taken_from_the_picker_and_pasted_is_first_the_next_time() {
    let mut w = world();
    w.targets.set(Some(program("outlook.exe")));
    w.ctl.open_picker();
    let taken = w.ctl.picker_take(1).expect("the second row");
    w.ctl.use_item(taken, UseMode::Paste);
    w.ctl.services.timing.now += std::time::Duration::from_secs(1);
    w.ctl.paste_tick();
    let first = w.ids[0];
    paste_in(&mut w, "code.exe", first, 5);
    assert_eq!(picker_order(&mut w, "outlook.exe")[0], taken);
}

#[test]
fn erasing_the_library_forgets_which_programs_used_what() {
    let temp = tempfile::tempdir().expect("dir");
    let mut w = world();
    let first = w.ids[0];
    paste_in(&mut w, "outlook.exe", first, 1);
    assert_ne!(w.ctl.settings().picker_app_uses.len(), 0);
    assert!(w.ctl.erase_library(temp.path(), false));
    assert_eq!(w.ctl.settings().picker_app_uses.len(), 0);
}

#[test]
fn resetting_the_panel_section_and_its_undo_bring_the_switch_back() {
    let mut w = world();
    w.ctl.update_settings(|s| s.picker_app_first = false);
    w.ctl.reset_settings_section(3);
    assert!(w.ctl.settings().picker_app_first);
    assert!(w.ctl.undo_settings_reset().is_some());
    assert!(!w.ctl.settings().picker_app_first);
    assert_eq!(w.ctl.settings().picker_app_uses.len(), 0);
}
