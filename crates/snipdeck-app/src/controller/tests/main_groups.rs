//! Groups in the Main window's lists: the same controller paths as the Panel, driven by the Main window's rows.

use super::*;
use crate::main_window::{Section, SelectMode};

/// Opens the Replies list (One, Two, Three, Greeting) in the Main window.
fn open_replies() -> World {
    let mut w = world();
    let board = w.ctl.store().boards().expect("boards")[0].id;
    let replies = w.ctl.store().lists(board).expect("lists")[0].id;
    w.ctl.main_open(Section::List(replies));
    w
}

/// Row shapes: `(title, is header, grouped)`.
fn shape(w: &mut World) -> Vec<(String, bool, bool)> {
    w.ctl
        .main_screen()
        .rows
        .iter()
        .map(|r| (r.title.clone(), r.header.is_some(), r.depth > 0))
        .collect()
}

fn group_first_two(w: &mut World) {
    w.ctl.main_select(0, SelectMode::Replace);
    w.ctl.main_select(1, SelectMode::Toggle);
    w.ctl.main_group_marked(0);
}

/// `[Group] One Two [Second] Three Greeting`.
fn two_groups(w: &mut World) {
    group_first_two(w);
    w.ctl.main_select(3, SelectMode::Replace);
    w.ctl.main_select(4, SelectMode::Toggle);
    w.ctl.main_group_marked(3);
    w.ctl.main_group_rename(3, "Second");
}

#[test]
fn ctrl_g_groups_the_selected_rows_as_one_undo_step_and_starts_the_rename() {
    let mut w = open_replies();
    group_first_two(&mut w);
    let screen = w.ctl.main_screen();
    assert_eq!(screen.rows.len(), 5, "a header joins the four items");
    assert_eq!(screen.rows[0].header.as_ref().map(|h| h.count), Some(2));
    assert!(screen.rows[1].depth > 0 && screen.rows[2].depth > 0 && screen.rows[3].depth == 0);
    assert_eq!(screen.rename_row, Some(0), "the new header starts renaming");
    assert_eq!(screen.selected_count, 0, "the marks are spent");
    w.ctl.undo();
    assert_eq!(w.ctl.main_screen().rows.len(), 4, "one Undo ungroups");
    w.ctl.redo();
    assert!(w.ctl.main_screen().rows[0].header.is_some());
}

#[test]
fn ctrl_g_on_the_cursor_row_alone_groups_that_item() {
    let mut w = open_replies();
    w.ctl.main_group_marked(2);
    let rows = shape(&mut w);
    assert_eq!(rows.len(), 5);
    assert!(rows[2].1 && rows[3].2, "Three sits under its own header");
}

#[test]
fn a_list_that_sorts_itself_offers_manual_order_instead_of_grouping() {
    let mut w = open_replies();
    let board = w.ctl.store().boards().expect("boards")[0].id;
    let id = w.ctl.store().lists(board).expect("lists")[0].id;
    w.ctl.set_list_sort(id, snipdeck_core::Sort::MOST_USED);
    w.ctl.main_select(0, SelectMode::Replace);
    w.ctl.main_group_marked(0);
    assert_eq!(shape(&mut w).iter().filter(|r| r.1).count(), 0);
    assert!(
        matches!(
            w.ctl.main_screen().toast.map(|t| t.message),
            Some(ToastMessage::SwitchToManual { .. })
        ),
        "the toast offers manual order"
    );
}

#[test]
fn a_header_collapses_and_expands_and_the_cursor_stays_on_it() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_group_collapse(0, Some(true));
    assert_eq!(shape(&mut w).len(), 3, "header + Three + Greeting");
    assert_eq!(w.ctl.main_screen().cursor, 0);
    assert!(
        w.ctl.main_screen().rows[0]
            .header
            .as_ref()
            .is_some_and(|h| h.collapsed)
    );
    w.ctl.main_group_collapse(0, None);
    assert_eq!(shape(&mut w).len(), 5, "None toggles");
    w.ctl.main_group_collapse(0, Some(false));
    assert_eq!(shape(&mut w).len(), 5, "already open: nothing changes");
}

