//! Final audit 1b, keyboard walk: Tab and Shift+Tab through every stop of Settings, Help (all four
//! tabs), the item editor (template kind, the Formatted notice) and the template fill form (every
//! field kind), at 1x and 2.25x text size. For each window:
//! - the stops come in visual order (top to bottom, left to right in a row);
//! - every stop paints the focus ring (the `focus.ring` colour on the border of its control) in a
//!   frame rendered while it has the focus, so a stop clipped away or scrolled out of view fails;
//! - Tab comes back to the first stop (no trap), Shift+Tab walks the same stops backwards;
//! - Esc, pressed on the first, a middle and the last stop, still reaches the window's Esc handler.
//!
//! The focus holder is read from the window (`WindowInner::focus_item`); the control is its nearest
//! accessible ancestor. Frames are drawn by the headless renderer; the frozen clock never moves.

#![allow(
    dead_code,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "pixel geometry of a test frame"
)]

use std::{cell::Cell, rc::Rc};

use i_slint_core::{
    accessibility::AccessibleStringProperty,
    item_tree::{ItemRc, ParentItemTraversalMode},
    lengths::LogicalPoint,
    window::WindowInner,
};
use slint::{ComponentHandle, platform::Key};
use snipdeck_ui::{
    HelpWindow, ItemEditor, SettingsPage, SystemLook, TemplateFillWindow,
    testing::{Frame, Harness},
};

#[path = "support/editor_fixture.rs"]
mod editor;
#[path = "support/fill_fixture.rs"]
mod fill;
#[path = "support/mod.rs"]
mod support;

const RING_LIGHT: [u8; 3] = [0x28, 0x70, 0xD4];
const RING_DARK: [u8; 3] = [0x74, 0xAC, 0xFF];

#[derive(Clone, Debug, PartialEq)]
struct Stop {
    name: String,
    role: String,
    inner: String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

/// The control that has the keyboard focus: its nearest accessible ancestor (or itself).
fn focused(window: &slint::Window) -> Option<Stop> {
    let item = WindowInner::from_pub(window)
        .focus_item
        .borrow()
        .upgrade()?;
    let mut cur: Option<ItemRc> = Some(item.clone());
    while let Some(i) = cur {
        if i.is_accessible() {
            let g = i.geometry();
            let p = i.map_to_window(LogicalPoint::new(g.origin.x, g.origin.y));
            let name = i
                .accessible_string_property(AccessibleStringProperty::Label)
                .unwrap_or_default()
                .to_string();
            return Some(Stop {
                name,
                role: format!("{:?}", i.accessible_role()),
                inner: {
                    let g = item.geometry();
                    let q = item.map_to_window(LogicalPoint::new(g.origin.x, g.origin.y));
                    format!(
                        "focus item at ({:.0},{:.0}) {:.0}x{:.0}",
                        q.x, q.y, g.size.width, g.size.height
                    )
                },
                x: p.x,
                y: p.y,
                w: g.size.width,
                h: g.size.height,
            });
        }
        cur = i.parent_item(ParentItemTraversalMode::FindAllParents);
    }
    None
}

/// Ring pixels in the band 4 px around the control's border (the headless frame has scale 1).
fn ring_pixels(f: &Frame, s: &Stop, ring: [u8; 3]) -> usize {
    let (x0, y0) = ((s.x - 4.0).max(0.0) as u32, (s.y - 4.0).max(0.0) as u32);
    let (x1, y1) = (
        ((s.x + s.w + 4.0) as u32).min(f.width),
        ((s.y + s.h + 4.0) as u32).min(f.height),
    );
    let (ix0, iy0, ix1, iy1) = (
        (s.x + 4.0) as u32,
        (s.y + 4.0) as u32,
        (s.x + s.w - 4.0).max(0.0) as u32,
        (s.y + s.h - 4.0).max(0.0) as u32,
    );
    let mut n = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            let inner = x >= ix0 && x < ix1 && y >= iy0 && y < iy1;
            if !inner && f.pixel(x, y) == ring {
                n += 1;
            }
        }
    }
    n
}

