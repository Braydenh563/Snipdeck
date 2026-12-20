# f1-backup-keys (A2-1, A2-2, A2-3, A1-1, A1-8)

## Done
- Decision in docs/crypto.md ("Backups across a key rotation and without the live database").
- Store: key history (schema v19), adopt_key_record, sealed_formats, older_keys. Tests green.
- Portable: manifest key_record/key_history (format 1.4), SensitivePolicy::Sealed, multi-key import,
  archive_key_material. tests/key_rotation.rs green.

## Next
- App: older keys in read_options; daily backup while locked (remove deferral); restore adopts the
  backup's key record when the library has none; rebuild carries the history.
- A2-3: parked sensitive editor across a password change while locked.
- A1-8: Restore/Rebuild copy says Trash is not included (i18n).
- Reviewer (sonnet), gate, PR.

## Blocked
- nothing