#[test]
fn renaming_a_group_is_undoable_and_an_empty_name_does_nothing() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_group_rename(0, "Work");
    assert_eq!(w.ctl.main_screen().rows[0].title, "Work");
    w.ctl.main_group_rename(0, "  ");
    assert_eq!(w.ctl.main_screen().rows[0].title, "Work");
    w.ctl.undo();
    assert_eq!(w.ctl.main_screen().rows[0].title, "Group");
}

#[test]
fn f2_on_a_header_asks_the_window_to_rename_it_in_place() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_group_rename_ended();
    let before = w.ctl.main_screen().rename_seq;
    w.ctl.main_group_rename_start(0);
    let screen = w.ctl.main_screen();
    assert_eq!(screen.rename_row, Some(0));
    assert_eq!(screen.rename_seq, before + 1);
    w.ctl.main_group_rename_ended();
    assert_eq!(w.ctl.main_screen().rename_row, None);
    w.ctl.main_group_rename_start(1);
    assert_eq!(
        w.ctl.main_screen().rename_row,
        None,
        "an item row has no header to rename"
    );
}

#[test]
fn ungroup_keeps_the_items_and_undo_brings_the_header_back() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_group_ungroup(0);
    assert_eq!(shape(&mut w).len(), 4);
    w.ctl.undo();
    assert!(shape(&mut w)[0].1);
}

#[test]
fn delete_group_trashes_the_header_and_its_items_in_one_undo() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_group_delete(0);
    assert_eq!(shape(&mut w).len(), 2);
    assert!(w.ctl.main_screen().toast.expect("toast").undo);
    w.ctl.undo();
    assert_eq!(shape(&mut w).len(), 5, "items and header are back");
}

#[test]
fn a_header_is_never_selected_and_select_all_leaves_it_out() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_select(0, SelectMode::Replace);
    assert_eq!(w.ctl.main_screen().selected_count, 0);
    w.ctl.main_select_all();
    assert_eq!(w.ctl.main_screen().selected_count, 4);
}

#[test]
fn dragging_a_group_down_onto_the_next_group_moves_it_below() {
    let mut w = open_replies();
    two_groups(&mut w);
    let before = shape(&mut w);
    w.ctl.main_drop_row(0, 3);
    assert_eq!(shape(&mut w), [&before[3..], &before[..3]].concat());
    w.ctl.undo();
    assert_eq!(shape(&mut w), before, "one Undo puts it back");
}

#[test]
fn dragging_an_item_onto_a_header_joins_that_group_at_its_top() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_drop_row(4, 0);
    let rows = shape(&mut w);
    assert_eq!(rows[0].0, "Group");
    assert_eq!(rows[1].0, "Greeting", "it joined at the top");
    assert!(rows[1].2);
    w.ctl.undo();
    assert_eq!(shape(&mut w).len(), 5);
    assert_eq!(shape(&mut w)[1].0, "One");
}

#[test]
fn dropping_an_item_on_the_top_half_of_the_first_header_puts_it_above_the_group() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_drop_row_above(4, 0);
    let rows = shape(&mut w);
    assert_eq!(rows[0].0, "Greeting", "the item is the new first row");
    assert!(!rows[0].1 && !rows[0].2, "it is an item outside any group");
    assert_eq!(rows[1].0, "Group", "the group follows it");
    w.ctl.undo();
    assert_eq!(shape(&mut w)[0].0, "Group", "one Undo puts it back");
    assert_eq!(shape(&mut w).len(), 5);
}