fn tab(window: &slint::Window, back: bool) {
    // The Code and Template editors take Tab to indent; Esc, then Tab, is the documented way out.
    if focused(window).is_some_and(|s| s.name == "Template text") {
        support::press(window, &support::key(Key::Escape));
    }
    if back {
        support::chord(window, &[Key::Shift], &support::key(Key::Tab));
    } else {
        support::press(window, &support::key(Key::Tab));
    }
}

/// Walks the stops with Tab until the first one comes round again (or `limit` presses), then back
/// with Shift+Tab. Returns the problems found.
/// A frame after a key press; the renderer has nothing to draw when the press changed nothing on screen.
fn snap<C: ComponentHandle>(h: &Harness<C>) -> Option<Frame> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| h.render_settled())).ok()
}

fn audit<C: ComponentHandle>(
    h: &Harness<C>,
    scene: &str,
    dark: bool,
    limit: usize,
    esc: &dyn Fn() -> bool,
) -> Vec<String> {
    let ring = if dark { RING_DARK } else { RING_LIGHT };
    let w = h.component.window();
    let mut out = Vec::new();
    let first = h.render_settled();
    let mut stops: Vec<(Stop, Frame)> = Vec::new();
    // A window that opens with a control focused starts the walk there.
    if let Some(s) = focused(w) {
        stops.push((s, first));
    }
    tab(w, false);
    let mut presses = 0usize;
    loop {
        presses += 1;
        if presses > limit * 3 {
            out.push(format!(
                "{scene}: the walk did not finish after {presses} loops"
            ));
            break;
        }
        let mut cur = focused(w);
        if cur.is_none() {
            // Tab from the last stop leaves the window (to the OS); one more Tab comes back to the first.
            tab(w, false);
            cur = focused(w);
        }
        let Some(frame) = snap(h) else {
            out.push(format!(
                "{scene}: Tab {} changed nothing on screen (no visible focus)",
                stops.len() + 1
            ));
            tab(w, false);
            continue;
        };
        let Some(s) = cur else {
            out.push(format!(
                "{scene}: Tab {} left no focused control",
                stops.len() + 1
            ));
            break;
        };
        // Came round (no trap) when this stop and the one before it have been seen in that order. Names can repeat
        // (two "Add" buttons), a name after the same predecessor cannot.
        let prev = stops.last().map(|(p, _)| p.name.clone());
        if let Some(j) = stops
            .iter()
            .position(|(p, _)| p.name == s.name)
            .filter(|&j| j == 0 || stops.get(j - 1).map(|(q, _)| q.name.clone()) == prev)
        {
            if j > 0 {
                let skipped: Vec<&str> = stops[..j].iter().map(|(p, _)| p.name.as_str()).collect();
                out.push(format!("{scene}: Tab reaches {skipped:?} once but never again: the cycle goes on at {:?}", s.name));
                stops.drain(..j);
            }
            break;
        }
        stops.push((s, frame));
        if stops.len() > limit {
            let names: Vec<&str> = stops
                .iter()
                .skip(40)
                .map(|(s, _)| s.name.as_str())
                .collect();
            out.push(format!(
                "{scene}: no way round after {limit} Tab presses (trap?); stops 40..: {names:?}"
            ));
            break;
        }
        tab(w, false);
    }
    for (i, (s, f)) in stops.iter().enumerate() {
        if s.role == "Groupbox" {
            out.push(format!(
                "{scene}: stop {i} {:?} is a group, not a control ({})",
                s.name, s.inner
            ));
        }
        if s.name.trim().is_empty() {
            out.push(format!(
                "{scene}: stop {i} at ({:.0},{:.0}) has no name",
                s.x, s.y
            ));
        }
        let n = ring_pixels(f, s, ring);
        if n < 8 {
            out.push(format!(
                "{scene}: stop {i} {:?} ({:.0},{:.0} {:.0}x{:.0}) shows {n} focus-ring pixels",
                s.name, s.x, s.y, s.w, s.h
            ));
        }
    }
    // Visual order: the cycle may break once (where it wraps); a second break means focus jumps around. Pages
    // that scroll (Tips, Settings) move their stops between presses, so window y cannot be compared there.
    // The Help tab 1 rows have "?" buttons that scroll the page to show their ring, so at 2.25x it moves too.
    let scrolls = scene.contains("tab 3")
        || (scene.starts_with("help tab 1") && scene.contains("2.25x"))
        || scene.starts_with("settings")
        || (scene.starts_with("item") && scene.contains("2.25x"));
    if !scrolls && stops.len() > 2 {
        let n = stops.len();
        let mut breaks = Vec::new();
        for i in 0..n {
            let (p, s) = (&stops[i].0, &stops[(i + 1) % n].0);
            let same_row = (s.y - p.y).abs() < p.h.min(s.h) / 2.0;
            let ok = if same_row {
                s.x >= p.x - 1.0
            } else {
                s.y >= p.y - 1.0
            };
            if !ok {
                breaks.push(format!(
                    "{:?} ({:.0},{:.0}) -> {:?} ({:.0},{:.0})",
                    p.name, p.x, p.y, s.name, s.x, s.y
                ));
            }
        }
        if breaks.len() > 1 {
            let all: Vec<String> = stops
                .iter()
                .map(|(s, _)| format!("{} ({:.0},{:.0})", s.name, s.x, s.y))
                .collect();
            out.push(format!(
                "{scene}: focus order jumps against the visual order at {}; order: {}",
                breaks.join("; "),
                all.join(" > ")
            ));
        }
    }
    // Shift+Tab from the first stop goes to the last, and back again reaches the same stops.
    if stops.len() > 1 {
        let back = || {
            tab(w, true);
            if focused(w).is_none() {
                tab(w, true); // the first Shift+Tab left the window
            }
            focused(w)
        };
        let last = back();
        if last.as_ref().map(|l| &l.name) != stops.last().map(|(s, _)| &s.name) {
            out.push(format!(
                "{scene}: Shift+Tab from the first stop did not reach the last"
            ));
        }
        for (s, _) in stops.iter().rev().skip(1) {
            let got = back();
            if got.as_ref().map(|g| &g.name) != Some(&s.name) {
                out.push(format!(
                    "{scene}: Shift+Tab walk differs: expected {:?}, got {:?}",
                    s.name,
                    got.map(|g| g.name)
                ));
                break;
            }
        }
    }
    // Esc from the first, a middle and the last stop.
    let n = stops.len();
    for target in [0, n / 2, n.saturating_sub(1)] {
        // Walk from wherever we are to `target` with Tab.
        for _ in 0..(2 * n) {
            if focused(w).map(|f| f.name) == stops.get(target).map(|(s, _)| s.name.clone()) {
                break;
            }
            tab(w, false);
        }
        // In the Code and Template editors the first Esc only arms the Tab exit; the second one closes the window.
        let in_text = focused(w).is_some_and(|f| f.name == "Template text");
        if !(esc() || (in_text && esc())) {
            out.push(format!(
                "{scene}: Esc on stop {target} ({:?}) did not reach the window",
                stops.get(target).map(|(s, _)| s.name.clone())
            ));
        }
    }
    out
}

