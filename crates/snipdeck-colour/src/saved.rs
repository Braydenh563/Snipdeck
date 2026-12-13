//! Text stored when a colour is saved as a snippet.

use std::fmt::Write as _;

use crate::format::{Format, format};
use crate::model::Rgba8;
use crate::names::nearest_name;
use crate::parse::parse;

/// The text a saved colour item holds: `format(c, f)` when `parse` gives `c` back exactly (every
/// format but `Name`, which is exact only for a keyword), else hex.
pub fn saved_text(c: Rgba8, f: Format) -> String {
    let text = format(c, f);
    if parse(&text) == Ok(c) {
        text
    } else {
        c.to_hex()
    }
}

/// The default item title: the CSS keyword when `c` is opaque and exactly a keyword, else the hex
/// and the nearest keyword (`#3a7bd5 ≈ steelblue`), so search finds a saved colour by either.
pub fn title_for(c: Rgba8) -> String {
    let n = nearest_name(c);
    if n.exact && c.a == 255 {
        n.name.to_owned()
    } else {
        format!("{} ≈ {}", c.to_hex(), n.name)
    }
}

fn slug(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            out.extend(ch.to_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_owned()
}

/// One unique, lower-case name per `(title, colour text)` pair, in order: the slug of the title
/// (letters and digits, other runs become `-`; the colour's own hex digits are dropped from the
/// front when the title goes on after them, so `#3a7bd5 ≈ steelblue` is `steelblue`), else the
/// colour's hex digits (`3a7bd5`), else `colour`; a repeated name gets `-2`, `-3`, and so on.
pub(crate) fn unique_names(items: &[(&str, &str)]) -> Vec<String> {
    let mut used: Vec<String> = Vec::new();
    for (title, value) in items {
        let hex = parse(value.trim())
            .ok()
            .map(|c| c.to_hex().trim_start_matches('#').to_owned());
        let mut base = slug(title);
        if let Some(rest) = hex
            .as_deref()
            .and_then(|hex| base.strip_prefix(hex))
            .and_then(|rest| rest.strip_prefix('-'))
            .filter(|rest| !rest.is_empty())
        {
            base = rest.to_owned();
        }
        if base.is_empty() {
            base = hex.unwrap_or_default();
        }
        if base.is_empty() {
            "colour".clone_into(&mut base);
        }
        let mut name = base.clone();
        let mut n = 2;
        while used.contains(&name) {
            name = format!("{base}-{n}");
            n += 1;
        }
        used.push(name);
    }
    used
}

/// `:root {` custom properties `}` for `(title, stored text)` pairs in order, named by
/// `unique_names`.
pub fn css_variables(items: &[(&str, &str)]) -> String {
    let mut out = String::from(":root {\n");
    for (name, (_, value)) in unique_names(items).iter().zip(items) {
        let _ = writeln!(out, "  --{name}: {};", value.trim());
    }
    out.push('}');
    out
}
