# Audit 4: tools
Snapshot c7e8365d. Method: read the diff 9168f077..c7e8365d for the Symbols and Colours code, then in full
`snipdeck-symbols/src/fancy.rs`, `snipdeck-app/src/styles_editor.rs`, `symbols_binding.rs`, the Styles parts of
`symbols_panel.rs` and `ui/symbols.slint`, `snipdeck-core/src/text_tools.rs:130-305`, `controller/colour_ctl.rs:325-560`
and the eyedropper effects in `main.rs`. The data files were inflated and measured with read-only Python
(groups, duplicates, name coverage per language, Japanese readings, the cmap of the bundled symbols font).
`scripts/i18n.py check --strict` and `scripts/symbols.py --check` ran clean. No cargo, no running app: every UI
claim is read from source; nothing was seen on Windows.

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| H4 / tools 1 | Icons and Characters break into hundreds of sections | fixed | `symbols_panel.rs:351-372` buckets by group (BTreeMap) before making sections; test `each_group_is_one_section_even_when_the_data_is_not_sorted_by_group` at `symbols_panel.rs:537` |
| M23 / tools 2 | Eyedropper hides only Main and Panel | open | `main.rs:1054-1055` still has only `HideMainForEyedropper` / `RestoreMainAfterEyedropper` (plus the Panel hide); `windows/eyedrop.rs:823-835` still waits on every process window. Unverified on Windows |
| M24 / tools 3 | Most character, kaomoji and icon names are English in every language | open (wider) | measured: 512 of 3,817 characters have a name in each of de/es/fr/ja/pt/zh (was 511 of 2,705: the 1,112 added runes, accented letters, Cyrillic, Braille, cards have none); 190 of 653 kaomoji have a translated first tag; `label_of` now asks `Catalog::term` (`symbols_binding.rs:586-592`) but only 71 terms exist |
| tools 4 | Generated Japanese readings wrong for compounds | fixed | `scripts/symbols.py:473-492` reads with pykakasi; measured in `names-ja.tsv.z`: 笑顔 27 of 28 rows `えがお`, 0 `しょうがん`; 矢印 36 `やじるし`, 0 `しいん`; 怒り 8 of 8; 笑う 6 of 6. A few readings are still off (上付き3 gives `うえづけき3`) |
| tools 5 | Ctrl+V turns a plain number or hex word into a colour | fixed | `snipdeck-colour/src/parse.rs:505` uses `parse_live` for the whole text; test added in `tests/audit_tools.rs` |
| tools 6 | Format menu shows "Copy" and "Copy only" with no target | fixed | `ui/colours.slint:1847` `hidden: ColourState.target == ""` |
| tools 7 | Colour sliders: text as value, no PageUp/PageDown | fixed | `ui/colours.slint:688-692` numeric `accessible-value`, words in the description; `:705-706` and `:817-818` PageUp/PageDown |
| tools 8 | Focused group button outside the strip not scrolled into view | fixed | `ui/symbols.slint:533-541` scrolls the strip when a chip becomes current |
| tools 9 | Key names in the eyedropper "keys in use" toast are English | fixed | `wording.rs:506-524` words each `KeyName` through the UI texts |
| tools 10 (info) | 166 symbols appear twice (emoji and character) | open (info) | measured: 167 character rows are also an emoji sequence; no duplicate inside characters (0) or kaomoji (0) |

Tally: 7 fixed, 3 open (M23, M24, info 10), 0 partly, 0 regressed.

## New findings

