# Security audit, 2026-12-20 (worker A2)

Scope: what audit A1 (`audit-2026-12-20-data.md`, PR #218) skipped: the master password and key
handling, `trash.rs`, `batch.rs`, `recent.rs`, the body of `import.rs`, and platform security.
Audit only: no product code was changed.

How the evidence was gathered: every finding was traced in the code at the lines given. **No
finding was reproduced by a running test.** Rows marked (agent) were found by a delegated reader;
the lead spot-checked the cited lines for A2-7, A2-8, A2-9 and A2-10 and did not re-check the rest.
Everything under `cfg(windows)` is **unverified on Windows**.

**Platform security (A2-14 to A2-18 and the platform "Sound" items) is the delegated reader's
report as received.** It arrived at this session's context ceiling and the lead did not re-check
any of its lines; treat those rows as leads to confirm, not as verified findings.

Lenses: **SEC** security, **DL** data loss, **SAFE** a safeguard a user would expect, **COPY** text
shown on failure, **PERF**.

## 1. Coverage

| Module | Checked | Lenses | Not checked, and why |
|---|---|---|---|
| store `crypto/aead.rs`, `crypto/key.rs` | whole | SEC | - |
| store `crypto/keyring.rs` | 1-441 | SEC | tests |
| store `crypto/envelope.rs` | 1-145 | SEC | tests |
| store `crypto/hello.rs` | 1-176 | SEC | tests |
| store `crypto/provider.rs`, `crypto/error.rs`, `codec.rs` | no | | time |
| store `keys.rs` | whole (doc comments skipped) | SEC DL | - |
| platform `windows/dpapi.rs`, `windows/hello.rs` | whole | SEC | runtime behaviour unverified on Windows |
| app `key_provider.rs`, `master_job.rs` (1-190) | yes | SEC | `master_job.rs` worker plumbing |
| app `master_password.rs` | rules only (58-80) | SAFE | strength meter |
| app `controller/lock_ctl.rs` | whole | SEC DL COPY | - |
| app `controller/lock_ctl/hello_ctl.rs` | 1-330 of the code lines | SEC | rest: time |
| app `controller/editor_ctl.rs` | 540-610 (parked editor) | DL SEC | rest |
| app `controller/editor_ctl/save.rs` | 371-397 (`ensure_key`) | SEC | rest |
| app `controller/main_ctl/detail.rs` | 60-125, 255-310 | SEC | rest |
| app `thumb_cache.rs`, `index_cache.rs`, `drafts.rs` | header and `sensitive` greps | SEC | bodies |
| app `settings.rs` | string and path fields listed | SEC (plain text at rest) | rest (A1) |
| app `headless.rs` | 83-105 (`--backup`) | SEC | rest |
| app `unlock_binding.rs`, `hello_job.rs` | no | | time |
| portable `backup.rs`, `export.rs`, `import.rs`, `report.rs` | key handling only (greps, then the lines cited) | DL | - |
| store `trash.rs`, `batch.rs`, `recent.rs` | whole (agent) | DL SEC PERF | tests |
| portable `import.rs` body, `decoded.rs`; `plan.rs` 30-100, 286-700 | (agent) | SEC DL | per-format importers (A1) |
| app `maintenance.rs` 395-494, `history_ctl.rs`, `main_ctl/items.rs` 340-480 and 940-1063, `recent_ctl.rs` 20-220 | (agent) | DL | - |
| Item duplicate / tag merge of sensitive items | no | | the code path was not located |
| User-facing error strings (`wording.rs`, `failure.rs`, store and portable `Error` Display) | partly: master password and key toasts only | COPY | time |
| platform `clipboard_watch.rs` 90-289, `windows/clipboard.rs` 1-60, 400-600, 920-1410, `clipboard_history.rs` (both); app `recent.rs` 195-424 | (agent, not re-checked) | SEC | - |
| platform `pipeline.rs` 136-375, `windows/target.rs` 150-460 and 700-730, `windows/typing_hook.rs` 1-400; app `usecase.rs` 240-430, `controller/use_ctl.rs` 1000-1110 and 1300-1645 | (agent, not re-checked) | SEC | `typing.rs`, `typing_worker.rs` outside the matcher and password check |
| platform `windows/single_instance.rs`, `instance_names.rs`, `handover.rs` 36-365; app `main.rs` 120-130, 870-900 | (agent, not re-checked) | SEC | - |
| shell `lib.rs`, `command.rs`, `server.rs`; platform `explorer_menu.rs` (both), `command_line.rs`, `associations.rs`, `windows/autostart.rs`; app `explorer_save.rs` 1-185, `controller/create_ctl.rs` 80-150 and 325-385 | (agent, not re-checked) | SEC | how the MSIX manifest registers the COM server; `startup_task.rs`, `windows/package.rs` bodies |
| app `link_open.rs`; platform `windows/shell_open.rs`, `windows/dll_search.rs`; app `build.rs:57` | greps (agent) | SEC | - |
| app `log.rs`, `trace.rs`, `diag.rs`, `doctor.rs`, `crash.rs`; platform `native_crash.rs`, `windows/exception.rs` | module docs and greps only (agent) | SEC (content, retention) | bodies; app `cli.rs` |
| Network and update code | whole-tree grep for network crates and APIs: none found (agent) | SEC | - |
| Timing side channels | key and tag compares read (`DataKey::same_as`, `hello::same`, AEAD tag) | SEC | not measured |

## 2. Findings

Prior reviews (`security-v1.md`, `security-review-2026-10-18.md`): M1 (import strips Sensitive) is
still fixed (`import.rs:825-839`, agent). The accepted residual risks I1 to I9 are not repeated.

| Id | Sev | Lens | Where | What fails | Scenario | Suggested fix | Effort |
|---|---|---|---|---|---|---|---|
| A2-1 | high | DL | `snipdeck-store/src/keys.rs:276-306` (`rotate_key_ring`); `snipdeck-app/src/controller/lock_ctl.rs:498-540`; `snipdeck-portable/src/backup.rs:339`; `snipdeck-portable/src/import.rs:1245-1246` | Setting, changing or removing the master password makes a new data key. Backups and exports hold sensitive payloads sealed under the old key and carry no key record (no `KeyRecord` or `key_ring` anywhere in `snipdeck-portable`); restore decrypts with the key the library holds now (`settings_ctl.rs:454`). Every sensitive item in every earlier backup is then unreadable for good. Nothing warns, and no fresh backup is forced. `docs/crypto.md` ("a backup file made before the change still opens with the old password and the old OS key") is wrong: there is nothing in the backup for the old password to open. | A user keeps daily backups for months, then sets a master password for the first time. A week later they delete a sensitive item by mistake and restore from an older backup: "could not be decrypted with this computer's key and was skipped". | On rotation re-seal the sensitive payloads of the kept backups, or keep earlier data keys sealed under the new one (a key history that import tries), or at least write a backup at once and tell the user that older ones no longer hold sensitive items. Correct `docs/crypto.md`. | M-L |
| A2-2 | high | DL SAFE | `snipdeck-store/src/keys.rs:19-36` (the record lives only in table `key_ring`); `snipdeck-portable/src/dto.rs:20-26` (manifest has no key record); `snipdeck-ui/ui/settings.slint:1891` | The wrapped key record (`SNKEY1`, described in `keyring.rs` as "safe to store and to back up") exists only inside `snipdeck.db`. When that file is lost or set aside as damaged, the backups still hold the sensitive items, but the key that opens them is gone, on the same PC, the same Windows account and with the right password. The Settings help says sensitive items in a backup "can only be restored by this Windows account on this PC", which reads as "can be". | The data folder's disk fails; backups are in Documents or OneDrive. A fresh install restores the newest backup: every sensitive item is skipped. | Write the key record into each backup (it is useless without DPAPI and the password) and let restore install it when the library has no ring, or unlock the backup's own record to decrypt and re-seal. Fixes A2-1 for the same-PC case too if each backup carries the record of its own time. | M |
| A2-3 | medium | DL | `snipdeck-app/src/controller/lock_ctl.rs:513-540` (Change and Remove arms do not call `complete_unlock`); `controller/editor_ctl.rs:553-560` (sealed under the key held at lock time), `:583-602` | A sensitive editor parked by the idle lock is sealed under the data key of that moment and is given back only by `complete_unlock`. Changing or removing the password from a locked library (allowed: test `changing_the_password_from_a_locked_library_unlocks_it`) unlocks through `rotate_key_ring` without restoring the parked editor, and the new key cannot open it. At the next lock and unlock it fails and the typed text is dropped with "closed without saving", after the lock toast had said it was kept. | Edit a sensitive item, walk away (idle lock: "kept"), come back, open Settings, change the password. The editor does not return; the next unlock discards the text. | In `park` keep the text under a random in-memory key held beside it (it is memory only), or re-seal the parked editor in the Change and Remove arms before rotating and call the restore there. | S |
| A2-4 | low | SEC | `snipdeck-app/src/controller/main_ctl/detail.rs:279-292`; `controller/lock_ctl.rs:690-714` | `viewer_pics` keeps the decoded picture of a revealed sensitive image item (up to two). `lock_now` clears `revealed`, the viewers and the transient blobs, not this cache, so decoded pixels of a sensitive image stay in memory while locked. Not shown on screen (the masked check comes first). | Memory read of a locked app. | `self.viewer_pics.borrow_mut().clear()` in `lock_now`; do not cache when `item.sensitive`. | S |
| A2-5 | low | COPY | `controller/lock_ctl.rs:192-195`, `:253-256`; `snipdeck-ui/ui/toast_texts.slint:620-622`; `lock_ctl.rs:144-149` with `master_password.slint` (`failed`) | `ToastMessage::KeyUnavailable` reads "Couldn't open the encryption key. Nothing was saved." It is shown at start-up when the key record cannot be read and when a backup or export is refused, where nothing was being saved. A key record that DPAPI rejects for good (Windows password reset, profile rebuilt) gives the generic "The library could not be unlocked or changed. Nothing was changed." on every try, with no hint that retrying cannot work. | After an administrator resets the Windows password the user types the right master password again and again. | Separate strings: start-up ("Sensitive items can't be opened on this PC right now"), blocked copy ("Nothing was backed up"), and for `Provider(Rejected)` on unlock a text that says Windows no longer has the key and what is lost. | S |
| A2-6 | low | SEC DL | `snipdeck-store/src/keys.rs:225-230`, `:365-389` | `open_with_key` and `seal_and_unlock` accept any 32-byte key and at once seal every plain sensitive item and Recent row under it; only `rotate_key_ring` checks the key against a stored payload (`opens_a_payload`). All four callers pass a verified key today, so this is a missing guard, not a live bug. | A future caller passes the wrong key: items are sealed under a key no record protects. | Run `opens_a_payload` in `seal_and_unlock` when a ring exists. | S |
| A2-7 | medium | SAFE DL | `snipdeck-portable/src/decoded.rs:277-379`, `:362`; `snipdeck-portable/src/plan.rs:543-560`; `snipdeck-portable/src/import.rs:116-118`; `snipdeck-store/src/items.rs:523` (agent) | The import preview is a pure computation, not the rolled-back run that the `dry_run` doc and `security-v1.md` describe. (1) Write-time failures are invisible to it (a sensitive item with plain payloads into a library that has a ring but no open key fails the whole import with `EncryptionLocked` after a clean preview). (2) It compares triggers with `==` and `starts_with`; the write uses `Trigger::same_code` (case-insensitive unless both are exact), so the list the user agrees to can differ from what is installed. (3) Triggers of sensitive items are dropped without a warning. | Library has `;Sig` (ignore case), the archive has `;sig`: the preview shows no clash, the import treats it as taken. | Use `same_code` in the preview, warn about dropped triggers, and either make the dry run a real rolled-back apply or correct the doc. **Partly fixed (F2): (2) the preview and the write ask one index with `same_code` and `shadows` and report through `plan::note_trigger`; the `dry_run` doc is corrected. Open: (1) a write-time failure such as `EncryptionLocked` is still not previewed; (3) a sensitive item's trigger is still dropped without a warning (needs a new translated note in the app).** | S-M |
| A2-8 | medium, **fixed** (the guard uses the retention setting; Empty Trash takes every entry) | DL | `snipdeck-app/src/maintenance.rs:440-466`; `controller/main_ctl/items.rs:1002`, `:1032-1035` (agent) | The trash purge is held only when the clock jumps by more than 30 days (`TRASH_DAYS_DEFAULT`, not the user's setting), and only for 24 hours. With "Days in the Trash" set low, a smaller forward jump expires everything at the next tick; the purge scrubs blobs and has no undo. After a backward correction, Empty Trash (cutoff `now + 1 s`) skips entries stamped later, which stay listed. | `trash_days = 1`, the clock jumps two days forward (BIOS reset, VM resume): the trash is purged. | Compare the jump with the configured retention; skip entries stamped in the future; give Empty Trash no cutoff. | S |
| A2-9 | low | DL | `snipdeck-store/src/recent.rs:1027-1040` (agent) | The Recent cap keeps rows by `copied_at DESC`. After the clock goes back, the newest copies sort oldest and are evicted first; rows stamped in the future never age out. | Clock set back a day with a full inbox: each new copy disappears at once. | Rank the cap by `id`, or clamp a new `copied_at` to the newest stored. | S |
| A2-10 | low | DL | `snipdeck-store/src/recent.rs:571-671`, error arm `:665-668` (agent) | During a key rotation, a Recent row that fails for any reason is deleted, including a passing blob read error (antivirus lock), not only a row that does not decrypt. | Password change while a scanner holds a Recent image blob: the entry is gone. | Delete only on a decrypt or format error; abort the rotation on an I/O error. Confidence medium: the error classes were not traced. | S |
| A2-11 | low | PERF | `snipdeck-portable/src/plan.rs:496-509`, `:543-560` (agent) | Inside the one write transaction the import reloads all triggers per trigger-bearing item and scans all boards and lists per plan list: quadratic at the 100,000-item limit, with the write lock held (other connections wait `busy_timeout`, 5 s). Not measured. | A 50,000-item archive with triggers stalls the app. | Build the trigger set and the list map once. **Fixed (F2): as A1-4.** | S-M |
| A2-12 | low | SEC | `snipdeck-store/src/recent.rs:747-775` against `trash.rs:188-193` (agent) | Recent delete, clear and prune do not checkpoint the WAL. Only rows still plain (`encrypted = 0`, before the first key or unlock) could leave plain text in `snipdeck.db-wal`. | Disk read between "Clear Recent" and the next checkpoint. | Checkpoint when a deleted row was plain. | S |
| A2-13 | low | COPY | `controller/main_ctl/items.rs:418`, `:1010`; `controller/history_ctl.rs` (`permanent`) (agent, partial) | Empty Trash and purge failures show one generic toast for busy, disk-full and real faults, and do not say that nothing was purged (it is one transaction). A dropped undo step does not say which change was lost. | - | Say "nothing was removed"; name the step. | S |
| A2-14 | medium, **fixed** except `Refocus::None` (every later piece, key and caret press asks for the aimed window; the rest is copied) | SEC | `snipdeck-app/src/usecase.rs:400-412`, `:420-426`, `:333-363`; `controller/use_ctl.rs:1364-1371`, `:1046-1053`; `snipdeck-platform/src/pipeline.rs:331-349`; `windows/target.rs:404-420` (agent, not re-checked, unverified on Windows) | A template is pasted piece by piece (about 0.5 s each); only a typed trigger checks that the target window is still in front, and only for the first piece. Later pieces, `{key:...}` stops and `{cursor}` presses are sent with no foreground check, and a paste still goes out after `Refocus::None` (focus refused or target gone). | `user{key:tab}{password}{key:enter}`: a chat window takes focus after the first piece; the sensitive piece and Enter go to the chat. | Capture the target window once, check the foreground before every piece and key send, stop and copy the rest on a mismatch; treat `Refocus::None` as "copied instead". Test with the fake target source in `tests/use_paste.rs`. | S-M |
| A2-15 | low | SEC | `snipdeck-platform/src/windows/single_instance.rs:162`; `snipdeck-app/src/main.rs:870-900`; `controller/create_ctl.rs:344`; `explorer_save.rs:148-158` (agent, not re-checked, unverified on Windows) | The instance mailbox is writable from medium integrity by design. A Snipdeck run as administrator then reads the files named in a Save request with its elevated token and files them at once (toast only). Nothing detects or warns about running elevated. | A medium-integrity process of the same user names admin-only text files; they land in the library, which it can read. | When elevated, refuse Save and OpenFile from the mailbox (or ask); add a "running elevated" line to the doctor report and a start-up warning. | S |
| A2-16 | low | SEC | `snipdeck-platform/src/windows/clipboard_history.rs:82-95` against `clipboard_watch.rs:142-148` (agent, not re-checked, unverified on Windows) | The Windows clipboard-history import takes every text entry: no password-page check, no secret-looking check, no size cap, unlike live Recent capture. | A password copied from the browser's password manager is in Windows history; the import stores it as an ordinary item. | Run the same per-item checks and the Recent size cap; mark matches Sensitive or skip them. | S |
| A2-17 | low | SEC | `snipdeck-platform/src/windows/single_instance.rs:334-356`, `:571-644` (agent, not re-checked, unverified on Windows) | Existing single-instance objects are opened without an owner check; the hand-over then writes the request (file paths, Save payloads) into the mailbox and grants foreground rights to the pid read from it. Beyond accepted risk I7 (name squatting as denial of service) the squatter also receives the requests. | A same-session process pre-creates the names. | On `ERROR_ALREADY_EXISTS` compare the object owner with the own SID and refuse on a mismatch. | S |
| A2-18 | low | SEC | `snipdeck-platform/src/handover.rs:225-262` (agent, not re-checked, unverified on Windows) | `--open` accepts UNC paths, which Save refuses on purpose. Opening one can send the user's NTLM hash to the named server. | A file association or same-user sender passes `\\server\share\x.snipdeck`. | Refuse UNC in `parse_file` too, or open only after a confirmation. | S |

Not findings, for the owner to decide:

- **A master password does not make sensitive items portable.** The DPAPI wrap is outside the
  password seal, so the password alone opens nothing on another PC. This is documented in Settings
  and the user guide; a user with a password may still expect it to travel.
- **Windows Hello.** The sealed copy is memory-only and its key is a Hello signature of a stored
  challenge. A process that can already read Snipdeck's memory could ask Hello to sign the same
  challenge under the credential name `Snipdeck` (one more prompt). The 7-day age check uses the
  wall clock, so setting the clock back revives an expired copy while the app keeps running.
  Unverified on Windows.
- **Wrong-password wait** (`lock_ctl.rs:136-142`) is kept in memory: restarting the app clears it.
  It is described in the code as a speed bump, and each guess still costs one Argon2 run.

## 3. Sound

- AEAD: XChaCha20-Poly1305, a fresh 24-byte OS-random nonce per seal, short blobs rejected as an
  authentication failure. Envelope associated data binds item id and slot.
- Key record: Argon2id 64 MiB, 3 passes, 16-byte random salt per record; parameters and salt are
  authenticated twice; stored parameters are bounded (floor 19 MiB and 2 passes outside test
  builds, ceiling 1 GiB) before any hashing; the tag is the only password verifier; NFC with a
  fallback for older records.
- Key hygiene: `DataKey` is not `Clone`, zeroized, redacted in `Debug`; constant-time compares;
  DPAPI output wiped before `LocalFree`, `CRYPTPROTECT_UI_FORBIDDEN`, no machine scope; password
  copies in `master_job.rs` are `Zeroizing`. The Slint string is the documented exception.
- Rotation re-seals items and Recent rows and replaces the record in one transaction, with blob
  files rewound on failure; no earlier record is kept.
- Lock: session lock and suspend lock the library (`system_look.rs:157-158`); a stale unlock,
  change or Hello outcome is refused by generation; lock clears the clipboard copy, reveals, the
  fill form and transient blobs; backup, export and restore refuse a locked library.
- Plain text at rest: no draft for a sensitive item; settings hold no item content; non-sensitive
  thumbnails only in the row cache (live and trashed); `--backup` leaves sensitive items out.
- Trash, batch, undo (agent): purge collects blobs by subquery (no SQL variable limit), scrubs
  and checkpoints after commit; `Batch::scoped` uses a savepoint, the blob log and `catch_unwind`;
  undo and redo are atomic; sensitive text is not kept in undo history.
- Recent at rest (agent): every insert path seals text, app and rich content under the data key;
  the duplicate hash is keyed; a locked library or a missing key provider stores nothing.
- Import (agent): fresh ids, so an archive cannot overwrite an item; `sensitive` must agree with
  payload encryption; assets re-hashed; decrypt budgets; one transaction.

- Platform (agent, not re-checked, unverified on Windows): exclusion markers are read before any
  clipboard content and stamped on Snipdeck's own transient and private writes; the clear timer
  checks digest and sequence; elevated targets and unreadable password fields are not pasted
  into; the typing hook logs nothing and its 32-character buffer is zeroized; instance names are
  per user and data folder, owner-only DACL, capped mailbox and request sizes; registry writes
  are HKCU with a quoted exe (quote or NUL refused); the COM DLL launches the exe beside it with
  an argument vector; `SetDefaultDllDirectories` and `/DEPENDENTLOADFLAG:0x800`; links limited to
  http, https, mailto, tel; no network or update code; logs and reports carry no item content.

## Not finished

- No finding was reproduced by a test, and nothing was run on Windows.
- The files and rows left unread here (`crypto/provider.rs`, `codec.rs`, `unlock_binding.rs`,
  `hello_job.rs`, `doctor.rs`, `log.rs`, `diag.rs`, `crash.rs`, `cli.rs`, the MSIX manifest, the
  duplicate and tag-merge paths, and a check of A2-14 to A2-18) were read in the third audit:
  [audit-2026-12-20-perf-platform.md](audit-2026-12-20-perf-platform.md). Its verdicts, severities
  included, stand.

## Second pass, 2026-12-22 (read only)

Adds `keys.rs`, `trash.rs`, `batch.rs` and `import.rs`, which the third audit did not cover, and
reads the rest once more. Read: `keys.rs`, `trash.rs`, `batch.rs` (the transaction and after-commit code, not the trait
forwarding), `log.rs`, `diag.rs`, `crash.rs`, the checks in `doctor.rs`, the decode and verify parts
of `import.rs`, and the duplicate and tag-merge paths. No test was written for any line here and
nothing ran on Windows.

- **Sensitive items, duplicate and tag merge:** no finding. A copy keeps the Sensitive mark before it
  is inserted, a locked library refuses it, and merging tags touches only the links.
- **Log, diag, crash, doctor, trash, batch:** no finding. Log lines are cut at 400 characters in a
  file capped at 128 KiB, the crash hook leaves out panic messages that are built at run time, and
  the doctor reports counts and dates, not item text.
- **`keys.rs`, low:** `older_keys` reads a key history that does not open as an empty one, so the next
  key rotation replaces it and the keys of older backups are gone without a word. It needs a damaged
  `history` column.
- **`import.rs`, info:** decrypted Sensitive payloads are copied into an ordinary buffer
  (`plain.to_vec()`) and stay in memory, not wiped, until the import ends.
- **A2-15, confirmed by reading:** nothing in the app or platform crates asks whether the process runs
  elevated.
- **A2-16, confirmed by reading:** `importers/history.rs` checks size and emptiness only; no
  secret-looking or password-page check.
- **A2-17, confirmed by reading:** `Objects::open` compares no owner on an object that already exists.
- **A2-18, confirmed by reading:** `parse_file` accepts a `\\server\share\file.snipdeck` path.
