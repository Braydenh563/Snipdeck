# symbols-extras (branch claude/symbols-extras off the base)

## Done
- `snipdeck_symbols::fancy` + `FancyStyle` (13 styles), tests/fancy.rs (9 pass).

## Next (not started)
- (1) converter UI: Panel + Main Symbols row, click a style to copy/paste; 6 locales via scripts/glossary.json; goldens crops to .claude/audit/symbols-extras/, not blessed.
- (2) new Characters groups: accented Latin, Cyrillic, chess, cards, dice, zodiac, Braille, music (scripts/symbols.py CHAR_RANGES + groups; Symbols font coverage via scripts/symbols_font.py and tests/glyphs.rs; needs pykakasi + network for the generator).
- (3) kaomoji 346 -> ~1,000 (original text only) and text emoticons, data/symbols/kaomoji.tsv.


## Update: kaomoji
- Done: kaomoji 346 -> ~655 (hub asked for quality over count: curated ~300 generated combinations + ~100 classic emoticons), kaomoji.tsv.z budget raised to 20 KB (script + spec). Manifest patched by hand (generator without --art drops the art block; generator also rewrites THIRD_PARTY_NOTICES badly: revert it).
- Next: new Characters groups, converter UI.

## Update: characters
- Done: new Characters groups (Accented letters, Cyrillic, Braille, Games [chess, dice, cards], Zodiac, Music), 6 translations in i18n.tsv, font regenerated (scripts/symbols_font.py needs fonttools), data regenerated (manifest patched by hand again; revert THIRD_PARTY_NOTICES). snipdeck-symbols tests pass.
- Unchecked: snipdeck-app/ui tests that count character groups (app symbol tests were still compiling), group-strip layout with 17 groups, goldens.
- Next: converter UI (new Styles view in Symbols tab, 6 locales).
