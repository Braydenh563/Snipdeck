# Tools audit 3 (snapshot 9168f077)

Colour tool, eyedropper (app and UI side), symbols and emoji picker, their data files and font coverage.

## Scope and method (files read, what was not verified)

Read from the snapshot only (line ranges, not whole files unless small):

- `crates/snipdeck-colour/src/`: `format.rs`, `parse.rs`, `scheme.rs`, `contrast.rs`, `saved.rs`, `code.rs` (formats list).
- `crates/snipdeck-app/src/controller/`: `colour_ctl.rs`, `eyedrop_ctl.rs`, `symbol_ctl.rs`, `panel_ctl.rs` (settings saver); `binding/colours.rs`; `symbols_panel.rs`; `symbols_binding.rs`; `main.rs:1020-1055`; `accent.rs:101-210`.
- `crates/snipdeck-ui/ui/colours.slint` (ranges 237-475, 541-566, 668-760, 959-1009, 1800-1815 and a grep of every string and accessible property); `symbols.slint` (226-600 and a grep of the rest); `panel.slint` (shortcut and name-row lines only).
- `crates/snipdeck-symbols/src/`: `catalog.rs`, `search.rs`, `fold.rs`; skim of `recents.rs`, `blank.rs`.
- `crates/snipdeck-platform/src/eyedrop.rs` (constants, frame, zoom) and `windows/eyedrop.rs` (capture, own-window wait, HDR, keys): read, not run.
- Data, with python on the snapshot files (`.z` = raw deflate): `emoji.tsv.z`, `kaomoji.tsv.z`, `icons.bin.z`, `characters.tsv.z`, `tones.tsv.z`, `names-*.tsv.z`, `manifest.json`; the cmap of `fonts/noto/SnipdeckSymbols-Regular.ttf` with a small parser (fontTools is not installed).
- `python3 scripts/i18n.py check --strict` in the snapshot: exit 0.
- Open branches: `git diff --stat 9168f077 origin/claude/<b>` for dropdowns, template-help, boards-manage, boards-drag, ci-split over every file named below. Only dropdowns touches one of them (`colours.slint`, two `y: 0px` lines, unrelated). edge-polish is an older tree (per the other auditors) and fixes nothing here. claude/perf-lag and claude/symbols-math-runes are not on the remote: could not check; symbols-math-runes may be relevant to finding 1.

Not verified: nothing was built or run (no cargo). Every statement about what the user sees (section headers, strip, focus ring, scrolling) is derived from the code and the data, not measured in a running app. All eyedropper behaviour on Windows (capture, cloaking wait, HDR, hotkeys) is read only. Mark positioning of the combining marks used in kaomoji in the subset font is unverified.

## Earlier findings: status

