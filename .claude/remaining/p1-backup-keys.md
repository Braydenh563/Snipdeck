# p1-backup-keys (package 1: Backups, keys and unlock)

Branch `claude/p1-backup-keys`, PR base `claude/compassionate-pascal-pod8ux`.

## Done
- Store: a key carries a mark of the record it was opened from; the store takes only a key of its own record
  (audits-a2-6). `adopt_key_ring` takes a foreign ring over whole or not at all.
- Portable: what a source opened and what it left out.
- App: `lock_ctl/backup_key.rs`, the one key path of Restore, Rebuild and the restore preview; the count and reason in the
  preview, the restore toast and the rebuild notice; a2-4, a2-5, the rebuild refusal.
- UI, six locales, docs/crypto.md, SPEC 5.7, CHANGELOG, plan ticks.

## Next
- App tests on the security-review fixes (two rounds done), full gate, merge base, ux-auditor; PR; CI green; report to the hub.

## Blocked
- nothing
