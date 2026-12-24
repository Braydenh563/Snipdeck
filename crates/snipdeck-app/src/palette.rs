//! List colours for the Panel's tabs and mixed-view labels.
//!
//! The nine list hues live in `design/tokens/palette.json`, the same file `snipdeck-ui` generates
//! its tokens from (DESIGN.md §2: step 600 on light, step 400 on dark). Reading that file keeps one
//! source of truth: the app never spells a hex value.

use std::{collections::HashMap, sync::LazyLock};

use snipdeck_core::{ItemLabel, ListAccent};

const PALETTE_JSON: &str = include_str!("../../../design/tokens/palette.json");

/// The palette file, parsed once (a list row asks for several tokens on every redraw).
static PARSED: LazyLock<serde_json::Value> =
    LazyLock::new(|| serde_json::from_str(PALETTE_JSON).unwrap_or_default());

static PRIMITIVES: LazyLock<HashMap<String, [u8; 3]>> = LazyLock::new(|| {
    PARSED
        .get("primitives")
        .and_then(serde_json::Value::as_object)
        .map(|map| {
            map.iter()
                .filter_map(|(name, hex)| Some((name.clone(), parse_hex(hex.as_str()?)?)))
                .collect()
        })
        .unwrap_or_default()
});

fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 || !digits.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// A palette primitive by name (`teal-600`).
#[must_use]
pub fn primitive(name: &str) -> Option<[u8; 3]> {
    PRIMITIVES.get(name).copied()
}

/// The colour of a list's accent: step 600 on light, step 400 on dark. A list without an accent
/// is slate.
#[must_use]
pub fn list_color(accent: Option<ListAccent>, dark: bool) -> slint::Color {
    let hue = accent.unwrap_or(ListAccent::Slate).key();
    let step = if dark { 400 } else { 600 };
    let [r, g, b] = PRIMITIVES
        .get(&format!("{hue}-{step}"))
        .copied()
        .unwrap_or([0x7C, 0x7A, 0x76]);
    slint::Color::from_rgb_u8(r, g, b)
}

/// The least contrast a list's colour needs against a sidebar row to tint its icon (WCAG 1.4.11).
pub const ICON_MIN_CONTRAST: f64 = 3.0;

/// The theme's semantic colour (`bg.app`) from the palette file.
fn theme_token(dark: bool, name: &str) -> Option<[u8; 3]> {
    parse_hex(
        PARSED
            .get("themes")?
            .get(if dark { "dark" } else { "light" })?
            .get(name)?
            .as_str()?,
    )
}

/// `c` when it keeps [`ICON_MIN_CONTRAST`] against every background in `bgs`, otherwise
/// transparent, which a sidebar row reads as "use the default icon colour".
fn tint_over(c: slint::Color, bgs: &[[u8; 3]]) -> slint::Color {
    let rgb = [c.red(), c.green(), c.blue()];
    if !bgs.is_empty()
        && bgs
            .iter()
            .all(|bg| crate::accent::contrast(rgb, *bg) >= ICON_MIN_CONTRAST)
    {
        c
    } else {
        slint::Color::from_argb_u8(0, 0, 0, 0)
    }
}

/// The colour that tints a tag's icon in the sidebar: its item colour, when it reads there (the
/// item colours are the list hues of the same names).
#[must_use]
pub fn tag_icon_tint(colour: Option<ItemLabel>, dark: bool) -> slint::Color {
    let accent = colour.map(|c| match c {
        ItemLabel::Blue => ListAccent::Blue,
        ItemLabel::Teal => ListAccent::Teal,
        ItemLabel::Green => ListAccent::Green,
        ItemLabel::Amber => ListAccent::Amber,
        ItemLabel::Orange => ListAccent::Orange,
        ItemLabel::Red => ListAccent::Red,
        ItemLabel::Violet => ListAccent::Violet,
        ItemLabel::Slate => ListAccent::Slate,
    });
    list_icon_tint(accent, dark)
}

/// The colour that tints a list's icon in the sidebar: the list colour when it reads against the
/// row at rest, hovered and selected, otherwise transparent (the default icon colour).
#[must_use]
pub fn list_icon_tint(accent: Option<ListAccent>, dark: bool) -> slint::Color {
    let bgs: Vec<[u8; 3]> = ["bg.app", "bg.hover", "bg.selected"]
        .iter()
        .filter_map(|name| theme_token(dark, name))
        .collect();
    tint_over(list_color(accent, dark), &bgs)
}