| id / title | status | evidence |
|---|---|---|
| TOOLS-1 alpha dropped in HSB, CMYK, Name | fixed | `format.rs`: `hsba(...)`, `cmyk(... / a)`; `copy_text` gives None for a non-exact Name |
| TOOLS-2 alpha two decimals | fixed | `format.rs` `alpha()` prints the shortest text that parses back |
| TOOLS-3 HSL/HSB/CMYK whole numbers | fixed (one decimal by decision, `docs/SPEC.md:262-274`) | `format.rs` `shortest()` |
| TOOLS-4 OKLCH round trip | fixed | same `shortest()` loop |
| TOOLS-5, 6, 7 schemes (hue clip, tints invert, greys) | fixed | `scheme.rs`: HSL rotation, `LIGHT_END`/`DARK_END`, `has_hue` |
| TOOLS-8 words and numbers parsed live | fixed for typing; open for paste, see finding 5 | `parse.rs` `parse_live`; `extract` still calls `parse` |
| TOOLS-9 formats not parsed | fixed | `parse.rs`: hwb, lab, lch, oklab, color(), 0x, FromArgb, UIColor |
| TOOLS-10 pasted code rejected | fixed | `parse.rs:503 extract` |
| TOOLS-11 full-width input | fixed | `parse.rs` NFKC `fold` |
| TOOLS-12 Name row pastes a near name | fixed | `binding/colours.rs` `use_nearest_name`; toast per SPEC |
| TOOLS-13 contrast ignores alpha | fixed | `contrast.rs` `composite`, `contrast_over`, `needs_backdrop` |
| TOOLS-14 swap, pick for other, nearest pass | fixed | `colour_ctl.rs:183 swap_contrast`; eyedrop for other; APCA |
| TOOLS-15 ratio text | fixed | `colours.slint:959-1009` thresholds named |
| TOOLS-16 Saved strip shows oldest 24 | fixed | `colour_ctl.rs` `read_saved_colours`: `.rev().take(SAVED_STRIP)` |
| TOOLS-17 duplicate saves | fixed | `saved_colour_in`, AlreadySaved toast |
| TOOLS-18 no delete or edit of a saved swatch | fixed | `delete_saved_colour`, `edit_saved_colour` |
| TOOLS-19 click meaning differs | fixed | ChipGrid and FormatList take Enter and Space; hint at `colours.slint:106` |
| TOOLS-20 settings write per keystroke | fixed | `set_colour_live` / `settle_colour`, debounced saver (`panel_ctl.rs:38`) |
| TOOLS-21 "Paste or copy" label | partly open, finding 6 | `colours.slint:1809-1810` |
| TOOLS-22 alpha field disappears | fixed | alpha channel always listed (tests in `colours_panel.rs`) |
| TOOLS-23 chip captions elide | fixed | captions use `chip.hex` |
| TOOLS-24 Ctrl+V, previous colour | fixed | `panel.slint:1371-1377`; `restore_previous_colour` |
| TOOLS-25 slider accessibility | partly open, finding 7 | `colours.slint` TrackSlider |
| TOOLS-26 HDR toast replaces copied | fixed | one toast `EyedropHdrCopied` |
| TOOLS-27 Failed reason dropped | fixed | `eyedrop_ctl.rs` traces and shows `EyedropRefused` |
| TOOLS-28 own windows in the frozen frame | partly open, finding 2 | Main is hidden now; other windows are not |
| TOOLS-29 saved colour untitled | fixed | `saved.rs:23 title_for`: `#3a7bd5 ≈ steelblue` |
| TOOLS-30 accent contrast 3:1 | fixed | `accent.rs:101-210` requires 4.5, 3.0 only as last fallback |
| TOOLS-31 copy formats | fixed; Tailwind and custom editor deferred in SPEC | `code.rs` `ExtraFormat::ALL` |
| TOOLS-32 loupe readout always hex | fixed | readout closure in the default format |
| TOOLS-33 window title English | fixed | `colours.slint:112` `@tr("Eyedropper, {}")` |
| TOOLS-34 frame covers the picked cell | fixed | `eyedrop.rs:259 ZOOMS = [8,12,16,24]`, `pick_frame` around the block, test at 2399 |
| TOOLS-35, 36, 37 zoom keys, averaged sample, hint bar | fixed (unverified on Windows) | Plus/Minus/Aperture keys, hint fade |
| TOOLS-38 pixels held twice | fixed | `DibPixels` reads the DIB |
| TOOLS-39 loupe text size | fixed | `text_scale` passed in |
| TOOLS-40 silent end | fixed | `Ended(reason)` toast |
| TOOLS-41 one failed monitor fails all | fixed | `Shot::uncaptured`, `guarded` callbacks |
| TOOLS-42 HDR detection | addressed, unverified | `GET_ADVANCED_COLOR_INFO_2` |
| TOOLS-43 settle time | addressed, unverified | cloak wait, 800 ms cap |
| TOOLS-44 no symbol characters | fixed | 2,705 characters in 10 groups; but see finding 1 |
| TOOLS-45 emoji without art dropped | fixed | 1,923 emoji, Flags 270 |
| TOOLS-46 skin tones | fixed (grid stays yellow by decision) | 332 bases, menu `Tone(0..=5)` |
| TOOLS-47 kaomoji and icon names English | partly open, finding 3 | measured below |
| TOOLS-48, 50, 51, 52 folding, short CJK, dakuten, tolerance | fixed | `fold.rs`, `search.rs` |
| TOOLS-49 readings not searchable | fixed; quality issue, finding 4 | kana and pinyin keywords in `names-ja`, `names-zh` |
| TOOLS-53 odd keyword hits | fixed | `pizza` no longer on the mushroom; `100` only on hundred points |
| TOOLS-54 arrows with a query | fixed | `symbols.slint:351-386` `gridscope` |
| TOOLS-55 strip and links mouse-only | fixed; focus scrolling see finding 8 | FocusScope on each strip button |
| TOOLS-56 shared kaomoji names | fixed | label "tag, n of m" (`symbols_binding.rs:321`) |
| TOOLS-57 kaomoji glyph coverage | fixed statically | 0 of the kaomoji and character code points missing from the symbols font |
| TOOLS-58 standalone tool window | deferred by decision | `docs/SPEC.md:272` |
| TOOLS-59 icon PNG size and ink | fixed | `PngSize`, `PngInk` in `symbol_ctl.rs` |
| TOOLS-60 All view ordering | fixed | `kinds_by_use` |
| TOOLS-61 first search builds names | fixed in effect | `display_name` loads the language when the tab draws; `Catalog::prepare` itself has no caller outside a test |
| TOOLS-62 SPEC drift | fixed | `docs/SPEC.md:69`, `:266` |
| TOOLS-63 emoji art size, preview | fixed | `emoji72.bin`; preview at `symbols.slint:556` |
| final2 #1 group strip gap | fixed | strip is `for grow in root.groups` (`symbols.slint:301`) |