#[test]
fn alt_arrows_on_a_header_move_the_whole_group_one_step() {
    let mut w = open_replies();
    two_groups(&mut w);
    w.ctl.main_select(3, SelectMode::Replace);
    w.ctl.main_reorder_items(-1);
    let rows = shape(&mut w);
    assert_eq!(
        rows[0].0, "Second",
        "the second group moved above the first"
    );
    assert_eq!(rows[1].0, "Three");
    assert_eq!(
        w.ctl.main_screen().cursor,
        0,
        "the cursor follows the header"
    );
    w.ctl.main_reorder_items(-1);
    assert_eq!(
        shape(&mut w)[0].0,
        "Second",
        "at the top there is nowhere to go"
    );
    w.ctl.main_reorder_items(1);
    assert_eq!(shape(&mut w)[0].0, "Group");
}

/// Gives the first `n` rows of the open list the Red label.
fn label_first_rows_red(w: &mut World, n: usize) {
    let ids: Vec<_> = w
        .ctl
        .main_screen()
        .rows
        .iter()
        .take(n)
        .filter_map(|r| match r.key {
            crate::main_window::Key::Item(id) => Some(id),
            _ => None,
        })
        .collect();
    w.ctl.label_items(&ids, Some(snipdeck_core::ItemLabel::Red));
}

#[test]
fn ctrl_g_under_a_colour_filter_groups_nothing_because_no_header_could_show() {
    let mut w = open_replies();
    label_first_rows_red(&mut w, 2);
    w.ctl
        .main_set_label_filter(Some(snipdeck_core::ItemLabel::Red));
    assert_eq!(shape(&mut w).len(), 2, "the filter shows two rows");
    w.ctl.main_select(0, SelectMode::Replace);
    w.ctl.main_select(1, SelectMode::Toggle);
    w.ctl.main_group_marked(0);
    w.ctl.main_set_label_filter(None);
    assert_eq!(
        shape(&mut w).iter().filter(|r| r.1).count(),
        0,
        "no group was made behind the filter"
    );
    assert!(
        w.ctl.main_screen().rename_row.is_none(),
        "and no rename is waiting for a header that is not there"
    );
}

#[test]
fn a_refused_ctrl_g_under_a_colour_filter_leaves_the_existing_group_and_its_undo_alone() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_group_rename_ended();
    label_first_rows_red(&mut w, 1);
    w.ctl
        .main_set_label_filter(Some(snipdeck_core::ItemLabel::Red));
    w.ctl.main_select(0, SelectMode::Replace);
    w.ctl.main_group_marked(0);
    w.ctl.main_set_label_filter(None);
    let rows = shape(&mut w);
    assert_eq!(rows.iter().filter(|r| r.1).count(), 1, "{rows:?}");
    assert_eq!(rows.iter().filter(|r| r.2).count(), 2, "{rows:?}");
    // The one Undo is still the first grouping: it ungroups, and nothing else was recorded on top of it.
    w.ctl.undo();
    assert_eq!(shape(&mut w).iter().filter(|r| r.1).count(), 0);
}

/// Whether the screen shows the "not saved" toast.
fn toast_failed(w: &mut World) -> bool {
    matches!(
        w.ctl.main_screen().toast.map(|t| t.message),
        Some(ToastMessage::NotSaved)
    )
}

fn titles(w: &mut World) -> Vec<String> {
    shape(w).into_iter().map(|r| r.0).collect()
}

#[test]
fn alt_down_on_the_only_member_of_a_group_leaves_it_without_a_failed_toast() {
    let mut w = open_replies();
    w.ctl.main_group_marked(2); // [One Two [Group] Three Greeting]
    w.ctl.main_select(3, SelectMode::Replace);
    w.ctl.main_reorder_items(1);
    assert!(!toast_failed(&mut w), "no failed toast");
    assert_eq!(titles(&mut w), ["One", "Two", "Greeting", "Three"]);
    assert_eq!(w.ctl.main_screen().cursor, 3, "the cursor follows the item");
    w.ctl.undo();
    assert_eq!(
        titles(&mut w),
        ["One", "Two", "Group", "Three", "Greeting"],
        "one Undo puts the group back"
    );
}

