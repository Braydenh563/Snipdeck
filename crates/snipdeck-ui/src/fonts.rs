//! Which system family renders CJK text for a UI language (DESIGN.md §3, SPEC §13a).
//!
//! The Slint side takes one family name (`Fonts.cjk-family`, empty = no change). This module picks it: the host
//! passes the language setting and a check for installed families (fontique/fontconfig on the host side), and
//! sets the global to the answer. Pure, so it is tested without any font installed.

/// System families to try for `language` (a locale tag such as `ja`, `zh-Hans`, `zh_CN`, `pt-BR`), best first.
/// Empty for a language that needs none.
#[must_use]
pub fn cjk_font_candidates(language: &str) -> &'static [&'static str] {
    let tag = language.replace('_', "-").to_ascii_lowercase();
    let mut parts = tag.split('-');
    let lang = parts.next().unwrap_or("");
    let traditional = parts.any(|p| matches!(p, "hant" | "tw" | "hk" | "mo"));
    match lang {
        "ja" => &[
            "Yu Gothic UI",
            "Meiryo UI",
            "Noto Sans CJK JP",
            "IPAexGothic",
            "IPAGothic",
        ],
        "zh" if traditional => &["Microsoft JhengHei UI", "Noto Sans CJK TC", "PingFang TC"],
        "zh" => &[
            "Microsoft YaHei UI",
            "Noto Sans CJK SC",
            "PingFang SC",
            "WenQuanYi Micro Hei",
        ],
        "ko" => &["Malgun Gothic", "Noto Sans CJK KR", "Apple SD Gothic Neo"],
        _ => &[],
    }
}

/// The first of [`cjk_font_candidates`] that `installed` accepts, or an empty string (leave `Fonts.cjk-family`
/// empty: the renderer's own fallback applies).
#[must_use]
pub fn cjk_font_family(language: &str, installed: impl Fn(&str) -> bool) -> String {
    cjk_font_candidates(language)
        .iter()
        .find(|family| installed(family))
        .map(|family| (*family).to_owned())
        .unwrap_or_default()
}

/// The fallback for styled text (`scripts/symbols_font.py --styles`): Mathematical Alphanumeric Symbols,
/// Letterlike Symbols, circled and fullwidth forms and small capitals, which IBM Plex Sans lacks, plus printable
/// ASCII.
static STYLES_FONT: &[u8] = include_bytes!("../fonts/noto/SnipdeckStyles-Regular.ttf");

/// Whether the styles font goes before the system fallbacks of the script with this ISO 15924 code. Only for
/// Latin and Common: there it is the font that draws a styled letter Plex lacks. For every other script it goes
/// last, so the fullwidth forms, the ideographic space and the circled digits it also holds do not replace the
/// CJK font's own glyphs (weight, and the punctuation placement of Chinese) in Japanese or Chinese text.
fn styles_first(script: [u8; 4]) -> bool {
    matches!(&script, b"Latn" | b"Zyyy")
}

/// Registers the styles font on Slint's shared font collection: first in the fallback list of Latin and Common,
/// last in that of every other script, so a styled letter Plex lacks draws from it instead of from whatever
/// system font the renderer happens to pick (or from none: invisible). Every script gets it, not only Latin and
/// Common: parley shapes a run under the first real script of its text, so styled letters beside Cyrillic or
/// Japanese are shaped under that script and need it in that script's list.
/// (The Styles tab's rows name the font outright, `Fonts.styles`, so they never depend on this.) Once per UI
/// thread; call it after the backend or platform exists and before the first window is shown.
pub fn register_styles_fallback() {
    use slint::fontique_011::{
        fontique::{Blob, FallbackKey, Script, ScriptExt},
        shared_collection,
    };
    thread_local! {
        static DONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if DONE.with(|d| d.replace(true)) {
        return;
    }
    let mut collection = shared_collection();
    let ours: Vec<_> = collection
        .register_fonts(Blob::new(std::sync::Arc::new(STYLES_FONT)), None)
        .into_iter()
        .map(|(family, _)| family)
        .collect();
    for script in Script::all_samples().iter().map(|(script, _)| *script) {
        let key = FallbackKey::new(script, None);
        let rest: Vec<_> = collection
            .fallback_families(key)
            .filter(|f| !ours.contains(f))
            .collect();
        if styles_first(script.to_bytes()) {
            collection.set_fallbacks(key, ours.iter().copied().chain(rest));
        } else {
            collection.set_fallbacks(key, rest.into_iter().chain(ours.iter().copied()));
        }
    }
}

#[cfg(test)]
mod fallback_order_tests {
    use super::styles_first;

    #[test]
    fn the_styles_font_leads_only_for_latin_and_common() {
        assert!(styles_first(*b"Latn"));
        assert!(styles_first(*b"Zyyy"));
        for other in [*b"Hani", *b"Jpan", *b"Hans", *b"Cyrl", *b"Hira", *b"Arab"] {
            assert!(!styles_first(other), "{other:?}");
        }
    }
}