## New and still-open findings, most severe first

### 1. high: Icons and Characters tabs break into hundreds of sections because the data is not ordered by group
`crates/snipdeck-app/src/symbols_panel.rs:311-339`, `crates/snipdeck-symbols/src/catalog.rs:359-384`, `crates/snipdeck-app/src/symbols_binding.rs:186-194`, data `crates/snipdeck-symbols/data/icons.bin.z`, `characters.tsv.z`

- **Scenario:** Open Symbols, choose the Icons tab with an empty search. Expected: 18 category sections. The code gives a new header each time the category changes from one icon to the next, and the icon file is alphabetical by name. Result: about 676 headers for 1,512 icons, most with one to three icons under them ("MATH & FINANCE" acorn, "COMMUNICATION" address-book and one more, "MAPS & TRAVEL" ...). The group strip is built from the header rows, so it gets about 676 buttons with the 18 names repeated. A strip button jumps to the last run of its category, not the first, because each run overwrites `grid.groups[g]`. The Characters tab has the same fault on a smaller scale: 47 sections for 10 groups (the curated block at the start of the file mixes groups).
- **Evidence:** `browse()` comment: "One section per group, in catalog order (the catalog is sorted by group)"; it flushes a section whenever `symbol.group != current`. `Catalog::build` pushes icons in file order and numbers a category by first appearance; no sort exists in `catalog.rs`, `symbols_panel.rs` or `symbols_binding.rs`. Measured with python on the snapshot data: icons 1,512 rows, 18 categories, 676 runs (first runs: math & finance 1, communication 2, maps & travel 7, media 1, system & devices 1, games 1, design 12, brands 1); characters 2,705 rows, 10 groups, 47 runs. Emoji (9 runs for 9 groups) and kaomoji (10 for 10) are correct. `rebuild` makes one strip entry per row with `group >= 0`, with no dedupe.
- **Why tests miss it:** `icons_are_grouped_by_category` only checks that the first row is an `IconCategory` title and the item count; `characters_are_the_fifth_tab...` and `every_kind_has_group_jump_points` check `groups.len()` and that at least 2 (or 5) slots are set. No test compares the number of header rows with the number of distinct groups.
- **Fix direction:** Bucket by group in `browse()` (stable, keeping file order inside a group) instead of relying on file order, or sort the kind's range by group at catalog build; add a test: header rows == distinct groups for every kind, and strip entries unique.
- **Open branches:** none of dropdowns, template-help, boards-manage, boards-drag, ci-split touches these files or the data; edge-polish older tree. symbols-math-runes is not on the remote, could not check.
- **Verified by:** two passes: the code path read again end to end (data load, `browse`, `rows_of`, strip), and the run counts recomputed from the snapshot files in a second script. Not seen in a running app.

