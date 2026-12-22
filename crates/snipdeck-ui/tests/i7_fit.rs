//! Audit round 7: overflow and overlap of the parts that are new since round 6, at three text sizes in
//! English, German and Simplified Chinese, at the smallest width each window allows.
#![allow(
    clippy::all,
    clippy::pedantic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code"
)]

use i_slint_backend_testing::{AccessibleRole as Role, ElementHandle, ElementQuery};
use slint::{ComponentHandle, LogicalSize, ModelRc, VecModel};
use snipdeck_ui::testing::{Harness, assert_golden};
use snipdeck_ui::{
    ItemEditor, MasterMode, MasterProblem, PanelWindow, SettingsPage, StartupFailureWindow,
    SystemLook, TemplateFillWindow, ToastTexts, UpdatingWindow,
};

#[path = "support/editor_fixture.rs"]
mod editor;
#[path = "support/fill_fixture.rs"]
mod fill;

struct English;
impl Drop for English {
    fn drop(&mut self) {
        let _ = slint::select_bundled_translation("");
    }
}

#[test]
fn i7_settings_rows_hold_their_words_at_large_text() {
    let _e = English;
    let _ = Harness::new(PanelWindow::new, 100, 100);
    let mut found: Vec<String> = Vec::new();
    let (mut radios, mut lines) = (0, 0);
    for lang in ["", "de", "es", "fr", "ja", "pt-BR", "zh-Hans"] {
        slint::select_bundled_translation(lang).unwrap();
        for scale in [1.0_f32, 1.5, 2.25] {
            // The smallest width the window allows (`min-window-width`).
            let w = (420.0_f32).max(340.0 * scale).ceil();
            let h = Harness::new(SettingsPage::new, w as u32, 16000);
            h.component.global::<SystemLook<'_>>().set_text_scale(scale);
            editor::settings(&h.component);
            let _ = h.render_settled();
            assert!(
                h.component.get_min_window_width() <= w,
                "control: the window may be this narrow"
            );
            let all = ElementQuery::from_root(&h.component)
                .match_descendants()
                .find_all();
            let name = |e: &ElementHandle| e.accessible_label().unwrap_or_default().to_string();
            // A choice that ends outside the window.
            for e in all
                .iter()
                .filter(|e| e.accessible_role() == Some(Role::RadioButton))
            {
                radios += 1;
                let right = e.absolute_position().x + e.size().width;
                if right > w + 0.5 {
                    found.push(format!(
                        "[{lang}] {scale}: choice {:?} ends at {right:.0} of {w}",
                        name(e)
                    ));
                }
            }
            // The words under a shortcut that run into the help button of the next row.
            let helps: Vec<_> = all
                .iter()
                .filter(|e| e.accessible_role() == Some(Role::Button))
                .collect();
            for t in all
                .iter()
                .filter(|e| e.accessible_role() == Some(Role::Text))
            {
                let (tp, ts) = (t.absolute_position(), t.size());
                lines += 1;
                for b in &helps {
                    let (bp, bs) = (b.absolute_position(), b.size());
                    let over = (tp.y + ts.height).min(bp.y + bs.height) - tp.y.max(bp.y);
                    let wide = (tp.x + ts.width).min(bp.x + bs.width) - tp.x.max(bp.x);
                    if wide > 1.0 && over > 5.0 && bp.y > tp.y {
                        found.push(format!(
                            "[{lang}] {scale}: {:?} runs {over:.0} px into {:?}",
                            name(t),
                            name(b)
                        ));
                    }
                }
            }
        }
    }
    assert!(radios > 100 && lines > 100, "control: {radios} {lines}");
    let mut once: Vec<String> = Vec::new();
    for f in found {
        if !once.contains(&f) {
            once.push(f);
        }
    }
    assert!(
        once.is_empty(),
        "I7 {} places:\n{}",
        once.len(),
        once.join("\n")
    );
}
