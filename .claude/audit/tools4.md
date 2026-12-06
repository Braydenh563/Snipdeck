# Audit 4: tools
Snapshot c7e8365d. In progress (draft written early; see the final version below when complete).

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| H4 / tools 1 | Icons and Characters break into hundreds of sections | fixed | `symbols_panel.rs:351-372` buckets by group in a BTreeMap; test `each_group_is_one_section_even_when_the_data_is_not_sorted_by_group` (`symbols_panel.rs:537`) |
| tools 5 | Ctrl+V turns a plain number or hex word into a colour | fixed | `snipdeck-colour/src/parse.rs:505` uses `parse_live` for the whole-text case |

## New findings
### tools 1. [medium] Ten of the 17 character group names are English in every language
- Where: `crates/snipdeck-symbols/src/catalog.rs:618-632`, `crates/snipdeck-symbols/data/names-*.tsv.z` (`t:` rows), `crates/snipdeck-app/src/symbols_binding.rs:568`
- Evidence: measured from the data: the `t:` rows hold the 7 new groups (Runes, Accented letters, Cyrillic, Braille, Games, Zodiac, Music) but not Punctuation, Arrows (only lower-case `arrows`, the icon category), Maths, Currency, Letters and numbers, Super and subscripts, Technical, Box drawing, Shapes, Symbols.

(more to come)
