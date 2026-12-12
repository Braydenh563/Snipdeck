//! Blind user test 1, focus, keyboard and accessibility tree (`.claude/audit/blind1.md` H2, H3, H10,
//! H13, M1, M2, M9, M16, L9, L10, L11, L13). What a screen reader meets is read from the window's
//! focus item (`WindowInner::focus_item`): its nearest accessible ancestor, with role, label and value.
//! Frames come from the headless renderer; the frozen clock never moves on its own.

#![allow(
    dead_code,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "test code: a failure is a failed test"
)]

use i_slint_core::{
    accessibility::{AccessibleStringProperty, accessible_descendents},
    item_tree::{ItemRc, ParentItemTraversalMode},
    window::WindowInner,
};
use slint::{ComponentHandle, platform::Key};
use snipdeck_ui::{
    ItemEditor, ListEditor, OnboardingWindow, PanelWindow, SettingsPage,
    testing::{Frame, Harness},
};

#[path = "support/mod.rs"]
mod support;
use support::{chord, key, press};

#[path = "support/editor_fixture.rs"]
mod editor;
#[path = "support/panel_fixture.rs"]
mod panel_fx;

const RING_LIGHT: [u8; 3] = [0x28, 0x70, 0xD4];

#[derive(Clone, Debug, PartialEq)]
struct Node {
    role: String,
    label: String,
    value: String,
    description: String,
    checked: String,
}

fn node(i: &ItemRc) -> Node {
    let s = |p| {
        i.accessible_string_property(p)
            .unwrap_or_default()
            .to_string()
    };
    Node {
        role: format!("{:?}", i.accessible_role()),
        label: s(AccessibleStringProperty::Label),
        value: s(AccessibleStringProperty::Value),
        description: s(AccessibleStringProperty::Description),
        checked: s(AccessibleStringProperty::Checked),
    }
}

/// The focus holder's nearest accessible ancestor.
fn focused_item(window: &slint::Window) -> Option<ItemRc> {
    let item = WindowInner::from_pub(window)
        .focus_item
        .borrow()
        .upgrade()?;
    let mut cur: Option<ItemRc> = Some(item);
    while let Some(i) = cur {
        if i.is_accessible() {
            return Some(i);
        }
        cur = i.parent_item(ParentItemTraversalMode::FindAllParents);
    }
    None
}

/// What the platform adapter reports as focused: the focus holder, or the child it delegates the
/// focus to (`accessible-delegate-focus`, resolved the way Slint's AccessKit adapter does).
fn reader_focus(window: &slint::Window) -> Option<Node> {
    let parent = focused_item(window)?;
    let delegated = parent
        .accessible_string_property(AccessibleStringProperty::DelegateFocus)
        .and_then(|s| s.parse::<usize>().ok())
        .and_then(|i| accessible_descendents(&parent).nth(i));
    Some(node(&delegated.unwrap_or(parent)))
}

/// What has the keyboard focus: the nearest accessible ancestor of the focus holder.
fn focused(window: &slint::Window) -> Option<Node> {
    focused_item(window).map(|i| node(&i))
}

fn ring_pixels(f: &Frame) -> usize {
    let mut n = 0;
    for y in 0..f.height {
        for x in 0..f.width {
            if f.pixel(x, y) == RING_LIGHT {
                n += 1;
            }
        }
    }
    n
}

fn panel() -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, 320, 560);
    panel_fx::populate(&h.component);
    h.component.set_selected_index(0);
    h.settle();
    h
}

// H2: the list the arrows move through is what holds the focus, named, with the current row as its value.
#[test]
fn panel_list_holds_the_focus_with_the_current_row_as_value() {
    let h = panel();
    let w = h.component.window();
    let n = focused(w).expect("the Panel opens with the focus in the list");
    assert_eq!(n.role, "List", "{n:?}");
    assert_eq!(n.label, "Item list", "{n:?}");
    assert_eq!(n.value, "Thanks, received", "{n:?}");
    press(w, &key(Key::DownArrow));
    h.settle();
    let n = focused(w).expect("still focused");
    assert_eq!(
        n.value, "Invoice reminder",
        "Down moves the value with the cursor: {n:?}"
    );
}

