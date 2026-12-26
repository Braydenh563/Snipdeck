//! A colour as the UI names it: -1 none, 0 to 8 a named hue (the order of [`Colour::NAMED`] and
//! the `.slint` `ListHue`), 9 and up a custom colour.
//!
//! Custom colours are listed once each, in the `Hues` global every window that shows colours
//! shares ([`attach`]). The list only grows while the app runs, so an index held by an open editor
//! keeps meaning the same colour.

use std::{cell::RefCell, rc::Rc};

use slint::{ComponentHandle, Global, Model, ModelRc, VecModel};
use snipdeck_core::Colour;
use snipdeck_ui as ui;

/// The first index of a custom colour.
const FIRST_CUSTOM: usize = Colour::NAMED.len();

/// How many custom colours of the library the pickers offer.
pub const QUICK_MAX: usize = 8;

struct Registry {
    rgb: RefCell<Vec<[u8; 3]>>,
    custom: Rc<VecModel<ui::CustomHue>>,
    quick: Rc<VecModel<i32>>,
}

thread_local! {
    static REGISTRY: Registry = Registry {
        rgb: RefCell::new(Vec::new()),
        custom: Rc::new(VecModel::default()),
        quick: Rc::new(VecModel::default()),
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
        Some(custom) => {
            REGISTRY.with(|r| r.rgb.borrow().get(custom).copied().map(Colour::Custom))
        }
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

/// Gives `window` the shared list of custom colours.
pub fn attach<W>(window: &W)
where
    W: ComponentHandle,
    for<'a> ui::Hues<'a>: Global<'a, W>,
{
    let hues = window.global::<ui::Hues>();
    REGISTRY.with(|r| {
        hues.set_custom(ModelRc::from(Rc::clone(&r.custom)));
        hues.set_quick(ModelRc::from(Rc::clone(&r.quick)));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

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
