//! A palette list as text and files: the copy formats of "Copy all as", the `.gpl` and `.txt`
//! files and the PNG of "Export", and the two-line words under a colour row.

use std::fmt::Write as _;

use crate::format::{Format, format};
use crate::model::{Rgba8, to_hsl};
use crate::saved::unique_names;

/// One colour of a palette: the item's title (names the colour in code and files) and its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteColour {
    /// The item's title; may be empty (the name then comes from the hex digits).
    pub title: String,
    /// The colour.
    pub colour: Rgba8,
}

/// A way to copy every colour of a palette at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaletteCopy {
    /// One `#rrggbb` per line.
    Hex,
    /// A `:root { --name: #rrggbb; }` block.
    Css,
    /// `$name: #rrggbb;` lines.
    Scss,
    /// A JSON object of name to hex.
    Json,
    /// A `tailwind.config.js` colours block.
    Tailwind,
    /// `#rrggbb, #rrggbb, …` on one line.
    Comma,
}

impl PaletteCopy {
    /// Every way, in menu order.
    pub const ALL: [Self; 6] = [
        Self::Hex,
        Self::Css,
        Self::Scss,
        Self::Json,
        Self::Tailwind,
        Self::Comma,
    ];
}

fn names(colours: &[PaletteColour]) -> Vec<String> {
    let hexes: Vec<String> = colours.iter().map(|c| c.colour.to_hex()).collect();
    let pairs: Vec<(&str, &str)> = colours
        .iter()
        .zip(&hexes)
        .map(|(c, h)| (c.title.as_str(), h.as_str()))
        .collect();
    unique_names(&pairs)
}

/// `colours` written as `how`, in order. Alpha shows in the hex (`#rrggbbaa`). An empty palette
/// gives an empty block, never an error.
#[must_use]
pub fn palette_text(colours: &[PaletteColour], how: PaletteCopy) -> String {
    let names = names(colours);
    let lines = |each: &dyn Fn(&str, &str) -> String| -> String {
        names
            .iter()
            .zip(colours)
            .map(|(n, c)| each(n, &c.colour.to_hex()))
            .collect::<Vec<_>>()
            .join("\n")
    };
    match how {
        PaletteCopy::Hex => colours
            .iter()
            .map(|c| c.colour.to_hex())
            .collect::<Vec<_>>()
            .join("\n"),
        PaletteCopy::Comma => colours
            .iter()
            .map(|c| c.colour.to_hex())
            .collect::<Vec<_>>()
            .join(", "),
        PaletteCopy::Css => {
            let body = lines(&|n, h| format!("  --{n}: {h};"));
            if body.is_empty() {
                ":root {\n}".to_owned()
            } else {
                format!(":root {{\n{body}\n}}")
            }
        }
        // A Sass variable cannot start with a digit: `3a7bd5` becomes `colour-3a7bd5`.
        PaletteCopy::Scss => lines(&|n, h| {
            let lead = if n.starts_with(|ch: char| ch.is_ascii_digit()) {
                "colour-"
            } else {
                ""
            };
            format!("${lead}{n}: {h};")
        }),
        PaletteCopy::Json => {
            if colours.is_empty() {
                return "{}".to_owned();
            }
            let body = names
                .iter()
                .zip(colours)
                .map(|(n, c)| format!("  \"{}\": \"{}\"", escape(n), c.colour.to_hex()))
                .collect::<Vec<_>>()
                .join(",\n");
            format!("{{\n{body}\n}}")
        }
        PaletteCopy::Tailwind => {
            let body = names
                .iter()
                .zip(colours)
                .map(|(n, c)| format!("        '{}': '{}',\n", escape(n), c.colour.to_hex()))
                .collect::<String>();
            format!(
                "module.exports = {{\n  theme: {{\n    extend: {{\n      colors: {{\n{body}      }},\n    }},\n  }},\n}};"
            )
        }
    }
}

/// Names are slugs of letters, digits and `-`; this keeps a stray quote or backslash from
/// breaking the JSON or JS string anyway.
fn escape(name: &str) -> String {
    name.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\'', "\\'")
}

/// A file the palette can be exported as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaletteFile {
    /// A picture of the colours (`.png`).
    Png,
    /// A GIMP/Inkscape/Krita palette (`.gpl`).
    Gpl,
    /// A plain text list (`.txt`).
    Txt,
}

impl PaletteFile {
    /// Every kind, in menu order.
    pub const ALL: [Self; 3] = [Self::Png, Self::Gpl, Self::Txt];

    /// The file name's extension without the dot.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Gpl => "gpl",
            Self::Txt => "txt",
        }
    }
}

/// The bytes of `file` for the palette called `name`; `None` when there is nothing to write (no
/// colours, or the PNG encoder failed).
#[must_use]
pub fn palette_file(file: PaletteFile, name: &str, colours: &[PaletteColour]) -> Option<Vec<u8>> {
    if colours.is_empty() {
        return None;
    }
    match file {
        PaletteFile::Png => palette_png(colours),
        PaletteFile::Gpl => Some(palette_gpl(name, colours).into_bytes()),
        PaletteFile::Txt => Some(palette_txt(colours).into_bytes()),
    }
}

