# Audit 5: tools
Snapshot dfa50fd7. Method: read the diff c7e8365d..dfa50fd7 for the Symbols and Colours code, then in full
`snipdeck-symbols/src/fancy.rs`, `formatted.rs`, `tests/styles_glyphs.rs`, `snipdeck-app/src/styles_editor.rs:1-215`,
`symbols_panel.rs:240-285`, `controller/symbol_ctl.rs:120-215`, `controller/palette_ctl.rs`, `snipdeck-colour/src/palette.rs:1-330`,
`palette_grid.rs`, `contrast.rs:1-110`, `saved.rs`, `scheme.rs`, `model.rs:150-352`, `format.rs:60-170`,
`ui/components/contrast-grid.slint`, `snipdeck-ui/src/fonts.rs:45-82`, the Styles parts of `ui/symbols.slint` and
`binding.rs:1335-1450`, `wording.rs:880-930`, `panel.rs:831-871`. The data files were inflated and measured with
read-only Python. `python3 scripts/symbols.py --check` printed `symbols --check: ok`; `scripts/i18n.py check --strict`
exited 0. No cargo, no running app: every UI claim is read from source; nothing was seen on Windows. The bundled
Styles font could not be opened here (no fontTools): its coverage is taken from the Rust test that holds it.

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| M13 / tools4 1 | Ten of 17 character group names English in every language | fixed | measured: all six `names-*.tsv.z` now hold `t:Punctuation`, `t:Arrows`, `t:Maths`, `t:Currency`, `t:Letters and numbers`, `t:Super and subscripts`, `t:Technical`, `t:Box drawing`, `t:Shapes`, `t:Symbols` (81 terms each, was 71); test `every_character_group_is_named_in_every_language` at `crates/snipdeck-symbols/tests/audit_symbols.rs:200-213` |
| M14 / tools4 2 | Applying a style rewrites characters it does not own | partly | fixed for fullwidth punctuation and U+3000 in text with no fullwidth letter or digit (`fancy.rs:181-203,229-234`, test `tests/fancy.rs:134-161`). Still open for: circled digits, Letterlike symbols, IPA small-caps look-alikes, and all fullwidth punctuation as soon as the text has one fullwidth letter or digit; and it now reaches the Formatted rows' paste. See tools 1 below |
| M15 / tools4 3 | Styled text has no glyphs in the bundled fonts | fixed (unverified on Windows) | `crates/snipdeck-ui/fonts/noto/SnipdeckStyles-Regular.ttf` (109,704 bytes) built by `scripts/symbols_font.py --styles` (`:58-61,89-113`); the style rows and the preview name it outright (`ui/symbols.slint:827,938`, `theme.slint:59-61`); it is registered first in every script's fallback list for the editor field (`snipdeck-ui/src/fonts.rs:57-82`); `tests/styles_glyphs.rs:19-43` holds it to every character each of the 13 styles makes from printable ASCII (and `:46-71` to nothing more); notices entry at `THIRD_PARTY_NOTICES.md:250-260` (Noto Sans Math, OFL), `DESIGN.md:150-153`. The editor field itself is Plex plus the fallback: one look on Windows is still owed |
| M17 (M23) | Eyedropper hides only Main and Panel | fixed (unverified on Windows) | `crates/snipdeck-app/src/main.rs:1115,1137-1152` hides Main, Settings and Help (those visible) and `:1155-` brings back the ones it hid |
| M18 (M24) | Most character, kaomoji and icon names English in every language | open (re-verified) | measured: 512 `c:` name rows in each of de and ja for 3,817 characters, as at audit 4 |
| tools4 4 | No notice line for pykakasi, UnicodeData, Unihan | fixed | `THIRD_PARTY_NOTICES.md:8-9` |
| tools4 10 (info) | Symbols listed as emoji and as character | open (info) | not re-counted by sequence; 61 character rows share their bare code point key with an emoji row |

Tally: 4 fixed, 1 partly (M14), 2 open (M18, info 10), 0 regressed.

## New findings

