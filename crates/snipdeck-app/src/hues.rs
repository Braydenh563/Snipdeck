//! A colour as the UI names it: -1 none, 0 to 8 a named hue (the order of [`Colour::NAMED`] and
//! the `.slint` `ListHue`), 9 and up a custom colour.
//!
//! Custom colours are listed once each, in the `Hues` global every window that shows colours
//! shares ([`attach`]). The list only grows while the app runs, so an index held by an open editor
//! keeps meaning the same colour.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use slint::{ComponentHandle, Global, Model, ModelRc, VecModel};
use snipdeck_colour::{PickerStyle, Rgba8, render_square};
use snipdeck_core::Colour;
use snipdeck_ui as ui;

use crate::{
    binding::colours::{SQUARE, image},
    colours_panel::{self as panel, Hsb},
};

/// The first index of a custom colour.
const FIRST_CUSTOM: usize = Colour::NAMED.len();

/// How many custom colours of the library the pickers offer.
pub const QUICK_MAX: usize = 8;

struct Registry {
    rgb: RefCell<Vec<[u8; 3]>>,
    custom: Rc<VecModel<ui::CustomHue>>,
    quick: Rc<VecModel<i32>>,
    /// The library (by address) and its change counter that `quick` was last read from.
    read_at: Cell<Option<(usize, u64)>>,
}

thread_local! {
    static REGISTRY: Registry = Registry {
        rgb: RefCell::new(Vec::new()),
        custom: Rc::new(VecModel::default()),
        quick: Rc::new(VecModel::default()),
        read_at: Cell::new(None),
    };
}

fn colour_of_rgb([r, g, b]: [u8; 3]) -> slint::Color {
    slint::Color::from_rgb_u8(r, g, b)
}

fn custom_hue(rgb: [u8; 3]) -> ui::CustomHue {
    let black = [0, 0, 0];
    let white = [255, 255, 255];
    let on = if crate::accent::contrast(rgb, black) >= crate::accent::contrast(rgb, white) {
        black
    } else {
        white
    };
    ui::CustomHue {
        chip: colour_of_rgb(rgb),
        light: colour_of_rgb(crate::palette::readable(rgb, false)),
        dark: colour_of_rgb(crate::palette::readable(rgb, true)),
        on: colour_of_rgb(on),
        name: Colour::Custom(rgb).key().as_ref().into(),
    }
}

fn to_i32(i: usize) -> i32 {
    i32::try_from(i).unwrap_or(-1)
}

/// The UI's index of `colour`; a custom colour not yet listed is added.
#[must_use]
pub fn index(colour: Option<Colour>) -> i32 {
    match colour {
        None => -1,
        Some(Colour::Custom(rgb)) => REGISTRY.with(|r| {
            let known = r.rgb.borrow().iter().position(|c| *c == rgb);
            let at = known.unwrap_or_else(|| {
                r.rgb.borrow_mut().push(rgb);
                r.custom.push(custom_hue(rgb));
                r.custom.row_count() - 1
            });
            to_i32(FIRST_CUSTOM + at)
        }),
        Some(named) => Colour::NAMED
            .iter()
            .position(|c| *c == named)
            .map_or(-1, to_i32),
    }
}

/// The colour the UI's `index` means; `None` for no colour and for an index nothing has.
#[must_use]
pub fn colour(index: i32) -> Option<Colour> {
    let at = usize::try_from(index).ok()?;
    match at.checked_sub(FIRST_CUSTOM) {
        None => Colour::NAMED.get(at).copied(),
        Some(custom) => REGISTRY.with(|r| r.rgb.borrow().get(custom).copied().map(Colour::Custom)),
    }
}

/// Offers `colours` (the custom colours the library uses, most used first) in every picker.
pub fn set_quick(colours: &[[u8; 3]]) {
    let wanted: Vec<i32> = colours
        .iter()
        .take(QUICK_MAX)
        .map(|rgb| index(Some(Colour::Custom(*rgb))))
        .collect();
    REGISTRY.with(|r| {
        if r.quick.iter().ne(wanted.iter().copied()) {
            r.quick.set_vec(wanted);
        }
    });
}

/// Offers the custom colours of `library` in every picker, reading them again only after the
/// library changed. A library that cannot be read offers none.
pub fn refresh_quick<S: snipdeck_store::ItemRepo>(library: &S) {
    let now = (std::ptr::from_ref(library).addr(), library.change_counter());
    if REGISTRY.with(|r| r.read_at.replace(Some(now))) == Some(now) {
        return;
    }
    let colours: Vec<[u8; 3]> = library
        .custom_colours(QUICK_MAX)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|c| match c {
            Colour::Custom(rgb) => Some(rgb),
            _ => None,
        })
        .collect();
    set_quick(&colours);
}

/// Gives `window` the shared list of custom colours, and answers its small colour picker.
pub fn attach<W>(window: &W)
where
    W: ComponentHandle + 'static,
    for<'a> ui::Hues<'a>: Global<'a, W>,
    for<'a> ui::HuePick<'a>: Global<'a, W>,
{
    let hues = window.global::<ui::Hues<'_>>();
    REGISTRY.with(|r| {
        hues.set_custom(ModelRc::from(Rc::clone(&r.custom)));
        hues.set_quick(ModelRc::from(Rc::clone(&r.quick)));
    });
    wire_picker(window);
}

