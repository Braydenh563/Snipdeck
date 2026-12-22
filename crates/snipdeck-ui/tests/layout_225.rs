//! Playtest #27 (owner, 2026-12-20): at the 225% Windows text size the Settings rows and the Panel's header and
//! footer keep their layout. Frames are compared to goldens; measures below state what the frames must show.

use slint::ComponentHandle;
use snipdeck_ui::testing::{Harness, assert_golden};
use snipdeck_ui::{MainSection, MainWindow, PanelLayout, PanelWindow, SettingsPage, SystemLook};

#[path = "support/editor_fixture.rs"]
mod editor;
#[path = "support/main_fixture.rs"]
mod main_fixture;
#[path = "support/panel_fixture.rs"]
mod panel;
#[path = "support/mod.rs"]
mod support;

#[test]
fn settings_rows_at_225() {
    let h = Harness::new(SettingsPage::new, 765, 900);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    editor::settings(&h.component);
    assert_golden("settings-rows-225", &h.render_settled());
}

use i_slint_backend_testing::{AccessibleRole as Role, ElementHandle, ElementQuery};
use slint::{ModelRc, VecModel};
use snipdeck_ui::TabItem;

type Rect = (f32, f32, f32, f32);

fn rect(e: &ElementHandle) -> Rect {
    let (p, s) = (e.absolute_position(), e.size());
    (p.x, p.y, s.width, s.height)
}

fn label(e: &ElementHandle) -> String {
    e.accessible_label()
        .map(|l| l.to_string())
        .unwrap_or_default()
}

fn named(root: &impl ComponentHandle, role: Role, name: &str) -> ElementHandle {
    ElementQuery::from_root(root)
        .match_descendants()
        .match_accessible_role(role)
        .find_all()
        .into_iter()
        .find(|e| label(e) == name && e.size().width > 0.5)
        .unwrap_or_else(|| panic!("no {role:?} named {name:?}"))
}

/// A Settings row that has a "?" button: either its control sits beside the title with at least 120 x text scale
/// of room for the title (and the "?"), or it sits under the "?" line. At 225% the hotkey and the Theme rows
/// used to leave the title a word per line and the "?" behind the control.
#[test]
fn a_settings_row_never_squeezes_its_title_or_covers_its_help_button() {
    for (scale, width) in [(1.0_f32, 640_u32), (2.25, 765)] {
        let h = Harness::new(SettingsPage::new, width, 6000);
        h.component.global::<SystemLook<'_>>().set_text_scale(scale);
        editor::settings(&h.component);
        let _ = h.render_settled();
        let mut checked = 0;
        for row in ElementQuery::from_root(&h.component)
            .match_descendants()
            .match_accessible_role(Role::Groupbox)
            .find_all()
        {
            let r = rect(&row);
            // A section holds rows; a row is the box that holds none.
            if r.2 < 0.5
                || r.3 < 0.5
                || row
                    .query_descendants()
                    .match_accessible_role(Role::Groupbox)
                    .find_all()
                    .iter()
                    .any(|g| g.size().width > 0.5)
            {
                continue;
            }
            let Some(help) = row
                .query_descendants()
                .match_accessible_role(Role::Button)
                .find_all()
                .into_iter()
                .find(|b| label(b).starts_with("Help: "))
            else {
                continue;
            };
            let k = rect(&help);
            let controls = row.query_descendants().find_all().into_iter().filter(|c| {
                matches!(
                    c.accessible_role(),
                    Some(
                        Role::Button
                            | Role::RadioButton
                            | Role::TextInput
                            | Role::Checkbox
                            | Role::Combobox
                            | Role::Switch
                    )
                ) && label(c) != label(&help)
                    && c.size().width > 0.5
            });
            for c in controls {
                let c = rect(&c);
                assert!(
                    c.1 + c.3 <= r.1 + r.3 + 0.5,
                    "at {scale}: {:?}: a control {c:?} runs past the bottom of its row {r:?}",
                    label(&row)
                );
                let beside = c.1 < k.1 + k.3;
                if beside {
                    assert!(
                        c.0 >= r.0 + 120.0 * scale,
                        "at {scale}: {:?}: a control {c:?} (help {k:?}, row {r:?}) leaves the title {} of the row's {} (floor {})",
                        label(&row),
                        c.0 - r.0,
                        r.2,
                        120.0 * scale
                    );
                }
                assert!(
                    c.0 >= k.0 + k.2 - 0.5 || c.1 >= k.1 + k.3 - 0.5,
                    "at {scale}: {:?}: a control {c:?} lies over its help button {k:?}",
                    label(&row)
                );
            }
            checked += 1;
        }
        assert!(
            checked >= 5,
            "at {scale}: only {checked} rows had a help button"
        );
    }
}