// H2: a keyboard move draws the focus ring on the current row.
#[test]
fn panel_keyboard_move_draws_the_ring_on_the_current_row() {
    let h = Harness::new(PanelWindow::new, 320, 560);
    panel_fx::populate(&h.component);
    h.component.set_selected_index(0);
    let w = h.component.window();
    let before = ring_pixels(&h.render_settled());
    press(w, &key(Key::DownArrow));
    let after = ring_pixels(&h.render_settled());
    assert!(
        after > before + 400,
        "a ring is drawn round the current row: {before} ring pixels before, {after} after"
    );
}

// L10: Home and End move to the first and last row while the list holds the focus.
#[test]
fn panel_home_and_end_move_in_the_list() {
    let h = panel();
    let w = h.component.window();
    press(w, &key(Key::End));
    h.settle();
    assert_eq!(h.component.get_selected_index(), 5, "End: the last row");
    press(w, &key(Key::Home));
    h.settle();
    assert_eq!(h.component.get_selected_index(), 0, "Home: the first row");
    chord(w, &[Key::Control], &key(Key::End));
    h.settle();
    assert_eq!(h.component.get_selected_index(), 5, "Ctrl+End still works");
}

/// Tabs through up to `limit` stops; at every radio group the reader's focus must be the checked
/// option. Returns the groups met.
fn radio_groups_delegate(w: &slint::Window, scene: &str, limit: usize) -> usize {
    let mut met = 0;
    for _ in 0..limit {
        press(w, &key(Key::Tab));
        let Some(g) = focused(w) else { continue };
        if g.role != "RadioGroup" {
            continue;
        }
        met += 1;
        let r = reader_focus(w).expect("a reader focus");
        assert_eq!(
            r.role, "RadioButton",
            "{scene}: group {:?} hands the focus to an option: {r:?}",
            g.label
        );
        assert_eq!(
            r.checked, "true",
            "{scene}: group {:?} hands it to the checked option: {r:?}",
            g.label
        );
        // An arrow moves the check, and the reader's focus with it (unless the host keeps the choice).
        press(w, &key(Key::RightArrow));
        let r2 = reader_focus(w).expect("a reader focus");
        assert_eq!(
            r2.role, "RadioButton",
            "{scene}: {:?} after Right: {r2:?}",
            g.label
        );
    }
    met
}

// H10: segmented choices, colour and icon grids hand the reader's focus to the checked option.
#[test]
fn radio_groups_hand_the_focus_to_the_checked_option() {
    let h = Harness::new(SettingsPage::new, 640, 700);
    editor::settings(&h.component);
    // The host owns `current`: the page asks, the test answers, as the app does.
    assert!(
        radio_groups_delegate(h.component.window(), "settings", 120) >= 2,
        "settings has radio groups"
    );

    let h = Harness::new(ItemEditor::new, 560, 900);
    editor::text_item(&h.component);
    assert!(
        radio_groups_delegate(h.component.window(), "editor", 60) >= 1,
        "editor has radio groups"
    );

    let h = Harness::new(ListEditor::new, 440, 700);
    editor::list_editor_existing(&h.component);
    assert!(
        radio_groups_delegate(h.component.window(), "list editor", 30) >= 2,
        "colour and icon"
    );

    let h = Harness::new(OnboardingWindow::new, 560, 760);
    editor::onboarding(&h.component, 0);
    assert!(
        radio_groups_delegate(h.component.window(), "welcome", 10) >= 1,
        "welcome step 1"
    );
}

// H10: a menu hands the reader's focus to the highlighted row.
#[test]
fn panel_menu_hands_the_focus_to_the_highlighted_row() {
    let h = panel();
    let w = h.component.window();
    h.component.set_app_menu_open(true);
    h.settle();
    let m = focused(w).expect("the menu holds the focus");
    assert_eq!(m.role, "List", "{m:?}");
    assert_eq!(m.label, "Panel menu", "{m:?}");
    // The menu opens on its first row (blind test 4, M1): the reader is already there.
    let r = reader_focus(w).expect("a reader focus");
    assert_eq!(r.role, "ListItem", "open: the reader is on the row: {r:?}");
    let first = panel_fx::app_menu()
        .into_iter()
        .find(|e| !e.separator && !e.hidden && !e.disabled)
        .unwrap();
    assert_eq!(r.label, first.text.as_str(), "{r:?}");
    press(w, &key(Key::DownArrow));
    h.settle();
    let r2 = reader_focus(w).expect("a reader focus");
    assert_ne!(r2.label, r.label, "the next Down moves the reader too");
}

