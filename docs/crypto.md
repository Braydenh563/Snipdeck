# Encryption of sensitive items

Code: `crates/snipdeck-store/src/crypto.rs` and `crypto/`. SPEC §5.7.

## Hierarchy

```text
item payload --XChaCha20-Poly1305--> SNENC2 envelope          key: data key (DEK, 32 random bytes)
DEK --[optional master password: Argon2id + XChaCha20-Poly1305]--> --KeyProvider (DPAPI)--> SNKEY1 record
```

* `SNENC2` envelope: `"SNENC2" | nonce (24, random per message) | ciphertext | tag (16)`.
  Associated data is `0x02 | item id (16) | slot`, where the slot is `0x00` (detached, e.g. an
  export), `0x01 | key length | format key` (`text`, `html`, `rtf`, `image/png`) or
  `0x02 | file index (u32 LE)`. An envelope copied to another item, to another format or file
  of the same item, or between a stored and a detached use fails authentication (review L8).
  `encrypt_payload`/`decrypt_payload` take the slot; `encrypt_item`/`decrypt_item` are the
  detached form. Version 1 (`SNENC1`, item id only) never shipped, so there is no reader for
  it: such bytes are not an envelope.
  Random 192-bit nonces make collisions negligible without a counter (a test draws 100 000
  and checks uniqueness and bit balance).
* `SNKEY1` record: the DEK wrapped by the OS (`KeyProvider`) and, if the user set a master
  password, sealed under an Argon2id-derived key **inside** the OS wrapper. An attacker with a
  stolen copy of the record cannot even start guessing passwords without the user's OS
  session; an attacker inside the user's session still needs the password. The Argon2
  parameters, salt and mode byte are inside the OS-authenticated blob and are also AAD of the
  password seal. The AEAD tag doubles as the password verifier, so a wrong password is a clean
  `WrongPassword` and no separate hash exists to attack.
* Setting, changing or removing the password **rotates the DEK**: a new DEK and record are made
  (`KeyRing::rotate`), every sensitive item and every Recent row is re-sealed under it, and the
  new record replaces the old one in one transaction (`Store::rotate_key_ring`). No earlier
  *record* is kept (the `previous` column is always empty; migration 10 clears older ones), so the
  old password opens nothing in the live library or in a backup made after the change. A backup
  made before it carries the record of its time (next section): the old password, with this
  Windows account, still opens that backup and older ones. The old *data key* is kept,
  sealed under the new one (the key history, next section), so backups made before the change
  still restore. The automatic `pre-v*.bak` copy made at an
  upgrade has the previous key record cleared (and is deleted if that fails).
* An encrypted item that the current DEK does not open (a damaged payload, a lost attachment file) stops the rotation:
  the transaction and its new envelope files are rolled back, and `Error::Unreadable` lists every such item with where
  it is, the Trash included, and why: `Damaged` (the data is there and does not open) or `File` (an attachment file is
  missing, incomplete or cannot be read, so it may come back). The app names them, and advises deleting only as the last
  resort for a missing file; none is skipped or deleted, because leaving one behind would leave it under a key only the
  history holds. Errors of the database, and of writing the new envelopes, are not put down to an item.

## Backups across a key rotation and without the live database (audits A2-1, A2-2, A1-1)

Before this, a rotation left every earlier backup's sensitive items sealed under a key nothing
held any more, and the key record lived only in `snipdeck.db`. Decision (2026-12-20):

* **Key history.** A rotation seals the old DEK under the new one and adds it to
  `key_ring.history` (schema v19): `"SNKH1" | entries`, each `nonce | AEAD(new DEK, old DEK)`
  (72 bytes), AAD `"SNKH1"`, re-sealed as a whole at each rotation, newest first, at most 32.
  A restore tries the live DEK, then each older one. An entry that does not open (a damaged
  byte) is skipped and costs that one key; the others are kept at the next write. Chosen over re-sealing the kept backups at
  rotation (slow, not atomic, misses copies the user moved) and over prompting for the old
  password (the old record is deliberately gone).
