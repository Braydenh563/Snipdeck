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
        // A Sass variable cannot start with a digit: `3a7bd5` becomes `colour-3a7bd5`. The prefix
        // can make two names equal (`colour-00ff00` and a colour titled that), so uniqueness is
        // checked on the final names.
        PaletteCopy::Scss => {
            let mut used: Vec<String> = Vec::new();
            for n in &names {
                let base = if n.starts_with(|ch: char| ch.is_ascii_digit()) {
                    format!("colour-{n}")
                } else {
                    n.clone()
                };
                let mut name = base.clone();
                let mut k = 2;
                while used.contains(&name) {
                    name = format!("{base}-{k}");
                    k += 1;
                }
                used.push(name);
            }
            used.iter()
                .zip(colours)
                .map(|(n, c)| format!("${n}: {};", c.colour.to_hex()))
                .collect::<Vec<_>>()
                .join("\n")
        }
        PaletteCopy::Json => {
            if colours.is_empty() {
                return "{}".to_owned();
            }
            let body = names
                .iter()
                .zip(colours)
                .map(|(n, c)| format!("  \"{}\": \"{}\"", escape(n, '"'), c.colour.to_hex()))
                .collect::<Vec<_>>()
                .join(",\n");
            format!("{{\n{body}\n}}")
        }
        PaletteCopy::Tailwind => {
            let mut body = String::new();
            for (n, c) in names.iter().zip(colours) {
                let _ = writeln!(
                    body,
                    "        '{}': '{}',",
                    escape(n, '\''),
                    c.colour.to_hex()
                );
            }
            format!(
                "module.exports = {{\n  theme: {{\n    extend: {{\n      colors: {{\n{body}      }},\n    }},\n  }},\n}};"
            )
        }
    }
}

/// Names are slugs of letters, digits and `-`; this keeps a stray quote or backslash from
/// breaking the JSON or JS string (quoted with `quote`) anyway.
fn escape(name: &str, quote: char) -> String {
    name.replace('\\', "\\\\")
        .replace(quote, &format!("\\{quote}"))
}

/// A file name (without extension) to suggest for the palette named `name`: the characters
/// Windows refuses in a file name (`<>:"/\\|?*`, controls) become `-`, trailing dots and spaces go,
/// and nothing left gives `palette`. A device name (`CON`, `COM1`…) gets a `-` after it, and the
/// name is cut to [`FILE_STEM_CHARS`] characters.
#[must_use]
pub fn file_stem(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    let edge = |c: char| c == '.' || c.is_whitespace();
    let capped: String = cleaned
        .trim_matches(edge)
        .chars()
        .take(FILE_STEM_CHARS)
        .collect();
    let trimmed = capped.trim_end_matches(edge);
    if trimmed.chars().all(|c| c == '-') {
        return "palette".to_owned();
    }
    let device = trimmed.split('.').next().unwrap_or_default();
    if is_device_name(device.trim_end_matches(' ')) {
        let (head, tail) = trimmed.split_at(device.len());
        format!("{head}-{tail}")
    } else {
        trimmed.to_owned()
    }
}

/// The longest file name (without extension) suggested: room for the folder and `.tailwind.js`.
const FILE_STEM_CHARS: usize = 100;

