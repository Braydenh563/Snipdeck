//! Learnability pass, icon buttons and disabled controls: every button of the Panel and the Main window has an
//! accessible name, every `IconButton` in the `.slint` sources declares what it does, and a disabled button says why
//! (tooltip and accessible name). Time is mocked, never the real clock.

#![allow(
    dead_code,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery, ElementRoot};
use snipdeck_ui::{MainSection, MainWindow, PanelWindow, testing::Harness};

#[path = "support/main_fixture.rs"]
mod main_fx;
#[path = "support/panel_fixture.rs"]
mod panel_fx;

const ROLES: [AccessibleRole; 4] = [
    AccessibleRole::Button,
    AccessibleRole::Checkbox,
    AccessibleRole::Switch,
    AccessibleRole::Tab,
];

/// What is wrong with the shown controls under `root`: no name, or off with no reason.
fn problems(root: &impl ElementRoot, scene: &str, seen: &mut usize) -> Vec<String> {
    let mut out = Vec::new();
    for role in ROLES {
        for e in ElementQuery::from_root(root)
            .match_descendants()
            .match_accessible_role(role)
            .find_all()
        {
            let s = e.size();
            if s.width < 0.5 || s.height < 0.5 {
                continue;
            }
            *seen += 1;
            let p = e.absolute_position();
            let name = e.accessible_label().unwrap_or_default().to_string();
            let desc = e.accessible_description().unwrap_or_default().to_string();
            if name.trim().is_empty() {
                out.push(format!(
                    "{scene}: {role:?} at ({:.0},{:.0}) has no name",
                    p.x, p.y
                ));
            } else if e.accessible_enabled() == Some(false)
                && role == AccessibleRole::Button
                && !name.contains(':')
                && desc.trim().is_empty()
            {
                out.push(format!("{scene}: disabled {name:?} does not say why"));
            }
        }
    }
    out
}

fn panel(w: u32) -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, w, 560);
    panel_fx::populate(&h.component);
    h
}

fn main_window() -> Harness<MainWindow> {
    let h = Harness::new(MainWindow::new, 1100, 700);
    main_fx::populate(&h.component);
    h
}

#[test]
fn every_button_in_the_panel_and_main_window_has_a_name() {
    let mut all = Vec::new();
    let mut seen = 0;
    // The Panel: plain, with the paste stack bar before and while it runs, with a selection, with no Target.
    let h = panel(320);
    h.settle();
    all.extend(problems(&h.component, "panel", &mut seen));
    h.component.set_stack_visible(true);
    h.component.set_stack_count(3);
    h.component.set_stack_next_title("Thanks".into());
    h.settle();
    all.extend(problems(&h.component, "panel stack", &mut seen));
    h.component.set_stack_running(true);
    h.component.set_stack_position(1);
    h.settle();
    all.extend(problems(&h.component, "panel stack running", &mut seen));
    h.component.set_target_name("".into());
    h.settle();
    all.extend(problems(&h.component, "panel stack no target", &mut seen));
    let h = panel(320);
    h.component.set_marked_count(2);
    h.settle();
    all.extend(problems(&h.component, "panel selection", &mut seen));
    // The Main window: the library, the Trash, a list with groups, an empty list.
    let h = main_window();
    h.settle();
    all.extend(problems(&h.component, "main", &mut seen));
    h.component.set_has_groups(true);
    h.settle();
    all.extend(problems(&h.component, "main groups", &mut seen));
    h.component.set_has_groups(false);
    h.component.set_section(MainSection::Trash);
    h.settle();
    all.extend(problems(&h.component, "main trash", &mut seen));
    h.component.set_section(MainSection::Pinned);
    main_fx::set_rows(&h.component, Vec::new());
    h.settle();
    all.extend(problems(&h.component, "main empty pinned", &mut seen));
    assert!(seen > 20, "the walk found only {seen} controls");
    assert!(
        all.is_empty(),
        "{} problems:\n{}",
        all.len(),
        all.join("\n")
    );
}

