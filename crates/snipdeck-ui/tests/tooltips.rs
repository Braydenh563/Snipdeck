//! A tooltip draws above everything in its window and is never clipped by a container or a narrow parent (DESIGN.md §4
//! Tooltip): the window's `TipLayer` is its last child, so a later sibling (the heading, the toolbar) cannot paint over
//! it, the collapsed sidebar cannot cut it off, and a tooltip near an edge is shifted to stay inside the window.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::expect_used,
    reason = "pixel geometry of a test frame: logical sizes are small and positive"
)]

use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use slint::{ComponentHandle, LogicalPosition, platform::WindowEvent};
use snipdeck_ui::{
    MainWindow,
    testing::{Frame, Harness},
};

#[path = "support/main_fixture.rs"]
mod fixture;

const INK_LIGHT: [u8; 3] = [0x17, 0x16, 0x13];

fn window(size: (u32, u32), collapsed: bool) -> Harness<MainWindow> {
    let h = Harness::new(MainWindow::new, size.0, size.1);
    h.component.set_dark(false);
    h.component.set_sidebar_collapsed(collapsed);
    let _ = fixture::populate(&h.component);
    let _ = h.render_settled();
    h
}

fn button(h: &Harness<MainWindow>, label: &str) -> ElementHandle {
    ElementHandle::find_by_accessible_label(&h.component, label)
        .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
        .unwrap_or_else(|| panic!("no button labelled {label:?}"))
}

/// Hovers the button until its tooltip is up and returns the tooltip's box (x, y, w, h) and the frame.
fn hover_tip(h: &Harness<MainWindow>, label: &str) -> ((f32, f32, f32, f32), Frame) {
    let control = button(h, label);
    let (at, size) = (control.absolute_position(), control.size());
    h.component
        .window()
        .dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0),
        });
    h.advance(Duration::from_millis(600));
    // A frame creates the tooltip and starts its 90ms fade; the next one, after the fade, is checked.
    let _ = h.render_settled();
    h.advance(Duration::from_millis(200));
    let frame = h.render_settled();
    let tips = ElementQuery::from_root(&h.component)
        .match_inherits("Tooltip")
        .find_all();
    let tip = tips.last().expect("a tooltip is on screen");
    let (pos, dims) = (tip.absolute_position(), tip.size());
    ((pos.x, pos.y, dims.width, dims.height), frame)
}

/// Every pixel of the tooltip's left and right padding columns (clear of the glyphs, which start 8px in) is the ink
/// fill: the whole width is on screen and nothing paints over it.
fn assert_whole(f: &Frame, (x, y, w, hgt): (f32, f32, f32, f32), what: &str) {
    assert!(
        w > 40.0 && hgt > 16.0,
        "{what}: a tooltip box, got {w}x{hgt}"
    );
    for col in [x as u32 + 2, (x + w) as u32 - 3] {
        for row in (y as u32 + 3)..((y + hgt) as u32 - 3) {
            assert_eq!(
                f.pixel(col, row),
                INK_LIGHT,
                "{what}: ink at ({col}, {row}), box {x},{y} {w}x{hgt}"
            );
        }
    }
}

#[test]
fn the_collapse_tooltip_is_whole_over_the_heading_and_toolbar_below_it() {
    let h = window((1040, 640), false);
    let (b, f) = hover_tip(&h, "Collapse sidebar (Ctrl+B)");
    assert_whole(&f, b, "expanded sidebar");
}

#[test]
fn the_expand_tooltip_on_a_collapsed_sidebar_is_not_cut_off() {
    let h = window((1040, 640), true);
    assert!(h.component.get_rail(), "the sidebar is a rail");
    let btn = button(&h, "Expand sidebar (Ctrl+B)");
    let (b, f) = hover_tip(&h, "Expand sidebar (Ctrl+B)");
    assert!(
        b.2 > btn.size().width * 3.0,
        "the tooltip ({}px) is much wider than the rail button",
        b.2
    );
    assert_whole(&f, b, "collapsed sidebar");
}

#[test]
fn a_tooltip_near_the_right_edge_stays_inside_the_window() {
    let size = (720, 480);
    let h = window(size, false);
    // The Detail pane toggle is the toolbar's rightmost icon button at every width (the Panel button leaves below 524px).
    let (b, f) = hover_tip(&h, "Detail pane");
    assert!(b.0 >= 8.0, "starts at x {}", b.0);
    assert!(b.0 + b.2 <= size.0 as f32 - 8.0, "ends at x {}", b.0 + b.2);
    assert_whole(&f, b, "right edge");
}

