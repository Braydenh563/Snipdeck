//! Playtest item 27 (owner, 2026-12-20, "Settings tooltip buttons"): the "?" help buttons of Settings and the
//! popups they open, measured at the 100% and the 225% Windows text size on the narrowest window each allows.
//! Every "?" is at least the minimum target size, lies whole inside the window's width, touches no other control,
//! and its popup opens whole inside the window without covering the button. Sizes are logical pixels.

use i_slint_backend_testing::{AccessibleRole as Role, ElementHandle, ElementQuery};
use slint::ComponentHandle;
use snipdeck_ui::testing::Harness;
use snipdeck_ui::{SettingsPage, SystemLook};

#[path = "support/editor_fixture.rs"]
mod editor;

/// WCAG 2.2 SC 2.5.8, the smallest pointer target.
const TARGET_MIN: f32 = 24.0;
/// The narrowest Settings window at each text size, and a height that shows a few sections.
const SIZES: [(f32, u32, u32); 2] = [(1.0, 640, 760), (2.25, 765, 760)];

type Rect = (f32, f32, f32, f32);

fn rect(e: &ElementHandle) -> Rect {
    let (p, s) = (e.absolute_position(), e.size());
    (p.x, p.y, s.width, s.height)
}

fn overlap(a: Rect, b: Rect) -> bool {
    let eps = 0.5;
    a.0 + a.2 > b.0 + eps && b.0 + b.2 > a.0 + eps && a.1 + a.3 > b.1 + eps && b.1 + b.3 > a.1 + eps
}

fn label(e: &ElementHandle) -> String {
    e.accessible_label()
        .map(|l| l.to_string())
        .unwrap_or_default()
}

fn shown(e: &ElementHandle) -> bool {
    let r = rect(e);
    r.2 > 0.5 && r.3 > 0.5
}

fn page(scale: f32, width: u32, height: u32) -> Harness<SettingsPage> {
    let h = Harness::new(SettingsPage::new, width, height);
    h.component.global::<SystemLook<'_>>().set_text_scale(scale);
    editor::settings(&h.component);
    let _ = h.render_settled();
    h
}

fn with_role(h: &Harness<SettingsPage>, role: Role) -> Vec<ElementHandle> {
    ElementQuery::from_root(&h.component)
        .match_descendants()
        .match_accessible_role(role)
        .find_all()
        .into_iter()
        .filter(shown)
        .collect()
}

fn help_buttons(h: &Harness<SettingsPage>) -> Vec<ElementHandle> {
    with_role(h, Role::Button)
        .into_iter()
        .filter(|e| label(e).starts_with("Help: "))
        .collect()
}

#[test]
fn every_help_button_is_a_whole_target_clear_of_other_controls() {
    let mut problems: Vec<String> = Vec::new();
    for (scale, width, height) in SIZES {
        let h = page(scale, width, height);
        let helps = help_buttons(&h);
        assert!(
            helps.len() > 10,
            "Settings has its help buttons: {}",
            helps.len()
        );
        let mut others: Vec<(String, Rect)> = Vec::new();
        for role in [
            Role::Button,
            Role::Switch,
            Role::Checkbox,
            Role::Combobox,
            Role::TextInput,
            Role::Slider,
            Role::Spinbox,
            Role::RadioButton,
        ] {
            for e in with_role(&h, role) {
                others.push((label(&e), rect(&e)));
            }
        }
        for e in &helps {
            let (name, r) = (label(e), rect(e));
            if r.2 < TARGET_MIN || r.3 < TARGET_MIN {
                problems.push(format!("{scale}x {name:?}: target {:.0}x{:.0}", r.2, r.3));
            }
            #[expect(clippy::cast_precision_loss, reason = "a window width")]
            if r.0 < 0.0 || r.0 + r.2 > width as f32 {
                problems.push(format!(
                    "{scale}x {name:?}: x {:.0}..{:.0} leaves the {width} px window",
                    r.0,
                    r.0 + r.2
                ));
            }
            for (other, o) in &others {
                if *other != name && overlap(r, *o) {
                    problems.push(format!("{scale}x {name:?} {r:?} overlaps {other:?} {o:?}"));
                }
            }
        }
    }
    assert_eq!(problems, Vec::<String>::new());
}

/// One window size per test: a harness resets the frozen clock, and a second one on the same thread would run it backwards.
fn popups_fit(scale: f32, width: u32, height: u32) {
    let mut problems: Vec<String> = Vec::new();
    {
        let h = page(scale, width, height);
        #[expect(clippy::cast_precision_loss, reason = "a window size")]
        let (w, ht) = (width as f32, height as f32);
        let mut opened = 0;
        for e in help_buttons(&h) {
            let (name, r) = (label(&e), rect(&e));
            // Only the buttons on screen: a popup opens where its button is.
            if r.1 < 0.0 || r.1 + r.3 > ht {
                continue;
            }
            e.invoke_accessible_default_action();
            h.settle();
            h.advance(std::time::Duration::from_millis(200));
            h.settle();
            let tips: Vec<Rect> = ElementQuery::from_root(&h.component)
                .match_inherits("Tooltip")
                .find_all()
                .iter()
                .filter(|t| shown(t))
                .map(rect)
                .collect();
            let Some(tip) = tips.first().copied() else {
                problems.push(format!("{scale}x {name:?}: no popup opened"));
                continue;
            };
            opened += 1;
            if tip.0 < 0.0 || tip.1 < 0.0 || tip.0 + tip.2 > w || tip.1 + tip.3 > ht {
                problems.push(format!(
                    "{scale}x {name:?}: popup {tip:?} is not whole in {width}x{height}"
                ));
            }
            if overlap(tip, r) {
                problems.push(format!(
                    "{scale}x {name:?}: popup {tip:?} covers its button {r:?}"
                ));
            }
        }
        assert!(
            opened > 0,
            "{scale}x: at least one help button is on screen"
        );
    }
    assert_eq!(problems, Vec::<String>::new());
}

#[test]
fn every_help_popup_opens_whole_inside_the_window_beside_its_button_at_100_percent() {
    popups_fit(SIZES[0].0, SIZES[0].1, SIZES[0].2);
}

#[test]
fn every_help_popup_opens_whole_inside_the_window_beside_its_button_at_225_percent() {
    popups_fit(SIZES[1].0, SIZES[1].1, SIZES[1].2);
}
