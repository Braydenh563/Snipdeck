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
- Open defect, ignored test `a_backup_whose_password_is_forgotten_still_restores_the_rest`:
  a library with no key ring never restores (or rebuilds from) a password backup without the
  password, plain items included. Needs a decision on the way out; the author's test pins the
  second restore after a cancel as asking again.
- The flagged follow-up (no password prompt for a foreign password-sealed backup) stays open.

## Blocked
- Nothing. Windows behaviour unverified.