#[test]
fn a_tooltip_fades_in_over_90ms() {
    let h = window((1040, 640), false);
    let control = button(&h, "Compact view");
    let (at, size) = (control.absolute_position(), control.size());
    h.component
        .window()
        .dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0),
        });
    // The rest ends: the tooltip is created, closed, and starts to fade in.
    h.advance(Duration::from_millis(500));
    let first = h.render_settled();
    let tips = ElementQuery::from_root(&h.component)
        .match_inherits("Tooltip")
        .find_all();
    let tip = tips.last().expect("a tooltip is on screen");
    let (pos, dims) = (tip.absolute_position(), tip.size());
    let (col, row) = (pos.x as u32 + 2, (pos.y + dims.height / 2.0) as u32);
    assert_ne!(
        first.pixel(col, row),
        INK_LIGHT,
        "not yet opaque when it appears"
    );
    h.advance(Duration::from_millis(200));
    let later = h.render_settled();
    assert_eq!(later.pixel(col, row), INK_LIGHT, "opaque after the fade");
}

fn overlaps(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// Blind test 2, L12: the "Commands (Ctrl+K)" tip, centred under the toolbar's icon-only Commands button, lay over the
/// "Filter" and "Sort by" buttons of the heading row just below it. The tip keeps clear of them: it moves sideways
/// along the toolbar, still below its own button and inside the window.
#[test]
fn the_commands_tooltip_does_not_cover_the_filter_or_sort_buttons() {
    let size = (1100, 640);
    let h = window(size, false);
    let boxed = |label: &str| {
        let e = button(&h, label);
        let (p, s) = (e.absolute_position(), e.size());
        (p.x, p.y, s.width, s.height)
    };
    let commands = boxed("Commands (Ctrl+K)");
    let filter = boxed("Filter the items");
    // The Detail pane toggle (36px and its gap) now sits between the two, so "near" is the old 100px plus that 44px.
    assert!(
        commands.0 < filter.0 + filter.2 && filter.0 < commands.0 + commands.2 + 144.0,
        "the setup has Commands above the heading's controls: {commands:?} {filter:?}"
    );
    let (tip, f) = hover_tip(&h, "Commands (Ctrl+K)");
    assert!(
        !overlaps(tip, filter),
        "the tip {tip:?} covers Filter {filter:?}"
    );
    // The sort button, when the view has one, sits right of Filter and is kept clear too.
    for e in ElementHandle::find_by_accessible_label(&h.component, "Sort by")
        .filter(|e| e.accessible_role() == Some(AccessibleRole::Button))
    {
        let (p, s) = (e.absolute_position(), e.size());
        let sort = (p.x, p.y, s.width, s.height);
        assert!(!overlaps(tip, sort), "the tip {tip:?} covers Sort {sort:?}");
    }
    assert!(
        tip.1 >= commands.1 + commands.3,
        "the tip {tip:?} is below its button {commands:?}"
    );
    assert!(tip.0 >= 8.0 && tip.0 + tip.2 <= size.0 as f32 - 8.0);
    assert_whole(&f, tip, "commands tip");
}

/// The Help window opened alone (no Main, no Panel): hovering an About row's "?" shows its tip. Owner report: the
/// tip never showed there because `HelpWindow` had no `TipLayer` to draw it.
#[test]
fn the_help_windows_question_mark_tooltip_shows_on_hover() {
    let h = Harness::new(snipdeck_ui::HelpWindow::new, 600, 640);
    h.component.set_dark(true);
    h.component.set_tab(1);
    let _ = h.render_settled();
    let control = ElementHandle::find_by_accessible_label(&h.component, "Help: User guide")
        .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
        .expect("the About tab's User guide row has a ? button");
    let (at, size) = (control.absolute_position(), control.size());
    h.component
        .window()
        .dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0),
        });
    h.advance(Duration::from_millis(600));
    let _ = h.render_settled();
    h.advance(Duration::from_millis(200));
    let _ = h.render_settled();
    let tips = ElementQuery::from_root(&h.component)
        .match_inherits("Tooltip")
        .find_all();
    assert!(
        !tips.is_empty(),
        "a tooltip is on screen in the Help window"
    );
}