### 2. medium: the eyedropper hides only Main and the Panel; any other Snipdeck window stays in the frozen frame and costs the full 800 ms wait
`crates/snipdeck-app/src/main.rs:1028-1037`, `crates/snipdeck-app/src/controller/eyedrop_ctl.rs` (effects `[HidePanel, HideMainForEyedropper]`), `crates/snipdeck-platform/src/windows/eyedrop.rs:823-835`

- **Scenario:** Settings, Help, an item or list editor, the tag manager or a toast is open; the user starts the eyedropper (hotkey or the Pick button). That window is not hidden. `wait_for_own_windows` waits until every window of the process is hidden, cloaked or minimised, so it runs to its 800 ms limit, then the shot is taken with the window in it: the pixels behind it cannot be picked. A toast shown just before the pick (for example the "copied" toast of the previous pick) has the same effect.
- **Evidence:** only `hide_main_for_eyedropper` and the Panel hide exist; no effect for the other top-level windows (SettingsPage, HelpWindow, editors, TagManager, ToastWindow, Picker, Onboarding, TemplateFill, Unlock). The wait loop tests all process windows.
- **Why tests miss it:** controller tests assert the two effects; the platform wait is Windows-only and not run in CI.
- **Fix direction:** one effect that hides every visible Snipdeck window and restores the same set afterwards (replace the Main-only flag with a list), or exclude the overlay's own process windows from the shot with `WDA_EXCLUDEFROMCAPTURE`.
- **Open branches:** none touches these files.
- **Verified by:** second read of `main.rs` effect handling and of the wait loop. Unverified on Windows.

### 3. medium: most characters, kaomoji and icons have English names and labels in every language (rest of TOOLS-47)
`crates/snipdeck-symbols/data/names-*.tsv.z`, `crates/snipdeck-app/src/symbols_binding.rs:373-388`

- **Scenario:** A German or Japanese user opens Characters: 2,194 of 2,705 characters show an English name in the name row and to a screen reader, and are found only by English words. The label of a kaomoji is its first English tag and the label of an icon its English file name, whatever the language (`label_of` ignores `lang` for both).
- **Evidence:** measured: 511 of 2,705 characters have a translated name in each of de, es, fr, ja, pt, zh; 71 of 341 kaomoji names and 2 of 1,512 icon names match a translated term (categories and many tags are translated, so search by tag works in part). `label_of`: `Kind::Kaomoji => sym.keywords.first()`, `Kind::Icon => sym.name.replace('-', " ")`.
- **Why tests miss it:** the names tests check emoji coverage (all 1,923 named in six languages) and that term rows exist, not coverage per kind.
- **Fix direction:** take character names from CLDR annotations where they exist (arrows, maths and currency are covered there); for kaomoji use the translated tag in `label_of`; state the icon names as English-only in the SPEC if that is the decision.
- **Open branches:** none touches the data or the binding.
- **Verified by:** counts recomputed per language in a second run; `label_of` read.

### 4. low: many generated Japanese readings are wrong, so typing the real reading finds nothing
`crates/snipdeck-symbols/data/names-ja.tsv.z` (made by `scripts/symbols.py`)

