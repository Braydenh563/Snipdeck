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
use slint::ComponentHandle;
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
                out.push(format!("{scene}: {role:?} at ({:.0},{:.0}) has no name", p.x, p.y));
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
    assert!(all.is_empty(), "{} problems:\n{}", all.len(), all.join("\n"));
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
                bad.push(format!("{}:{line}", f.file_name().unwrap().to_string_lossy()));
            }
        }
    }
    assert!(count > 30, "found only {count} IconButtons");
    assert!(bad.is_empty(), "IconButtons with no tooltip or name: {bad:?}");
}

#[test]
fn a_disabled_button_says_why_in_its_name() {
    let h = panel(320);
    h.component.set_stack_visible(true);
    h.component.set_stack_count(3);
    h.component.set_stack_next_title("Thanks".into());
    h.settle();
    let back: Vec<_> = ElementHandle::find_by_accessible_label(&h.component, "Back: You are at the first item").collect();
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
