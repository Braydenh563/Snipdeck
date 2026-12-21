# R1: security and data-safety review of PR #228

## Done
- Read the store, portable and app diff against audit rows A2-1, A2-2, A1-1, A2-3, A1-8.
- Fixed: `Store::remember_key` dropped a backup's key silently when the history was full (32).
- Tests added: set + locked change + remove in a row with a locked backup; old key material
  opens nothing newer; locked change keeps history; 34 changes keep the newest 32; migration
  18 -> 19 (record kept, second run a no-op, an 18-only build refuses); own key ring + password
  backup (pins the flagged follow-up).
- `docs/crypto.md`: an old backup still opens with the old password; the 32-key limit.
- #226 merged into a local scratch branch: `master_password` 111 passed, `unlock_window` 25.
- `cargo +1.100.0 clippy` on store, portable, app, ui: three `assert_is_empty` fixed.

## Next (for the hub)
- Done (owner's call "Restore plain items"): after a cancelled backup password, the next restore
  brings back the plain items and the notice counts the sensitive items left out; the restore
  after that asks again. Test un-ignored; the author's test updated to the decided behaviour.
- The flagged follow-up (no password prompt for a foreign password-sealed backup) stays open.

## Blocked
- Nothing. Windows behaviour unverified.

## State at 803ba57 (local, not pushed yet)
- Owner's call is implemented and committed. Base 2155258 is merged.
- Gate --changed and clippy 1.100.0 are running; output in the scratchpad gate.txt.
- After they pass:
  1. Push.
  2. Replace `## Review` in the PR #228 body. The draft is in the scratchpad review.md: mark item 1 as resolved by the owner's call and paste in the gate lines.
  3. Send @parent the sha, then stop.