/// The text of each `IconButton { ... }` block of a source file.
fn icon_button_blocks(src: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let bytes = src.as_bytes();
    let mut from = 0;
    while let Some(i) = src[from..].find("IconButton {") {
        let at = from + i;
        let is_decl = !src[..at].ends_with("component ")
            && !src[..at].ends_with("inherits ")
            && !src[at - 1..at].eq("_");
        let open = at + "IconButton ".len();
        let mut depth = 0;
        let mut end = open;
        for (k, b) in bytes[open..].iter().enumerate() {
            match b {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = open + k;
                        break;
                    }
                }
                _ => {}
            }
        }
        if is_decl {
            out.push((src[..at].matches('\n').count() + 1, &src[at..end]));
        }
        from = open;
    }
    out
}

fn slint_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            slint_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "slint") {
            out.push(p);
        }
    }
}

#[test]
fn every_icon_button_declares_what_it_does() {
    let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    let mut files = Vec::new();
    slint_files(&ui, &mut files);
    let mut bad = Vec::new();
    let mut count = 0;
    for f in files {
        if f.ends_with("components/icon-button.slint") || f.to_string_lossy().contains("gallery") {
            continue;
        }
        let src = std::fs::read_to_string(&f).unwrap();
        for (line, block) in icon_button_blocks(&src) {
            count += 1;
            let named = block.lines().any(|l| {
                let l = l.trim_start();
                (l.starts_with("tooltip:") || l.starts_with("a11y-name:"))
                    && !l.trim_end().ends_with(": \"\";")
            });
            if !named {
                bad.push(format!(
                    "{}:{line}",
                    f.file_name().unwrap().to_string_lossy()
                ));
            }
        }
    }
    assert!(count > 30, "found only {count} IconButtons");
    assert!(
        bad.is_empty(),
        "IconButtons with no tooltip or name: {bad:?}"
    );
}

#[test]
fn a_disabled_button_says_why_in_its_name() {
    let h = panel(320);
    h.component.set_stack_visible(true);
    h.component.set_stack_count(3);
    h.component.set_stack_next_title("Thanks".into());
    h.settle();
    let back: Vec<_> =
        ElementHandle::find_by_accessible_label(&h.component, "Back: You are at the first item")
            .collect();
    assert_eq!(back.len(), 1, "Back at the first item names why");
    assert_eq!(back[0].accessible_enabled(), Some(false));
    h.component.set_target_name("".into());
    h.settle();
    let next: Vec<_> = ElementHandle::find_by_accessible_label(
        &h.component,
        "Paste next: Switch to the app you want to paste into first",
    )
    .collect();
    assert_eq!(next.len(), 1, "Paste next with no Target names why");
}

// ---- Empty states: what to do next ------------------------------------------------------------------------------

use std::{cell::RefCell, rc::Rc};

fn labels(root: &impl ElementRoot, role: AccessibleRole) -> Vec<String> {
    ElementQuery::from_root(root)
        .match_descendants()
        .match_accessible_role(role)
        .find_all()
        .into_iter()
        .filter(|e| e.size().width > 0.5 && e.size().height > 0.5)
        .filter_map(|e| e.accessible_label().map(|l| l.to_string()))
        .collect()
}

fn has(root: &impl ElementRoot, role: AccessibleRole, label: &str) -> bool {
    labels(root, role).iter().any(|l| l == label)
}

/// An empty Main window in `section`, with nothing typed.
fn empty_main(section: MainSection) -> Harness<MainWindow> {
    let h = main_window();
    main_fx::set_rows(&h.component, Vec::new());
    h.component.set_section(section);
    h.settle();
    h
}

#[test]
fn the_library_with_no_items_offers_new_item_clipboard_and_import() {
    let h = empty_main(MainSection::All);
    assert!(has(&h.component, AccessibleRole::Text, "No items yet"));
    assert!(has(
        &h.component,
        AccessibleRole::Text,
        "Save what you paste often."
    ));
    for b in ["Save from clipboard", "Import…"] {
        assert!(has(&h.component, AccessibleRole::Button, b), "{b}");
    }
    assert!(has(&h.component, AccessibleRole::Button, "New item"));
}

