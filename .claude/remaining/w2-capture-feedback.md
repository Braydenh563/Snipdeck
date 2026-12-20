# w2-capture-feedback (owner playtest 2026-12-20)

## Done
- (a) toast window shows while the Panel is collapsed; capture-hotkey and Explorer toasts are `outside` (shown on screen even with Main/Settings open). Tests in `tests/picker_window.rs`.

## Next
- (a) target-list rule decision + destination in toast; PR.
- (b) file-text clarity copy (menu label / toast / import UI), all locales.
- (c) #13: honour `CanUploadToCloudClipboard` = 0 (Chromium/Edge confidential copies write it with `CanIncludeInClipboardHistory` = 0; no `Exclude…` marker). Unit tests.
- (d) Win+V single delete: decision = no sync (`Clipboard.HistoryChanged` is documented for adds only; WinRT clipboard access needs focus). Docs/help + now.md.

## Blocked
- none
