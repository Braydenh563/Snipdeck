//! The "Default: ..." text on the Settings and Welcome shortcut rows is written in the `.slint`
//! files; it must name the chords `HotkeyAction::default_chord` gives (what a new install and
//! Reset store).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

use snipdeck_app::settings::HotkeyAction;

const SETTINGS: &str = include_str!("../../snipdeck-ui/ui/settings.slint");
const ONBOARDING: &str = include_str!("../../snipdeck-ui/ui/onboarding.slint");

fn defaults_line(source: &str) -> &str {
    source
        .lines()
        .find(|l| l.contains("property <[string]> hotkey-defaults"))
        .expect("the hotkey-defaults list")
}

#[test]
fn the_default_text_of_every_shortcut_row_is_the_default_chord() {
    for (name, source) in [("settings", SETTINGS), ("onboarding", ONBOARDING)] {
        let line = defaults_line(source);
        let listed: Vec<&str> = line
            .split('"')
            .skip(1)
            .step_by(2)
            .collect();
        let expected: Vec<&str> = HotkeyAction::ALL
            .into_iter()
            .map(HotkeyAction::default_chord)
            .collect();
        assert_eq!(listed, expected, "{name}.slint hotkey-defaults");
        assert!(source.contains("\"{} Default: {}\", root.hotkey-help[i]"));
    }
}
