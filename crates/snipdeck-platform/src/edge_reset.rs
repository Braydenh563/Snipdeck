//! Double-click on a window edge: which sizes it resets and to what (pure, no OS calls).
//!
//! Windows reports the press as `WM_NCLBUTTONDBLCLK` with a hit-test code (`HTLEFT` ...). The
//! Main window's hook turns the code into [`Sides`] with [`sides_of_hit`] and the new frame with
//! [`reset_frame`]; the Panel (its own grips) builds the [`Sides`] itself. The edge that was
//! hit moves, the opposite one stays where it is.

/// Which edges of the window a press touched (one flag per edge, so a corner sets two).
#[allow(
    clippy::struct_excessive_bools,
    reason = "one flag per window edge; a corner sets two"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sides {
    /// The left edge.
    pub left: bool,
    /// The right edge.
    pub right: bool,
    /// The top edge.
    pub top: bool,
    /// The bottom edge.
    pub bottom: bool,
}

impl Sides {
    /// Whether a side edge (left or right) was hit: the width resets.
    #[must_use]
    pub const fn horizontal(self) -> bool {
        self.left || self.right
    }

    /// Whether the top or bottom edge was hit: the height resets.
    #[must_use]
    pub const fn vertical(self) -> bool {
        self.top || self.bottom
    }
}

/// `HTLEFT` ... `HTBOTTOMRIGHT` (`winuser.h`), plain numbers so this runs on every OS.
pub mod hit {
    /// `HTLEFT`.
    pub const LEFT: u32 = 10;
    /// `HTRIGHT`.
    pub const RIGHT: u32 = 11;
    /// `HTTOP`.
    pub const TOP: u32 = 12;
    /// `HTTOPLEFT`.
    pub const TOP_LEFT: u32 = 13;
    /// `HTTOPRIGHT`.
    pub const TOP_RIGHT: u32 = 14;
    /// `HTBOTTOM`.
    pub const BOTTOM: u32 = 15;
    /// `HTBOTTOMLEFT`.
    pub const BOTTOM_LEFT: u32 = 16;
    /// `HTBOTTOMRIGHT`.
    pub const BOTTOM_RIGHT: u32 = 17;
}

/// The sides a hit-test code stands for; `None` for anything that is not a sizing border.
#[must_use]
pub const fn sides_of_hit(code: u32) -> Option<Sides> {
    let (left, right, top, bottom) = match code {
        hit::LEFT => (true, false, false, false),
        hit::RIGHT => (false, true, false, false),
        hit::TOP => (false, false, true, false),
        hit::BOTTOM => (false, false, false, true),
        hit::TOP_LEFT => (true, false, true, false),
        hit::TOP_RIGHT => (false, true, true, false),
        hit::BOTTOM_LEFT => (true, false, false, true),
        hit::BOTTOM_RIGHT => (false, true, false, true),
        _ => return None,
    };
    Some(Sides {
        left,
        right,
        top,
        bottom,
    })
}

/// A frame `(x, y, width, height)` in physical pixels.
pub type Frame = (i32, i32, u32, u32);

/// The frame after a double-click on `sides`: the width becomes `default_w` when a side edge was
/// hit, the height becomes `default_h` when the top or bottom was hit and a default height is
/// given (`None` leaves it to the system: Windows stretches to the screen height itself). The
/// edge that was hit moves, the opposite one stays. `None` when nothing would change.
#[must_use]
pub fn reset_frame(
    frame: Frame,
    sides: Sides,
    default_w: u32,
    default_h: Option<u32>,
) -> Option<Frame> {
    let (mut x, mut y, mut w, mut h) = frame;
    if sides.horizontal() && w != default_w {
        if sides.left {
            x = x
                .saturating_add_unsigned(w)
                .saturating_sub_unsigned(default_w);
        }
        w = default_w;
    }
    if let (true, Some(dh)) = (sides.vertical(), default_h)
        && h != dh
    {
        if sides.top {
            y = y.saturating_add_unsigned(h).saturating_sub_unsigned(dh);
        }
        h = dh;
    }
    ((x, y, w, h) != frame).then_some((x, y, w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: Frame = (100, 50, 900, 700);

    fn at(code: u32, dh: Option<u32>) -> Option<Frame> {
        reset_frame(F, sides_of_hit(code).unwrap(), 1100, dh)
    }

    #[test]
    fn a_side_edge_resets_the_width_and_keeps_the_far_edge() {
        assert_eq!(at(hit::RIGHT, None), Some((100, 50, 1100, 700)));
        assert_eq!(at(hit::LEFT, None), Some((-100, 50, 1100, 700)));
    }

    #[test]
    fn top_and_bottom_do_nothing_without_a_default_height() {
        assert_eq!(at(hit::TOP, None), None);
        assert_eq!(at(hit::BOTTOM, None), None);
    }

    #[test]
    fn top_and_bottom_reset_the_height_when_one_is_given() {
        assert_eq!(at(hit::BOTTOM, Some(480)), Some((100, 50, 900, 480)));
        assert_eq!(at(hit::TOP, Some(480)), Some((100, 270, 900, 480)));
    }

    #[test]
    fn a_corner_resets_both() {
        assert_eq!(at(hit::BOTTOM_RIGHT, Some(480)), Some((100, 50, 1100, 480)));
        assert_eq!(at(hit::TOP_LEFT, Some(480)), Some((-100, 270, 1100, 480)));
        assert_eq!(at(hit::TOP_RIGHT, None), Some((100, 50, 1100, 700)));
    }

    #[test]
    fn a_window_already_at_the_default_is_left_alone() {
        let s = sides_of_hit(hit::LEFT).unwrap();
        assert_eq!(reset_frame((0, 0, 1100, 700), s, 1100, Some(700)), None);
    }

    #[test]
    fn only_sizing_borders_have_sides() {
        for code in [0, 1, 2, 9, 18, 20] {
            assert_eq!(sides_of_hit(code), None, "{code}");
        }
        for code in 10..=17 {
            assert!(sides_of_hit(code).is_some(), "{code}");
        }
    }
}
