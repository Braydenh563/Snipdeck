# claude/roam-b-editor-edges, claude/roam-b-editor-sensitive
Done: PR 280 (merged): Tab with a selection, Esc and the find bar, untitled template names, the "made from items" line; audit 7 D3, D4/F7-1, F7-6, I7-1; blind test 7 M11.
Done on claude/roam-b-editor-sensitive (joined into PR 287, no PR of its own): M19; imported sensitive pictures and files stay sensitive, with their own help text and a masked preview; unreadable drafts are left alone.
Next, both low, tests first:
- `editor_ctl.rs` `blank`: also drop the picture in `slot.attachment` (`preview`); it stays in memory while the library is locked. The unlock already takes `attachment` from the stored item again.
- An imported sensitive picture whose file cannot be read after an unlock: the warning speaks of "the text" and says saving replaces it for good. For a picture Save writes only the fields, so it needs its own line (`editor_ctl.rs`, `form_texts.slint`; six languages). Start from claude/hub3-train-4, where `Unparked` is a struct.
Left alone: a tenth unsaved new item keeps no draft and nothing says so.
Blocked: nothing.
