//! The scroll surfaces keep their content clear of the overlay scrollbar's widest (hovered) well. One helper
//! asserts it for each surface: the rightmost content element's right edge is at or left of the well's left edge,
//! which is the surface's right edge less `WELL`. No clock is read.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "test code: a failure is a failed test"
)]

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use snipdeck_ui::{HelpWindow, ShortcutGroup, ShortcutLineData, testing::Harness};

/// The hovered well of `OverlayScrollbar`: a 6px thumb and a 4px margin each side.
const WELL: f32 = 14.0;

fn right(e: &ElementHandle) -> f32 {
    e.absolute_position().x + e.size().width
}

/// `content` must end at or before the well's left edge, `surface_right - WELL`.
fn assert_clear_of_well(what: &str, content_right: f32, surface_right: f32) {
    let limit = surface_right - WELL;
    assert!(
        content_right <= limit + 0.5,
        "{what}: content ends at {content_right}, the hovered scrollbar well starts at {limit}"
    );
}

fn line(title: &str, keys: &[&str]) -> ShortcutLineData {
    ShortcutLineData {
        title: title.into(),
        keys: slint::ModelRc::new(slint::VecModel::from(
            keys.iter()
                .map(|k| (*k).into())
                .collect::<Vec<slint::SharedString>>(),
        )),
        spoken: keys.join(" ").into(),
        plain: false,
        state: 0,
    }
}

#[test]
fn the_help_shortcuts_keys_stay_left_of_the_scrollbar_well() {
    let h = Harness::new(HelpWindow::new, 608, 400);
    let lines: Vec<_> = (0..30)
        .map(|i| line(&format!("Shortcut {i}"), &["Ctrl", "Shift", "Space"]))
        .collect();
    h.component
        .set_shortcut_groups(slint::ModelRc::new(slint::VecModel::from(vec![
            ShortcutGroup {
                title: "Main window".into(),
                note: "".into(),
                lines: slint::ModelRc::new(slint::VecModel::from(lines)),
            },
        ])));
    h.component.set_tab(2);
    let _ = h.render_settled();
    let surface = ElementQuery::from_root(&h.component)
        .match_accessible_role(AccessibleRole::TextInput)
        .find_all();
    let surface_right = right(surface.first().expect("the search field"));
    let rows = ElementQuery::from_root(&h.component)
        .match_accessible_role(AccessibleRole::Groupbox)
        .find_all();
    assert!(!rows.is_empty(), "shortcut lines on screen");
    let rightmost = rows.iter().map(right).fold(0.0, f32::max);
    assert_clear_of_well("Help > Shortcuts", rightmost, surface_right);
}

#[path = "support/panel_fixture.rs"]
mod fixture;

/// Buttons and texts (not the row cards, whose fill may run under the bar) whose right edge enters the well.
fn content_in_well(
    root: &impl i_slint_backend_testing::ElementRoot,
    surface_right: f32,
) -> Vec<String> {
    ElementQuery::from_root(root)
        .find_all()
        .iter()
        .filter(|e| {
            matches!(
                e.accessible_role(),
                Some(AccessibleRole::Button | AccessibleRole::Text | AccessibleRole::Checkbox)
            ) && right(e) > surface_right - WELL + 0.5
        })
        .map(|e| {
            format!(
                "{:?} {:?} ends at {}",
                e.accessible_role(),
                e.accessible_label(),
                right(e)
            )
        })
        .collect()
}

#[test]
fn the_panel_rows_stay_left_of_the_scrollbar_well() {
    let h = Harness::new(snipdeck_ui::PanelWindow::new, 320, 560);
    fixture::populate(&h.component);
    fixture::set_rows(&h.component, fixture::numbered_rows(40));
    let _ = h.render_settled();
    // The list sits 4px in from the window edge: its bar's well starts WELL left of 316.
    let items: Vec<_> = ElementHandle::find_by_accessible_label(&h.component, "Items")
        .filter(|e| e.accessible_role() == Some(AccessibleRole::List))
        .collect();
    let list_right = right(items.first().expect("the item list"));
    let bad: Vec<_> = content_in_well(&h.component, list_right)
        .into_iter()
        .filter(|l| l.contains("Snippet") || l.contains("More") || l.contains("Body of"))
        .collect();
    assert!(
        bad.is_empty(),
        "panel rows reach under the hovered scrollbar: {bad:?}"
    );
}

#[test]
fn the_panel_delete_buttons_stay_left_of_the_scrollbar_well() {
    let h = Harness::new(snipdeck_ui::PanelWindow::new, 320, 560);
    fixture::populate(&h.component);
    fixture::set_rows(&h.component, fixture::numbered_rows(40));
    h.component.set_delete_mode(true);
    let _ = h.render_settled();
    let lists: Vec<_> = ElementQuery::from_root(&h.component)
        .match_accessible_role(AccessibleRole::List)
        .find_all();
    let list_right = right(lists.first().expect("the item list"));
    let deletes = ElementQuery::from_root(&h.component)
        .match_accessible_role(AccessibleRole::Button)
        .find_all()
        .into_iter()
        .filter(|e| {
            e.accessible_label()
                .is_some_and(|l| l.starts_with("Delete"))
        })
        .map(|e| right(&e))
        .fold(0.0, f32::max);
    assert!(
        deletes > list_right - 40.0,
        "delete buttons sit at the row's right end (rightmost {deletes}, list {list_right})"
    );
    let bad: Vec<_> = content_in_well(&h.component, list_right)
        .into_iter()
        .filter(|l| l.contains("Delete"))
        .collect();
    assert!(
        bad.is_empty(),
        "panel delete buttons reach under the hovered scrollbar: {bad:?}"
    );
}

