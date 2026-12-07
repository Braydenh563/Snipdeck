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
/// Letterlike Symbols, circled and fullwidth forms and small capitals, which IBM Plex Sans lacks. 107 KB.
static STYLES_FONT: &[u8] = include_bytes!("../fonts/noto/SnipdeckStyles-Regular.ttf");

/// Scripts the Styles tab's output is shaped under: the styled letters are script Common (maths, circled,
/// fullwidth punctuation) or Latin (small capitals, fullwidth letters), and the renderer picks a fallback per
/// script, never per character.
const STYLES_SCRIPTS: [[u8; 4]; 3] = [*b"Latn", *b"Zyyy", *b"Zinh"];

/// Registers the styles font on Slint's shared font collection and puts it first in the fallback list of the
/// scripts styled text is shaped under, so a styled letter Plex lacks draws from it on every machine instead of
/// from whatever system font the renderer happens to pick (or from none: invisible). Once per UI thread; call
/// it after the backend or platform exists and before the first window is shown.
pub fn register_styles_fallback() {
    use slint::fontique_011::{
        fontique::{Blob, FallbackKey, Script},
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
    for script in STYLES_SCRIPTS {
        let key = FallbackKey::new(Script::from_bytes(script), None);
        let rest: Vec<_> = collection
            .fallback_families(key.clone())
            .filter(|f| !ours.contains(f))
            .collect();
        collection.set_fallbacks(key, ours.iter().copied().chain(rest));
    }
}