### tools 1. [medium] Ten of the 17 character group names stay English in every language, beside seven translated ones
- Where: `crates/snipdeck-symbols/src/catalog.rs:32-50,618-632`; `data/symbols/i18n.tsv` (74 lines; has `Runes`, `Accented letters`, ... only); `crates/snipdeck-app/src/symbols_binding.rs:568`
- Scenario: a German, French, Spanish, Portuguese, Japanese or Chinese user opens Symbols, Characters. The section headers and the group strip read PUNCTUATION, ARROWS, MATHS, CURRENCY, LETTERS AND NUMBERS, SUPER AND SUBSCRIPTS, TECHNICAL, BOX DRAWING, SHAPES, SYMBOLS in English, then RUNEN, AKZENTBUCHSTABEN, KYRILLISCH, BLINDENSCHRIFT, SPIELE, TIERKREIS, MUSIK in their language. The same English names are the screen-reader labels of the strip buttons.
- Evidence: `group_name` looks the English name up in the language's `t:` terms and falls back to English. Measured in all six `names-*.tsv.z`: the terms hold the 7 groups added with math and runes, but none of the first 10 (`arrows` exists only in lower case, the icon category; the lookup is case-sensitive and asks for `Arrows`). The 18 icon categories and 10 kaomoji groups are all present.
- Why tests miss it: `audit_symbols.rs:59` checks one new group (Runes) in German; `:99` only checks that group 0 is not empty in English. `symbols.py --check` counts terms, not which groups have one.
- Fix direction: add the 10 rows to `data/symbols/i18n.tsv` and regenerate; add a test that every name of `CHARACTER_GROUPS`, `KAOMOJI_GROUPS` and every icon category differs from English (or is listed as same-on-purpose) in each shipped language.

### tools 2. [medium] Applying a style rewrites characters the style does not own: fullwidth punctuation, ideographic spaces, circled numbers, maths letters
- Where: `crates/snipdeck-symbols/src/fancy.rs:181-207,213-224`; `crates/snipdeck-app/src/styles_editor.rs:65-81`
- Scenario: a Japanese or Chinese user types `你好，Tom！` or `①　こんにちは（Hello）` in the Styles editor and clicks Bold. Besides the Latin letters, `，` `！` `（` `）` become ASCII `,` `!` `(` `)`, the ideographic space U+3000 becomes a plain space, and `①` becomes `𝟏`. In maths text, Italic turns `x ∈ ℝ` into `𝑥 ∈ 𝑅`, and Bold turns the Planck constant `ℎ` into `𝐡`. IPA letters (`ɪ ʀ ɴ ʏ ʟ ɢ ʜ ʙ`) and `ǫ` are read as "small caps" and become `i r n y l g h b q`. With no selection the whole text is rewritten.
- Evidence: `fancy_range` first runs `plain()` over the range "so re-styling converts instead of stacking". `plain_map` is every styled form of every ASCII character for all 13 styles, so it holds the whole Fullwidth block U+FF01-FF5E, U+3000, the circled digits, the Letterlike holes (ℂ ℍ ℕ ℙ ℚ ℝ ℤ ℎ ...) and the small-caps look-alikes (real IPA letters, U+01EB). These are ordinary characters of Japanese, Chinese, maths and phonetic text, not only output of this tool. Undo brings the text back, so nothing is lost for good; the change is silent.
- Why tests miss it: `tests/fancy.rs:62-67` checks the ASCII round trip and that `héllo — 日本` stays; no test has fullwidth punctuation, U+3000, a circled digit or a Letterlike symbol in the input.
- Fix direction: when a style is applied, map back only what a restyle needs: letters and digits of the styles' own ranges (Mathematical Alphanumerics, enclosed letters, fullwidth letters and digits), not fullwidth punctuation, U+3000, the Letterlike symbols or the small-caps set unless the range is wholly made by this tool; keep the full map for the Plain row only (or drop the space and punctuation there too).

### tools 3. [medium] Styled text has no glyphs in the bundled fonts for 10 of the 13 styles, small caps and most of fullwidth; drawing depends on a fallback the design notes call unreliable
- Where: `crates/snipdeck-ui/ui/symbols.slint:758-766` (style row, `Fonts.symbols`), `:870` (preview), the editor field (Plex); `crates/snipdeck-ui/fonts/noto/SnipdeckSymbols-Regular.ttf`; `DESIGN.md:147-149`; `scripts/symbols_font.py`
- Scenario: on Windows the user types `Hello` on the Styles tab. If the renderer does not fall back per character, the rows Bold, Italic, Bold italic, Script, Bold script, Fraktur, Bold fraktur, Double-struck, Sans-serif, Monospace and Small caps show blanks or boxes, and so does the editor after a style is applied (the pasted result is still right).
- Evidence: measured from the font's cmap: Mathematical Alphanumeric Symbols U+1D400-1D7FF 0 of 1,024 present; small caps 24 of 26 missing (only `ǫ` and `x` present); fullwidth U+FF01-FF5E 14 of 94 present; circled letters and digits and the Letterlike holes are all present. `DESIGN.md:147-149` says the font was bundled "because the renderer falls back per script, not per character, and would leave lone symbols blank", and `scripts/test_symbols.py:209-213` says of Phonetic Extensions (the small caps) "no default font is known to cover them". The font was built to hold "every glyph of those catalogues" (characters and kaomoji: confirmed, only the 14 spaces with stand-ins are absent); the Styles output was added later and is not a catalogue. The only screenshots (`.claude/audit/fancy-text-ui/`) predate the editor and show symbol samples, not converted letters.
- Why tests miss it: `test_every_character_is_in_a_bundled_font_or_a_windows_10_block` covers the catalogues only; nothing renders a style row.
- Fix direction: add the ranges `fancy()` can produce to `symbols_font.py` (Noto Sans Math has the maths alphanumerics; Noto Sans has the small caps and Latin Extended-D; Noto Sans JP the fullwidth forms), use `Fonts.symbols` for the Styles editor field too, and add a script test that every output code point of `fancy()` is in the font. Until then the owner should look at the Styles tab on Windows. Unverified on Windows: Segoe UI Symbol and Cambria Math do hold these blocks, so it may draw.