/// The colour the Panel's grab line takes from the open list: the list colour when it keeps
/// [`ICON_MIN_CONTRAST`] (WCAG 1.4.11, non-text 3:1) against the Panel's background, otherwise
/// transparent, which the Panel reads as "use the theme accent". A list without an accent is the
/// accent too.
#[must_use]
pub fn grip_tint(accent: Option<ListAccent>, dark: bool) -> slint::Color {
    let Some(accent) = accent else {
        return slint::Color::from_argb_u8(0, 0, 0, 0);
    };
    let bgs: Vec<[u8; 3]> = theme_token(dark, "bg.app").into_iter().collect();
    tint_over(list_color(Some(accent), dark), &bgs)
}

/// The colour of the collapsed dock strip's grip: the open list's colour when it keeps
/// [`ICON_MIN_CONTRAST`] against the strip's fill at rest and hovered, otherwise transparent (the
/// strip then wears the theme accent). A list without an accent is the accent too.
#[must_use]
pub fn dock_tint(accent: Option<ListAccent>, dark: bool) -> slint::Color {
    let Some(accent) = accent else {
        return slint::Color::from_argb_u8(0, 0, 0, 0);
    };
    let bgs: Vec<[u8; 3]> = ["bg.overlay", "bg.overlay-hover"]
        .iter()
        .filter_map(|name| theme_token(dark, name))
        .collect();
    tint_over(list_color(Some(accent), dark), &bgs)
}