- **Scenario:** A Japanese user types `えがお` (笑顔) or `やじるし` (矢印) before converting. The stored readings are per-character on-readings: 笑顔 = `しょうがん`, 矢印 = `しいん`, 怒り = `いかるり`, 笑う = `わらうう`, にっこり笑う猫 = `にっこりしょううびょう`. No hit until the text is converted to kanji.
- **Evidence:** measured in the keyword column: 笑顔 on 28 rows, correct reading 0, wrong reading 27; 矢印 67 rows, correct 0, wrong 36; 怒り 8 and 0; 笑う 6 and 0. Single-kanji words are right (女 67 of 68, 人 23 of 23, 花 12 of 12).
- **Why tests miss it:** `audit_symbols.rs` checks that a kana query finds something (`ねこ`), not that readings are correct.
- **Fix direction:** generate readings with a dictionary-based reader (word level, with okurigana) or take them from CLDR's kana annotations; drop readings of compounds that cannot be verified.
- **Open branches:** none touches the data or the script.
- **Verified by:** two measurements (rows listed, then counted per word).

### 5. low: Ctrl+V in the Colours tab turns an ordinary number or word on the clipboard into a colour
`crates/snipdeck-colour/src/parse.rs:503-507`, `crates/snipdeck-app/src/controller/colour_ctl.rs:159-174`

- **Scenario:** The clipboard holds `2024`, `255`, an order number `123456`, or a word of hex letters (`bad`, `face`, `decade`). The user presses Ctrl+V on the Colours tab. `extract` first tries the lenient `parse` on the whole text, which reads bare 3, 4, 6 and 8 digit runs as hex, so the current colour changes (to `#22002244` for `2024`) with no "no colour on the clipboard" toast. Typing the same text is already refused by `parse_live` (TOOLS-8); paste is not.
- **Evidence:** `extract`: `if let Ok(c) = parse(text) { return ... }`; `paste_colour` sets the colour from it.
- **Why tests miss it:** the extract tests cover code fragments and keywords, not plain numbers and words.
- **Fix direction:** use `parse_live` rules for the whole-text case in `extract` (bare hex only at 6 or 8 digits and not all decimal digits), keeping `#` forms and keywords.
- **Open branches:** none touches these files.
- **Verified by:** second read of `parse` and `parse_live` branches. Not run. The previous colour can be restored, so no data is lost.

### 6. low: with no paste target the format menu shows "Copy" and "Copy only", which do the same (rest of TOOLS-21)
`crates/snipdeck-ui/ui/colours.slint:1809-1810`

- **Scenario:** Open the Panel with no target window (from the tray), right-click a format row: two entries with the same effect.
- **Evidence:** `{ text: target != "" ? @tr("Paste into {}", target) : @tr("Copy") }, { text: @tr("Copy only") }`.
- **Why tests miss it:** no test of the menu model without a target.
- **Fix direction:** leave out the second entry when `target == ""`.
- **Open branches:** dropdowns changes two unrelated lines of this file; not fixed.
- **Verified by:** second read of the menu block.

### 7. low: colour sliders give a screen reader text, not a number, and have no large step (rest of TOOLS-25)
`crates/snipdeck-ui/ui/colours.slint` (TrackSlider, lines 237-330)

- **Scenario:** With Narrator on a hue slider: minimum, maximum and step are numeric, but `accessible-value` is the formatted text ("210 degrees"), so the UIA RangeValue has no usable number. PageUp and PageDown do nothing; the large step is Shift+arrow only, which no screen-reader user will guess.
- **Evidence:** `accessible-value: root.value-text` beside `accessible-value-minimum/maximum/step`; key handler has arrows, Shift+arrow, Home, End.
- **Why tests miss it:** accessibility properties are not asserted.
- **Fix direction:** `accessible-value` = the number; add PageUp/PageDown = 10 steps.
- **Open branches:** not fixed in any.
- **Verified by:** second read. How Narrator announces it is unverified.

### 8. low: a focused group button outside the visible part of the strip is not scrolled into view
`crates/snipdeck-ui/ui/symbols.slint:289-340`