### tools 1. [medium] Styles and Formatted rows still rewrite ordinary characters: fullwidth digits and punctuation in Japanese text, circled numbers, maths letters, IPA (rest of M14, now also in what is pasted)
- Where: `crates/snipdeck-symbols/src/fancy.rs:181-203` (`plain_maps`), `:229-234` (`unstyle`); `crates/snipdeck-app/src/styles_editor.rs:75-77` (`format_text`); `crates/snipdeck-app/src/symbols_panel.rs:256,275-279`; `crates/snipdeck-app/src/binding.rs:1431-1435`
- Scenario (a): a Japanese user types `２０２４年１月，東京！` (fullwidth digits are everyday Japanese typing) on Styles and clicks "Format: bold" to paste it into Word. Word receives `2024年1月,東京!` in bold: the digits are ASCII, and because the text has a fullwidth digit, `，` and `！` and any U+3000 become ASCII too. The same happens to the 13 style rows' previews and to a click on Bold.
- Scenario (b): `x ∈ ℝ` or `①②③ Step` with "Format: italic" or any style: `ℝ` is pasted as `R`, `ℎ` as `h`, `①` as `1`; IPA `ɪ ʀ ɴ ʏ ʟ ɢ ʜ ʙ` and `ǫ` become ASCII letters. The Formatted rows are advertised as "the same letters, formatted" (`formatted.rs:3-4`).
- Evidence: the `letters` map of `plain_maps` keeps every styled form whose source is ASCII alphanumeric, so it holds the circled digits and letters, the Letterlike holes, the small-caps set (real IPA letters) and fullwidth letters and digits. `unstyle` switches to the full map (punctuation and U+3000 too) when the range has any of U+FF10-FF19, FF21-FF3A, FF41-FF5A; its comment says those are "only made by the Fullwidth style", which is not so for Japanese text. `format_text()` is `unstyle(preview)` and is what `use_formatted_text` writes as text, HTML and RTF. Nothing is lost in the editor (the text there is unchanged by a Formatted row; a style click has Undo), but the paste is silently different from what was typed.
- Second look: the row does show the rewritten text as its preview, and the tests pin the choice for the no-fullwidth-letter case only (`tests/fancy.rs:134-161`); no test has a fullwidth digit, a circled digit, `ℝ` or an IPA letter in the input. No decision in `.claude/now.md` covers these characters. Stays medium (wrong output in an everyday Japanese case; not data loss).
- Why tests miss it: every input of `tests/fancy.rs` and `styles_editor.rs` tests is ASCII, CJK ideographs, or fullwidth punctuation without fullwidth letters.
- Fix for the class: the editor must know what it made, not guess from the characters. (1) Formatted rows: stop unstyling the user's text; in `StylesEditor::format_text` return the preview with only what the editor itself styled taken back. Simplest whole fix: keep, beside `text`, the byte ranges the editor has written with a style (updated in `apply`, cleared by `typed`, saved with Undo), and have `unstyle`/`fancy_range` map back only inside those ranges; outside them a character is the user's and stays. (2) If range tracking is too much for 1.0.0: narrow the `letters` map to the Mathematical Alphanumeric block U+1D400-1D7FF only (nothing else types those), and drop circled, Letterlike, small-caps and fullwidth from the automatic fold (keep them in `plain()` for the explicit Plain row); delete the `fullwidth_letters` switch. Tests: `unstyle("２０２４年，東京！")`, `unstyle("x ∈ ℝ")`, `unstyle("①")`, `unstyle("ɪ")` are unchanged; `format_text` of each equals the input; Bold then Italic of `Hello` still gives italic only.
- Effort: M (range tracking) or S (narrow map).

### tools 2. [low] The Styles font is the first fallback of every script, so fullwidth forms, U+3000 and circled digits in any Plex-drawn text come from it, not from the CJK font beside them
- Where: `crates/snipdeck-ui/src/fonts.rs:57-82`; `scripts/symbols_font.py:58-61,113`
- Scenario: an English-language user (Plex is the UI font, `theme.slint:53`) has Japanese or Chinese items. In titles, previews and editors the kanji come from the system CJK fallback, but `，` `！` `（` `：`, fullwidth digits and letters, the ideographic space and `①` are now drawn from Snipdeck Styles (Noto Sans JP outlines): a different weight and, for Chinese, Japanese punctuation placement (centred `！` `：` instead of lower left). Users whose UI language is ja or zh-Hans are not affected (their primary font has these glyphs).
- Evidence: `register_styles_fallback` puts the font first for every `Script`; the font holds U+FF01-FF5E and U+3000 by design. Read from source; unverified on Windows.
- Why tests miss it: no rendering test; `styles_glyphs.rs` checks coverage only.
- Fix: register the Styles font first only for Latin and Common (as `DESIGN.md:153` says it is), and append it last for the other scripts; or leave the fullwidth forms and U+3000 out of the fallback by building two faces (rows-only face with them, fallback face without). Add a unit test on the fallback order per script if fontique lets it be read back. Effort: S.

