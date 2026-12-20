# f1-backup-keys (A2-1, A2-2, A2-3, A1-1, A1-8)

## Done
- Decision in docs/crypto.md ("Backups across a key rotation and without the live database").
- Store: key history (schema v19), adopt_key_record, remember_key, sealed_formats, older_keys.
- Portable: manifest key_record/key_history (format 1.4), SensitivePolicy::Sealed, multi-key import,
  archive_key_material.
- App: locked libraries are backed up (deferral removed); restore/rebuild take the backup's key
  (password verified before it is stored); rebuild and erase carry the history; parked editor
  comes back after change/remove while locked; Trash line in Restore preview and Rebuild dialog;
  toast BackupNeedsPassword; six locales; user guide, troubleshooting, changelog.

## Next
- Follow-up (not in this PR): a library that already has its own key ring and restores a backup
  whose record is sealed with a master password (needs a key check in the manifest to know when to
  ask for the backup's password).

## Blocked
- nothing