#[test]
fn alt_up_on_the_first_member_leaves_the_group_and_records_exactly_one_step() {
    let mut w = open_replies();
    group_first_two(&mut w); // [Group] One Two Three Greeting
    w.ctl.main_select(1, SelectMode::Replace);
    w.ctl.main_reorder_items(-1);
    assert_eq!(titles(&mut w), ["One", "Group", "Two", "Three", "Greeting"]);
    w.ctl.undo();
    assert_eq!(
        titles(&mut w),
        ["Group", "One", "Two", "Three", "Greeting"],
        "one Undo re-joins"
    );
    w.ctl.undo();
    assert_eq!(
        titles(&mut w),
        ["One", "Two", "Three", "Greeting"],
        "the next Undo is the grouping, not an empty step"
    );
}

#[test]
fn an_item_steps_past_a_folded_group_instead_of_joining_it() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_group_collapse(0, Some(true)); // [Group*] Three Greeting
    w.ctl.main_select(1, SelectMode::Replace);
    w.ctl.main_reorder_items(-1);
    assert_eq!(titles(&mut w), ["Three", "Group", "Greeting"]);
    let count = |w: &mut World| {
        w.ctl
            .main_screen()
            .rows
            .iter()
            .find_map(|r| r.header.as_ref().map(|h| h.count))
    };
    assert_eq!(count(&mut w), Some(2), "Three did not join");
    w.ctl.main_select(0, SelectMode::Replace);
    w.ctl.main_reorder_items(1);
    assert_eq!(titles(&mut w), ["Group", "Three", "Greeting"]);
    assert_eq!(count(&mut w), Some(2), "nor on the way back");
    w.ctl.undo();
    w.ctl.undo();
    assert_eq!(titles(&mut w), ["Group", "Three", "Greeting"]);
}

#[test]
fn the_palette_groups_folds_renames_moves_ungroups_and_deletes_like_the_keys() {
    use crate::commands::{Command, CursorGroup};
    let mut w = open_replies();
    // Group the cursor row (Two) from the palette: the cursor item alone, as Ctrl+G does.
    w.ctl.run_command(Command::GroupItems, 1);
    assert!(
        shape(&mut w).iter().any(|r| r.1),
        "a header appeared: {:?}",
        shape(&mut w)
    );
    w.ctl.main_group_rename_ended();
    // Put the cursor on the header (row 1: One, [Group], Two, ...).
    let head = shape(&mut w).iter().position(|r| r.1).expect("header");
    w.ctl.main_select(head, SelectMode::Replace);
    let screen = w.ctl.main_screen();
    assert_eq!(
        screen.cursor_group,
        Some(CursorGroup {
            up: true,
            down: true
        }),
        "a place above and below"
    );
    // Fold and unfold.
    let rows = screen.rows.len();
    w.ctl.run_command(Command::FoldGroup, head);
    assert_eq!(w.ctl.main_screen().rows.len(), rows - 1, "Two is hidden");
    w.ctl.run_command(Command::FoldGroup, head);
    assert_eq!(w.ctl.main_screen().rows.len(), rows, "and shown again");
    // Rename starts the inline edit on that header.
    w.ctl.run_command(Command::RenameGroup, head);
    assert_eq!(w.ctl.main_screen().rename_row, Some(head));
    w.ctl.main_group_rename_ended();
    // Move up: the header passes the item above it; the cursor stays on it.
    w.ctl.run_command(Command::MoveGroupUp, head);
    let screen = w.ctl.main_screen();
    assert_eq!(screen.cursor, head - 1);
    assert!(screen.rows[head - 1].header.is_some());
    assert_eq!(
        screen.cursor_group,
        Some(CursorGroup {
            up: false,
            down: true
        }),
        "now first"
    );
    w.ctl.run_command(Command::MoveGroupDown, head - 1);
    assert!(w.ctl.main_screen().rows[head].header.is_some());
    // Ungroup keeps the items; the header goes.
    w.ctl.run_command(Command::UngroupGroup, head);
    assert!(shape(&mut w).iter().all(|r| !r.1), "no header left");
    assert_eq!(w.ctl.main_screen().rows.len(), 4);
    // Delete group trashes the header's items (Undo is the usual toast).
    w.ctl.main_select(1, SelectMode::Replace);
    w.ctl.run_command(Command::GroupItems, 1);
    w.ctl.main_group_rename_ended();
    let head = shape(&mut w).iter().position(|r| r.1).expect("header");
    w.ctl.run_command(Command::DeleteGroup, head);
    assert_eq!(
        w.ctl.main_screen().rows.len(),
        3,
        "its item went to the Trash"
    );
}