#[test]
fn an_empty_list_says_so_and_offers_new_item() {
    let h = empty_main(MainSection::List);
    assert!(has(
        &h.component,
        AccessibleRole::Text,
        "This list is empty"
    ));
    assert!(has(
        &h.component,
        AccessibleRole::Text,
        "Add an item, or move items here from another list."
    ));
    assert!(has(&h.component, AccessibleRole::Button, "New item"));
}

#[test]
fn nothing_pinned_says_how_to_pin_and_leads_back_to_all_items() {
    let h = empty_main(MainSection::Pinned);
    assert!(has(&h.component, AccessibleRole::Text, "Nothing pinned"));
    assert!(has(
        &h.component,
        AccessibleRole::Text,
        "Open an item’s menu and choose Pin to keep it here, one click away."
    ));
    let went = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&went);
    h.component
        .on_section_selected(move |s, i| log.borrow_mut().push((s, i)));
    ElementHandle::find_by_accessible_label(&h.component, "Show all items")
        .next()
        .expect("the action")
        .invoke_accessible_default_action();
    h.settle();
    assert_eq!(*went.borrow(), [(MainSection::All, 0)]);
}

#[test]
fn an_empty_tag_says_how_to_fill_it_and_leads_back_to_all_items() {
    let h = empty_main(MainSection::Tag);
    assert!(has(
        &h.component,
        AccessibleRole::Text,
        "No items with this tag"
    ));
    assert!(has(
        &h.component,
        AccessibleRole::Text,
        "Add this tag to an item and it appears here."
    ));
    assert!(has(&h.component, AccessibleRole::Button, "Show all items"));
}

#[test]
fn an_empty_trash_says_how_long_deleted_items_stay() {
    let h = empty_main(MainSection::Trash);
    assert!(has(
        &h.component,
        AccessibleRole::Text,
        "The Trash is empty"
    ));
    assert!(
        labels(&h.component, AccessibleRole::Text)
            .iter()
            .any(|l| l.starts_with("Deleted items stay here for")),
        "{:?}",
        labels(&h.component, AccessibleRole::Text)
    );
}

#[test]
fn an_empty_search_names_the_query_and_offers_to_clear_it() {
    let h = empty_main(MainSection::All);
    h.component.set_query("zzz".into());
    h.settle();
    assert!(has(&h.component, AccessibleRole::Text, "No matches"));
    assert!(has(
        &h.component,
        AccessibleRole::Text,
        "Nothing matches “zzz”."
    ));
    assert!(has(&h.component, AccessibleRole::Button, "Clear search"));
}

#[test]
fn the_recent_inbox_says_what_to_do_in_each_state() {
    let h = empty_main(MainSection::Recent);
    h.component.set_recent_on(false);
    h.settle();
    assert!(has(&h.component, AccessibleRole::Text, "No recent items"));
    assert!(has(&h.component, AccessibleRole::Button, "Open Settings"));
    h.component.set_recent_on(true);
    h.settle();
    assert!(has(
        &h.component,
        AccessibleRole::Text,
        "Nothing copied yet"
    ));
    h.component.set_recent_locked(true);
    h.settle();
    assert!(has(&h.component, AccessibleRole::Text, "Recent is locked"));
    assert!(has(&h.component, AccessibleRole::Button, "Unlock"));
}

#[test]
fn the_panel_with_no_items_says_what_to_do() {
    let h = Harness::new(PanelWindow::new, 320, 560);
    panel_fx::populate(&h.component);
    panel_fx::set_rows(&h.component, Vec::new());
    h.settle();
    assert!(has(
        &h.component,
        AccessibleRole::Text,
        "This list is empty"
    ));
    assert!(has(
        &h.component,
        AccessibleRole::Text,
        "Copy something, then save it here."
    ));
    assert!(has(&h.component, AccessibleRole::Button, "New item"));
    assert!(has(
        &h.component,
        AccessibleRole::Button,
        "Save from clipboard"
    ));
    h.component.set_query("zz".into());
    h.settle();
    assert!(has(&h.component, AccessibleRole::Button, "Clear search"));
}