/// What hovering a swatch says: the item's title and the colour's hex (the title alone when it
/// already holds the hex, as the default title `#3a7bd5 ≈ steelblue` does).
#[must_use]
pub fn swatch_tip(title: &str, c: Rgba8) -> String {
    let hex = c.to_hex();
    let title = title.trim();
    if title.is_empty() {
        hex
    } else if title.to_lowercase().contains(&hex) {
        title.to_owned()
    } else {
        format!("{title}  {hex}")
    }
}

/// A GIMP/Inkscape/Krita palette file (`.gpl`): the name, then `R G B title` per colour. The
/// format has no alpha, so a translucent colour is written as its colour with the alpha dropped.
/// A line break in a title becomes a space; a name or title may be empty.
#[must_use]
pub fn palette_gpl(name: &str, colours: &[PaletteColour]) -> String {
    let one_line = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = format!("GIMP Palette\nName: {}\nColumns: 0\n#\n", one_line(name));
    for c in colours {
        let title = if c.title.trim().is_empty() {
            c.colour.to_hex()
        } else {
            one_line(&c.title)
        };
        let _ = writeln!(
            out,
            "{:3} {:3} {:3}\t{title}",
            c.colour.r, c.colour.g, c.colour.b
        );
    }
    out
}

/// A plain text file: `#hex`, the `rgb()` and the `hsl()` words and the title per line.
#[must_use]
pub fn palette_txt(colours: &[PaletteColour]) -> String {
    let mut out = String::new();
    for c in colours {
        let _ = write!(out, "{}  {}", c.colour.to_hex(), words(c.colour));
        if !c.title.trim().is_empty() {
            let _ = write!(
                out,
                "  {}",
                c.title.split_whitespace().collect::<Vec<_>>().join(" ")
            );
        }
        out.push('\n');
    }
    out
}

/// The RGB and HSL of a colour on one line (`rgb(58, 123, 213) · hsl(215, 65%, 53%)`): the
/// words under a colour row, in place of its hex, which the title already says.
#[must_use]
pub fn words(c: Rgba8) -> String {
    let h = to_hsl(c);
    let (hue, sat, light) = (h.h.round(), (h.s * 100.0).round(), (h.l * 100.0).round());
    let hsl = if c.a == 255 {
        format!("hsl({hue}, {sat}%, {light}%)")
    } else {
        let alpha = (f64::from(c.a) / 255.0 * 100.0).round() / 100.0;
        format!("hsla({hue}, {sat}%, {light}%, {alpha})")
    };
    format!("{} · {hsl}", format(c, Format::Rgb))
}

/// Columns at most in the exported picture.
const PNG_COLUMNS: usize = 8;
/// Side of one square in the exported picture, in pixels.
const PNG_CELL: usize = 64;

/// The size of the exported picture for `count` colours, in pixels: squares left to right, eight to
/// a row, then down.
#[must_use]
pub fn png_size(count: usize) -> (u32, u32) {
    let cols = count.clamp(1, PNG_COLUMNS);
    let rows = count.div_ceil(PNG_COLUMNS).max(1);
    let px = |n: usize| u32::try_from(n * PNG_CELL).unwrap_or(u32::MAX);
    (px(cols), px(rows))
}

