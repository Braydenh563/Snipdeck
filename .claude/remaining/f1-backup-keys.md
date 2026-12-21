# F1 backup keys (PR #228)

## Done
- A2-1 key history, A2-2 key record carried in backups (format 1.4) and adopted on restore,
  A2-3 parked editor, A1-1 locked backups, A1-8 Trash copy. Decision in docs/crypto.md.
- Base f0f1591 merged. Reviewer (sonnet): approve with fixes; three fixed (see PR body).

## Next
- No passing gate. After the merge and the review fixes nothing was compiled or tested locally:
  run clippy (`-p snipdeck-store -p snipdeck-portable -p snipdeck-app`), the store and portable
  suites, app `master_password`, `archive_jobs`, `toast_texts`, lib tests; then UI tests
  (two new text lines may move goldens); then `scripts/gate.sh --changed`.
- Read CI on #228 and fix what is red. Update the PR "Checks" section with real results.
- Follow-up: a library with its own key ring does not ask for the password of a foreign
  password-sealed backup record (needs a key check in the manifest).
- Reviewer lows left: key record stored at preview time before confirm; other-account password
  record says "wrong password"; possible double refuse in `begin_rebuild_from_backup`.
- Fit with #226 (stored Hello copy) reasoned from its description only; test both together.

## Blocked
- Windows behaviour: owner run.