/// Every walk must be clean: no known findings are pinned any more.
fn expect_clean(problems: &[String]) {
    assert_eq!(
        problems,
        Vec::<String>::new(),
        "keyboard walk found problems"
    );
}

macro_rules! scene {
    ($c:expr, $s:expr) => {
        $c.global::<SystemLook<'_>>().set_text_scale($s)
    };
}

/// Presses Esc and tells whether `fired` went off.
fn esc_fires(window: &slint::Window, fired: &Rc<Cell<bool>>) -> bool {
    fired.set(false);
    support::press(window, &support::key(Key::Escape));
    fired.get()
}

#[test]
fn help_keyboard_walk() {
    let mut all = Vec::new();
    for (s, w, h_) in [(1.0f32, 600u32, 640u32), (2.25, 608, 700)] {
        for tab_i in 0..4 {
            let h = Harness::new(HelpWindow::new, w, h_);
            scene!(h.component, s);
            editor::help(&h.component);
            editor::shortcuts(&h.component);
            editor::tips(&h.component);
            h.component.set_tab(tab_i);
            let fired = Rc::new(Cell::new(false));
            let f = fired.clone();
            h.component.on_close_requested(move || f.set(true));
            let win = h.component.window();
            let esc = || esc_fires(win, &fired);
            all.extend(audit(
                &h,
                &format!("help tab {tab_i} at {s}x"),
                false,
                60,
                &esc,
            ));
        }
    }
    expect_clean(&all);
}