#[test]
fn an_item_row_has_no_cursor_group() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_group_rename_ended();
    w.ctl.main_select(1, SelectMode::Replace);
    assert_eq!(w.ctl.main_screen().cursor_group, None);
}

#[test]
fn a_rename_started_in_the_main_window_does_not_reach_the_panel_and_ending_one_keeps_the_other() {
    let mut w = open_replies();
    group_first_two(&mut w);
    assert!(w.ctl.main_screen().rename_row.is_some());
    assert_eq!(
        w.ctl.view().rename_row,
        None,
        "the Panel was not asked to rename"
    );
    let panel_seq = w.ctl.view().rename_seq;
    w.ctl.group_rename_ended();
    assert!(
        w.ctl.main_screen().rename_row.is_some(),
        "the Panel's end does not close the Main window's editor"
    );
    assert_eq!(w.ctl.view().rename_seq, panel_seq);
}

#[test]
fn saving_a_name_ends_the_request_so_a_later_move_cannot_reopen_it_on_another_header() {
    let mut w = open_replies();
    two_groups(&mut w); // renames "Second" while the new header's request is still open
    w.ctl.main_group_rename(0, "Work");
    assert_eq!(w.ctl.main_screen().rename_row, None, "the save ended it");
    w.ctl.main_select(3, SelectMode::Replace);
    w.ctl.main_reorder_items(-1);
    assert_eq!(
        w.ctl.main_screen().rename_row,
        None,
        "moving a group opens no editor"
    );
}

#[test]
fn deleting_a_folded_group_trashes_its_hidden_members_and_undo_restores_them() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_group_collapse(0, Some(true)); // [Group*] Three Greeting
    w.ctl.main_group_delete(0);
    assert_eq!(
        titles(&mut w),
        ["Three", "Greeting"],
        "the folded members went too"
    );
    w.ctl.undo();
    assert_eq!(
        titles(&mut w),
        ["Group", "Three", "Greeting"],
        "still folded"
    );
    assert_eq!(
        w.ctl.main_screen().rows[0].header.as_ref().map(|h| h.count),
        Some(2),
        "one Undo brings the header and both members back"
    );
}

#[test]
fn folding_a_group_with_its_members_selected_drops_them_from_the_selection() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_select(1, SelectMode::Replace);
    w.ctl.main_select(2, SelectMode::Toggle);
    assert_eq!(w.ctl.main_screen().selected_count, 2);
    w.ctl.main_group_collapse(0, Some(true));
    assert_eq!(
        w.ctl.main_screen().selected_count,
        0,
        "hidden rows are not acted on by a later delete"
    );
    assert_eq!(titles(&mut w), ["Group", "Three", "Greeting"]);
}

/// The message of the toast on screen.
fn toast_message(w: &mut World) -> Option<ToastMessage> {
    w.ctl.main_screen().toast.map(|t| t.message)
}

#[test]
fn ctrl_g_refusals_say_why() {
    // A list that sorts itself offers manual order (tested above); a colour filter says so.
    let mut w = open_replies();
    label_first_rows_red(&mut w, 2);
    w.ctl
        .main_set_label_filter(Some(snipdeck_core::ItemLabel::Red));
    w.ctl.main_select(0, SelectMode::Replace);
    w.ctl.main_group_marked(0);
    assert_eq!(toast_message(&mut w), Some(ToastMessage::GroupColourFilter));
    // Outside a list there is nothing to group in.
    let mut w = world();
    w.ctl.main_group_marked(0);
    assert_eq!(toast_message(&mut w), Some(ToastMessage::GroupNeedsList));
}