/// The colour of the Panel's selected or cursor row bar: the open list's colour when it keeps
/// [`ICON_MIN_CONTRAST`] against the row at rest, hovered and selected (the same rule as a sidebar
/// icon, [`list_icon_tint`]); otherwise transparent, which the row reads as "use the accent".
#[must_use]
pub fn row_bar_tint(accent: Option<ListAccent>, dark: bool) -> slint::Color {
    if accent.is_none() {
        return slint::Color::from_argb_u8(0, 0, 0, 0);
    }
    list_icon_tint(accent, dark)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one named palette: the nine list hues. Item labels and accents offer subsets, under the
    /// same keys and names, and every key they store is one of these.
    #[test]
    fn labels_and_accents_are_subsets_of_the_one_named_palette() {
        use crate::accent::AccentChoice;
        use snipdeck_core::ItemLabel;
        let palette: Vec<&str> = ListAccent::ALL.iter().map(|a| a.key()).collect();
        assert_eq!(
            palette,
            [
                "blue", "teal", "green", "amber", "orange", "red", "rose", "violet", "slate"
            ]
        );
        // Labels: all but Rose (the library file restricts the stored keys), same names and colours.
        let labels: Vec<&str> = ItemLabel::ALL.iter().map(|l| l.key()).collect();
        assert_eq!(labels.len(), 8);
        for label in ItemLabel::ALL {
            let key = label.key();
            assert!(palette.contains(&key), "{key}");
            let _hue: ListAccent = key.parse().expect("a list hue with the label key");
        }
        assert!(!labels.contains(&"rose"));
        // Accents: six presets under the palette's keys; their stored ids stay the kebab names.
        for choice in AccentChoice::ALL {
            let stored = serde_json::to_string(&choice).expect("json");
            let key = choice.hue().unwrap_or(match choice {
                AccentChoice::Windows => "windows",
                _ => "blue",
            });
            assert_eq!(stored, format!("\"{key}\""));
            if choice != AccentChoice::Windows {
                assert!(palette.contains(&key), "{key}");
            }
        }
    }

    #[test]
    fn a_list_icon_is_tinted_only_where_it_keeps_three_to_one() {
        let mut tinted = 0;
        for dark in [false, true] {
            for &accent in ListAccent::ALL {
                let tint = list_icon_tint(Some(accent), dark);
                if tint.alpha() == 0 {
                    continue;
                }
                tinted += 1;
                assert_eq!(tint, list_color(Some(accent), dark));
                for name in ["bg.app", "bg.hover", "bg.selected"] {
                    let bg = theme_token(dark, name).expect("token");
                    let rgb = [tint.red(), tint.green(), tint.blue()];
                    assert!(
                        crate::accent::contrast(rgb, bg) >= 3.0,
                        "{accent:?} {dark} {name}"
                    );
                }
            }
        }
        assert!(tinted > 0, "some colours are readable");
    }

    #[test]
    fn a_colour_too_close_to_the_row_falls_back_to_the_default_icon_colour() {
        let row = [[0xF5, 0xF3, 0xF1]];
        let pale = slint::Color::from_rgb_u8(0xF0, 0xEE, 0xEC);
        assert_eq!(tint_over(pale, &row).alpha(), 0);
        let strong = slint::Color::from_rgb_u8(0x19, 0x5A, 0xB3);
        assert_eq!(tint_over(strong, &row), strong);
        assert_eq!(tint_over(strong, &[]).alpha(), 0, "no row known: default");
    }

    #[test]
    fn light_uses_step_600_and_dark_step_400() {
        assert_eq!(
            list_color(Some(ListAccent::Teal), false),
            slint::Color::from_rgb_u8(0x04, 0x84, 0x84)
        );
        assert_eq!(
            list_color(Some(ListAccent::Teal), true),
            slint::Color::from_rgb_u8(0x59, 0xBD, 0xBD)
        );
    }

    #[test]
    fn every_accent_resolves_from_the_palette_file() {
        let fallback = slint::Color::from_rgb_u8(0x7C, 0x7A, 0x76);
        for accent in [
            ListAccent::Blue,
            ListAccent::Teal,
            ListAccent::Green,
            ListAccent::Amber,
            ListAccent::Orange,
            ListAccent::Red,
            ListAccent::Rose,
            ListAccent::Violet,
        ] {
            for dark in [false, true] {
                assert_ne!(
                    list_color(Some(accent), dark),
                    fallback,
                    "{accent:?} {dark}"
                );
            }
        }
    }

    #[test]
    fn no_accent_is_slate() {
        assert_eq!(
            list_color(None, false),
            list_color(Some(ListAccent::Slate), false)
        );
    }

    #[test]
    fn hex_parsing_rejects_junk() {
        assert_eq!(parse_hex("#048484"), Some([4, 0x84, 0x84]));
        assert_eq!(parse_hex("048484"), None);
        assert_eq!(parse_hex("#04848"), None);
        assert_eq!(parse_hex("#04848é"), None);
        assert_eq!(parse_hex("#GG8484"), None);
    }

    // --- Panel v2 tokens (docs/reviews/panel-v2-spec.md section 1/2.9): the checks `palette.py` runs, repeated from
    // the generated JSON so CI fails when a token drifts below its contrast floor.

    fn theme_colour(theme: &str, token: &str) -> [u8; 3] {
        let value: serde_json::Value = serde_json::from_str(PALETTE_JSON).unwrap();
        let hex = value["themes"][theme][token]
            .as_str()
            .unwrap_or_else(|| panic!("{theme} theme has no token `{token}`"));
        parse_hex(hex).unwrap()
    }

    fn luminance([r, g, b]: [u8; 3]) -> f64 {
        let channel = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
    }

    fn contrast(theme: &str, fg: &str, bg: &str) -> f64 {
        let (a, b) = (
            luminance(theme_colour(theme, fg)),
            luminance(theme_colour(theme, bg)),
        );
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn type_tile_glyphs_read_on_their_tile_in_both_themes() {
        for theme in ["light", "dark"] {
            for kind in [
                "text",
                "template",
                "code",
                "link",
                "sensitive",
                "image",
                "file",
            ] {
                let ratio = contrast(
                    theme,
                    &format!("kind.{kind}.glyph"),
                    &format!("kind.{kind}.tile"),
                );
                assert!(ratio >= 4.5, "{theme} {kind} glyph on tile {ratio:.2}");
            }
        }
    }

    #[test]
    fn search_mark_is_readable_and_stays_visible_on_every_row_fill() {
        for theme in ["light", "dark"] {
            let text = contrast(theme, "search.mark-text", "search.mark");
            assert!(text >= 4.5, "{theme} mark text {text:.2}");
            for fill in ["bg.selected", "bg.surface", "bg.hover"] {
                let ratio = contrast(theme, "search.mark", fill);
                assert!(ratio >= 1.3, "{theme} mark vs {fill} {ratio:.2}");
            }
        }
    }

    #[test]
    fn toast_action_reads_on_the_ink_fill() {
        for theme in ["light", "dark"] {
            let ratio = contrast(theme, "toast.action", "ink.default");
            assert!(ratio >= 4.5, "{theme} toast action {ratio:.2}");
        }
    }

    /// The backgrounds a control or a label can sit on.
    const SURFACES: [&str; 7] = [
        "bg.app",
        "bg.surface",
        "bg.sunken",
        "bg.hover",
        "bg.selected",
        "bg.overlay",
        "bg.overlay-hover",
    ];

    /// UX-32: every token drawn as TEXT reaches 4.5:1 on every surface. `text.tertiary` is for glyphs,
    /// dots and disabled labels (1.4.3 exempts disabled text), never for text that has to be read.
    #[test]
    fn every_text_token_reads_on_every_surface_in_both_themes() {
        for theme in ["light", "dark"] {
            for token in [
                "text.primary",
                "text.secondary",
                "accent.text",
                "danger.fg",
                "success.fg",
                "warning.fg",
                "info.fg",
            ] {
                for bg in SURFACES {
                    let ratio = contrast(theme, token, bg);
                    assert!(ratio >= 4.5, "{theme} {token} on {bg} is {ratio:.2}:1");
                }
            }
        }
    }

    /// UX-33: every token drawn as a boundary, a glyph or a focus ring reaches 3:1 on every surface it
    /// can be drawn on. The pairs in `NOT_DRAWN` do not occur: a selected row and a hovered overlay row
    /// draw their accent as `accent.text` (`Theme.accent-on-selected`) and their danger as `danger.fg`.
    #[test]
    fn every_non_text_token_keeps_three_to_one_where_it_is_drawn() {
        const NOT_DRAWN: [(&str, &str, &str); 5] = [
            ("dark", "accent.default", "bg.selected"),
            ("dark", "accent.default", "bg.overlay-hover"),
            ("dark", "danger.solid", "bg.selected"),
            ("dark", "danger.solid", "bg.overlay-hover"),
            ("dark", "border.strong", "bg.selected"),
        ];
        for theme in ["light", "dark"] {
            for token in [
                "accent.default",
                "danger.solid",
                "border.strong",
                "focus.ring",
            ] {
                for bg in SURFACES {
                    if NOT_DRAWN.contains(&(theme, token, bg)) {
                        continue;
                    }
                    let ratio = contrast(theme, token, bg);
                    assert!(ratio >= 3.0, "{theme} {token} on {bg} is {ratio:.2}:1");
                }
            }
        }
    }

    #[test]
    fn the_grip_takes_a_list_colour_only_where_it_reads_against_the_panel() {
        for dark in [false, true] {
            let bg = theme_token(dark, "bg.app").expect("bg.app");
            let mut tinted = 0;
            for accent in ListAccent::ALL.iter().copied() {
                let c = grip_tint(Some(accent), dark);
                if c.alpha() == 0 {
                    // Fell back: the list colour really would not have read.
                    let own = list_color(Some(accent), dark);
                    let ratio = crate::accent::contrast([own.red(), own.green(), own.blue()], bg);
                    assert!(ratio < ICON_MIN_CONTRAST, "{accent:?} dark={dark}: {ratio}");
                } else {
                    tinted += 1;
                    let ratio = crate::accent::contrast([c.red(), c.green(), c.blue()], bg);
                    assert!(
                        ratio >= ICON_MIN_CONTRAST,
                        "{accent:?} dark={dark}: {ratio}"
                    );
                }
            }
            assert!(tinted >= 5, "most hues should tint (dark={dark}): {tinted}");
        }
        assert_eq!(grip_tint(None, false).alpha(), 0, "no accent: the theme's");
    }

    #[test]
    fn the_row_bar_takes_a_list_colour_only_where_it_reads_on_every_row_state() {
        for dark in [false, true] {
            let bgs: Vec<[u8; 3]> = ["bg.app", "bg.hover", "bg.selected"]
                .iter()
                .filter_map(|n| theme_token(dark, n))
                .collect();
            assert_eq!(bgs.len(), 3);
            for accent in ListAccent::ALL.iter().copied() {
                let c = row_bar_tint(Some(accent), dark);
                let own = list_color(Some(accent), dark);
                let reads = bgs.iter().all(|bg| {
                    crate::accent::contrast([own.red(), own.green(), own.blue()], *bg)
                        >= ICON_MIN_CONTRAST
                });
                assert_eq!(c.alpha() != 0, reads, "{accent:?} dark={dark}");
            }
        }
        assert_eq!(row_bar_tint(None, false).alpha(), 0);
    }

    #[test]
    fn the_dock_strip_takes_a_list_colour_only_where_it_reads_on_its_fill() {
        for dark in [false, true] {
            let bgs: Vec<[u8; 3]> = ["bg.overlay", "bg.overlay-hover"]
                .iter()
                .filter_map(|n| theme_token(dark, n))
                .collect();
            assert_eq!(bgs.len(), 2);
            let mut tinted = 0;
            for accent in ListAccent::ALL.iter().copied() {
                let c = dock_tint(Some(accent), dark);
                let own = list_color(Some(accent), dark);
                let reads = bgs.iter().all(|bg| {
                    crate::accent::contrast([own.red(), own.green(), own.blue()], *bg)
                        >= ICON_MIN_CONTRAST
                });
                assert_eq!(c.alpha() != 0, reads, "{accent:?} dark={dark}");
                tinted += usize::from(reads);
            }
            assert!(tinted >= 5, "dark={dark}: {tinted}");
        }
        assert_eq!(dock_tint(None, true).alpha(), 0);
    }
}
