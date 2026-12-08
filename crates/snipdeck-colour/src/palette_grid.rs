//! A palette's contrast grid: the WCAG ratio of every colour on every other, as a text table the
//! Panel's viewer shows in a monospace face.

use std::fmt::Write as _;

use crate::contrast::{composite, contrast_ratio, marks, ratio_text};
use crate::model::Rgba8;
use crate::palette::PaletteColour;

/// The most colours the grid takes (the first ones, in list order): ten make a hundred cells, which
/// the viewer still shows whole.
pub const GRID_MAX: usize = 10;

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
    let ratios = shown
        .iter()
        .flat_map(|fg| shown.iter().map(|bg| contrast_ratio(*fg, *bg)))
        .collect();
    ContrastGrid {
        colours: shown,
        total: colours.len(),
        ratios,
    }
}

/// The words around the table, in the app's language (the table's own cells need none).
#[derive(Debug, Clone, Copy)]
pub struct GridWords<'a> {
    /// What the rows and columns are ("Text colour down, background across. WCAG contrast ratio.").
    pub heading: &'a str,
    /// What the codes mean ("AAA 7 or more · AA 4.5 or more · L large text, 3 or more · - below 3").
    pub legend: &'a str,
    /// Said when the palette was cut at [`GRID_MAX`] colours; empty when it was not.
    pub cut: &'a str,
}

impl ContrastGrid {
    /// The ratio of colour `fg` on colour `bg`, or `None` outside the grid.
    #[must_use]
    pub fn ratio(&self, fg: usize, bg: usize) -> Option<f64> {
        let n = self.colours.len();
        (fg < n && bg < n).then(|| self.ratios[fg * n + bg])
    }

    /// The table as text: the words, then the hex of each colour across and down, and a cell per
    /// pair (`4.52 AA`; a colour on itself is `.`). Columns are padded to line up in a monospace
    /// face. Empty for an empty palette.
    #[must_use]
    pub fn text(&self, words: GridWords<'_>) -> String {
        let n = self.colours.len();
        if n == 0 {
            return String::new();
        }
        let hexes: Vec<String> = self.colours.iter().map(|c| c.to_hex()).collect();
        let cell = |fg: usize, bg: usize| -> String {
            if fg == bg {
                return ".".to_owned();
            }
            let r = self.ratios[fg * n + bg];
            format!("{} {}", ratio_text(r), Level::of(r).code())
        };
        let wide = (0..n)
            .flat_map(|fg| (0..n).map(move |bg| (fg, bg)))
            .map(|(fg, bg)| cell(fg, bg).len())
            .chain(hexes.iter().map(String::len))
            .max()
            .unwrap_or(0);
        let label = hexes.iter().map(String::len).max().unwrap_or(0);

        let mut out = String::new();
        for line in [words.heading, words.legend, words.cut] {
            if !line.is_empty() {
                out.push_str(line);
                out.push('\n');
            }
        }
        out.push('\n');
        let _ = write!(out, "{:label$}", "");
        for h in &hexes {
            let _ = write!(out, "  {h:wide$}");
        }
        out.push('\n');
        for (fg, h) in hexes.iter().enumerate() {
            let _ = write!(out, "{h:label$}");
            for bg in 0..n {
                let _ = write!(out, "  {:wide$}", cell(fg, bg));
            }
            out.push('\n');
        }
        out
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

    const WORDS: GridWords<'static> = GridWords {
        heading: "H",
        legend: "L",
        cut: "",
    };

    #[test]
    fn black_on_white_is_21_and_triple_a_either_way_round() {
        let g = contrast_grid(&pal(&[rgb(255, 255, 255), rgb(0, 0, 0)]));
        assert_eq!(g.ratio(0, 1).map(ratio_text).as_deref(), Some("21.00"));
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
    fn the_table_lines_up_and_names_each_colour_across_and_down() {
        let g = contrast_grid(&pal(&[rgb(255, 255, 255), rgb(0, 0, 0), rgb(59, 130, 246)]));
        let t = g.text(WORDS);
        let lines: Vec<&str> = t.lines().collect();
        assert_eq!(&lines[..3], ["H", "L", ""]);
        let table = &lines[3..];
        assert_eq!(table.len(), 4);
        assert!(table[0].trim_start().starts_with("#ffffff"));
        assert!(table[0].contains("#000000") && table[0].contains("#3b82f6"));
        assert!(table[1].starts_with("#ffffff  ."));
        assert!(table[1].contains("21.00 AAA"));
        assert!(table[2].starts_with("#000000  21.00 AAA"));
        // Every line is as wide as the first, so the columns line up.
        assert!(table.iter().all(|l| l.len() == table[0].len()));
    }

    #[test]
    fn a_cut_palette_says_so_and_an_empty_one_is_empty() {
        let words = GridWords {
            cut: "First 10 of 25",
            ..WORDS
        };
        let many: Vec<Rgba8> = (0..25).map(|i| rgb(i * 10, 0, 0)).collect();
        assert!(
            contrast_grid(&pal(&many))
                .text(words)
                .lines()
                .any(|l| l == "First 10 of 25")
        );
        assert_eq!(contrast_grid(&[]).text(words), "");
    }

    #[test]
    fn a_failing_pair_shows_the_dash_and_a_large_text_pair_shows_l() {
        // #767676 on white is 4.54 (AA); #949494 on white is 3.03 (large only); #bbbbbb is 1.91 (fail).
        let g = contrast_grid(&pal(&[
            rgb(255, 255, 255),
            rgb(0x76, 0x76, 0x76),
            rgb(0x94, 0x94, 0x94),
            rgb(0xbb, 0xbb, 0xbb),
        ]));
        let t = g.text(WORDS);
        let row = t.lines().nth(4).unwrap_or_default();
        assert!(row.contains("4.54 AA"), "{row}");
        assert!(row.contains("3.03 L"), "{row}");
        assert!(row.contains("1.91 -"), "{row}");
    }
}