### tools 4. [low] Japanese readings come from pykakasi's dictionary, and UnicodeData and Unihan are used, with no line in the notices
- Where: `scripts/symbols.py:473-492,818-821`; `scripts/requirements-symbols.txt:2`; `THIRD_PARTY_NOTICES.md:7-14`
- Scenario: the shipped `names-ja.tsv.z` holds kana readings produced by pykakasi 2.3.0 (GPL-3.0-or-later, with its bundled dictionary data); character names come from `UnicodeData.txt` and pinyin from Unihan. The notices name only `emoji-test.txt` and CLDR under the Unicode licence and do not mention pykakasi (grep for `pykakasi`, `UnicodeData`, `Unihan` in the notices: no hit).
- Evidence: as above; `manifest.json` lists `unicode-data` and `unihan` as sources.
- Why tests miss it: `--check` compares the licence texts it knows; it has no entry for these sources.
- Fix direction: one line each: UnicodeData and Unihan under the existing Unicode License v3 section; pykakasi (and its dictionary credit) as the source of the Japanese readings. The app is GPL-3.0-only, so this is credit, not a conflict; the owner may want to confirm the dictionary's terms.

## Dropped candidates
- Fancy-text tables wrong or missing code points: checked every base and hole against Unicode (bold, italic with ℎ, script, fraktur, double-struck holes, sans, mono, circled with ⓪, fullwidth, small caps): all correct; ASCII round trip holds for all 13 styles.
- Panic in `StylesEditor` on a stale or mid-character selection: every path clamps to the text and to character edges (`styles_editor.rs:160-175`); `fancy_range` moves out to edges.
- Find with a regular expression that matches empty text loops: `find_all` drops empty matches (`text_tools.rs:194`); an invalid or oversized pattern counts as invalid.
- A deleted home colours list swallows saves: `find_home_list_id` plus test `a_deleted_home_list_is_made_again_on_the_next_save` (`controller/tests/colours.rs:236`).
- Blank glyphs in the Characters and Kaomoji grids: every code point of both catalogues is in the bundled font except the 14 spaces, which draw a stand-in.
- Duplicate or unassigned characters in the new data: 0 duplicates, 0 unassigned (against Unicode 15.1 tables; the 18.0-only points could not be checked here).
- New Styles and find-bar strings untranslated or plural-wrong: all present in de, ja, zh-Hans (spot check) and `i18n.py check --strict` is clean.
- Styles text shared with the search query of the other kinds (a long text becomes "No symbols match"): by design of the one field; cosmetic.
- Find bar second Enter, editor text wiped on leaving the tab, 14 styled copies per caret move: reported by others.

## Not verified
- Anything in a running app or on Windows: glyph fallback for styled text (finding 3), the eyedropper wait (M23), how Narrator reads the sliders and the style rows.
- Whether a click on a style row keeps the field's selection (the field comment at `components/text_field.slint:89` says the caret stays while unfocused); not run.
- Colour parsing and conversion beyond the one changed line in `extract`: unchanged since audit 3, not re-read.
- Palette rename/reorder/export/import: in flight (PR for palettes gaps), not audited.
- Correctness of translated names and of pykakasi readings beyond the four words measured.