#[test]
fn folding_and_unfolding_a_group_is_an_undo_step() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_group_rename_ended();
    let before = shape(&mut w);
    w.ctl.main_group_collapse(0, Some(true));
    assert_ne!(shape(&mut w), before, "the group is folded");
    w.ctl.undo();
    assert_eq!(shape(&mut w), before, "Undo unfolds it");
    w.ctl.redo();
    assert_ne!(shape(&mut w), before, "Redo folds it again");
}

/// Saves a new item titled `title` from a Main-window editor opened with the cursor on row `at`.
fn add_item_after_row(w: &mut World, at: usize, title: &str) {
    w.ctl.main_select(at, SelectMode::Replace);
    w.ctl.open_new_item(crate::item_editor::Origin::Main);
    let v = w.ctl.item_editor_view().expect("editor");
    w.ctl.item_editor_save(&crate::item_editor::EditorInput {
        title: title.to_owned(),
        content: format!("text of {title}"),
        ..v.fields
    });
    assert!(!w.ctl.item_editor_open(), "saved");
}

#[test]
fn a_new_item_goes_after_the_cursor_row_and_joins_its_group() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_group_rename_ended();
    // Rows: [Group] One Two Three Greeting. The cursor is on One (row 1, inside the group).
    add_item_after_row(&mut w, 1, "Fresh");
    assert_eq!(
        titles(&mut w),
        ["Group", "One", "Fresh", "Two", "Three", "Greeting"]
    );
    let rows = shape(&mut w);
    assert!(
        rows[2].2,
        "Fresh joined the group of the row it follows: {rows:?}"
    );
    assert_eq!(
        w.ctl.main_screen().rows[0].header.as_ref().map(|h| h.count),
        Some(3)
    );
    // Outside a group, after the cursor row, ungrouped.
    add_item_after_row(&mut w, 4, "Plain");
    let rows = shape(&mut w);
    assert_eq!(rows[5].0, "Plain");
    assert!(!rows[5].2);
}

#[test]
fn duplicating_titles_the_copy_and_puts_the_cursor_on_it() {
    let mut w = open_replies();
    w.ctl.set_copy_title("{title} (kopie)");
    w.ctl
        .main_action(crate::controller::MainAction::Duplicate, 1);
    let screen = w.ctl.main_screen();
    assert_eq!(screen.rows[2].title, "Two (kopie)");
    assert_eq!(screen.cursor, 2, "the cursor follows the copy");
}

/// Marks rows `rows`; the last one has the cursor.
fn mark(w: &mut World, rows: &[usize]) {
    for (n, row) in rows.iter().enumerate() {
        let mode = if n == 0 {
            SelectMode::Replace
        } else {
            SelectMode::Toggle
        };
        w.ctl.main_select(*row, mode);
    }
}

/// The rows after `act`, and that one Undo and one Redo give the rows before and after it.
fn act_undo_redo(w: &mut World, act: impl FnOnce(&mut World)) -> Vec<(String, bool, bool)> {
    let before = shape(w);
    act(w);
    let after = shape(w);
    assert_ne!(after, before, "something moved");
    w.ctl.undo();
    assert_eq!(shape(w), before, "one Undo takes all of it back");
    w.ctl.redo();
    assert_eq!(shape(w), after, "Redo repeats it");
    after
}

fn row(title: &str, grouped: bool) -> (String, bool, bool) {
    (title.to_owned(), false, grouped)
}

fn header(title: &str) -> (String, bool, bool) {
    (title.to_owned(), true, false)
}

#[test]
fn marked_rows_dropped_on_a_header_all_join_in_order() {
    let mut w = open_replies();
    group_first_two(&mut w);
    mark(&mut w, &[3, 4]);
    let after = act_undo_redo(&mut w, |w| w.ctl.main_drop_row(3, 0));
    let want = [
        header("Group"),
        row("Three", true),
        row("Greeting", true),
        row("One", true),
        row("Two", true),
    ];
    assert_eq!(after, want);
}