/// Whether Windows takes `stem` for a device rather than a file.
fn is_device_name(stem: &str) -> bool {
    let upper = stem.to_uppercase();
    matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || upper
        .strip_prefix("COM")
        .or_else(|| upper.strip_prefix("LPT"))
        .is_some_and(|n| {
            matches!(
                n,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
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
    let (hue, sat, light) = (
        h.h.round() % 360.0,
        (h.s * 100.0).round(),
        (h.l * 100.0).round(),
    );
    let hsl = if c.a == 255 {
        format!("hsl({hue}, {sat}%, {light}%)")
    } else {
        // The same alpha text as the `rgba(...)` half, so the two never disagree (alpha 127 is
        // 0.498 in both, not 0.498 and 0.5).
        format!(
            "hsla({hue}, {sat}%, {light}%, {})",
            crate::format::alpha(c.a)
        )
    };
    format!("{} · {hsl}", format(c, Format::Rgb))
}

/// Columns at most in the exported picture of a small palette.
const PNG_COLUMNS: usize = 8;
/// Side of one square in the exported picture, in pixels (smaller for a huge palette).
const PNG_CELL: usize = 64;
/// The longest side of the picture a huge palette shrinks its squares to fit, in pixels.
const PNG_MAX_SIDE: usize = 2048;

/// Columns, square side and rows of the picture for `count` colours: up to 64 colours eight to
/// a row in 64-pixel squares; more make a near-square grid whose squares shrink (to 1 pixel) so
/// the picture stays about 2048 pixels a side however long the palette is.
fn png_layout(count: usize) -> (usize, usize, usize) {
    let count = count.max(1);
    if count <= PNG_COLUMNS * PNG_COLUMNS {
        let cols = count.min(PNG_COLUMNS);
        return (cols, PNG_CELL, count.div_ceil(PNG_COLUMNS));
    }
    let mut cols = 1;
    while cols * cols < count {
        cols += 1;
    }
    let cell = (PNG_MAX_SIDE / cols).clamp(1, PNG_CELL);
    (cols, cell, count.div_ceil(cols))
}

/// The size of the exported picture for `count` colours, in pixels.
#[must_use]
pub fn png_size(count: usize) -> (u32, u32) {
    let (cols, cell, rows) = png_layout(count);
    let px = |n: usize| u32::try_from(n * cell).unwrap_or(u32::MAX);
    (px(cols), px(rows))
}

/// A PNG of the palette: one square per colour in order, alpha kept, unused squares transparent.
/// `None` for an empty palette or when the encoder fails.
#[must_use]
pub fn palette_png(colours: &[PaletteColour]) -> Option<Vec<u8>> {
    if colours.is_empty() {
        return None;
    }
    let (cols, cell, rows) = png_layout(colours.len());
    let (wu, hu) = (cols * cell, rows * cell);
    let (w, h) = png_size(colours.len());
    let mut rgba = vec![0u8; wu * hu * 4];
    for (i, c) in colours.iter().enumerate() {
        let (x0, y0) = ((i % cols) * cell, (i / cols) * cell);
        for y in y0..y0 + cell {
            for x in x0..x0 + cell {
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
    fn the_two_halves_of_words_write_the_same_alpha() {
        for hex in ["#11223380", "#1122337f", "#11223301", "#112233fe"] {
            let text = words(Rgba8::from_hex(hex).unwrap());
            let alphas: Vec<&str> = text
                .split(" · ")
                .map(|half| half.rsplit(", ").next().unwrap().trim_end_matches(')'))
                .collect();
            assert_eq!(alphas[0], alphas[1], "{text}");
        }
    }

    #[test]
    fn a_name_does_not_say_the_colours_hex_twice() {
        // The default title of a saved colour is `#3a7bd5 ≈ steelblue`.
        let names = unique_names(&[
            ("#3a7bd5 ≈ steelblue", "#3a7bd5"),
            ("#3A7BD5 ≈ steelblue", "#3a7bd5"),
            ("#11223380 ≈ darkslategray", "#11223380"),
            ("3a7bd5", "#3a7bd5"),
            ("3a7bd5 brand", "#3a7bd5"),
            ("3a7bd5x", "#3a7bd5"),
        ]);
        assert_eq!(
            names,
            [
                "steelblue",
                "steelblue-2",
                "darkslategray",
                "3a7bd5",
                "brand",
                "3a7bd5x"
            ]
        );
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

    #[test]
    fn scss_names_stay_unique_after_the_digit_prefix() {
        let c = |t: &str, rgb: (u8, u8, u8)| PaletteColour {
            title: t.to_owned(),
            colour: Rgba8::rgb(rgb.0, rgb.1, rgb.2),
        };
        let text = palette_text(
            &[c("", (0, 255, 0)), c("Colour 00ff00", (0x11, 0x22, 0x33))],
            PaletteCopy::Scss,
        );
        assert_eq!(text, "$colour-00ff00: #00ff00;\n$colour-00ff00-2: #112233;");
    }

    #[test]
    fn the_hue_never_reads_360() {
        assert_eq!(
            words(Rgba8::rgb(255, 0, 1)),
            "rgb(255, 0, 1) · hsl(0, 100%, 50%)"
        );
    }

    #[test]
    fn escape_leaves_the_other_quote_alone() {
        assert_eq!(escape("a'b\"c\\d", '"'), "a'b\\\"c\\\\d");
        assert_eq!(escape("a'b\"c", '\''), "a\\'b\"c");
    }

    #[test]
    fn a_huge_palette_keeps_the_picture_small() {
        assert_eq!(png_size(64), (512, 512));
        for count in [65, 1000, 10_000, 50_000, 1_000_000] {
            let (w, h) = png_size(count);
            assert!(w <= 2100 && h <= 2100, "{count}: {w}x{h}");
            let (cols, cell, rows) = png_layout(count);
            assert!(cols * rows >= count && cell >= 1, "{count}");
        }
    }

    #[test]
    fn a_big_palette_png_has_every_colour_in_its_square() {
        let colours: Vec<PaletteColour> = (0..100u8)
            .map(|i| PaletteColour {
                title: String::new(),
                colour: Rgba8::rgb(i, 255 - i, 7),
            })
            .collect();
        let (cols, cell, _) = png_layout(colours.len());
        assert_eq!((cols, cell), (10, 64));
        let bytes = palette_png(&colours).expect("png");
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes.as_slice()))
            .read_info()
            .expect("info");
        let mut buf = vec![0; reader.output_buffer_size().expect("size")];
        let frame = reader.next_frame(&mut buf).expect("frame");
        assert_eq!((frame.width as usize, frame.height as usize), (640, 640));
        for (i, c) in colours.iter().enumerate() {
            let (x, y) = ((i % cols) * cell + 1, (i / cols) * cell + 1);
            let at = (y * 640 + x) * 4;
            assert_eq!(
                &buf[at..at + 4],
                &[c.colour.r, c.colour.g, c.colour.b, 255],
                "{i}"
            );
        }
    }

    #[test]
    fn file_stems_are_names_windows_accepts() {
        assert_eq!(file_stem("Brand colours"), "Brand colours");
        assert_eq!(file_stem("UI/Brand"), "UI-Brand");
        assert_eq!(file_stem("Q1: blues"), "Q1- blues");
        assert_eq!(file_stem("a|b?"), "a-b-");
        assert_eq!(file_stem("Colours. "), "Colours");
        assert_eq!(file_stem("   "), "palette");
        assert_eq!(file_stem("///"), "palette");
        assert_eq!(file_stem(""), "palette");
        // Windows reads these as devices, with or without an extension, in any letter case.
        assert_eq!(file_stem("CON"), "CON-");
        assert_eq!(file_stem("nul"), "nul-");
        assert_eq!(file_stem("Com1"), "Com1-");
        assert_eq!(file_stem("LPT9.old"), "LPT9-.old");
        assert_eq!(file_stem("AUX .x"), "AUX -.x");
        assert_eq!(file_stem("Console"), "Console");
        // A name of any length is cut to 100 characters, and what the cut leaves at the end is trimmed.
        assert_eq!(file_stem(&"é".repeat(300)), "é".repeat(100));
        assert_eq!(file_stem(&format!("{} b", "a".repeat(99))), "a".repeat(99));
    }
}