#[test]
fn item_editor_keyboard_walk() {
    let mut all = Vec::new();
    for (s, w) in [(1.0f32, 560u32), (2.25, 608)] {
        for dark in [false, true] {
            let h = Harness::new(ItemEditor::new, w, 900);
            scene!(h.component, s);
            h.component.set_dark(dark);
            editor::text_item(&h.component);
            h.component.set_kind_index(3);
            h.component
                .set_content("Hello {field:Name}, due on {date}.".into());
            h.component.set_formatted(true);
            h.component.set_saved_content("Hello".into());
            let fired = Rc::new(Cell::new(false));
            let f = fired.clone();
            h.component.on_cancel_requested(move || f.set(true));
            let win = h.component.window();
            let esc = || esc_fires(win, &fired);
            all.extend(audit(
                &h,
                &format!("item editor template dark={dark} at {s}x"),
                dark,
                80,
                &esc,
            ));
        }
    }
    expect_clean(&all);
}

/// The form scrolls to its real end at 2.25x. A wrapped line that the form counts as one line leaves the end out
/// of reach: the last control then sits against the footer or below it, and Tab to it loses the keyboard. The
/// narrow window wraps the lines further, which a longer translation also does.
#[test]
fn item_editor_scrolls_to_its_real_end_at_225() {
    let mut problems = Vec::new();
    // 608 is the editor window's least width at 225% (`min-window-width`).
    for (width, more_open) in [(608u32, false), (608, true)] {
        let scene = format!("{width}, More options open={more_open}");
        let h = Harness::new(ItemEditor::new, width, 900);
        scene!(h.component, 2.25);
        editor::text_item(&h.component);
        h.component.set_kind_index(3);
        h.component.set_more_open(more_open);
        h.component
            .set_content("Hello {field:Name}, due on {date}.".into());
        // The help under the placeholders, as the host sets it: at this size its words wrap.
        let rows = |list: &[(&str, &str)]| {
            slint::ModelRc::new(slint::VecModel::from_iter(list.iter().map(
                |(code, text)| snipdeck_ui::HelpRow {
                    code: (*code).into(),
                    text: (*text).into(),
                },
            )))
        };
        h.component.set_examples(rows(&[(
            "{choice:Size|*Small|Large}",
            "Small, or whichever of the two is picked when the item is used",
        )]));
        h.component.set_rules(rows(&[
            (
                "*",
                "Before a choice option, it is the one to start on. An empty option is the none choice.",
            ),
            (
                "",
                "Up to 20 different questions in one template, and up to 4 offsets on one date.",
            ),
        ]));
        let w = h.component.window();
        let _ = h.render_settled();
        // Tab to the footer's first button, past every control of the form.
        let mut last_name = None;
        for _ in 0..80 {
            tab(w, false);
            let _ = snap(&h);
            match focused(w) {
                Some(s) if s.name == "Cancel" => break,
                Some(s) => last_name = Some(s.name),
                None => break,
            }
        }
        if !focused(w).is_some_and(|s| s.name == "Cancel") {
            problems.push(format!(
                "{scene}: Tab lost the keyboard after {last_name:?}, before the footer"
            ));
            continue;
        }
        // To the end of the form with the wheel: every line of it, the last one too, comes into the
        // view and keeps the form's padding (`Space.s4`) below it.
        w.dispatch_event(slint::platform::WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(20.0, 450.0),
            delta_x: 0.0,
            delta_y: -100_000.0,
        });
        let _ = snap(&h);
        let all = i_slint_backend_testing::ElementQuery::from_root(&h.component)
            .match_descendants()
            .find_all();
        let of_type = |name: &'static str| {
            all.iter()
                .filter(move |e| e.type_name().is_some_and(|t| t == name))
                .map(|e| (e.absolute_position().y, e.size().height))
        };
        // The form's scroll view is the tallest one; the footer's words start under it.
        let (top, height) = of_type("Flickable")
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .expect("the form's scroll view");
        let lowest = of_type("Text")
            .filter(|(y, _)| *y < top + height)
            .map(|(y, h)| y + h)
            .fold(0.0_f32, f32::max);
        if lowest > top + height - 16.0 + 0.5 {
            problems.push(format!(
                "{scene}: the form's last line ends at {lowest}, its view at {}",
                top + height
            ));
        }
    }
    expect_clean(&problems);
}

