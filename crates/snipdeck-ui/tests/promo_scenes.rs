//! Promo-only scenes: short sequences of real app states that `scripts/promo_video.py` cuts into the promo video
//! (a search narrowing as it is typed, the fill form filling in, the unlock window taking a password, the chrome
//! in another language). They add no goldens: every test returns at once unless `SNIPDECK_SHOTS_DIR` is set
//! (`scripts/release_shots.sh` sets it), and then each frame is written there as `promo-<scene>-<nn>.png`.
//! Nothing is drawn that the app does not draw: each frame is the component after the same property changes and
//! key presses the other tests make.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a failure is a failed test"
)]

use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalSize};
use snipdeck_ui::{
    MainRow, MainWindow, PanelRow, PanelWindow, TemplateFillWindow, UnlockWindow,
    testing::{Frame, Harness, assert_golden},
};

#[path = "support/fill_fixture.rs"]
mod fill_fx;
#[path = "support/main_fixture.rs"]
mod main_fx;
#[path = "support/panel_fixture.rs"]
mod panel_fx;

/// True when the frames are being collected for the video.
fn collecting() -> bool {
    std::env::var_os("SNIPDECK_SHOTS_DIR").is_some()
}

fn emit(scene: &str, n: usize, frame: &Frame) {
    assert_golden(&format!("promo-{scene}-{n:02}"), frame);
}

/// Splits `text` around the first case-insensitive match of `query`: (before, match, after).
fn split_match<'a>(text: &'a str, query: &str) -> Option<(&'a str, &'a str)> {
    let lower = text.to_lowercase();
    let at = lower.find(&query.to_lowercase())?;
    // Lowercasing can change byte offsets for exotic text; the sample library is ASCII, so bail out if it did.
    (lower.len() == text.len()).then_some(())?;
    Some((&text[..at], &text[at..at + query.len()]))
}

/// The preview windowed to its match, the way the host does: (before, match), `before` shortened to a few words.
fn preview_window(preview: &str, query: &str) -> Option<(String, String)> {
    let (before, hit) = split_match(preview, query)?;
    let tail: String = before
        .chars()
        .rev()
        .take(18)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let lead = if tail.len() < before.len() { "…" } else { "" };
    Some((format!("{lead}{tail}"), hit.to_owned()))
}

/// The sample library's rows that match `query` in the title or the preview, marked as a search marks them.
fn main_matches(query: &str) -> Vec<MainRow> {
    main_fx::sample_rows()
        .into_iter()
        .filter(|r| r.kind != snipdeck_ui::ItemKind::Sensitive || query.is_empty())
        .filter_map(|mut r| {
            if query.is_empty() {
                return Some(r);
            }
            if let Some((before, hit)) = split_match(&r.title, query) {
                r.mark_before = before.into();
                r.mark_text = hit.into();
                return Some(r);
            }
            let (before, hit) = preview_window(&r.preview, query)?;
            r.preview_before = before.into();
            r.preview_match = hit.into();
            Some(r)
        })
        .collect()
}

fn panel_matches(query: &str) -> Vec<PanelRow> {
    panel_fx::sample_rows()
        .into_iter()
        .filter(|r| r.kind != snipdeck_ui::ItemKind::Sensitive || query.is_empty())
        .filter_map(|mut r| {
            if query.is_empty() {
                return Some(r);
            }
            if let Some((before, hit)) = split_match(&r.title, query) {
                r.mark_before = before.into();
                r.mark_text = hit.into();
                return Some(r);
            }
            let (before, hit) = preview_window(&r.preview, query)?;
            r.preview_before = before.into();
            r.preview_match = hit.into();
            Some(r)
        })
        .collect()
}

fn main_window(dark: bool) -> Harness<MainWindow> {
    let h = Harness::new(MainWindow::new, 1040, 640);
    h.component.set_dark(dark);
    let _ = main_fx::populate(&h.component);
    h
}

/// Chapter "find it": the Main window's search, one letter at a time, the list narrowing to the template.
#[test]
fn promo_search_main() {
    if !collecting() {
        return;
    }
    let h = main_window(false);
    for (n, query) in ["", "i", "in", "inv"].into_iter().enumerate() {
        main_fx::set_rows(&h.component, main_matches(query));
        h.component.set_query(query.into());
        h.component.set_selected_count(i32::from(!query.is_empty()));
        emit("search-main", n, &h.render_settled());
    }
}

