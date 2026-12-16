//! The "Default: ..." text on the Settings and Welcome shortcut rows is written in the `.slint`
//! files; it must name the chords `HotkeyAction::default_chord` gives (what a new install and
//! Reset store). A chord that is off by default (Paste previous, Paste from the first) is an empty
//! entry: its row's help text says "Off until you choose one" instead.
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
    // Settings has a row per action; the Welcome tour shows the first four.
    for (name, source, rows) in [
        ("settings", SETTINGS, HotkeyAction::ALL.len()),
        ("onboarding", ONBOARDING, 4),
    ] {
        let line = defaults_line(source);
        let listed: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
        let expected: Vec<&str> = HotkeyAction::ALL
            .into_iter()
            .map(HotkeyAction::default_chord)
            .take(rows)
            .collect();
        assert_eq!(listed, expected, "{name}.slint hotkey-defaults");
        assert!(source.contains("\"{} Default: {}\", root.hotkey-help[i]"));
    }
}