#[test]
fn settings_keyboard_walk() {
    let mut all = Vec::new();
    for (s, w, h_) in [(1.0f32, 640u32, 700u32), (2.25, 765, 700)] {
        let h = Harness::new(SettingsPage::new, w, h_);
        scene!(h.component, s);
        editor::settings(&h.component);
        h.component.set_hello_offered(true);
        let fired = Rc::new(Cell::new(false));
        let f = fired.clone();
        h.component.on_close_requested(move || f.set(true));
        let win = h.component.window();
        let esc = || esc_fires(win, &fired);
        all.extend(audit(&h, &format!("settings at {s}x"), false, 240, &esc));
    }
    expect_clean(&all);
}

fn every_kind() -> Vec<snipdeck_ui::FormField> {
    vec![
        fill::text("Name", "Ada", true),
        fill::choice("Tone", &["Friendly", "Formal", "Brief"], 0),
        fill::multiline("Notes"),
        fill::date("Due date"),
        snipdeck_ui::FormField {
            label: "Send a copy".into(),
            kind: snipdeck_ui::TemplateFieldKind::Toggle,
            enabled: true,
            ..Default::default()
        },
    ]
}

#[test]
fn fill_form_keyboard_walk() {
    let mut all = Vec::new();
    for (s, w) in [(1.0f32, 440u32), (2.25, 608)] {
        for dark in [false, true] {
            let h = Harness::new(TemplateFillWindow::new, w, 1600);
            scene!(h.component, s);
            h.component.set_dark(dark);
            h.component.set_template_title("Invoice reminder".into());
            fill::set_fields(&h.component, every_kind());
            h.component.set_preview(fill::PREVIEW.into());
            let _ = h.render_settled();
            let height = h.component.get_content_height();
            h.component
                .window()
                .set_size(slint::LogicalSize::new(w as f32, height));
            let fired = Rc::new(Cell::new(false));
            let f = fired.clone();
            h.component.on_cancelled(move || f.set(true));
            let win = h.component.window();
            let esc = || esc_fires(win, &fired);
            all.extend(audit(
                &h,
                &format!("fill dark={dark} at {s}x"),
                dark,
                30,
                &esc,
            ));
        }
    }
    expect_clean(&all);
}

/// 2.25x text at the new smallest width: the multi-line box is whole and a date the form could not
/// read shows its message in full (not clipped by the form or the footer).
#[test]
fn fill_form_multiline_and_date_error_fit_at_225() {
    let w = 608u32;
    let h = Harness::new(TemplateFillWindow::new, w, 1600);
    scene!(h.component, 2.25);
    let mut fields = every_kind();
    fields[3].error = "Not a date. Use the form 2026-11-30.".into();
    fields[2].value = "line one\nline two\nline three".into();
    h.component.set_template_title("Invoice reminder".into());
    fill::set_fields(&h.component, fields);
    h.component.set_preview(fill::PREVIEW.into());
    let _ = h.render_settled();
    let height = h.component.get_content_height();
    h.component
        .window()
        .set_size(slint::LogicalSize::new(w as f32, height));
    h.component.window().request_redraw();
    let f = h.render_settled();
    // Dump for the findings file.
    if let Some(dir) = std::env::var_os("SNIPDECK_AUDIT_DIR") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = std::fs::File::create(dir.join("fill-225-errors.png")).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), f.width, f.height);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .unwrap()
            .write_image_data(&f.rgb)
            .unwrap();
    }
    assert!(
        f.height as f32 >= height,
        "frame {} vs content {height}",
        f.height
    );
    // The date error is drawn in full: red text pixels exist and none reach the right padding (a clipped or
    // overflowing line would run to the edge of the window).
    let (mut n, mut max_x) = (0u32, 0u32);
    for y in 0..f.height {
        for x in 0..f.width {
            let [r, g, b] = f.pixel(x, y);
            if r > 150 && g < 80 && b < 90 {
                n += 1;
                max_x = max_x.max(x);
            }
        }
    }
    assert!(n > 200, "the date error is not drawn ({n} red pixels)");
    assert!(
        max_x < w - 16,
        "the date error runs to the window edge (x {max_x} of {w})"
    );
    // The multiline box (three lines typed) keeps all three lines inside its border: the last line's ink
    // sits above the box's bottom edge. Found by scanning the column at x = 40 for ink below "Notes".
    let ink = |x: u32, y: u32| f.pixel(x, y).iter().all(|c| *c < 100);
    let rows: Vec<u32> = (400..560)
        .filter(|&y| (24..140).any(|x| ink(x, y)))
        .collect();
    assert!(
        rows.len() > 30,
        "multiline text not drawn ({} ink rows)",
        rows.len()
    );
}