// H10: a second-level item menu is named after the row that opened it, not "Item actions" again.
#[test]
fn panel_item_submenu_takes_the_name_it_is_given() {
    let h = panel();
    let w = h.component.window();
    h.component.set_item_menu_label("Move to list".into());
    h.component.set_item_menu_open(true);
    h.settle();
    let m = focused(w).expect("the menu holds the focus");
    assert_eq!(m.label, "Move to list", "{m:?}");
    h.component.set_item_menu_label("".into());
    h.settle();
    assert_eq!(focused(w).unwrap().label, "Item actions");
}

/// Tabs until the focus holder matches `want`, at most `limit` stops.
fn tab_to(w: &slint::Window, limit: usize, want: impl Fn(&Node) -> bool) -> Option<Node> {
    for _ in 0..limit {
        press(w, &key(Key::Tab));
        if let Some(n) = focused(w).filter(|n| want(n)) {
            return Some(n);
        }
    }
    None
}

// H13: a shortcut recorder says its chord (or "Not set") and how to clear it; Backspace clears it too.
#[test]
fn hotkey_recorders_say_their_chord_and_clear_with_backspace() {
    let h = Harness::new(SettingsPage::new, 640, 700);
    editor::settings(&h.component);
    let cleared = std::rc::Rc::new(std::cell::Cell::new(-1));
    let c = cleared.clone();
    h.component.on_hotkey_cleared(move |i| c.set(i));
    let w = h.component.window();
    let n = tab_to(w, 120, |n| n.value == "Ctrl+Alt+V").expect("the first recorder");
    assert_eq!(n.role, "Button", "{n:?}");
    assert!(
        n.description.contains("Ctrl+Alt+V"),
        "the chord is spoken: {n:?}"
    );
    assert!(
        n.description.contains("Delete"),
        "the way to clear it is spoken: {n:?}"
    );
    press(w, &key(Key::Backspace));
    assert_eq!(cleared.get(), 0, "Backspace clears the shortcut");
    let n =
        tab_to(w, 20, |n| n.role == "Button" && n.value == "Not set").expect("the unset recorder");
    assert_eq!(n.description, "Not set", "{n:?}");
}

#[path = "support/main_fixture.rs"]
mod main_fx;

fn counter() -> (std::rc::Rc<std::cell::Cell<u32>>, impl Fn() + 'static) {
    let n = std::rc::Rc::new(std::cell::Cell::new(0));
    let m = n.clone();
    (n, move || m.set(m.get() + 1))
}

// H3: a fresh Main window takes the keys at once, and a closed board menu leaves the focus somewhere the
// window's shortcuts still reach.
#[test]
fn main_window_shortcuts_work_when_fresh_and_after_the_board_menu() {
    let h = Harness::new(snipdeck_ui::MainWindow::new, 1100, 700);
    main_fx::set_rows(&h.component, main_fx::sample_rows());
    h.settle();
    let w = h.component.window();
    let (settings, s) = counter();
    h.component.on_settings_requested(s);
    let (undo, u) = counter();
    h.component.on_undo_requested(u);
    chord(w, &[Key::Control], ",");
    assert_eq!(settings.get(), 1, "Ctrl+, in a fresh window");
    let (help, hp) = counter();
    h.component.on_help_requested(move |_| hp());
    press(w, &key(Key::F1));
    assert_eq!(help.get(), 1, "F1 in a fresh window (L10)");

    let weak = h.component.as_weak();
    h.component
        .on_board_menu_dismissed(move || weak.unwrap().set_board_menu_open(false));
    h.component
        .set_board_menu_entries(slint::ModelRc::new(slint::VecModel::from(
            main_fx::board_menu(),
        )));
    h.component.set_board_menu_open(true);
    h.settle();
    press(w, &key(Key::Escape));
    h.settle();
    assert!(
        focused(w).is_some(),
        "Escape from the board menu leaves a focus"
    );
    chord(w, &[Key::Control], "z");
    assert_eq!(undo.get(), 1, "Ctrl+Z after Escape from the board menu");
}