- **Scenario:** Kaomoji, Icons or Characters tab at the default Panel width: the named group buttons are wider than the strip, which scrolls sideways. Tab moves focus to a button beyond the right edge; the Flickable does not follow, so the focus ring is not visible (WCAG 2.2 2.4.11). Each button is also its own Tab stop (10 to 18 between the kind tabs and the grid); there is no arrow-key movement inside the strip.
- **Evidence:** the `Flickable` has no `viewport-x` binding and the `FocusScope` of a button has no focus-change handler.
- **Why tests miss it:** no UI test drives focus through the strip.
- **Fix direction:** on focus set `viewport-x` so the button is inside; make the strip one Tab stop with Left and Right.
- **Open branches:** not fixed in any.
- **Verified by:** second read of the strip block. Unverified in a running app; finding 1 makes the strip far longer than intended on Icons.

### 9. low: key names in the "keys are in use" eyedropper toast are English in every language
`crates/snipdeck-app/src/controller/eyedrop_ctl.rs:196-209`

- **Scenario:** Another program holds a key the eyedropper registers; the translated toast lists "Esc, Enter, Space, Left, Right, Up, Down" in English in German, Japanese and Chinese.
- **Evidence:** `key_label` returns `&'static str` literals that are joined into `EyedropKeysBusy`.
- **Why tests miss it:** `i18n.py check` scans `@tr` and the message catalogue, not Rust literals.
- **Fix direction:** key names from the catalogue (the app already has translated key names for shortcuts).
- **Open branches:** not fixed in any.
- **Verified by:** second read.

### 10. info: 166 symbols appear twice in All and in search (as emoji and as character)
`crates/snipdeck-symbols/data/characters.tsv.z`, `emoji.tsv.z`

- **Scenario:** Search `copyright` or `heart`: ©, ®, ♥, ↔ and others show once with emoji art and once as a text character. Probably intended (text or emoji presentation), but nothing in the cell says which is which besides the art.
- **Evidence:** 166 code points are in both files (measured).
- **Why tests miss it:** duplicate ids are checked per kind only.
- **Fix direction:** decide and record in the SPEC; if kept, add "text" to the character's label.
- **Open branches:** none.
- **Verified by:** one measurement and a look at the ids; a design question, not a defect.

## Dropped after second look

- Panics in `parse.rs` (hex slicing, `extract` byte ranges): guarded by ASCII checks, advances by char length.
- Index errors in `search.rs` `within_one`, `fuzzy`, `code_point`: none.
- `eyedrop_for_other` left set after a cancelled run: cleared on Cancelled, Ended and Failed.
- Settings written on every keystroke of the contrast field: debounced by the saver.
- HSL and HSB one decimal: decided in the SPEC.
- Panel returns to the Colours tab after a cancel: tested as intended.
- `Catalog::prepare` has no caller: the names load when the tab first draws through `display_name`, so the first keystroke does not pay.
- Contrast ratio text uses "." in every locale: matches WCAG notation.
- Context menu from the keyboard opens at a fixed offset in the grid, not at the selected cell: cosmetic.
- 14 blank characters: `blank_label` stand-ins exist (recent3 lists it as clean).

## Clean areas (checked, nothing found)

- Colour maths: format round trips, alpha in every format, schemes at the ends of the range, contrast with alpha and APCA.
- Saved colours: order, dedupe, delete, edit, titles; previous-colour restore.
- Eyedropper controller: outcome handling, toasts, HDR note, keys-not-registered note; loupe zoom and frame geometry in the portable part.
- Symbols data integrity: counts match `manifest.json` (emoji 1,923, kaomoji 341, icons 1,512, characters 2,705, tone bases 332); no duplicate ids, no bad columns, no unassigned, control or lone combining characters; every tone base known with 5 variants; every emoji named in six languages.
- Font coverage: every character and every kaomoji code point is in `SnipdeckSymbols-Regular.ttf`.
- Search: compact and fuzzy matching, code-point queries, shortcodes, German and kana folding.
- Symbols grid keyboard: arrows, Home, End, Page keys, Enter, Space, Shift+Enter, menu key; cells have role, label, description and selected state.
- Icon export: PNG sizes and ink, SVG copy, save with temp file and rename, no overwrite.
- i18n catalogue: `scripts/i18n.py check --strict` passes.