/// A PNG of the palette: one square per colour in order, alpha kept, unused squares transparent.
/// `None` for an empty palette or when the encoder fails.
#[must_use]
pub fn palette_png(colours: &[PaletteColour]) -> Option<Vec<u8>> {
    if colours.is_empty() {
        return None;
    }
    let (w, h) = png_size(colours.len());
    let (wu, hu) = (w as usize, h as usize);
    let mut rgba = vec![0u8; wu * hu * 4];
    for (i, c) in colours.iter().enumerate() {
        let (x0, y0) = ((i % PNG_COLUMNS) * PNG_CELL, (i / PNG_COLUMNS) * PNG_CELL);
        for y in y0..y0 + PNG_CELL {
            for x in x0..x0 + PNG_CELL {
                let at = (y * wu + x) * 4;
                rgba[at..at + 4].copy_from_slice(&[c.colour.r, c.colour.g, c.colour.b, c.colour.a]);
            }
        }
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().ok()?;
        writer.write_image_data(&rgba).ok()?;
        writer.finish().ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc(title: &str, hex: &str) -> PaletteColour {
        PaletteColour {
            title: title.to_owned(),
            colour: Rgba8::from_hex(hex).unwrap(),
        }
    }

    fn sample() -> Vec<PaletteColour> {
        vec![
            pc("Brand blue", "#3a7bd5"),
            pc("", "#00ff00"),
            pc("Brand blue", "#11223380"),
        ]
    }

    #[test]
    fn files_have_bytes_only_for_a_palette_with_colours() {
        assert!(palette_file(PaletteFile::Gpl, "x", &[]).is_none());
        assert!(palette_file(PaletteFile::Png, "x", &[]).is_none());
        let s = sample();
        let gpl = palette_file(PaletteFile::Gpl, "x", &s).unwrap();
        assert!(gpl.starts_with(b"GIMP Palette\nName: x\n"));
        assert!(
            palette_file(PaletteFile::Txt, "x", &s)
                .unwrap()
                .starts_with(b"#3a7bd5  ")
        );
        assert!(
            palette_file(PaletteFile::Png, "x", &s)
                .unwrap()
                .starts_with(b"\x89PNG")
        );
        assert_eq!(
            PaletteFile::ALL.map(PaletteFile::extension),
            ["png", "gpl", "txt"]
        );
    }

    #[test]
    fn a_swatch_tip_names_the_colour_once() {
        let c = Rgba8::rgb(58, 123, 213);
        assert_eq!(swatch_tip("Brand blue", c), "Brand blue  #3a7bd5");
        assert_eq!(swatch_tip("#3A7BD5 ≈ steelblue", c), "#3A7BD5 ≈ steelblue");
        assert_eq!(swatch_tip("  ", c), "#3a7bd5");
    }

    #[test]
    fn plain_lists() {
        let s = sample();
        assert_eq!(
            palette_text(&s, PaletteCopy::Hex),
            "#3a7bd5\n#00ff00\n#11223380"
        );
        assert_eq!(
            palette_text(&s, PaletteCopy::Comma),
            "#3a7bd5, #00ff00, #11223380"
        );
        assert_eq!(palette_text(&[], PaletteCopy::Hex), "");
        assert_eq!(palette_text(&[], PaletteCopy::Comma), "");
    }

    #[test]
    fn css_and_scss_name_each_colour_once() {
        let s = sample();
        assert_eq!(
            palette_text(&s, PaletteCopy::Css),
            ":root {\n  --brand-blue: #3a7bd5;\n  --00ff00: #00ff00;\n  --brand-blue-2: #11223380;\n}"
        );
        assert_eq!(
            palette_text(&s, PaletteCopy::Scss),
            "$brand-blue: #3a7bd5;\n$colour-00ff00: #00ff00;\n$brand-blue-2: #11223380;"
        );
        assert_eq!(palette_text(&[], PaletteCopy::Css), ":root {\n}");
        assert_eq!(palette_text(&[], PaletteCopy::Scss), "");
    }

    #[test]
    fn json_is_valid_and_keeps_order() {
        let s = sample();
        let text = palette_text(&s, PaletteCopy::Json);
        assert_eq!(
            text,
            "{\n  \"brand-blue\": \"#3a7bd5\",\n  \"00ff00\": \"#00ff00\",\n  \"brand-blue-2\": \"#11223380\"\n}"
        );
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["00ff00"], "#00ff00");
        assert_eq!(palette_text(&[], PaletteCopy::Json), "{}");
    }

    #[test]
    fn tailwind_is_a_colours_block() {
        let text = palette_text(&sample()[..2], PaletteCopy::Tailwind);
        assert_eq!(
            text,
            "module.exports = {\n  theme: {\n    extend: {\n      colors: {\n        'brand-blue': '#3a7bd5',\n        '00ff00': '#00ff00',\n      },\n    },\n  },\n};"
        );
    }

    #[test]
    fn gpl_has_the_header_and_integers_and_drops_alpha() {
        let text = palette_gpl("My\nbrand", &sample());
        assert_eq!(
            text,
            "GIMP Palette\nName: My brand\nColumns: 0\n#\n 58 123 213\tBrand blue\n  0 255   0\t#00ff00\n 17  34  51\tBrand blue\n"
        );
    }

    #[test]
    fn txt_has_hex_words_and_title() {
        let text = palette_txt(&sample()[..2]);
        assert_eq!(
            text,
            "#3a7bd5  rgb(58, 123, 213) · hsl(215, 65%, 53%)  Brand blue\n#00ff00  rgb(0, 255, 0) · hsl(120, 100%, 50%)\n"
        );
    }

    #[test]
    fn words_say_rgb_and_hsl_with_alpha() {
        assert_eq!(
            words(Rgba8::rgb(58, 123, 213)),
            "rgb(58, 123, 213) · hsl(215, 65%, 53%)"
        );
        assert!(words(Rgba8::from_hex("#00ff0080").unwrap()).starts_with("rgba(0, 255, 0, "));
    }

    #[test]
    fn png_size_wraps_at_eight() {
        assert_eq!(png_size(1), (64, 64));
        assert_eq!(png_size(8), (512, 64));
        assert_eq!(png_size(9), (512, 128));
        assert_eq!(png_size(0), (64, 64));
    }

    #[test]
    fn png_holds_each_colour_in_its_square() {
        assert!(palette_png(&[]).is_none());
        let bytes = palette_png(&sample()).unwrap();
        let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
        dec.set_transformations(png::Transformations::EXPAND);
        let mut reader = dec.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!((info.width, info.height), (192, 64));
        let at = |x: usize, y: usize| {
            let i = (y * 192 + x) * 4;
            [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
        };
        assert_eq!(at(0, 0), [58, 123, 213, 255]);
        assert_eq!(at(63, 63), [58, 123, 213, 255]);
        assert_eq!(at(64, 0), [0, 255, 0, 255]);
        assert_eq!(at(150, 30), [17, 34, 51, 128]);
    }
}