// Blind test 2, M3 (replaces blind 1's M9 steps): one Escape clears the text and closes the search; the next closes the Panel.
#[test]
fn panel_escape_leaves_the_search_in_one_press() {
    let h = panel();
    let w = h.component.window();
    let (closed, c) = counter();
    h.component.on_close_requested(c);
    support::type_text(w, "inv");
    h.settle();
    assert_eq!(h.component.get_query(), "inv");
    press(w, &key(Key::Escape));
    h.settle();
    assert_eq!(
        h.component.get_query(),
        "",
        "the first Escape clears the text"
    );
    assert_eq!(
        focused(w).map(|n| n.role),
        Some("List".into()),
        "and closes the search"
    );
    assert_eq!(closed.get(), 0, "the Panel is still open");
    press(w, &key(Key::Escape));
    assert_eq!(closed.get(), 1, "the second closes the Panel");
}

// M1: Enter presses the quick box's More options and Cancel buttons; it does not save from them.
#[test]
fn panel_quick_box_buttons_take_enter() {
    for (label, want_full) in [
        ("More options: open the full editor", true),
        ("Cancel", false),
    ] {
        let h = panel();
        let w = h.component.window();
        let (saved, s) = counter();
        h.component.on_quick_add_requested(move |_, _, _, _| s());
        let (full, f) = counter();
        h.component.on_quick_add_full(move |_, _, _, _| f());
        h.component
            .set_quick_add_request(h.component.get_quick_add_request() + 1);
        h.settle();
        support::type_text(w, "hello");
        tab_to(w, 12, |n| n.label == label).unwrap_or_else(|| panic!("{label} is a Tab stop"));
        press(w, &key(Key::Return));
        h.settle();
        assert_eq!(saved.get(), 0, "{label}: Enter did not save");
        assert_eq!(
            full.get(),
            u32::from(want_full),
            "{label}: Enter pressed the button"
        );
    }
}

// Blind 4, M3: Enter on "Make it a template" presses it; it does not save the item.
#[test]
fn panel_quick_box_make_it_a_template_takes_enter() {
    let h = panel();
    let w = h.component.window();
    let (saved, s) = counter();
    h.component.on_quick_add_requested(move |_, _, _, _| s());
    h.component
        .on_detect_kind(|t| if t.contains("{field:") { 2 } else { 0 });
    h.component
        .set_quick_add_request(h.component.get_quick_add_request() + 1);
    h.settle();
    support::type_text(w, "Hi {field:Name}");
    h.settle();
    // The offer shows once Text is chosen by hand over the detected Template.
    tab_to(w, 14, |n| n.label.starts_with("Kind")).expect("the kind row is a Tab stop");
    for _ in 0..2 {
        press(w, &key(Key::LeftArrow));
    }
    h.settle();
    // The offer sits above the kind row: Shift+Tab reaches it.
    let label = "Make it a template";
    let mut found = false;
    for _ in 0..4 {
        press(w, &key(Key::Backtab));
        if focused(w).is_some_and(|n| n.label == label) {
            found = true;
            break;
        }
    }
    assert!(found, "{label} is a Tab stop");
    press(w, &key(Key::Return));
    h.settle();
    assert_eq!(saved.get(), 0, "Enter did not save");
}

