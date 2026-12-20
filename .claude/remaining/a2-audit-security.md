# a2-audit-security

## Done
- oriented, read A1 coverage + security-v1
- crypto read (aead, key, keyring, envelope, hello, store keys.rs, dpapi, key_provider, master_job, lock_ctl, hello_ctl)
- findings so far (to write up): rotation orphans sensitive items in older backups (no key record in a
  backup, import uses the current DEK); key record lives only in snipdeck.db; parked sensitive editor lost
  after password change while locked (lock_ctl.rs:513-540, editor_ctl.rs:553/597); viewer_pics kept after
  lock (main_ctl/detail.rs:279); KeyUnavailable toast copy; open_with_key takes any key

## Next
- merge agent results (platform: opus; trash/batch/recent/import: sonnet), verify their file:line
- write docs/reviews/audit-2026-12-20-security.md, gate --changed, PR, message @parent

## Blocked
- none