#[test]
fn marked_rows_with_the_only_member_dropped_on_its_header_all_join() {
    let mut w = open_replies();
    w.ctl.main_group_marked(1); // One [Group] Two Three Greeting
    mark(&mut w, &[0, 2]);
    let after = act_undo_redo(&mut w, |w| w.ctl.main_drop_row(0, 1));
    let want = [
        header("Group"),
        row("One", true),
        row("Two", true),
        row("Three", false),
        row("Greeting", false),
    ];
    assert_eq!(after, want);
}

#[test]
fn marked_rows_dropped_on_the_top_half_of_a_header_all_land_above_the_group() {
    let mut w = open_replies();
    group_first_two(&mut w);
    mark(&mut w, &[3, 4]);
    let after = act_undo_redo(&mut w, |w| w.ctl.main_drop_row_above(3, 0));
    let want = [
        row("Three", false),
        row("Greeting", false),
        header("Group"),
        row("One", true),
        row("Two", true),
    ];
    assert_eq!(after, want);
}

#[test]
fn alt_arrows_move_marked_rows_past_a_folded_group_whole() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_group_collapse(0, Some(true)); // [Group*] Three Greeting
    mark(&mut w, &[1, 2]);
    let after = act_undo_redo(&mut w, |w| w.ctl.main_reorder_items(-1));
    let want = [row("Three", false), row("Greeting", false), header("Group")];
    assert_eq!(after, want);
    mark(&mut w, &[0, 1]);
    w.ctl.main_reorder_items(1);
    let want = [header("Group"), row("Three", false), row("Greeting", false)];
    assert_eq!(shape(&mut w), want);
}

#[test]
fn alt_up_on_the_marked_first_members_keeps_their_order() {
    let mut w = open_replies();
    group_first_two(&mut w);
    w.ctl.main_drop_row(3, 0); // [Group] Three One Two Greeting
    mark(&mut w, &[1, 2]);
    let after = act_undo_redo(&mut w, |w| w.ctl.main_reorder_items(-1));
    let want = [
        row("Three", false),
        row("One", false),
        header("Group"),
        row("Two", true),
        row("Greeting", false),
    ];
    assert_eq!(after, want);
}

/// `[Group] One Two [Second] Three Greeting`: a drop on Three, the first card of the second group.
#[test]
fn a_drop_on_the_first_card_of_a_group_goes_into_that_group() {
    type Drop = fn(&mut World, usize, usize);
    let above: Drop = |w, a, b| w.ctl.main_drop_row_above(a, b);
    let below: Drop = |w, a, b| w.ctl.main_drop_row_below(a, b);
    let plain: Drop = |w, a, b| w.ctl.main_drop_row(a, b);
    for (name, drop, from, want) in [
        (
            "above, from below",
            above,
            5,
            ["One", "Two", "Greeting", "Three"],
        ),
        (
            "tile, from below",
            plain,
            5,
            ["One", "Two", "Greeting", "Three"],
        ),
        (
            "above, from above",
            above,
            1,
            ["Two", "One", "Three", "Greeting"],
        ),
        (
            "below, from above",
            below,
            1,
            ["Two", "Three", "One", "Greeting"],
        ),
        (
            "tile, from above",
            plain,
            1,
            ["Two", "Three", "One", "Greeting"],
        ),
    ] {
        let mut w = open_replies();
        two_groups(&mut w);
        let after = act_undo_redo(&mut w, |w| drop(w, from, 4));
        let items: Vec<_> = after.iter().filter(|r| !r.1).map(|r| r.0.clone()).collect();
        assert_eq!(items, want, "{name}");
        assert!(after.iter().all(|r| r.1 || r.2), "{name}: {after:?}");
        let second = after.iter().position(|r| r.0 == "Second").expect("Second");
        assert_eq!(second, if from == 5 { 3 } else { 2 }, "{name}: {after:?}");
    }
    // The lower half from below: Greeting is already there, so there is nothing to undo.
    let mut w = open_replies();
    two_groups(&mut w);
    let before = shape(&mut w);
    let step = w.ctl.history.undo_len();
    w.ctl.main_drop_row_below(5, 4);
    assert_eq!(shape(&mut w), before);
    assert_eq!(w.ctl.history.undo_len(), step);
}