// ---- Re-audit of the typing features (final-audit-2 B3, B6, B8, B9) ---------------------------------------------

const ONE_CHAR_WARNING: &str = "A one-character trigger fires every time you type it, even inside words. Two or more characters are safer.";
const WINDOWS_ONLY_NOTE: &str = "Typing triggers work on Windows only.";
const TYPING_TOGGLES: [&str; 2] = ["Expand triggers as I type", "Suggest items as I type"];

fn rel_lum(c: [u8; 3]) -> f64 {
    let l = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * l(c[0]) + 0.7152 * l(c[1]) + 0.0722 * l(c[2])
}

fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (x, y) = (rel_lum(a), rel_lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Every shown accessible node with the role and label: (label, x, y, w, h) in logical pixels.
fn nodes<C: ComponentHandle>(
    h: &Harness<C>,
    role: i_slint_backend_testing::AccessibleRole,
) -> Vec<(String, bool, f32, f32, f32, f32)> {
    let mut seen: Vec<(String, bool, f32, f32, f32, f32)> = Vec::new();
    for e in i_slint_backend_testing::ElementQuery::from_root(&h.component)
        .match_descendants()
        .match_accessible_role(role)
        .find_all()
    {
        let (p, s) = (e.absolute_position(), e.size());
        if s.width < 0.5 || s.height < 0.5 {
            continue;
        }
        let n = (
            e.accessible_label()
                .map(|l| l.to_string())
                .unwrap_or_default(),
            e.accessible_enabled().unwrap_or(true),
            p.x,
            p.y,
            s.width,
            s.height,
        );
        if !seen
            .iter()
            .any(|o| o.0 == n.0 && (o.2 - n.2).abs() < 0.5 && (o.3 - n.3).abs() < 0.5)
        {
            seen.push(n);
        }
    }
    seen
}

/// Names of the stops Tab visits in one lap.
fn lap<C: ComponentHandle>(h: &Harness<C>) -> Vec<String> {
    let w = h.component.window();
    let _ = snap(h);
    let mut names: Vec<String> = Vec::new();
    for _ in 0..200 {
        tab(w, false);
        let Some(s) = focused(w) else { continue };
        if names.contains(&s.name) && names.first() == Some(&s.name) {
            break;
        }
        names.push(s.name);
    }
    names
}

/// The Typing rows of Settings: both toggles are named, inside the window, at least 24 px, and Tab reaches them only
/// while typing triggers are available; unavailable, they are disabled and the note says why.
#[test]
fn settings_typing_section_walk() {
    use i_slint_backend_testing::AccessibleRole as Role;
    let mut problems: Vec<String> = Vec::new();
    for (s, w) in [(1.0f32, 420u32), (2.25, 765)] {
        for available in [true, false] {
            let scene = format!("settings typing at {s}x, {available}");
            let h = Harness::new(SettingsPage::new, w, 3000);
            scene!(h.component, s);
            editor::settings(&h.component);
            h.component.set_typing_available(available);
            // The search leaves only the Typing section, so its rows are on screen (the tree lists only what is).
            {
                use slint::Global;
                let filter = snipdeck_ui::SettingsFilter::get(&h.component);
                filter
                    .on_matches(|text, query| text.to_lowercase().contains(&query.to_lowercase()));
                filter.set_query("as I type".into());
            }
            let _ = h.render_settled();
            let switches = nodes(&h, Role::Switch);
            for name in TYPING_TOGGLES {
                let Some(n) = switches.iter().find(|n| n.0 == name) else {
                    problems.push(format!("{scene}: no switch named {name:?}"));
                    continue;
                };
                if n.1 != available {
                    problems.push(format!("{scene}: {name:?} enabled is {}", n.1));
                }
                if n.4 < 24.0 || n.5 < 24.0 || n.2 + n.4 > w as f32 + 0.5 {
                    problems.push(format!(
                        "{scene}: {name:?} is {:.0}x{:.0} at x {:.0}",
                        n.4, n.5, n.2
                    ));
                }
            }
            let note_in_tree = i_slint_backend_testing::ElementQuery::from_root(&h.component)
                .match_descendants()
                .find_all()
                .iter()
                .any(|e| e.accessible_label().is_some_and(|l| l == WINDOWS_ONLY_NOTE));
            // Unavailable, the switches carry the reason as their description; available, nothing.
            for name in TYPING_TOGGLES {
                let want = if available { "" } else { WINDOWS_ONLY_NOTE };
                let got = i_slint_backend_testing::ElementQuery::from_root(&h.component)
                    .match_descendants()
                    .find_all()
                    .iter()
                    .find(|e| {
                        e.accessible_role() == Some(Role::Switch)
                            && e.accessible_label().is_some_and(|l| l == name)
                    })
                    .and_then(i_slint_backend_testing::ElementHandle::accessible_description)
                    .unwrap_or_default();
                if got != want {
                    problems.push(format!("{scene}: {name:?} describes {got:?}, not {want:?}"));
                }
            }
            if note_in_tree == available {
                problems.push(format!(
                    "{scene}: the Windows-only note shows is {note_in_tree}"
                ));
            }
            // The nodes above were measured with the search on; the walk is the page as it opens.
            let walk = Harness::new(SettingsPage::new, w, 900);
            scene!(walk.component, s);
            editor::settings(&walk.component);
            walk.component.set_typing_available(available);
            let names = lap(&walk);
            for name in TYPING_TOGGLES {
                if names.iter().any(|n| n == name) != available {
                    problems.push(format!("{scene}: Tab reaches {name:?} is {}", !available));
                }
            }
            // The whole lap is clean when they are enabled (ring painted on every stop).
            if available {
                let h = Harness::new(SettingsPage::new, w, 900);
                scene!(h.component, s);
                editor::settings(&h.component);
                h.component.set_typing_available(true);
                let fired = Rc::new(Cell::new(false));
                let f = fired.clone();
                h.component.on_close_requested(move || f.set(true));
                let win = h.component.window();
                let esc = || esc_fires(win, &fired);
                problems.extend(audit(&h, &scene, false, 150, &esc));
            }
        }
    }
    expect_clean(&problems);
}

/// The one-character trigger warning: its own accessible text node, inside the window at 1x and 2.25x, readable
/// (>= 4.5:1) in light and dark, gone for two characters, and the Trigger field is a named Tab stop that paints the
/// focus ring. A Sensitive item shows the explanation and no field.
#[test]
fn editor_trigger_warning_is_visible_readable_and_reachable() {
    use i_slint_backend_testing::AccessibleRole as Role;
    let mut problems: Vec<String> = Vec::new();
    for (s, w) in [(1.0f32, 560u32), (2.25, 608)] {
        for dark in [false, true] {
            let scene = format!("trigger warning at {s}x dark {dark}");
            let build = |trigger: &str, sensitive: bool, height: u32| {
                let h = Harness::new(ItemEditor::new, w, height);
                scene!(h.component, s);
                h.component.set_dark(dark);
                editor::text_item(&h.component);
                h.component.set_more_open(true);
                h.component.set_trigger(trigger.into());
                // The controller words the warning; the window only shows it.
                let one = trigger.chars().count() == 1 && !sensitive;
                h.component
                    .set_trigger_warning(if one { ONE_CHAR_WARNING } else { "" }.into());
                h.component.set_sensitive(sensitive);
                h
            };
            let h = build("a", false, 4000);
            let frame = h.render_settled();
            let found: Vec<_> = nodes(&h, Role::Text)
                .into_iter()
                .filter(|n| n.0 == ONE_CHAR_WARNING)
                .collect();
            if found.len() == 1 {
                let n = &found[0];
                if n.2 < 0.0 || n.2 + n.4 > w as f32 + 0.5 {
                    problems.push(format!(
                        "{scene}: warning runs from x {:.0} to {:.0} of {w}",
                        n.2,
                        n.2 + n.4
                    ));
                }
                let (x0, y0) = (n.2 as u32, n.3 as u32);
                let (x1, y1) = ((n.2 + n.4) as u32, (n.3 + n.5) as u32);
                let bg = frame.pixel(x0.saturating_sub(2).min(frame.width - 1), y0);
                let mut best = 1.0f64;
                for y in y0..y1.min(frame.height) {
                    for x in x0..x1.min(frame.width) {
                        best = best.max(contrast(frame.pixel(x, y), bg));
                    }
                }
                if best < 4.5 {
                    problems.push(format!(
                        "{scene}: warning text contrast {best:.2}:1 on {bg:?}"
                    ));
                }
            } else {
                problems.push(format!("{scene}: {} warning nodes", found.len()));
            }
            // The field is a named stop with the ring.
            let names = lap(&build("a", false, 900));
            if !names.iter().any(|n| n == "Trigger") {
                problems.push(format!(
                    "{scene}: Tab never reaches the Trigger field: {names:?}"
                ));
            }
            // Two characters: no warning.
            let h2 = build("ab", false, 4000);
            let _ = h2.render_settled();
            if nodes(&h2, Role::Text)
                .iter()
                .any(|n| n.0 == ONE_CHAR_WARNING)
            {
                problems.push(format!("{scene}: the warning shows for two characters"));
            }
            // Sensitive: the field is gone and the reason is said.
            let h3 = build("", true, 4000);
            let _ = h3.render_settled();
            if nodes(&h3, Role::TextInput).iter().any(|n| n.0 == "Trigger") {
                problems.push(format!(
                    "{scene}: a Sensitive item still shows the Trigger field"
                ));
            }
        }
    }
    expect_clean(&problems);
}

/// The headless harness cannot read `accessible-live-region`, so the markers that make a screen reader announce the
/// typing messages are pinned in the sources: the one-character warning (polite) and the suggest hint (polite).
#[test]
fn typing_messages_are_live_regions_in_the_source() {
    let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    let form = std::fs::read_to_string(ui.join("components/form.slint")).unwrap();
    let warning = form.split("if root.warning != \"\"").nth(1).unwrap();
    let warning = warning.split("if root.error").next().unwrap();
    assert!(
        warning.contains("accessible-live-region: polite;"),
        "FormField warning is not a polite live region"
    );
    let hint = std::fs::read_to_string(ui.join("suggest_hint.slint")).unwrap();
    assert!(
        hint.contains("accessible-live-region: polite;"),
        "the suggest hint is not a live region"
    );
}

/// Every drawn `Text` names the app font. One that does not falls back to whatever the system has (one font on one
/// machine, another on the next), so it looks different per machine and its goldens differ in CI. Zero-size
/// live regions are not drawn; the gallery's i18n probe is a harness check, not app UI.
#[test]
fn every_drawn_text_names_the_app_font() {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n != "gallery") {
                    walk(&path, out);
                }
            } else if path.extension().is_some_and(|e| e == "slint") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui"),
        &mut files,
    );
    let mut missing = Vec::new();
    for file in files {
        let src = std::fs::read_to_string(&file).unwrap();
        let bytes = src.as_bytes();
        for (at, _) in src.match_indices("Text {") {
            let before = at.checked_sub(1).map(|i| bytes[i]);
            if before.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
                continue;
            }
            let mut depth = 1;
            let mut end = at + "Text {".len();
            while depth > 0 && end < bytes.len() {
                match bytes[end] {
                    b'{' => depth += 1,
                    b'}' => depth -= 1,
                    _ => {}
                }
                end += 1;
            }
            let body = &src[at..end];
            let undrawn = body.contains("width: 0px;") && body.contains("height: 0px;");
            if !undrawn && !body.contains("font-family") {
                let line = src[..at].lines().count() + 1;
                missing.push(format!("{}:{line}", file.display()));
            }
        }
    }
    assert!(missing.is_empty(), "Text with no font-family: {missing:?}");
}
