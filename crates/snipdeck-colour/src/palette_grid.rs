//! A palette's contrast grid: the WCAG ratio of every colour on every other, for the Panel's viewer.

use crate::contrast::{composite, contrast_ratio, marks};
use crate::model::Rgba8;
use crate::palette::PaletteColour;

/// The most colours the grid takes (the first ones, in list order): six make thirty-six cells,
/// which the Panel's width holds at its usual size (the narrowest Panel scrolls it sideways).
pub const GRID_MAX: usize = 6;

/// How a ratio reads against WCAG 2: the code a cell shows after its ratio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// 7 or more: AAA for normal text.
    Aaa,
    /// 4.5 or more: AA for normal text.
    Aa,
    /// 3 or more: large text only.
    Large,
    /// Under 3.
    Fail,
}

impl Level {
    /// The level of `ratio`, compared unrounded (4.499 is not AA).
    #[must_use]
    pub fn of(ratio: f64) -> Self {
        let m = marks(ratio);
        if m.aaa {
            Self::Aaa
        } else if m.aa {
            Self::Aa
        } else if m.aa_large {
            Self::Large
        } else {
            Self::Fail
        }
    }

    /// The code in a cell. The codes are the same in every language; the legend explains them.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Aaa => "AAA",
            Self::Aa => "AA",
            Self::Large => "L",
            Self::Fail => "-",
        }
    }
}

/// The ratios between the first colours of a palette.
#[derive(Debug, Clone, PartialEq)]
pub struct ContrastGrid {
    /// The colours shown, opaque (a transparent one is laid over white first), in list order.
    pub colours: Vec<Rgba8>,
    /// How many colours the palette has (more than `colours` when it was cut at [`GRID_MAX`]).
    pub total: usize,
    /// Whether any of the colours shown is translucent: the grid shows it laid over white, a
    /// different (opaque) colour from the one in the list, and says so.
    pub translucent: bool,
    /// `colours.len()` squared ratios, row by row: row = the text colour, column = its background.
    pub ratios: Vec<f64>,
}

/// The grid of `colours`: the first [`GRID_MAX`] of them, each on each.
#[must_use]
pub fn contrast_grid(colours: &[PaletteColour]) -> ContrastGrid {
    let white = Rgba8 {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };
    let shown: Vec<Rgba8> = colours
        .iter()
        .take(GRID_MAX)
        .map(|c| composite(c.colour, white))
        .collect();
    let translucent = colours.iter().take(GRID_MAX).any(|c| c.colour.a < 255);
    let ratios = shown
        .iter()
        .flat_map(|fg| shown.iter().map(|bg| contrast_ratio(*fg, *bg)))
        .collect();
    ContrastGrid {
        colours: shown,
        total: colours.len(),
        translucent,
        ratios,
    }
}

impl ContrastGrid {
    /// The ratio of colour `fg` on colour `bg`, or `None` outside the grid.
    #[must_use]
    pub fn ratio(&self, fg: usize, bg: usize) -> Option<f64> {
        let n = self.colours.len();
        (fg < n && bg < n).then(|| self.ratios[fg * n + bg])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn rgb(r: u8, g: u8, b: u8) -> Rgba8 {
        Rgba8 { r, g, b, a: 255 }
    }

    fn pal(colours: &[Rgba8]) -> Vec<PaletteColour> {
        colours
            .iter()
            .map(|c| PaletteColour {
                title: String::new(),
                colour: *c,
            })
            .collect()
    }

    #[test]
    fn black_on_white_is_21_and_triple_a_either_way_round() {
        let g = contrast_grid(&pal(&[rgb(255, 255, 255), rgb(0, 0, 0)]));
        assert_eq!(g.ratio(0, 1).map(f64::round), Some(21.0));
        assert_eq!(g.ratio(1, 0), g.ratio(0, 1));
        assert_eq!(g.ratio(0, 0), Some(1.0));
        assert_eq!(g.ratio(2, 0), None);
        assert_eq!(g.ratio(0, 2), None);
    }

    #[test]
    fn levels_change_at_the_thresholds_and_never_round_up() {
        assert_eq!(Level::of(7.0), Level::Aaa);
        assert_eq!(Level::of(6.999), Level::Aa);
        assert_eq!(Level::of(4.5), Level::Aa);
        assert_eq!(Level::of(4.499), Level::Large);
        assert_eq!(Level::of(3.0), Level::Large);
        assert_eq!(Level::of(2.999), Level::Fail);
        assert_eq!(Level::of(1.0), Level::Fail);
    }

    #[test]
    fn the_codes_are_the_same_in_every_language() {
        let all = [Level::Aaa, Level::Aa, Level::Large, Level::Fail];
        let codes: Vec<&str> = all.iter().map(|l| l.code()).collect();
        assert_eq!(codes, ["AAA", "AA", "L", "-"]);
    }

    #[test]
    fn a_translucent_colour_among_the_first_six_is_flagged() {
        let see_through = Rgba8 {
            a: 128,
            ..rgb(17, 34, 51)
        };
        let opaque = contrast_grid(&pal(&[rgb(1, 2, 3), rgb(4, 5, 6)]));
        assert!(!opaque.translucent);
        let g = contrast_grid(&pal(&[rgb(1, 2, 3), see_through]));
        assert!(g.translucent);
        assert!(g.colours.iter().all(|c| c.a == 255), "laid over white");
        // Only the colours shown count: a translucent one past the cut is not in the grid.
        let mut cut: Vec<Rgba8> = (0..GRID_MAX)
            .map(|i| rgb(10, 10, u8::try_from(i).unwrap()))
            .collect();
        cut.push(see_through);
        assert!(!contrast_grid(&pal(&cut)).translucent);
    }

    #[test]
    fn the_grid_keeps_the_first_colours_and_says_how_many_there_were() {
        let many: Vec<Rgba8> = (0..25).map(|i| rgb(i * 10, 0, 0)).collect();
        let g = contrast_grid(&pal(&many));
        assert_eq!(g.colours.len(), GRID_MAX);
        assert_eq!(g.total, 25);
        assert_eq!(g.ratios.len(), GRID_MAX * GRID_MAX);
        assert_eq!(g.colours[3], many[3]);
        let few = contrast_grid(&pal(&many[..4]));
        assert_eq!((few.colours.len(), few.total), (4, 4));
    }

    #[test]
    fn a_transparent_colour_is_laid_over_white_first() {
        let clear_black = Rgba8 {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        };
        let g = contrast_grid(&pal(&[clear_black, rgb(255, 255, 255)]));
        assert_eq!(g.colours[0], rgb(255, 255, 255));
        assert_eq!(g.ratio(0, 1), Some(1.0));
    }

    #[test]
    fn known_greys_on_white_land_on_the_right_level() {
        // #767676 on white is 4.54, #949494 is 3.03, #bbbbbb is 1.91.
        let g = contrast_grid(&pal(&[
            rgb(255, 255, 255),
            rgb(0x76, 0x76, 0x76),
            rgb(0x94, 0x94, 0x94),
            rgb(0xbb, 0xbb, 0xbb),
        ]));
        let levels: Vec<Level> = (1..4)
            .map(|i| Level::of(g.ratio(i, 0).unwrap_or_default()))
            .collect();
        assert_eq!(levels, [Level::Aa, Level::Large, Level::Fail]);
    }
}