#[path = "support/editor_fixture.rs"]
mod editor_fixture;
#[path = "support/main_fixture.rs"]
mod main_fixture;
#[path = "support/picker_fixture.rs"]
mod picker_fixture;

/// The content of `list` (a labelled list in `root`), judged against that list's own right edge.
fn assert_list_content_clear(
    what: &str,
    root: &impl i_slint_backend_testing::ElementRoot,
    list: &str,
) {
    let lists: Vec<_> = ElementHandle::find_by_accessible_label(root, list)
        .filter(|e| e.accessible_role() == Some(AccessibleRole::List))
        .collect();
    assert_content_clear(what, root, right(lists.last().expect("the list")));
}

/// The row content in `root` against the scrollbar's well at `surface_right` (the surface's right edge).
fn assert_content_clear(
    what: &str,
    root: &impl i_slint_backend_testing::ElementRoot,
    surface_right: f32,
) {
    let bad = content_in_well(root, surface_right);
    let bad: Vec<_> = bad
        .into_iter()
        .filter(|l| {
            l.contains("Snippet")
                || l.contains("Body of")
                || l.contains("More")
                || l.contains("Edit")
                || l.contains("Notes")
        })
        .collect();
    assert!(
        bad.is_empty(),
        "{what}: rows reach under the hovered scrollbar: {bad:?}"
    );
}

#[test]
fn the_main_window_rows_stay_left_of_the_scrollbar_well() {
    for view in [
        snipdeck_ui::MainView::Comfortable,
        snipdeck_ui::MainView::Compact,
        snipdeck_ui::MainView::Tile,
    ] {
        let h = Harness::new(snipdeck_ui::MainWindow::new, 1040, 640);
        main_fixture::populate(&h.component);
        h.component.set_detail_open(false);
        main_fixture::set_rows(&h.component, main_fixture::numbered_rows(60));
        h.component.set_view(view);
        let _ = h.render_settled();
        // The Main window's rows stop short of the surface's edge (the cards' highlight too), so the well is
        // judged from the surface's right edge, the window's (no Detail pane here).
        assert_content_clear(&format!("main {view:?}"), &h.component, 1040.0);
    }
}

#[test]
fn the_tile_eye_and_actions_stay_left_of_the_scrollbar_well() {
    let h = Harness::new(snipdeck_ui::MainWindow::new, 1040, 640);
    main_fixture::populate(&h.component);
    h.component.set_detail_open(false);
    let rows: Vec<_> = main_fixture::numbered_rows(60)
        .into_iter()
        .map(|r| snipdeck_ui::MainRow {
            kind: snipdeck_ui::ItemKind::Sensitive,
            ..r
        })
        .collect();
    main_fixture::set_rows(&h.component, rows);
    h.component.set_view(snipdeck_ui::MainView::Tile);
    let _ = h.render_settled();
    let lists: Vec<_> = ElementHandle::find_by_accessible_label(&h.component, "Items")
        .filter(|e| e.accessible_role() == Some(AccessibleRole::List))
        .collect();
    let list_right = right(lists.last().expect("the list"));
    let eyes: Vec<_> = ElementQuery::from_root(&h.component)
        .match_accessible_role(AccessibleRole::Button)
        .find_all()
        .into_iter()
        .filter(|e| e.accessible_label().as_deref() == Some("Hold to reveal"))
        .collect();
    let widest = eyes.iter().map(right).fold(0.0, f32::max);
    assert!(
        widest > list_right - 80.0,
        "an eye sits in the last tile column (rightmost ends at {widest}, list at {list_right})"
    );
    for e in &eyes {
        assert_clear_of_well("tile button", right(e), list_right);
    }
}

#[test]
fn the_item_viewer_text_wraps_clear_of_the_scrollbar_well() {
    let h = Harness::new(snipdeck_ui::MainWindow::new, 1040, 640);
    main_fixture::populate(&h.component);
    let body = "wordy ".repeat(2000);
    h.component.set_viewer(snipdeck_ui::ViewerData {
        open: true,
        title: "Long".into(),
        text: body.trim_end().into(),
        ..snipdeck_ui::ViewerData::default()
    });
    let _ = h.render_settled();
    // The scroll surface ends at the window width less the card's inset (Space.s6, 24) and padding (Space.s4, 16).
    let surface_right = 1040.0 - 24.0 - 16.0;
    let text: Vec<_> = ElementQuery::from_root(&h.component)
        .match_accessible_role(AccessibleRole::Text)
        .find_all()
        .into_iter()
        .filter(|e| e.accessible_label().is_some_and(|l| l.starts_with("wordy")))
        .collect();
    assert_clear_of_well(
        "item viewer",
        right(text.first().expect("the viewer's text")),
        surface_right,
    );
}