// ---- One-time hints ---------------------------------------------------------------------------------------------

#[test]
fn a_hint_shows_its_words_and_a_named_dismiss_button() {
    let h = main_window();
    h.settle();
    assert!(
        labels(&h.component, AccessibleRole::Groupbox)
            .iter()
            .all(|l| !l.starts_with("Boards keep"))
    );
    h.component.set_hint(0);
    h.settle();
    let text = "Boards keep separate sets of lists. Tags label items across every list and board.";
    assert!(
        labels(&h.component, AccessibleRole::Groupbox)
            .iter()
            .any(|l| l == text),
        "{:?}",
        labels(&h.component, AccessibleRole::Groupbox)
    );
    let dismissed = Rc::new(RefCell::new(0));
    let n = Rc::clone(&dismissed);
    h.component.on_hint_dismissed(move || *n.borrow_mut() += 1);
    ElementHandle::find_by_accessible_label(&h.component, "Dismiss this hint")
        .next()
        .expect("a named dismiss button")
        .invoke_accessible_default_action();
    assert_eq!(*dismissed.borrow(), 1);
    // The host takes the hint away: the row of words goes.
    h.component.set_hint(-1);
    h.settle();
    assert!(
        ElementHandle::find_by_accessible_label(&h.component, "Dismiss this hint")
            .next()
            .is_none()
    );
}

#[test]
fn every_hint_has_words_in_the_panel_too() {
    for index in 0..6 {
        let h = Harness::new(PanelWindow::new, 320, 560);
        panel_fx::populate(&h.component);
        h.component.set_hint(index);
        h.settle();
        assert!(
            ElementHandle::find_by_accessible_label(&h.component, "Dismiss this hint")
                .next()
                .is_some(),
            "hint {index}"
        );
    }
}

// ---- Help › Troubleshoot ----------------------------------------------------------------------------------------

#[test]
fn the_logs_button_keeps_the_caption_gap_above_its_caption() {
    use snipdeck_ui::HelpWindow;
    let h = Harness::new(HelpWindow::new, 700, 700);
    h.component.set_tab(0);
    h.settle();
    let logs = ElementHandle::find_by_accessible_label(&h.component, "Open logs folder")
        .next()
        .expect("the button");
    let caption_top = ElementQuery::from_root(&h.component)
        .match_id("HelpWindow::tools-caption")
        .find_first()
        .expect("the caption")
        .absolute_position()
        .y;
    let gap = caption_top - (logs.absolute_position().y + logs.size().height);
    assert!(
        gap >= 8.0 - 0.5,
        "the caption sits {gap}px under the button"
    );
}

#[test]
fn the_folder_buttons_say_why_they_are_off() {
    use snipdeck_ui::HelpWindow;
    let h = Harness::new(HelpWindow::new, 700, 700);
    h.component.set_has_data_folder(false);
    h.settle();
    for b in ["Open data folder", "Open logs folder"] {
        let label = format!("{b}: There is no data folder in this session");
        let found = ElementHandle::find_by_accessible_label(&h.component, &label).next();
        assert!(found.is_some(), "{label}");
    }
}

#[test]
fn new_item_in_the_trash_keeps_its_name_and_says_why_in_its_description() {
    let h = empty_main(MainSection::Trash);
    let b = ElementHandle::find_by_accessible_label(&h.component, "New item")
        .find(|e| e.accessible_enabled() == Some(false))
        .expect("the toolbar's New item is off in the Trash");
    assert_eq!(
        b.accessible_description().as_deref(),
        Some("Items are added in a list, not in the Trash")
    );
}