// M2: the list is the Tab stop before the footer's Open Main window, both ways.
#[test]
fn panel_tab_reaches_the_list_before_the_footer() {
    let h = panel();
    let w = h.component.window();
    let mut seen = Vec::new();
    for _ in 0..30 {
        press(w, &key(Key::Tab));
        seen.push(focused(w).map(|n| n.label).unwrap_or_default());
    }
    let open = seen
        .iter()
        .position(|l| l == "Open Main window")
        .expect("the footer is a stop");
    let open2 = open
        + 1
        + seen[open + 1..]
            .iter()
            .position(|l| l == "Open Main window")
            .expect("a second round");
    assert_eq!(
        seen[open2 - 1],
        "Item list",
        "Tab: the list comes right before the footer: {seen:?}"
    );
    assert_ne!(
        seen[open + 1],
        "Item list",
        "and not right after it: {seen:?}"
    );
    // `seen` ends somewhere in the cycle; walk to the footer, then step back once.
    while focused(w).map(|n| n.label).as_deref() != Some("Open Main window") {
        press(w, &key(Key::Tab));
    }
    press(w, &key(Key::Backtab));
    assert_eq!(
        focused(w).map(|n| n.label).as_deref(),
        Some("Item list"),
        "Shift+Tab from the footer"
    );
}

// M2: the arrows of the list tabs reach the Symbols and Colours tabs: Right past the last list opens
// Symbols, then Colours; Left from the first list wraps to Colours.
#[test]
fn panel_tab_row_arrows_reach_symbols_and_colours() {
    let h = panel();
    h.component.set_symbols_available(true);
    h.component.set_colours_available(true);
    h.settle();
    let w = h.component.window();
    tab_to(w, 20, |n| n.label == "Lists").expect("the tab row is a stop");
    press(w, &key(Key::Home));
    press(w, &key(Key::LeftArrow));
    h.settle();
    assert!(
        h.component.get_colours_open(),
        "Left from the first list: Colours"
    );
    assert_eq!(
        focused(w).map(|n| n.label).as_deref(),
        Some("Lists"),
        "the tab row keeps the focus"
    );
    press(w, &key(Key::LeftArrow));
    h.settle();
    assert!(h.component.get_symbols_open(), "Left from Colours: Symbols");
    assert_eq!(
        focused(w).map(|n| n.label).as_deref(),
        Some("Lists"),
        "the tab row keeps the focus"
    );
    press(w, &key(Key::RightArrow));
    h.settle();
    assert!(
        h.component.get_colours_open(),
        "Right from Symbols: Colours"
    );
}

// L9: Undo and Redo keep their names; "Nothing to redo" is the description, not the name.
#[test]
fn main_undo_and_redo_keep_their_names() {
    use i_slint_backend_testing::ElementHandle;
    let h = Harness::new(snipdeck_ui::MainWindow::new, 1100, 700);
    main_fx::set_rows(&h.component, main_fx::sample_rows());
    h.component.set_redo_tip("Nothing to redo".into());
    h.settle();
    let redo: Vec<_> = ElementHandle::find_by_accessible_label(&h.component, "Redo").collect();
    assert_eq!(redo.len(), 1, "one Redo button");
    assert_eq!(
        redo[0].accessible_description().as_deref(),
        Some("Nothing to redo")
    );
    assert_eq!(
        ElementHandle::find_by_accessible_label(&h.component, "Nothing to redo").count(),
        0
    );
    assert_eq!(
        ElementHandle::find_by_accessible_label(&h.component, "Undo").count(),
        1
    );
}

// L10: the shortcut hints reach a screen reader: Save says Ctrl+Enter, the list tabs say Ctrl+Tab.
#[test]
fn shortcut_hints_are_spoken() {
    use i_slint_backend_testing::ElementHandle;
    let h = Harness::new(ItemEditor::new, 560, 900);
    editor::text_item(&h.component);
    h.settle();
    let save: Vec<_> = ElementHandle::find_by_accessible_label(&h.component, "Save").collect();
    assert!(
        save.iter()
            .any(|b| b.accessible_description().as_deref() == Some("Save (Ctrl+Enter)")),
        "Save carries its shortcut"
    );
    let h = panel();
    let tabs: Vec<_> = ElementHandle::find_by_accessible_label(&h.component, "Lists").collect();
    assert!(
        tabs.iter().any(|t| t
            .accessible_description()
            .is_some_and(|d| d.contains("Ctrl+Tab"))),
        "the list tabs say how to switch"
    );
}

// ---- L9: single-line fields say single line -----------------------------------------------------