#[test]
fn the_picker_rows_stay_left_of_the_scrollbar_well() {
    let h = Harness::new(snipdeck_ui::PickerWindow::new, 560, 480);
    picker_fixture::populate(&h.component);
    picker_fixture::set_rows(&h.component, picker_fixture::numbered_rows(60));
    let _ = h.render_settled();
    assert_list_content_clear("picker", &h.component, "Results");
}

fn many<T: Clone + 'static>(m: &slint::ModelRc<T>) -> slint::ModelRc<T> {
    use slint::Model;
    let rows: Vec<T> = m.iter().collect();
    slint::ModelRc::new(slint::VecModel::from(
        rows.iter().cycle().take(40).cloned().collect::<Vec<_>>(),
    ))
}

/// The row buttons ("Delete ...") of a manager's list, against the list's own right edge.
fn assert_row_buttons_clear(
    what: &str,
    root: &impl i_slint_backend_testing::ElementRoot,
    list: &str,
) {
    let lists: Vec<_> = ElementHandle::find_by_accessible_label(root, list)
        .filter(|e| e.accessible_role() == Some(AccessibleRole::List))
        .collect();
    let list_right = right(lists.first().expect("the list"));
    let bad: Vec<_> = content_in_well(root, list_right)
        .into_iter()
        .filter(|l| l.contains("Delete"))
        .collect();
    assert!(
        bad.is_empty(),
        "{what}: row buttons reach under the hovered scrollbar: {bad:?}"
    );
}

#[test]
fn the_manager_rows_stay_left_of_the_scrollbar_well() {
    let h = Harness::new(snipdeck_ui::BoardManager::new, 560, 420);
    editor_fixture::board_manager(&h.component);
    h.component.set_boards(many(&h.component.get_boards()));
    let _ = h.render_settled();
    assert_row_buttons_clear("Board manager", &h.component, "Boards");
    let h = Harness::new(snipdeck_ui::ListManager::new, 560, 420);
    editor_fixture::list_manager(&h.component);
    h.component.set_lists(many(&h.component.get_lists()));
    let _ = h.render_settled();
    assert_row_buttons_clear("List manager", &h.component, "Lists");
    let h = Harness::new(snipdeck_ui::TagManager::new, 560, 420);
    editor_fixture::tag_manager(&h.component);
    h.component.set_tags(many(&h.component.get_tags()));
    let _ = h.render_settled();
    assert_row_buttons_clear("Tag manager", &h.component, "Tags");
}

#[test]
fn the_chooser_counts_stay_left_of_the_scrollbar_well() {
    let h = Harness::new(snipdeck_ui::LongChooserGallery::new, 320, 320);
    let rows: Vec<snipdeck_ui::ChoiceEntry> = (0..60)
        .map(|i| snipdeck_ui::ChoiceEntry {
            label: format!("Tag {i:02}").into(),
            count: 100 + i,
            ..Default::default()
        })
        .collect();
    h.component
        .set_entries(slint::ModelRc::new(slint::VecModel::from(rows)));
    let _ = h.render_settled();
    let lists: Vec<_> = ElementQuery::from_root(&h.component)
        .match_accessible_role(AccessibleRole::List)
        .find_all();
    let list_right = right(lists.first().expect("the chooser list"));
    let bad = content_in_well(&h.component, list_right);
    assert!(
        bad.is_empty(),
        "chooser: counts reach under the scrollbar: {bad:?}"
    );
}

#[test]
fn a_multi_line_text_field_wraps_clear_of_the_scrollbar_well() {
    // The gallery's single-line and multi-line fields share one column, so one is as wide as the other.
    let h = Harness::new(snipdeck_ui::InputsGallery::new, 900, 700);
    let _ = h.render_settled();
    let single = h.component.get_name_visible_width();
    let multi = h.component.get_notes_visible_width();
    assert!(single > 0.0, "the single-line field has a width");
    assert!(
        multi <= single - WELL + 0.5,
        "multi-line text spans {multi}, the single-line field {single}: the hovered well takes {WELL}"
    );
}

#[test]
fn a_scrolling_dialog_body_wraps_clear_of_the_scrollbar_well_and_a_short_one_keeps_its_width() {
    let open = |body: &str| {
        let h = Harness::new(snipdeck_ui::DialogGallery::new, 420, 300);
        h.component.set_open(true);
        h.component.set_long_body(body.into());
        let _ = h.render_settled();
        let w = h.component.get_body_text_w();
        (h, w)
    };
    let (_short_h, short) = open("A short body.");
    let (_long_h, long) = open(&"A long body that keeps going. ".repeat(80));
    assert!(short > 0.0, "the short body has a width");
    assert!(
        long <= short - WELL + 0.5,
        "a scrolling body spans {long}, a short one {short}: the hovered well takes {WELL}"
    );
}