* **Each backup with encrypted payloads carries the key record and history of its time**
  (`key_record`, `key_history` in the manifest, format 1.4). Both are useless without the OS
  binding (DPAPI) and, when one is set, the master password; no key leaves that protection, so a
  backup never becomes readable without the password. Erase (key kept) and Rebuild carry the
  history with the record. Chosen over a portable password-wrapped key (new key format; makes
  offline guessing possible on a stolen backup).
* **One path to a backup's key** (`lock_ctl/backup_key.rs`), shared by Restore, Rebuild from
  backup and the restore preview. One data key seals a whole backup, so the record it carries
  decides:
  - *The library's own record, or a key in its history:* nothing to do.
  - *The Windows account alone opens it:* a library with no key ring takes it as its own
    (`Store::adopt_key_ring`, record and open key in one transaction); a library with one adds
    the key to its history (`Store::remember_key`). Its own ring is never replaced. The preview
    opens the record in memory only and writes nothing.
  - *It needs a password:* the backup is read first, and only when items stay sealed is the
    password asked for, before anything is written. The unlock window says it is the backup's
    password; the right one adds the key as above, and the user starts the restore again. The
    record is kept in memory until then, so a wrong or forgotten password changes nothing. The
    opened key also stays in memory until the library locks (a library without a master password
    never locks: until Snipdeck closes, like its own key), so the restore works if the library
    could not store it. When
    the user closes that window, the next restore or rebuild from that backup goes ahead without
    its key and says how many sensitive items it left out; the one after asks again (owner's
    call, review of #228).
  - *Another Windows account or PC sealed it:* it cannot be opened here (see Limits). The
    preview, the restore message and the rebuild message say so, with the count.

  *A library that cannot store the key* (a damaged database) does not stop a rebuild: the
  rebuilt library takes the key from memory, as its key ring if the old one had none; with a ring
  of its own it re-seals the items and does not keep the backup's key, so that backup asks again
  after a lock or a restart. A restore
  into a library with no key ring stops with an error instead, because it would have to store the
  sensitive items unsealed.

  *What a rebuild lost* is worked out item by item, before anything is touched: each sensitive item
  of the old library is looked for in the backup and the salvage copy, by its id in the same or a
  newer version, else by board, list, title and time of change; in doubt it is reported. If the old
  library cannot say what it held, the message says that newer items could not be read; the old
  library stays in its folder either way.

  *A lock while one runs* always holds. Before the write (also while a rebuild cuts its copy again)
  a rebuild or restore stops and no item has changed (a backup's key may already be kept). During the write the worker finishes with the
  key it was given, sealing what it writes, or undoes all of it; the library is locked afterwards
  either way, also when a failed rebuild puts the old library back. The worker's own copy of the
  key goes when it ends.

  An ordinary Import of a `.snipdeck` file does not do this, by design: it reads what the
  library's own keys open, never takes a key over from a file, and reports the skipped count.
* **A supplied key is checked before it seals anything** (audit A2-6). An opened `DataKey` carries
  a mark of the record it was opened from. The store takes a key (`open_with_key`,
  `adopt_key_ring`, `install_key_ring`) only when that is the record it stores or is given, and
  refuses any other with `Error::Invalid`, changing nothing. The stored payloads are not asked: a
  damaged one says nothing about the key and must not lock the user out.
* **Cost of the history, accepted.** Whoever holds the current DEK can read older backups. After
  "Remove password" that is the OS session alone, also for backups made while a password was
  set; the same session reads the live library, which holds those items re-sealed.
* **Cost of the carried record, accepted.** A backup made while no master password was set
  carries an OS-only record, so this Windows account opens it without a password also after a
  password is set later (before, such a backup was simply lost at the rotation). Setting a
  password protects the library and the backups made from then on; delete older backups to
  put them out of the account's reach.
* **Not solved.** Backups made before this version carry no record: they restore only while
  the library still holds their key (live or in the history), and a rotation done before this
  version already lost the older ones. A rotation past the 32 kept keys drops the oldest, and
  the backups under it. Another PC or Windows account: unchanged, see Limits.
* **Backups while locked.** Stored envelopes are bound to item id and slot, the same binding an
  archive uses, so a backup of a locked library copies them as they are (no key needed). The
  daily backup is no longer deferred while locked, and "Back up now" works locked. Export,
  restore and rebuild still ask for the unlock (they need the key).
* **Parked editor (A2-3).** Text parked at the lock is sealed under the DEK of that moment; after
  a change or removal from the locked library it opens with the newest history key.

## Argon2id parameters

Default: **64 MiB (65 536 KiB), 3 passes, 1 lane**, 16-byte random salt, 32-byte output.

* RFC 9106 §4's second recommendation (t=3, m=64 MiB), with one lane because the crate runs
  without its `parallel` feature and the unlock path should not depend on core count. It
  exceeds OWASP's minimum (19 MiB, t=2, p=1) with a wide margin.
* Unlock happens once per session or after an idle timeout, so a quarter second is invisible.
* **Floor** (review L6): `KdfParams::new` refuses anything below OWASP's minimum
  (`MIN_M_COST_KIB` = 19 MiB, `MIN_T_COST` = 2), and `unlock` refuses a stored record that asks
  for less, in every build without the `testing` feature. Cheaper settings
  (`KdfParams::insecure_for_tests`) and `MemoryKeyProvider` exist only with that feature, which
  the crate's own tests turn on through a dev-dependency on itself.
* The 64 MiB is a transient allocation (zeroized on drop) during unlock; it is outside the
  40 MB idle-RAM budget of SPEC §9 only while unlocking.
* **Typed master password (limit):** the unlock window clears the password field as soon as it is
  submitted, but that only drops the toolkit's reference: Slint stores the text in an immutable,
  reference-counted string that it frees without overwriting, and it keeps other copies (the
  text-input edit buffer, undo history, shaped-text caches). Snipdeck cannot wipe any of them, so
  the typed password can stay in freed UI memory until the allocator reuses it. (Overwriting the
  field with filler first was tried and dropped: it allocates a new string and leaves the old
  one untouched.) Only the Rust-side copies are zeroized. Not fixable without a toolkit change;
  the exposure is that of any process-memory read by an attacker already running as the user.
  (Audit A3-10 reached the same place from the unlock window: the `submitted` callback's argument
  and the field's text are such strings.) One part is checked: the host clears the field after
  every try, and Slint drops a field's undo and redo history when its text is set from outside,
  so Undo cannot draw the last password back into the field
  (`crates/snipdeck-ui/tests/password_copy_logic.rs`,
  `undo_does_not_bring_back_a_password_the_host_cleared`).
* **Measured** (release build, `cargo test -p snipdeck-store --release --lib -- --ignored
  --nocapture default_params`), 7 runs on a Linux cloud VM: min 238 ms, median 250 ms,
  max 253 ms. Re-measure on the reference Windows machine in milestone 2; adjust
  `KdfParams::DEFAULT` there if it is much outside 0.2 to 0.6 s. Parameters are stored in each
  record, so changing the default never locks anyone out; `change_password` adopts it.
* Stored parameters are bounds-checked before any hashing (at most 1 GiB, 16 passes,
  16 lanes), so a damaged record cannot exhaust memory.
* Argon2id output is checked against libargon2 (`argon2-cffi`) in a unit test.
* Passwords are hashed as the exact UTF-8 bytes given: no Unicode normalisation. The UI
  should normalise (NFC) before calling if it wants IME-independent passwords.

## KeyProvider contract (milestone 2: Windows DPAPI)

See the trait docs for the full list. In short: authenticated wrap (`CryptProtectData`
blobs are), no UI (`CRYPTPROTECT_UI_FORBIDDEN`), `unwrap_key` fails with `Rejected` for any
foreign or modified blob, errors carry no secrets, intermediate copies zeroized, round trip
holds across restarts and updates. Do not use `CRYPTPROTECT_LOCAL_MACHINE` (that lets any
local user unwrap). `MemoryKeyProvider` is for tests only (`testing` feature): its key dies
with the process.

## Storage contract (review M6)

The store does the encryption; the app never handles envelopes.

* **Key record.** `Store::create_key_ring(&KeyRing, password)` makes the DEK, stores the
  `SNKEY1` record in the single-row `key_ring` table (schema v2), unlocks, and encrypts every
  sensitive item still in plain text (made sensitive on Free). `unlock_key_ring`,
  `change_master_password` (rotates the DEK and re-seals every item and Recent row; the old
  record is replaced and not kept; the old data key joins the key history) and `lock_key_ring` (drops the DEK and every decrypted payload held in
  memory) complete it. The DEK is held in the `Store` only while unlocked. `KeyRing` brings the
  `KeyProvider`, so DPAPI plugs in at milestone 2 without store changes.
* **An item that cannot be read never keeps the library shut.** Making, opening or changing the key encrypts what
  is still in plain text. An item of those whose content cannot be read (its attachment file is lost, its row is damaged)
  is left exactly as it is, `encrypted = 0`, and every later opening or change tries it again. All its payloads are read
  before any is written, so a failed write is never taken for the item's fault: that still rolls everything back.
  `Store::take_left_plain` names these items and the app's toast lists them, after "unlocked" or "password set". A first
  password goes on rather than refuses: refusing would leave every other sensitive item in plain text too, and
  going on loses nothing.
  Until then the item is behind the lock like the others (`formats` answers `EncryptionLocked`, and it cannot be made
  not sensitive while locked), its name, tags and pin can change, an edit encrypts it once its content can be read, and
  the health check warns about it. Its bytes on disk are plain text.
  With a Windows key that is lost for good, such an item is therefore as shut in the app as the encrypted ones.
* **Which items.** Without a key ring, sensitive items are kept in plain text (Free: masking
  only, SPEC §6). With one, every write of a sensitive item stores each payload as an
  `SNENC2` envelope bound to its slot, and sets `items.encrypted = 1`. That column, not the
  bytes, says what is encrypted, so plaintext that looks like an envelope is never mistaken
  for one; `check_integrity` checks that encrypted items hold envelopes only.
* **Reads.** `ItemRepo::formats` decrypts. Payloads up to `INLINE_LIMIT` come back inline;
  larger ones are held in memory (zeroized when dropped) and read through `BlobStore::read`,
  never written to disk in plain text. `Store::put_sensitive` does the same for a new capture,
  so a large secret never reaches the blob folder; a plain `put` for a sensitive item works but
  writes the plaintext first (the store then zeroes and deletes that file).
* **Locked.** Metadata of encrypted items stays readable and editable (rename, pin, tags). Reading
  their content, writing new content of a sensitive item, marking an item sensitive, and
  clearing the flag of an encrypted item fail with `Error::EncryptionLocked`, so no new
  plaintext of a secret is stored and nothing is decrypted without the key.
* **Clearing `sensitive`** decrypts the content first (with the key) and rewrites it in plain
  text, then indexes its body. **Setting it** encrypts the stored content and removes the
  body from the search index.
* **Search.** A sensitive item is indexed by its title only, encrypted or not.

## What is left on disk (review H1)

Making an existing item sensitive, purging the trash, or replacing a sensitive item's
content deletes plaintext. The store takes these steps so it does not survive in the data folder:

| Where plaintext could linger | What the store does | Guarantee |
|---|---|---|
| Freed space in database pages and on the freelist | `PRAGMA secure_delete = ON` on every connection (before migrating), so SQLite overwrites deleted content with zeros. `ON`, not `FAST`: `FAST` skips freelist pages. | SQLite guarantees the zeroing of content it deletes in the database file. |
| The full-text index | FTS5 `secure-delete` option (schema v2): deleting a row removes its tokens from the index segments instead of adding a tombstone. One `optimize` during the v1 to v2 migration merges what v1 left behind. | Same as above, for the index's own tables. |
| `snipdeck.db-wal` | After a write that removes plaintext, `PRAGMA wal_checkpoint(TRUNCATE)`: the WAL is copied into the database and truncated to zero bytes. | Best effort: it runs after the commit. A crash between the commit and the checkpoint leaves the WAL as it was; the next open replays and later checkpoints it. Every open also folds the log. Workers (backup, export, the weekly check) read on other connections; while one reads, the checkpoint cannot empty the log, so it runs again when that job finishes. |
| `snipdeck.db-shm` | Nothing needed: it holds the WAL index (page numbers and checksums), not content. | |
| Blob files | Files that held plaintext are overwritten with zeros, flushed, then deleted, after the commit. A file that cannot be deleted is left for `gc_blobs`. | Best effort. |
| Versions before v2 | Opening a v1 database runs `VACUUM` once after migrating (v1 freed pages without zeroing), then a `TRUNCATE` checkpoint. | Best effort (it runs after the migration has committed). |

A regression test (`tests/remanence.rs`) marks an existing item (inline text and a large blob)
sensitive and encrypted, then scans `snipdeck.db`, `-wal`, `-shm` and the blob folder for the
plaintext and its lower-cased search token, after a clean close and after a simulated crash
(`mem::forget`), with 0, 50 and 500 other items. Switching any one of `secure_delete`, the
FTS5 option or the checkpoint off makes it fail.

What is **not** guaranteed:

* **Copies made earlier keep the plaintext:** the `snipdeck.db.pre-vN.bak` migration backups,
  the daily `.snipdeck` backups (SPEC §5.7a), OS file history, cloud sync of the data
  folder (a relocatable data folder is planned for v1.x), and file-system snapshots. The app should tell the user when they mark an existing
  item sensitive.
* **Below the file system.** Zeroing a page or a file rewrites it through the file system; a
  copy-on-write file system, SSD wear levelling or a journaling layer may keep the old blocks.
  Truncating the WAL frees its blocks without overwriting them. Only full-disk encryption
  (BitLocker) covers this.
* **SQLite temporary files** (sorting, large transactions) may be written to the OS temp
  folder and are deleted, not zeroed. Snipdeck's queries over sensitive content are small, but
  this is outside the store's control.
* **Pasted files.** Pasting a Files item (sensitive or not) writes its files, decrypted, to
  `%TEMP%\Snipdeck\<copy id>\paste-<random>\` in an unpackaged build, or `%USERPROFILE%\Snipdeck paste files\<copy id>\paste-<random>\` in a packaged (Store) build, which cannot share files under AppData (see `docs/packaging.md`), because `CF_HDROP` needs real paths. The folder is kept while
  the clipboard may point into it. The next paste and the next start zero each file, then delete
  the folder; a file another program has open stays until a later run. After a **sensitive** Files
  item was pasted, locking the library and quitting also delete these folders (a file the target
  still has open stays). Until then the plaintext is readable by that Windows account, and the
  zeroing has the same limit as the point above.
* **Log-off and shutdown.** The clipboard clear for a copied sensitive item runs when Snipdeck
  quits normally. When Windows ends the session or the process is killed it does not run, so a value
  copied in the last seconds can stay on the clipboard (and in a clipboard-history tool).
* **Process memory** still holds plaintext while an item is shown or decrypted (below).

## Windows Hello (v1.1)

Hello never holds the data key. After a password unlock the app asks
Hello once to sign a random per-seal challenge (kept with the sealed copy, so every seal has its own secret) (`KeyCredentialManager`, RSA PKCS#1 v1.5, deterministic).
`KEK = SHA-256("snipdeck-hello-kek-v1" || signature)` seals the data key with `aead.rs`
(`store/crypto/hello.rs`, `SealedKey`) into a copy. The AEAD's associated data is
`"snipdeck-hello-seal-v2" || mark || seconds`: `mark = SHA-256("snipdeck-hello-record-v1" || key record)`
names the key record the copy is for, and `seconds` is the time of the password unlock, so neither
can be edited without the copy failing to open.

**The copy is stored** (owner, 2026-12-20: Hello is offered on the unlock window right after a start, not only
after the password was typed once in that run). `SealedKey::to_stored` writes `sdh1:mark:seconds:challenge:ciphertext`
(hex) to `hello_copy` in `settings.json`; the controller keeps it the same as the copy in memory (written when a seal
finishes, emptied whenever the copy goes) and reads it back at start-up only when Hello is on, the mark is the
current key record's and the 7 days have not passed. What this changes: before, the data key could only leave
a locked, restarted Snipdeck through the password (Argon2id); now a second wrapped copy is on disk, and opening it
takes a signature from the Hello credential, which Windows keeps (in the TPM where the PC has one) and releases
only for the PIN or biometric. So someone with the user's files **and** their Hello gesture on this PC opens the
library without the master password, for at most 7 days after the last password unlock. The files alone (a copied
disk or backup of the profile) open nothing: the stored text holds no key and no signature. On a PC without a TPM
Windows keeps the credential in software, and the protection is then that of the Windows account and PIN. Turning
Hello off, a password change, an erase or a failed unlock empties the stored copy; turning Hello off, an erase and
removing or newly setting the password also delete the credential. Hello stays opt-in and off by default.

The copy records the time of the
password unlock. Turning Hello on is two Windows prompts, the fewest it needs: one makes the credential (`RequestCreateAsync`, which returns no signature) and one signature seals the copy (owner report 2026-12-08: it was three, a second signature compared for repeatability). Every later seal (after a password unlock) signs once with the existing credential; one that Windows lost, or that the library does not have yet (below), is made first, which is one prompt more. A Hello whose signatures are not repeatable is found at its first unlock instead (the copy does not open, the password is asked, the next seal compares two signatures and turns Hello off); it never opens the library. An unlock is one prompt; turning Hello off is none. A later Hello prompt re-signs the challenge and opens it, in the same run or after a restart
(the stored copy, above); after 7 days from the last password unlock (injected clock, the system's wall clock in the app; a clock set back to before the password unlock counts as
expired, but one set back to any later moment makes the 7 days last that much longer, and since the copy is stored a restart no longer ends that: the limit is a convenience bound against a forgotten password, not a defence against someone who can set the clock and pass Hello) the copy is dropped and the password is asked, without a Hello prompt. A cancelled unlock keeps the copy (the button stays for another try); failure, a removed PIN or a wrong signature (for example a PIN reset made a new credential) fall back to the
password and drop the copy; the option stays on and the next password unlock seals a new copy (one prompt). A cancelled seal never turns Hello off and never counts. A seal that fails twice in a row after password unlocks, or a Hello that is not repeatable, turns the option off and says why (toast, and a line in the unlock window); turning Hello on that fails or is cancelled leaves the switch off. After a changed credential the unlock window says so once, and the next password unlock re-checks that the signature repeats before it seals. Only the first Hello answer after start-up seals; opening Settings or the unlock window later never prompts. The copy is bound to the stored key record it was sealed for: if the record changed (the library was erased, the key forgotten) the copy is refused, Hello is turned off and the password is asked. Turning Hello off, erasing the library, removing or newly setting a password forgets the copy, switches Hello off and deletes this library's own Windows credential (below; `HelloAuthenticator::delete_credential`, `KeyCredentialManager::DeleteAsync`; UNVERIFIED on Windows); changing the password drops the copy and seals a new one at once (one Hello prompt). A switch-on cut short by a lock, or made while locked, goes back off with a message. Closing the unlock window stops a Hello unlock under way. Keys and signatures are zeroized after use, and so is the SHA-256 state that derives the wrapping key (sha2 `zeroize` feature).

**One Hello key per library.** Earlier builds used one key, `Snipdeck`, for every library of a Windows user, so turning
Hello off in one library took it from the others. Now each library has its own, named `Snipdeck-` and 32 random hex
digits.

* **Where the id is.** `hello_key` in `settings.json`, as `id:mark`. It is not a secret. The mark is a salted SHA-256 of
  the data folder's full path and the time the folder was made (`Store::folder_mark`): it says that the key was made in
  this very folder and not in a copy, usually also when the copy is put where the first was. Not when a tool brought the
  folder's creation time back too (a disk image, `robocopy /DCOPY:T`) or the drive keeps no such time: then turning Hello
  off in one of the two can delete the other's key, and the other asks for its password. On a drive whose folder times
  shift, a library makes a new key when they do.
* **Deleting.** A library deletes only a key whose mark matches its folder. A copied folder carries the id of the first
  one's key; it may open with that key, never deletes it, and gets its own at the next password unlock. A moved folder is
  treated like a copy: its old key stays in Windows. So does the key of a library whose settings were reset, or whose
  set-up was given up while Windows was still asking. If Windows refuses a deletion, the id is kept for the next try. The
  sealed copy goes from the settings in every case, written at once (a failed write is tried again), and without it a leftover key opens nothing.
* **The shared key.** A library that has a sealed copy and no id goes on opening with `Snipdeck`. The next password unlock
  or Hello set-up makes its own key and seals under that. Nothing ever deletes the shared key, because another library may
  still use it; it stays in Windows.
* **Restore and rebuild** do not touch `settings.json`. The sealed copy is bound to the key record, so a library whose
  record changed refuses it and asks for the password.
* **`settings.json` is not trusted.** The id must be exactly 32 lowercase hex digits before it is used in a name, so no
  other credential can be opened or deleted through it. A file that was edited, reset or brought back from another
  folder costs at most a new Hello set-up: the master password never depends on it. Someone who can edit the file on
  purpose could copy another library's id and forge the mark (it has no secret in it); switching Hello off would then
  delete that library's Hello key, and its password still opens it.
* **An older build** used for a while in between seals under `Snipdeck` again and leaves the id in the file. The next
  Hello unlock then fails once, and the password unlock after it sets Hello up again. Turning Hello off in an older build
  still deletes the shared key.

## Master password text and wrong tries

* The password is composed to Unicode NFC before it is hashed (sealing and opening), so the same
  visible text opens the library however the keyboard or a paste produced it. Records made before
  this were sealed under the raw text: when the NFC form does not open a record, the text as typed
  and its decomposed (NFD) form are tried too. A record is re-sealed in NFC at the next password
  change or removal (rotation, `KeyRing::rotate`).
* Three wrong passwords in a row start a wait of 2, 4, 8, 16 and then 30 seconds before the next
  try (unlock, change and remove); a right one clears it. The wait lasts only while the app runs:
  quitting and restarting resets it, so it is a speed bump and not brute-force protection. The clock is the controller's injected
  clock and the count lives in memory, so it is a speed bump for typing and not a defence against
  someone who has copies of the files (that is what Argon2id is for).
* The password fields warn when Caps Lock seems on (guessed from the keys typed; Slint has no
  Caps Lock state) and have a Show button that draws the text as typed.

## Plain metadata of sealed rows (audit PRIVACY-19)

Only the payload of a sensitive item is encrypted. Its `items` row still holds, in plain form: id,
list, title, kind, the pinned and sensitive flags, use count, last-used, created, updated and
deleted times, the source app name and its rank; its `item_formats` rows hold the format names and
the length of each sealed payload. (The preview of a sensitive item is empty.) Someone with the
database file can therefore see which items are sensitive, their titles, how big their content is,
which app they came from and when they were used, but not their text. Do not put a secret in a title. SQLite's temporary
files are kept in memory (`PRAGMA temp_store = MEMORY` on every open) so sorting and indexing do
not write row content to a temp file.

## Limits and non-goals

* No recovery if the master password is forgotten: while one is set the DEK is only inside the
  password-sealed record, so the OS binding alone cannot open it. The app says so before a
  password is set (Settings > Privacy).
* The app passes the typed password to the store as `&str` and keeps no copy, but the Slint
  string behind the field is not wiped from memory when the field is emptied.
* No recovery if the OS binding is lost (new Windows profile, DPAPI master key reset) and no
  recovery key. A "recovery key" export would be a separate feature.
* **Backups and exports open only for the same Windows account (audit G4; changed by A2-2).**
  A `.snipdeck` archive holds sensitive payloads as `SNENC2` envelopes and the `SNKEY1` record
  of its time, which DPAPI opens only for the same Windows account. On another PC or profile
  every sensitive item is skipped on import. A portable record (password-sealed key without
  the OS wrapper, or a recovery key) is still left as a feature. Settings says so before any
  backup or export. The import preview names the skipped count; the restore preview, the restore
  message and the rebuild message name the count and the reason.
* Encrypts item content only. Titles, tags and search text are not covered; the FTS index
  never receives the content of sensitive items (title-only indexing, architecture.md).
* Process memory can still hold plaintext while an item is shown.

## DLL search order (audit G20)

A DLL planted beside the exe must not load in place of a system one. Two parts, both **unverified
on Windows** until the owner runs the Windows build and checks that it starts:

- `build.rs` of `snipdeck-app` passes `/DEPENDENTLOADFLAG:0x800` to the MSVC linker, so the DLLs
  the exe imports are looked for in System32 only. The loader resolves these before `main`.
- `harden_dll_search` (`SetDefaultDllDirectories`, first thing in `main`) restricts later
  `LoadLibrary` calls to the application folder and System32. It cannot cover the static imports.
