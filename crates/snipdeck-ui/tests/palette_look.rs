//! A palette is told from a list at a glance (the owner's report: "palettes look the same as
//! lists"): in the Manage lists window its row says "Palette" and shows its first colours; in the
//! Panel its strip has a visible "Palette actions" button and says what a click does. Time never
//! moves (the harness clock is frozen).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "pixel geometry of a test frame"
)]

use std::cell::Cell;
use std::rc::Rc;

use i_slint_backend_testing::ElementHandle;
use slint::{Color, Global, ModelRc, VecModel};
use snipdeck_ui::{
    ListEntry, ListManager, PaletteSwatch, PanelWindow,
    testing::{Frame, Harness, assert_golden},
};

#[path = "support/panel_fixture.rs"]
mod fixture;

const MAGENTA: Color = Color::from_rgb_u8(0xFF, 0x00, 0xFF);
const LIME: Color = Color::from_rgb_u8(0x00, 0xFF, 0x00);

fn entry(name: &str, palette: bool) -> ListEntry {
    ListEntry {
        name: name.into(),
        items: 5,
        palette,
        swatches: ModelRc::new(VecModel::from(if palette {
            vec![MAGENTA, LIME]
        } else {
            Vec::new()
        })),
        ..Default::default()
    }
}

fn manager(dark: bool, rows: Vec<ListEntry>) -> Harness<ListManager> {
    let h = Harness::new(ListManager::new, 560, 360);
    h.component.set_dark(dark);
    // The app hands each row its glyph: the palette's own, else the folder.
    let icons = snipdeck_ui::Icons::get(&h.component);
    let rows: Vec<ListEntry> = rows
        .into_iter()
        .map(|mut r| {
            r.icon = if r.palette {
                icons.get_palette()
            } else {
                icons.get_folder()
            };
            r
        })
        .collect();
    h.component.set_lists(ModelRc::new(VecModel::from(rows)));
    h
}

/// How many pixels of `frame` are within a few levels of `colour`.
fn count(frame: &Frame, colour: [u8; 3]) -> usize {
    let mut n = 0;
    for y in 0..frame.height {
        for x in 0..frame.width {
            if frame
                .pixel(x, y)
                .iter()
                .zip(colour)
                .all(|(a, b)| a.abs_diff(b) <= 6)
            {
                n += 1;
            }
        }
    }
    n
}

#[test]
fn a_palette_row_shows_its_colours_and_a_plain_list_row_shows_none() {
    let plain = manager(false, vec![entry("Brand", false)]).render_settled();
    let palette = manager(false, vec![entry("Brand", true)]).render_settled();
    assert_eq!(
        count(&plain, [0xFF, 0x00, 0xFF]),
        0,
        "a list has no swatches"
    );
    assert_eq!(count(&plain, [0x00, 0xFF, 0x00]), 0);
    assert!(
        count(&palette, [0xFF, 0x00, 0xFF]) > 20,
        "the palette's first colour is drawn"
    );
    assert!(count(&palette, [0x00, 0xFF, 0x00]) > 20, "and its second");
    assert_ne!(plain.rgb, palette.rgb, "the two rows differ");
}

#[test]
fn a_palette_row_says_palette_to_a_screen_reader() {
    let h = manager(false, vec![entry("Brand", true), entry("Notes", false)]);
    let rows: Vec<_> = ElementHandle::find_by_accessible_label(&h.component, "Brand").collect();
    assert!(!rows.is_empty());
    let described = |name: &str| {
        ElementHandle::find_by_accessible_label(&h.component, name)
            .next()
            .and_then(|e| e.accessible_description())
            .map(|d| d.to_string())
            .unwrap_or_default()
    };
    assert!(
        described("Brand").starts_with("Palette"),
        "{}",
        described("Brand")
    );
    assert!(!described("Notes").contains("Palette"));
}

#[test]
fn list_manager_palette_row_golden_light_and_dark() {
    for (name, dark) in [
        ("list-manager-palette-light", false),
        ("list-manager-palette-dark", true),
    ] {
        let mut brand = entry("Brand", true);
        // A real palette: up to six colours beside the count.
        brand.swatches = ModelRc::new(VecModel::from(
            [
                (0x3A, 0x7B, 0xD5),
                (0xD5, 0x3A, 0x3A),
                (0x3A, 0xD5, 0x7B),
                (0xF2, 0xC9, 0x4C),
                (0x8E, 0x44, 0xAD),
                (0x22, 0x22, 0x22),
            ]
            .map(|(r, g, b)| Color::from_rgb_u8(r, g, b))
            .to_vec(),
        ));
        let rows = vec![entry("Notes", false), brand, entry("Email", false)];
        assert_golden(name, &manager(dark, rows).render_settled());
    }
}