### tools 3. [low] Contrast grid and Colours ratios use a decimal point in every language while the legend beside them uses a comma
- Where: `crates/snipdeck-colour/src/contrast.rs:63-66` (`ratio_text`); `crates/snipdeck-app/src/wording.rs:905-910`; `lang/de/.../snipdeck-ui.po:161` ("AA: 4,5 oder mehr"), `:158` ("AAA groß 4,5"); the same in fr
- Scenario: a German or French user opens a palette's Contrast grid: the cells read `4.47` and the legend under them reads `4,5`; a screen reader says "4.47 zu 1".
- Why tests miss it: ratio text is tested in English only.
- Fix: one function in `wording.rs` that swaps the `.` of `ratio_text` for the language's decimal mark (a `@tr("."`-style text or a per-language const), used by the grid cells, the `speak` text and `binding/colours.rs:158`; colour codes (`rgb()`, `oklch()`) keep the point, they are code. Test: German grid cell reads `4,47`. Effort: S.

### tools 4. [low] A translucent palette colour enters the contrast grid as a different, opaque colour with no word about it; the text export pairs two differently rounded alphas
- Where: `crates/snipdeck-colour/src/palette_grid.rs:66-85`; `crates/snipdeck-app/src/wording.rs:906-909`; `crates/snipdeck-colour/src/palette.rs:262-277` (`words`)
- Scenario: a palette holds `#11223380`. The grid lays it over white and shows and speaks it as `#8890a0`-like hex, which is in no row of the list; the note lines (heading, legend, "first 6 of N") do not say translucent colours are shown over white. In the `.txt` export and the row subtitle the same colour reads `rgba(17, 34, 51, 0.498) · hsla(210, 50%, 13%, 0.5)` for alpha 127: `words` rounds alpha itself instead of using `format::alpha`.
- Why tests miss it: grid tests use opaque colours; `words` is tested at alpha 128 only.
- Fix: in `palette_grid_words` add a note line when any of the first six colours has alpha below 255 ("Translucent colours are shown over white.", six languages) and speak the list's own hex; in `words` call `crate::format::format(c, Format::Hsl)` rounded once or at least `format::alpha(c.a)` so both halves agree (replace, do not layer). Tests for alpha 127 and a translucent grid. Effort: S.

### tools 5. [info] Code names made from the default colour title carry the hex and the keyword
- Where: `crates/snipdeck-colour/src/saved.rs:23-30,32-43,48-68`
- A colour saved with its default title `#3a7bd5 ≈ steelblue` exports as `--3a7bd5-steelblue`, `$colour-3a7bd5-steelblue`, `"3a7bd5-steelblue"`. Valid in every format; the name says the value twice. If wanted: in `unique_names`, when the slug starts with the colour's own hex digits, drop them (`steelblue`, then `steelblue-2`). Effort: S.

