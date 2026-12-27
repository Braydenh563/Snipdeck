# Audit 5: recent (pass A)
Snapshot dfa50fd7. Scope: the merges of 2026-12-09 to 2026-12-13 (#180 to #194). Method: read from source only (no cargo, no app run; every UI statement is "read from source", every Windows statement "unverified on Windows"). Read `pr195.diff` first; nothing below is fixed by it. Read per-PR diffs (`git diff <merge>^1 <merge>`) for #189, #193 and the stat of the others, then the resulting code in the snapshot: `crates/snipdeck-shell/src/*`, `snipdeck-platform/src/explorer_menu.rs`, the #189 part of `handover.rs`, `snipdeck-app/src/explorer_save.rs`, `controller/create_ctl.rs:300-420`, `capture.rs:117-290`, `snipdeck-store/src/items.rs:510-530`, `snipdeck-store/src/trash.rs` (whole), `controller/main_ctl/boards.rs` and `editors.rs` (board delete), `moment_format.rs:1-235`, every `RenderContext::new` site, `paste_next.rs`, `controller/use_ctl.rs:660-730, 796-1046, 1150-1232`, `settings_binding.rs:1835-1880`, `quick-add.slint:55-85`, `find-bar.slint`, the find parts of `editors.slint` and `symbols.slint`, `packaging/inno/snipdeck.iss` registry section. `python3 scripts/i18n.py check --strict` in the snapshot: exit 0; a Python read of the six `.po` files: 2023 entries each, 0 empty, 0 fuzzy, the only msgstr equal to msgid are format-only strings (`{} - Snipdeck`, the colour example, `PNG, {} × {}, {}`).

## Earlier findings
| id | title | status | evidence |
|---|---|---|---|
| H2 / recent 1 | Find: second Enter replaces the match with a line break | fixed | `crates/snipdeck-ui/ui/editors.slint:960-967, 1382` (`find-armed`: Enter on the placed selection steps); Styles: `ui/symbols.slint:348-349` |
| M1 / recent-b 2 | Quick box Sensitive saved plain first | fixed | `controller/use_ctl.rs:682-689` `ensure_key(true)` before `capture_as(.., sensitive, ..)` at `:699`; nothing stored when the key cannot open |
| M2 / recent-b 1 | Quick box text lost when an editor is open | fixed | `ui/components/quick-add.slint:65-72` resets only when `keep-ticks` did not move |
| recent-b 3 | Quick box cleared before the save is known | fixed (same mechanism) | `quick-add.slint:76-84`; the host side of `keep-ticks` on a failed save was not re-read |
| M6 / recent 2 | Reset stores defaults but does not apply them | fixed | `settings_binding.rs:1840, 1855-1880` `apply_section_to_host` (hotkeys with conflicts, text size, taskbar button); unverified on Windows |
| M7 / recent 3 | Reset wipes app lists with no Undo | fixed | `settings_binding.rs:1844-1850` `toast_undo` -> `undo_settings_reset` restores the section |
| recent 4 | Styles text thrown away on leaving the tab | fixed | `symbols_binding.rs:60-71` `opened` clears only `query` |
| recent 5 | Styles editor rebuilds 14 copies per caret move | open (low) | `ui/symbols.slint:342-343` still calls `selection-changed` on every caret and anchor change; no cap or delay found in `symbols_binding.rs` |
| recent 10 | Panel click settings skip Recent rows | fixed | `ui/panel.slint:2968-2969` `route-clicks: true` on the Recent row |
| recent 13 | `held_after_release` waits on the caller's thread | open (low, unverified on Windows) | `snipdeck-platform/src/pipeline.rs:347, 368`, `snipdeck-app/src/selection.rs:75` |
| recent 17 | `paste_create` / `submit_fill` test-only | open (low) | `controller/create_ctl.rs:72`, `use_ctl.rs:492`: no non-test caller by grep |
| recent-b 4 | "New tag…" with several rows tags one | open (low) | `controller/panel_select.rs:582-586` still clears `menu_targets` and returns one `EditItemTag(id)`; whether the row is now hidden for a multi-selection was not read |
| recent-b 5 | Tab replaces a one-line selection (info) | not re-checked | pinned by a test in audit 4 |
| recent 14, 18, 20 | cursor fill, docs drift, leftovers | not re-checked | outside the time box |

Tally: 8 fixed, 4 open (all low), 4 not re-checked, 0 regressed.

## New findings

### recent 1. [medium] Explorer "Save to Snipdeck": a secret-looking file is stored unencrypted when no library key exists yet, and a locked library leaves half a batch saved with no Undo and a stale list
- Where: `crates/snipdeck-app/src/controller/create_ctl.rs:322-372` (`explorer_save`), `crates/snipdeck-app/src/capture.rs:232-266`, `crates/snipdeck-store/src/items.rs:523-527`.
- Scenario A (plain at rest): a new install (or one with Recent history off) where no Sensitive item was ever made, so no key ring exists. The user right-clicks `.env` or `id_rsa` and picks Save to Snipdeck. `looks_secret` turns Sensitive on, but `explorer_save` never calls `ensure_key`. In `insert_item`, `encrypt = item.sensitive && key.is_some()` is false and the "never plain" guard only fires when a ring exists, so the content blob is written in plain text with the Sensitive flag. It stays plain until the next start (`unlock_library` migrates plain sensitive items, `controller/editor_ctl.rs:302-313`), or forever on a machine with no key protection.
- Scenario B (half a batch): a master password is set and the library is locked. The user selects `notes.txt` and `secrets.env`. The loop runs last file first; a secret that is not the last file fails with `EncryptionLocked` after the later files were inserted: line 357-360 shows the "failed" toast and returns. The items already made stay, with no history step (no Undo), and `library_changed()` is not called, so the Panel and Main do not show them until something else refreshes.
- Why tests miss it: `explorer_save` tests run with an unlocked key and one outcome per batch; no test saves a secret with no ring, or a mixed batch on a locked library.
- Fix for the class (every capture path that can set Sensitive must open the key first, as `quick_add` does at `use_ctl.rs:686`): in `explorer_save`, before the loop, if any `Loaded::Text` has `looks_secret(text).is_some()` call `self.ensure_key(true)`; on error drop those files from `loaded` and count them in `skipped` (toast "some were skipped"), storing nothing of them. Put the whole loop in one `atomically` batch, or on `Err` fall through to `finish_create` with what was made so the step and refresh always happen. Better still, move the guard into the store: `insert_item` returns `EncryptionLocked` (or a new `NoKey`) whenever `item.sensitive && key.is_none()`, ring or not, and callers create the ring. Tests: secret file with no ring ends encrypted (`has_plain_sensitive() == false`); mixed batch on a locked library saves the plain file with an Undo step and reports one skipped.
- Second look: `capture_as` -> `capture_with` has no key handling; the only `ensure_key` callers are the editor, Recent, quick add and start-up (grep). Recent's first kept copy makes the ring (`recent_ctl.rs:139`), so scenario A needs a fresh install before the first copy, Recent off, or private mode; that keeps it medium, not high. Effort S.

### recent 2. [medium] Paste stack: a marked item that is deleted (or cannot be pasted) blocks the stack for good
- Where: `crates/snipdeck-app/src/controller/use_ctl.rs:894-943` (`paste_next`), `:1042, :1223` (the only `queue.used` calls), `crates/snipdeck-app/src/paste_next.rs:46-76`.
- Scenario: mark three items, then delete the second (or trash its list or board, now one click with #193), or paste the first and delete the second. Paste next pastes item 1, then every further press offers item 2 again: `begin_use` fails, `queue.used` is never called, the position never moves, item 3 is never reached and "All pasted" never comes. Once running, unmarking is refused (`toggle_stack_mark`, "stack running"), so the only way out is End stack, which drops the rest. The bar still counts the dead item.
- Evidence: nothing removes ids from `self.stack` except `toggle_stack_mark` and `end_stack` (grep `self.stack`); `PasteQueue::peek` documents "a paste that did not happen is offered again".
- Why tests miss it: `tests/capture_stack.rs` and `paste_next.rs` tests keep every marked item alive.
- Fix for the class (ids held outside the store must be pruned when the library changes): in `library_changed` (or at the top of `paste_next` and `stack_view`) drop stack ids for which `store.item(id)` is not a live item, shifting `queue` position by the number removed before it; end the stack when it becomes empty. In `paste_next`, when the offered stack item no longer exists, skip to the next instead of retrying. Test: mark a, b, c; trash b; three presses paste a, c, then Finished. Effort S.
- Second look: a failed paste that is retried is right for a transient failure (no target); the bug is only the permanent case. No data loss, one click to recover, so medium at most.

### recent 3. [low] Explorer save started while Snipdeck is not running opens the Panel
- Where: `crates/snipdeck-app/src/main.rs:388-392, 689-693`, `crates/snipdeck-app/src/cli.rs:121-123`.
- The decision in `.claude/now.md` says "no window shown", and the user guide says the entries work whether or not Snipdeck runs. A cold start with `--save-files` computes `start_hidden` only from `--hidden` and the startup task, so the app starts as a normal launch (Panel shown if that is the start setting) and then saves. With the classic verb Explorer starts one process per file, so the first becomes the instance and the rest hand over. Unverified on Windows.
- Fix: treat `Some(Request::Save(_))` as `start_hidden` in `run`; test in `cli.rs`/main start-up tests. Effort S.

### recent 4. [low] Portable and development copies write the HKCU verbs and nothing removes them when the folder is deleted
- Where: `crates/snipdeck-app/src/platform.rs:709-745`, `crates/snipdeck-app/src/main.rs:394-397`, `packaging/inno/snipdeck.iss:153-155`.
- Setup's uninstall removes the two keys; the portable zip has no uninstaller, so deleting the folder leaves "Save to Snipdeck" entries that point at a missing exe (Explorer shows an error on click). Writing them is a recorded decision (now.md, explorer-menu item 4); the leftover is not addressed. Two copies (Setup plus portable, or a dev build) each rewrite the verbs to themselves at every start. Unverified on Windows.
- Fix: default `explorer_menu` to off when the build is portable (the same test `sync_autostart` uses for a moved portable folder), or say in the portable README and user guide to turn the switch off before deleting the folder; skip the sync for `--demo` runs. Effort S.

### recent 5. [low] Board delete now always takes its lists and items to the Trash; the Trash's retention then deletes them for good
- Where: `crates/snipdeck-app/src/controller/main_ctl/boards.rs:198-218`, `crates/snipdeck-store/src/trash.rs:135-170`.
- Before #193 the dialog offered "move the lists to another board". Now one confirm sends everything to the Trash and `purge` removes board, lists, items and blobs after `trash_days`. The Undo toast and Restore both work (read: `restore_reporting` revives the board; children were never marked). This is the owner's decision; noted because the confirm text must say how many lists and items go and that the Trash empties after N days. The dialog text in `board_manager.slint` was not read. Check in a blind test.

### recent 6. [low] The home board is "the oldest live board", so an import or merge that brings an older board changes which board is protected
- Where: `crates/snipdeck-store/src/trash.rs:56-65`, `controller/main_ctl/boards.rs:121-127`.
- After importing a library whose boards carry earlier `created_at` values, "My Snippets" becomes deletable and an imported board is marked "(default)". Both ends agree (same ordering key), so nothing breaks. Fix only if the owner wants a fixed home: store the home board id in `meta` at creation. Effort M. Not re-checked: whether import keeps the source `created_at`.

### recent 7. [info] Stack bar "next:" shows only the item title
- `controller/use_ctl.rs:805-811` uses `item.title`; an untitled item gives "next: " followed by nothing (read from source; whether `title` is filled from the first line at insert was not checked). No Sensitive content can leak here: the preview is not used. Fix: fall back to `item.preview` (already masked for Sensitive items).

## Checked and clean (the special-attention list)
- Panics across `extern "system"` in `snipdeck-shell` beyond PR #195: after the PR every `IExplorerCommand` and `IClassFactory` method, and `DllGetClassObject`, is inside `guarded`. `DllCanUnloadNow` returns a constant. `app_exe` and `paths_of` have no `unwrap`, index or slice that can fail (`buffer[..len]` is filtered to `0 < len < buffer.len()`). Left uncovered: the `Release`/`QueryInterface` glue that `#[implement]` generates (no user code runs there). `panic = "unwind"` must stay for this crate (PR #195 says so). Unverified on Windows.
- Explorer hand-over: paths must be absolute drive paths, no UNC, no `\\?\`, no control or reserved characters (`handover.rs` `parse_save_path`); save flags must be first and alone; the DLL filters with the same parser; files are only read, regular files only, 2 MiB cap, read with `take(cap + 1)`. The verb command quotes `%1`; an exe path with a quote is refused (`explorer_menu.rs:109-113`).
- Registry: values under `HKCU\Software\Classes\*\shell\Snipdeck.Save*` only; Setup uninstall deletes both keys and `Software\Snipdeck` (`snipdeck.iss:152-155`). Removal with the setting off at start-up is PR #195.
- Date and time format: production renders go through two sites only, `usecase.rs:645-648` and `fill.rs:306-309`, both with the setting (`use_ctl.rs:356, 1201`); `MomentFormats::default()` appears only in test code. Hand-edited values are repaired (`MomentFormat::sanitize`). The Help window's examples (`template_help.rs:35`) use a fixed sample and the default locale by design.
- Trash and restore of a board: the store refuses the last board and the home board; the controller and both editors refuse the same (`boards.rs:206`, `editors.rs:160-180, 473`); Undo is one `Change::Trash` step.
- i18n: strict check passes; all six catalogues complete (see method).

## Dropped candidates
- Sensitive text shown in the stack bar: title only (finding 7).
- Joined Explorer batches overflowing the mailbox: `save_payload` re-fits and counts the rest in `left_out`; `read_save` caps at 20 paths.
- `paths[..fits]` / `sendable[..fits]` out of range: `fitting` never returns more than the slice length.
- Restoring an item whose board is in the Trash leaves it hidden: `restore_reporting` revives the list and the board too.
- Date format not applied to text expansion or the Picker: they use the same `UseRequest` built at `use_ctl.rs:1186-1202`.
- Explorer save bypasses the single-instance check or runs the registry sync twice: `platform::connect` returns before `sync_explorer_menu` for a second instance (`main.rs:331-334, 394`).

## Not verified / what a Windows run must check
- Nothing was built or run. On Windows: Save to Snipdeck on a `.env` file on a fresh profile (is the blob encrypted?), a mixed selection with the library locked, a cold start from the menu (does the Panel open?), 16 or more files, the Store build's top-level entry and its `GetState` hiding with the switch off, uninstall leaving no `Snipdeck.Save*` key, portable folder deleted.
- Not read in the time box: #194 hints and tour (`hints.rs`, `hint_ctl.rs`, `hint-bar.slint`, focus order and names), #187 quick capture and selection capture (`shortcuts.rs`, default `Ctrl+Alt+C` conflicts), #186 security clarity (tray, panel lock button), #188 main window fixes, #192 long-text timing, #190 `formatted.rs` and the Styles/Formatted rows, #183 palette strip, #180 repaint, #181 clipboard changes (`windows/clipboard.rs`, `pipeline.rs`), the Settings UI of the date format (custom pattern errors, locale month names, `%p` in ja and zh-Hans), `board_manager.slint` confirm text, the Trash rows for boards and lists.

## Files read
See Method. All paths are relative to the snapshot root.