fn panel_at_floor(scale: f32, tabs: usize) -> (Harness<PanelWindow>, f32) {
    let probe = Harness::new(PanelWindow::new, 320, 700);
    probe
        .component
        .global::<SystemLook<'_>>()
        .set_text_scale(scale);
    let _ = probe.render_settled();
    let width = probe.component.get_floor_width().max(320.0).ceil();
    drop(probe);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a small positive pixel width"
    )]
    let panel_w = width as u32;
    let h = Harness::new(PanelWindow::new, panel_w, 700);
    h.component.global::<SystemLook<'_>>().set_text_scale(scale);
    panel::populate(&h.component);
    if tabs > 0 {
        let first = panel::tabs().remove(0);
        let many: Vec<TabItem> = (0..tabs)
            .map(|i| TabItem {
                text: format!("List number {i}").into(),
                ..first.clone()
            })
            .collect();
        h.component.set_tabs(ModelRc::new(VecModel::from(many)));
    }
    (h, width)
}

/// The Panel at its narrowest at each text size: the header's icon buttons are centred on the board name and as
/// big as the header's boxes get, the tab strip's buttons grow with the text, and the footer's "Open Main window"
/// button lies whole inside the window.
#[test]
fn the_panel_header_tabs_and_footer_hold_at_the_narrowest_width() {
    for scale in [1.0_f32, 1.5, 2.25] {
        let (h, width) = panel_at_floor(scale, 12);
        let _ = h.render_settled();
        let board = rect(
            &ElementQuery::from_root(&h.component)
                .match_descendants()
                .match_accessible_role(Role::Button)
                .find_all()
                .into_iter()
                .find(|e| label(e).starts_with("Board: "))
                .expect("the board switcher"),
        );
        let centre = board.1 + board.3 / 2.0;
        let box_side = 32.0 * scale.min(1.25);
        for name in ["Search (Ctrl+F)", "More", "Close Panel"] {
            let b = rect(&named(&h.component, Role::Button, name));
            assert!(
                (b.1 + b.3 / 2.0 - centre).abs() <= 1.0,
                "at {scale}: {name} is centred at y {}, the board name at {centre}",
                b.1 + b.3 / 2.0
            );
            assert!(
                b.2 >= box_side - 0.5 && b.3 >= box_side - 0.5,
                "at {scale}: {name} is {} x {}, under the {box_side} box",
                b.2,
                b.3
            );
            assert!(
                b.0 + b.2 <= width + 0.5,
                "at {scale}: {name} leaves the window"
            );
        }
        let tab_side = 24.0 * scale.min(1.25);
        for name in ["Scroll left", "Scroll right", "All lists"] {
            let b = rect(&named(&h.component, Role::Button, name));
            assert!(
                b.2 >= tab_side - 0.5 && b.3 >= tab_side - 0.5,
                "at {scale}: {name} is {} x {}, under {tab_side}",
                b.2,
                b.3
            );
        }
        let add = rect(&named(&h.component, Role::Button, "Add list"));
        assert!(
            add.2 >= 28.0 * scale.min(1.25) - 0.5,
            "at {scale}: Add list is {} wide",
            add.2
        );
        let open = rect(&named(&h.component, Role::Button, "Open Main window"));
        assert!(
            open.0 >= 0.0 && open.0 + open.2 <= width + 0.5 && open.1 + open.3 <= 700.0,
            "at {scale}: Open Main window {open:?} leaves the {width} x 700 window"
        );
        assert!(
            open.2 >= 16.0 * scale + 2.0 && open.3 >= 16.0 * scale + 2.0,
            "at {scale}: Open Main window {} x {} does not hold its {} glyph",
            open.2,
            open.3,
            16.0 * scale
        );
    }
}

#[test]
fn panel_at_its_narrowest_at_225() {
    for (name, tabs) in [("panel-narrow-225", 0), ("panel-narrow-225-tabs", 12)] {
        let (h, _) = panel_at_floor(2.25, tabs);
        assert_golden(name, &h.render_settled());
    }
}