/// Chapter "paste it": the Panel's search; the first printable key pulls the focus into the field.
#[test]
fn promo_search_panel() {
    if !collecting() {
        return;
    }
    let h = Harness::new(PanelWindow::new, 320, 560);
    h.component.set_dark(false);
    panel_fx::populate(&h.component);
    h.component
        .window()
        .dispatch_event(WindowEvent::WindowActiveChanged(true));
    emit("search-panel", 0, &h.render_settled());
    for (n, ch) in ["i", "n", "v"].into_iter().enumerate() {
        panel_fx::set_rows(&h.component, panel_matches(&"inv"[..=n]));
        for kind in [
            WindowEvent::KeyPressed { text: ch.into() },
            WindowEvent::KeyReleased { text: ch.into() },
        ] {
            h.component.window().dispatch_event(kind);
        }
        h.component.set_selected_index(0);
        emit("search-panel", n + 1, &h.render_settled());
    }
}

/// Chapter "templates": the fill form as the blanks are typed; the preview follows the fields.
#[test]
fn promo_fill() {
    if !collecting() {
        return;
    }
    let h = Harness::new(TemplateFillWindow::new, 440, 1400);
    h.component.set_dark(false);
    h.component.set_template_title("Invoice reminder".into());
    fill_fx::set_calendar(&h.component);
    // (name, number, due date, notes) at each step; the sign-off keeps its first choice.
    let steps = [
        ("", "", "", ""),
        ("Ada", "", "", ""),
        ("Ada", "1042", "", ""),
        ("Ada", "1042", "2026-11-02", ""),
        (
            "Ada",
            "1042",
            "2026-11-02",
            "The payment link is in the footer.",
        ),
    ];
    for (n, (name, number, due, notes)) in steps.into_iter().enumerate() {
        let mut fields = fill_fx::invoice_fields();
        for (f, v) in fields.iter_mut().zip([name, number, due, notes]) {
            f.value = v.into();
        }
        fill_fx::set_fields(&h.component, fields);
        let pick = |s: &str, blank: &str| {
            if s.is_empty() {
                blank.to_owned()
            } else {
                s.to_owned()
            }
        };
        let note = if notes.is_empty() {
            String::new()
        } else {
            format!("\n\n{notes}")
        };
        h.component.set_preview(
            format!(
                "Hi {}, a gentle reminder that invoice {} is due on {}.{}\n\nThanks,",
                pick(name, "{Name}"),
                pick(number, "{Number}"),
                pick(due, "{Due date}"),
                note
            )
            .into(),
        );
        h.component.window().request_redraw();
        let _ = h.render_settled();
        let height = h.component.get_content_height();
        let width = h
            .component
            .window()
            .size()
            .to_logical(h.component.window().scale_factor())
            .width;
        h.component
            .window()
            .set_size(LogicalSize::new(width, height));
        h.component.window().request_redraw();
        emit("fill", n, &h.render_settled());
    }
}

/// Chapter "private": the unlock window with a password typed in, and with Windows Hello offered.
#[test]
fn promo_unlock() {
    if !collecting() {
        return;
    }
    let h = Harness::new(UnlockWindow::new, 440, 400);
    h.component.set_dark(false);
    for (n, (typed, hello)) in [("", true), ("hunter2", true), ("hunter2-correct", false)]
        .into_iter()
        .enumerate()
    {
        h.component.set_password(typed.into());
        h.component.set_hello_available(hello);
        h.component.window().request_redraw();
        let _ = h.render_settled();
        let height = h.component.get_wanted_height();
        let width = h
            .component
            .window()
            .size()
            .to_logical(h.component.window().scale_factor())
            .width;
        h.component
            .window()
            .set_size(LogicalSize::new(width, height));
        h.component.window().request_redraw();
        emit("unlock", n, &h.render_settled());
    }
}

/// Chapter "your language": the same window with the interface in each bundled language.
#[test]
fn promo_languages() {
    if !collecting() {
        return;
    }
    // The bundled catalogue is registered when the first component is created, so build the window first.
    let h = main_window(false);
    for tag in ["de", "fr", "es", "pt-BR", "ja", "zh-Hans"] {
        slint::select_bundled_translation(tag).expect("bundled language");
        h.component.window().request_redraw();
        emit(&format!("lang-{tag}"), 0, &h.render_settled());
    }
    slint::select_bundled_translation("").expect("back to the source language");
}