## Checked and sound (no finding)
- Style tables: bases and holes unchanged since audit 4 (all correct); `SMALL_CAPS` has 26 entries; a style never panics on non-ASCII, combining marks, emoji/ZWJ, RTL or CJK (per-`char` map, everything else passes through); ranges move out to character edges (`fancy.rs:240-251`, `styles_editor.rs:199-213`); blank text gives no rows (`symbols_panel.rs:250`) and a blank Formatted text writes nothing (`symbol_ctl.rs:177`).
- Formatted rows: plain text is always on the clipboard beside HTML and RTF (`symbol_ctl.rs:182`), so a plain-text Target gets the letters; RTF writes non-ASCII as signed UTF-16 `\uN?` under `\uc1` (surrogate pairs for emoji), drops ASCII controls, folds CRLF to one `\par`.
- Sensitive: palette items skip Sensitive items (`panel.rs:840,865`); the Styles text is never logged (no log call in `symbols_binding.rs`, `styles_editor.rs`, `symbol_ctl.rs`, `palette_ctl.rs`), is not remembered in symbol recents (`symbol_ctl.rs:149-153`), and lives in memory only.
- Colour maths: OKLab matrices are Ottosson's; gamut mapping keeps L and h and bisects chroma; WCAG marks are compared unrounded and the ratio text is truncated, so 4.499 never shows as a pass (`contrast.rs:53-66`, `palette_grid.rs:27-40`); foreground alpha is composited before the ratio.
- Export syntax: names are slugs of Unicode letters and digits and `-`, never empty, unique (`saved.rs:32-68`); CSS `--name` is valid with a leading digit and non-ASCII; SCSS prefixes a leading ASCII digit and re-checks uniqueness (`palette.rs:92-113`); JSON and Tailwind keys are quoted and escaped; `{}` and `:root {\n}` for an empty palette; GPL folds line breaks in names, drops alpha as documented; PNG stays within about 2048 px a side. All numbers are written by Rust formatting: no locale decimal comma can enter code output.
- `choose_palette` index arithmetic cannot underflow (`palette_ctl.rs:86-100`: the two earlier returns cover every smaller index).
- i18n: the new Styles, Formatted and palette strings are translated in all six `.po` files (spot checks: "Format: strike", "Clear text", "Contrast grid", the three style notes).

## Dropped candidates
- Group names lower-case in es/fr/pt (`puntuación`): section headers are upper-cased (`symbols_binding.rs:495`) and the earlier seven groups were already lower-case there; consistent per language.
- `ratio_text` showing `4.50` for a failing ratio: needs a ratio within 1e-11 below 4.5; not reachable from 8-bit colours in practice.
- U+0332/0333/0335/0336 removed from the user's text: deliberate (`.claude/now.md:9`).
- Trailing space before a line break collapsing in the HTML fragment: invisible.
- Styles text kept in memory across Panel close: by decision (blind 4, M5; `symbols_binding.rs` open step).
- Division by `n` in the grid layout with no colours: no cell is instantiated when `cells` is empty.

## Not verified / what a Windows run must check
- Styles tab on Windows: the 13 rows and the preview draw every style (M15), and the editor field (Plex plus fallback) draws styled letters after a style click, also beside Cyrillic or Japanese text.
- tools 2: how fullwidth punctuation and `①` look inside Japanese and Chinese item text with the English UI.
- Formatted rows pasted into Word, OneNote, Outlook and Notepad: format applied in the app's own font; emoji and CJK survive the RTF path.
- Eyedropper with Settings and Help open (M17 fix) and with the Panel pinned.
- The Styles font's U+3000 advance and metrics (font not opened here).
- Icons scroll (#165), palette discoverability (#183), the Shades menu flow and the palette menu's keyboard path: not read this round for lack of time.
- Colour parsing (`parse.rs`): unchanged since audit 3, not re-read.

## Files read
`crates/snipdeck-symbols/src/{fancy,formatted}.rs`, `tests/{styles_glyphs,fancy(grep),formatted(grep),audit_symbols:198-213}.rs`, `data/*.z` (measured);
`crates/snipdeck-colour/src/{palette,palette_grid,contrast,saved,scheme}.rs`, `model.rs:150-352`, `format.rs:60-170`;
`crates/snipdeck-app/src/{styles_editor.rs:1-215, symbols_panel.rs:240-285, symbols_binding.rs:262-300,560-612, binding.rs:1335-1450, wording.rs:880-930, panel.rs:831-871, main.rs:1115-1160}`, `controller/{palette_ctl.rs, symbol_ctl.rs:120-215}`;
`crates/snipdeck-ui/src/fonts.rs:30-82`, `ui/theme.slint:52-62`, `ui/symbols.slint:805-850` and its diff, `ui/components/contrast-grid.slint`, `ui/menu_texts.slint:95-108`;
`scripts/symbols_font.py` (grep), `scripts/symbols.py --check` (run), `THIRD_PARTY_NOTICES.md:8-9,250-260`, `DESIGN.md:143-156`, six `.po` files (grep).