/// Every `TextInput` under `item`, with the `single-line` value the accessibility tree reads (the
/// cached one: Slint's AccessKit mapping takes `single_line.get_internal()`, which runs no
/// binding) and the value the field itself uses.
fn single_line_reads(item: &ItemRc, out: &mut Vec<(bool, bool)>) {
    if let Some(input) = item.downcast::<i_slint_core::items::TextInput>() {
        let read = input.as_pin_ref().single_line.get_internal();
        let used = input.as_pin_ref().single_line();
        out.push((read, used));
    }
    let mut child = item.first_child();
    while let Some(c) = child {
        single_line_reads(&c, out);
        child = c.next_sibling();
    }
}

fn assert_single_line_reads(window: &slint::Window, scene: &str) {
    let root = WindowInner::from_pub(window)
        .window_item_rc()
        .expect("a window item");
    let mut reads = Vec::new();
    single_line_reads(&root, &mut reads);
    assert_ne!(reads.len(), 0, "{scene}: has text fields");
    let wrong: Vec<_> = reads.iter().filter(|(read, used)| read != used).collect();
    assert_eq!(
        wrong.len(),
        0,
        "{scene}: every field reports the line mode it has, before it is focused ({} of {})",
        wrong.len(),
        reads.len()
    );
}

#[test]
fn text_fields_report_their_line_mode_before_they_are_focused() {
    {
        let h = Harness::new(ItemEditor::new, 560, 900);
        editor::text_item(&h.component);
        h.settle();
        assert_single_line_reads(h.component.window(), "editor");
    }
    {
        let h = Harness::new(SettingsPage::new, 640, 700);
        h.settle();
        assert_single_line_reads(h.component.window(), "settings");
    }
    {
        let h = Harness::new(ListEditor::new, 440, 700);
        h.settle();
        assert_single_line_reads(h.component.window(), "list editor");
    }
}

// ---- L9: no unnamed `unknown` nodes ---------------------------------------------------------------

/// The accessible nodes under `item`, walked the way Slint's AccessKit adapter builds its tree.
fn accessible_nodes(item: &ItemRc, out: &mut Vec<ItemRc>) {
    for child in accessible_descendents(item) {
        out.push(child.clone());
        accessible_nodes(&child, out);
    }
}

/// Nodes the adapter would send with no role (`Role::Unknown`, AT-SPI `unknown`), with their size.
fn unknown_nodes(window: &slint::Window) -> Vec<String> {
    let root = WindowInner::from_pub(window)
        .window_item_rc()
        .expect("a window item");
    let mut nodes = Vec::new();
    accessible_nodes(&root, &mut nodes);
    nodes
        .iter()
        .filter(|n| n.accessible_role() == i_slint_core::items::AccessibleRole::None)
        .map(|n| {
            let g = n.geometry();
            format!(
                "{:?} {}x{}",
                n.accessible_string_property(AccessibleStringProperty::Label),
                g.width(),
                g.height()
            )
        })
        .collect()
}

/// Draws `h` and returns its nodes without a role.
fn unknown_after_render<C: ComponentHandle>(h: &Harness<C>) -> Vec<String> {
    h.settle();
    unknown_nodes(h.component.window())
}

#[test]
fn no_window_has_nodes_without_a_role() {
    let none = Vec::<String>::new();
    {
        let h = panel();
        assert_eq!(unknown_after_render(&h), none, "panel");
    }
    {
        let h = Harness::new(snipdeck_ui::MainWindow::new, 1100, 700);
        assert_eq!(unknown_after_render(&h), none, "main");
    }
    {
        let h = Harness::new(ItemEditor::new, 560, 900);
        editor::text_item(&h.component);
        assert_eq!(unknown_after_render(&h), none, "editor");
    }
    {
        let h = Harness::new(SettingsPage::new, 640, 700);
        assert_eq!(unknown_after_render(&h), none, "settings");
    }
    {
        let h = Harness::new(ListEditor::new, 440, 700);
        assert_eq!(unknown_after_render(&h), none, "list editor");
    }
    {
        let h = Harness::new(OnboardingWindow::new, 560, 760);
        assert_eq!(unknown_after_render(&h), none, "welcome");
    }
}