fn panel_with_strip() -> Harness<PanelWindow> {
    let h = Harness::new(PanelWindow::new, 320, 900);
    fixture::populate(&h.component);
    fixture::set_rows(&h.component, fixture::sample_rows());
    let swatches = vec![
        PaletteSwatch {
            color: MAGENTA,
            tip: "Pink".into(),
        },
        PaletteSwatch {
            color: LIME,
            tip: "Lime".into(),
        },
    ];
    h.component
        .set_palette(ModelRc::new(VecModel::from(swatches)));
    h
}

#[test]
fn the_strip_has_a_visible_button_that_opens_the_palette_menu() {
    let h = panel_with_strip();
    let _ = h.render_settled();
    let asked = Rc::new(Cell::new(0));
    let seen = Rc::clone(&asked);
    h.component
        .on_palette_menu_requested(move || seen.set(seen.get() + 1));
    let button = ElementHandle::find_by_accessible_label(&h.component, "Palette actions")
        .next()
        .expect("a button named Palette actions");
    button.invoke_accessible_default_action();
    assert_eq!(asked.get(), 1, "the button asks for the palette menu");
    // It stays inside the strip, clear of the squares.
    let strip = ElementHandle::find_by_element_type_name(&h.component, "PaletteStrip")
        .next()
        .expect("the strip");
    let (b, s) = (button.absolute_position(), strip.absolute_position());
    assert!(b.x + button.size().width <= s.x + strip.size().width);
    assert!(b.y >= s.y && b.y + button.size().height <= s.y + strip.size().height);
}

#[test]
fn a_swatch_is_used_by_a_click_and_not_by_a_release_alone() {
    use slint::{
        ComponentHandle, LogicalPosition, platform::PointerEventButton, platform::WindowEvent,
    };
    let h = panel_with_strip();
    let _ = h.render_settled();
    let used = Rc::new(Cell::new(0));
    let seen = Rc::clone(&used);
    h.component.on_palette_used(move |i, copy| {
        assert_eq!((i, copy), (0, false));
        seen.set(seen.get() + 1);
    });
    let strip = ElementHandle::find_by_element_type_name(&h.component, "PaletteStrip")
        .next()
        .expect("the strip");
    let at = strip.absolute_position();
    let position = LogicalPosition::new(at.x + 14.0, at.y + 10.0);
    let button = PointerEventButton::Left;
    let send = |e| h.component.window().dispatch_event(e);
    send(WindowEvent::PointerMoved { position });
    send(WindowEvent::PointerReleased { position, button });
    assert_eq!(used.get(), 0, "pressed in another window");
    send(WindowEvent::PointerPressed { position, button });
    send(WindowEvent::PointerReleased { position, button });
    assert_eq!(used.get(), 1, "a click");
    send(WindowEvent::PointerReleased { position, button });
    assert_eq!(used.get(), 1, "a second release");
}

#[test]
fn a_swatch_tip_says_what_the_clicks_do() {
    use slint::{ComponentHandle, LogicalPosition, platform::WindowEvent};
    let h = panel_with_strip();
    let _ = h.render_settled();
    let strip = ElementHandle::find_by_element_type_name(&h.component, "PaletteStrip")
        .next()
        .expect("the strip");
    let at = strip.absolute_position();
    // Inside the first square (8 px in, 4 px down, a square is at least 16 px).
    h.component
        .window()
        .dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(at.x + 14.0, at.y + 10.0),
        });
    h.advance(std::time::Duration::from_millis(900));
    let tip = h.component.get_tooltip_shown().to_string();
    assert!(
        tip.starts_with("Pink"),
        "the colour's own words come first: {tip:?}"
    );
    assert!(tip.contains("Click to use"), "{tip:?}");
    assert!(tip.contains("Shift+click to copy"), "{tip:?}");
    assert!(tip.contains("Right-click for more"), "{tip:?}");
}

#[test]
fn the_strip_is_named_for_a_screen_reader_with_the_palette_and_its_colour_count() {
    use i_slint_backend_testing::AccessibleRole;
    use slint::Model;
    let h = panel_with_strip();
    let _ = h.render_settled();
    let tab = usize::try_from(h.component.get_current_tab()).unwrap();
    let name = h
        .component
        .get_tabs()
        .row_data(tab)
        .expect("the open tab")
        .text;
    let strip = ElementHandle::find_by_element_type_name(&h.component, "PaletteStrip")
        .next()
        .expect("the strip");
    assert_eq!(
        strip.accessible_label().map(|l| l.to_string()),
        Some(format!("Palette {name}, 2 colours")),
        "the strip says which palette it is and how many colours it holds"
    );
    assert_ne!(strip.accessible_role(), Some(AccessibleRole::None));
    // One colour reads in the singular.
    h.component
        .set_palette(ModelRc::new(VecModel::from(vec![PaletteSwatch {
            color: MAGENTA,
            tip: "Pink".into(),
        }])));
    let _ = h.render_settled();
    let strip = ElementHandle::find_by_element_type_name(&h.component, "PaletteStrip")
        .next()
        .expect("the strip");
    assert_eq!(
        strip.accessible_label().map(|l| l.to_string()),
        Some(format!("Palette {name}, 1 colour"))
    );
}