/// Owner playtest (2026-12-20): at 225% the Main window's minimum (480 x 360 times the text size = 1080 x 810)
/// is taller than the work area of a 1366 x 768 screen, so the window could not be resized. The host gives the
/// window the room its screen has; the minimum never exceeds it, and the window still holds its controls at it.
/// Rooms: 1366 x 768 at 100% (work area 728, less the 56 px title bar) and 1920 x 1080 at 150%
/// (1920 x 1040 physical, so 1280 x 693 logical, less the title bar).
#[test]
fn the_main_minimum_never_exceeds_the_room_the_screen_gives() {
    for (room_w, room_h) in [(1310.0_f32, 672.0_f32), (1224.0, 637.0)] {
        let probe = Harness::new(MainWindow::new, 800, 600);
        probe
            .component
            .global::<SystemLook<'_>>()
            .set_text_scale(2.25);
        let _ = probe.render_settled();
        assert!(
            (probe.component.get_min_h() - 810.0).abs() < 0.5,
            "without a screen to ask the minimum is 810, not {}",
            probe.component.get_min_h()
        );
        drop(probe);

        let probe = Harness::new(MainWindow::new, 800, 600);
        probe
            .component
            .global::<SystemLook<'_>>()
            .set_text_scale(2.25);
        probe.component.set_room_w(room_w);
        probe.component.set_room_h(room_h);
        let _ = probe.render_settled();
        let (mw, mh) = (probe.component.get_min_w(), probe.component.get_min_h());
        drop(probe);
        assert!(mh <= room_h + 0.5, "min height {mh} over the room {room_h}");
        assert!(mw <= room_w + 0.5, "min width {mw} over the room {room_w}");
        assert!(mh > 400.0, "min height {mh} is not a usable window");

        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "small positive pixel sizes"
        )]
        let (win_w, win_h) = (mw as u32, mh as u32);
        let h = Harness::new(MainWindow::new, win_w, win_h);
        h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
        h.component.set_room_w(room_w);
        h.component.set_room_h(room_h);
        let _ = main_fixture::populate(&h.component);
        main_fixture::set_rows(&h.component, main_fixture::sample_rows());
        h.component.set_section(MainSection::List);
        h.component.set_section_index(1);
        let _ = h.render_settled();
        for name in ["New item", "Detail pane"] {
            let b = rect(&named(&h.component, Role::Button, name));
            assert!(
                b.0 >= 0.0 && b.1 >= 0.0 && b.0 + b.2 <= mw + 0.5 && b.1 + b.3 <= mh + 0.5,
                "{name} {b:?} leaves the {mw} x {mh} window at the room {room_w} x {room_h}"
            );
        }
    }
}

/// Blind 7 H3: at 225 % text the smallest Panel, with the pinned strip and a one-time hint to show, still has three
/// whole rows in its list (one row of tiles in Cards): the hint and the strip give way.
#[test]
fn the_smallest_panel_keeps_three_rows_at_225() {
    for (layout, search_always, need) in [
        (PanelLayout::List, false, 3),
        (PanelLayout::List, true, 3),
        (PanelLayout::Compact, false, 3),
        (PanelLayout::Cards, false, 2),
    ] {
        let probe = Harness::new(PanelWindow::new, 361, 700);
        let set = |ui: &PanelWindow| {
            ui.global::<SystemLook<'_>>().set_text_scale(2.25);
            ui.set_layout(layout);
            ui.set_search_always(search_always);
            panel::populate(ui);
            ui.set_hint(0);
        };
        set(&probe.component);
        let _ = probe.render_settled();
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a small positive pixel height"
        )]
        let height = probe.component.get_min_h().ceil() as u32;
        drop(probe);
        let h = Harness::new(PanelWindow::new, 361, height);
        set(&h.component);
        let _ = h.render_settled();
        let list = rect(&named(&h.component, Role::List, "Items"));
        let whole = ElementQuery::from_root(&h.component)
            .match_descendants()
            .match_accessible_role(Role::ListItem)
            .find_all()
            .into_iter()
            .map(|e| rect(&e))
            .filter(|r| {
                r.1 >= list.1 - 0.5 && r.1 + r.3 <= list.1 + list.3 + 0.5 && r.2 > list.2 / 3.0
            })
            .count();
        assert!(
            whole >= need,
            "{layout:?}, search always {search_always}: {whole} whole rows in a list {} px high ({height} px window)",
            list.3
        );
    }
}

/// Blind 7 M18: at 225 % the open add box fits the smallest Panel: the text field and Add are on screen, Add in full.
#[test]
fn the_panels_add_box_shows_its_field_and_add_button_at_225() {
    let h = Harness::new(PanelWindow::new, 369, 500);
    h.component.global::<SystemLook<'_>>().set_text_scale(2.25);
    panel::populate(&h.component);
    let _ = h.render_settled();
    h.component.set_quick_add_request(1);
    let _ = h.render_settled();
    let field = rect(&named(&h.component, Role::TextInput, "New item"));
    let add = rect(&named(&h.component, Role::Button, "Add item"));
    for (what, r) in [("the field", field), ("Add", add)] {
        assert!(
            r.1 >= 0.0 && r.1 + r.3 <= 500.5,
            "{what} {r:?} leaves the window"
        );
    }
    // "…" instead of "Add" is a button narrower than its word.
    assert!(add.2 >= 80.0, "Add is {} px wide", add.2);
}