#[test]
fn a_drop_past_a_group_onto_a_loose_row_stays_outside_the_group() {
    let mut w = open_replies();
    group_first_two(&mut w); // [Group] One Two Three Greeting
    let after = act_undo_redo(&mut w, |w| w.ctl.main_drop_row(4, 3));
    let want = [
        header("Group"),
        row("One", true),
        row("Two", true),
        row("Greeting", false),
        row("Three", false),
    ];
    assert_eq!(after, want);
}

#[test]
fn a_drop_under_a_filter_goes_into_the_group_of_the_card_it_lands_on() {
    use snipdeck_core::ItemLabel;
    let mut w = open_replies();
    let ids = w.ids.clone();
    w.ctl.label_items(&[ids[1], ids[2]], Some(ItemLabel::Red));
    group_first_two(&mut w); // [Group] One Two Three Greeting; Two and Three are red
    w.ctl.main_set_label_filter(Some(ItemLabel::Red));
    assert_eq!(shape(&mut w).len(), 2, "Two and Three, no header");
    w.ctl.main_drop_row(1, 0);
    w.ctl.main_set_label_filter(None);
    let want = [
        header("Group"),
        row("One", true),
        row("Three", true),
        row("Two", true),
        row("Greeting", false),
    ];
    assert_eq!(shape(&mut w), want);
}

#[test]
fn alt_arrows_in_a_sorted_list_offer_manual_order_and_move_nothing() {
    for marks in [&[3][..], &[3, 4]] {
        let mut w = open_replies();
        group_first_two(&mut w);
        let before = shape(&mut w);
        w.ctl.main_set_sort(snipdeck_core::Sort::MOST_USED);
        let steps = w.ctl.history.undo_len();
        mark(&mut w, marks);
        w.ctl.main_reorder_items(-1);
        assert_eq!(w.ctl.history.undo_len(), steps, "{marks:?}: no step");
        let toast = w.ctl.main_screen().toast.expect("an offer");
        assert!(
            !matches!(toast.message, ToastMessage::ItemPlaced { .. }),
            "{:?}",
            toast.message
        );
        w.ctl.main_set_sort(snipdeck_core::Sort::MANUAL);
        assert_eq!(shape(&mut w), before, "{marks:?}");
    }
}

#[test]
fn cards_dropped_on_the_header_they_are_first_under_make_no_step() {
    for marks in [&[1][..], &[1, 2]] {
        let mut w = open_replies();
        group_first_two(&mut w);
        let before = shape(&mut w);
        let steps = w.ctl.history.undo_len();
        mark(&mut w, marks);
        w.ctl.main_drop_row(1, 0);
        assert_eq!(shape(&mut w), before);
        assert_eq!(w.ctl.history.undo_len(), steps, "{marks:?}");
    }
}

#[test]
fn an_older_drag_s_undo_never_splits_the_group_a_card_joined_in_place() {
    let mut w = open_replies();
    // One, Two, Three and the group with Greeting alone.
    w.ctl.main_select(3, SelectMode::Replace);
    w.ctl.main_group_marked(3);
    w.ctl.main_group_rename_ended();
    w.ctl.main_clear_selection();
    w.ctl.main_drop_on_list(2, 1);
    // Two is right above the header already: it joins without moving.
    w.ctl.main_drop_row_below(1, 2);
    let joined = shape(&mut w);
    let want = [
        row("One", false),
        header("Group"),
        row("Two", true),
        row("Greeting", true),
    ];
    assert_eq!(joined, want);
    w.ctl.main_undo();
    assert_eq!(shape(&mut w), joined, "the drag's Undo is withdrawn");
    w.ctl.undo();
    w.ctl.undo();
    let all: Vec<_> = titles(&mut w);
    assert_eq!(all, ["One", "Two", "Three", "Group", "Greeting"]);
}