/// The colour a hex field holds: six digits, with or without `#`, in either case.
fn typed_colour(text: &str) -> Option<Rgba8> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    (digits.len() == 6)
        .then(|| Rgba8::from_hex(&format!("#{digits}")))
        .flatten()
}

fn state(pick: &ui::HuePick<'_>) -> Hsb {
    (pick.get_hue(), pick.get_sat(), pick.get_bri())
}

/// Puts the square, the ring, the slider and the preview at `c`, leaving the hex field alone.
fn place(pick: &ui::HuePick<'_>, c: Rgba8, (hue, sat, bri): Hsb) {
    #[allow(clippy::float_cmp, reason = "the same number stored and read back")]
    if pick.get_surface().size().width == 0 || pick.get_hue() != hue {
        pick.set_surface(image(
            &render_square(hue, SQUARE.0, SQUARE.1),
            SQUARE.0,
            SQUARE.1,
        ));
    }
    pick.set_hue(hue);
    pick.set_sat(sat);
    pick.set_bri(bri);
    pick.set_chip(colour_of_rgb([c.r, c.g, c.b]));
    pick.set_valid(true);
}

/// [`place`], with the hex field showing the colour.
fn show(pick: &ui::HuePick<'_>, c: Rgba8, hsb: Hsb) {
    place(pick, c, hsb);
    pick.set_hex(Colour::Custom([c.r, c.g, c.b]).key().as_ref().into());
}

fn wire_picker<W>(window: &W)
where
    W: ComponentHandle + 'static,
    for<'a> ui::HuePick<'a>: Global<'a, W>,
{
    /// Runs `act` on the window's picker, when the window is still there.
    fn on<W>(weak: &slint::Weak<W>, act: impl FnOnce(ui::HuePick<'_>))
    where
        W: ComponentHandle + 'static,
        for<'a> ui::HuePick<'a>: Global<'a, W>,
    {
        if let Some(window) = weak.upgrade() {
            act(window.global::<ui::HuePick<'_>>());
        }
    }
    let pick = window.global::<ui::HuePick<'_>>();
    let weak = window.as_weak();
    pick.on_open(move |start| {
        on(&weak, |pick| {
            let start = start.to_argb_u8();
            let c = Rgba8::rgb(start.red, start.green, start.blue);
            show(&pick, c, panel::hsb(c, 0.0));
        });
    });
    let weak = window.as_weak();
    pick.on_surface_moved(move |x, y| {
        on(&weak, |pick| {
            let (c, next) = panel::pick_hsb(PickerStyle::Square, x, y, state(&pick), 255);
            show(&pick, c, next);
        });
    });
    let weak = window.as_weak();
    pick.on_nudged(move |dx, dy| {
        on(&weak, |pick| {
            let (c, next) = panel::nudge(PickerStyle::Square, state(&pick), dx, dy, 255);
            show(&pick, c, next);
        });
    });
    let weak = window.as_weak();
    pick.on_paged(move |delta| {
        on(&weak, |pick| {
            let (c, next) = panel::page(state(&pick), delta, 255);
            show(&pick, c, next);
        });
    });
    let weak = window.as_weak();
    pick.on_hue_moved(move |hue| {
        on(&weak, |pick| {
            let (_, sat, bri) = state(&pick);
            let hue = panel::slider(hue, 359.999);
            // The square's own point at this saturation and brightness, under the new hue.
            let (c, next) = panel::pick_hsb(
                PickerStyle::Square,
                sat / 100.0,
                1.0 - bri / 100.0,
                (hue, sat, bri),
                255,
            );
            show(&pick, c, next);
        });
    });
    let weak = window.as_weak();
    pick.on_typed(move |text| {
        on(&weak, |pick| match typed_colour(&text) {
            Some(c) => place(&pick, c, panel::hsb(c, pick.get_hue())),
            None => pick.set_valid(false),
        });
    });
    let weak = window.as_weak();
    pick.on_take(move || {
        weak.upgrade()
            .and_then(|w| typed_colour(&w.global::<ui::HuePick<'_>>().get_hex()))
            .map_or(-1, |c| index(Some(Colour::Custom([c.r, c.g, c.b]))))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hex_field_takes_six_digits_with_or_without_the_hash_in_either_case() {
        for text in ["#3a7bd5", "3A7BD5", " #3a7BD5 "] {
            assert_eq!(typed_colour(text), Some(Rgba8::rgb(58, 123, 213)), "{text}");
        }
        for text in ["", "#3a7bd", "#3a7bd5ff", "#3a7bdg", "blue"] {
            assert_eq!(typed_colour(text), None, "{text}");
        }
    }

    #[test]
    fn named_colours_keep_their_places_and_custom_ones_are_listed_once() {
        for (i, named) in Colour::NAMED.into_iter().enumerate() {
            assert_eq!(index(Some(named)), to_i32(i));
            assert_eq!(colour(to_i32(i)), Some(named));
        }
        assert_eq!(index(None), -1);
        assert_eq!(colour(-1), None);
        assert_eq!(colour(to_i32(FIRST_CUSTOM)), None, "nothing custom yet");
        let a = Some(Colour::Custom([1, 2, 3]));
        let b = Some(Colour::Custom([4, 5, 6]));
        assert_eq!((index(a), index(b), index(a)), (9, 10, 9));
        assert_eq!((colour(9), colour(10), colour(11)), (a, b, None));
    }
}
