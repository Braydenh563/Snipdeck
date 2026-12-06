# Security policy

## Reporting a vulnerability

Please do not open a public issue for a security problem.

Report it privately with a GitHub private security advisory:
<https://github.com/Braydenh563/Snipdeck/security/advisories/new>
(repository **Security** tab, **Report a vulnerability**). Include what you found, the steps or a file
that reproduces it, the version or commit, and what an attacker gains. A proof of concept helps; please
do not use real personal data in it.

Snipdeck is maintained by one person, so replies are best effort. Reports are read, confirmed or
declined with a reason, fixed, and credited in the changelog unless you prefer not to be named.
Please give a fix reasonable time before you publish details.

## Supported versions

Snipdeck 1.0.0 is the first release. Only the latest release (and the `main` branch it comes from) is
supported; fixes ship in a new release and are listed in the changelog. When there is more than one release
line, this section will say which are supported.

## Scope

In scope:

- **Reading untrusted files:** `.snipdeck` archives and the Ditto, CopyQ and folder importers
  (`snipdeck-portable`): zip tricks, decompression bombs, path traversal, memory or time exhaustion,
  data written outside the library.
- **Sensitive items and encryption** (`snipdeck-store`, [`docs/crypto.md`](docs/crypto.md)): plaintext of
  a sensitive item stored or logged where the design says it is not, key handling, authentication of
  envelopes.
- **The clipboard and paste path** (`snipdeck-platform`, `snipdeck-app`): content leaking to history
  features that should exclude it, pasting into a window other than the Target, handling of other
  programs' clipboard data.
- **Dependencies:** a known advisory in a crate that Snipdeck ships (`cargo deny check` runs in CI).

Out of scope:

- Anyone who can already run code as you, or read your user profile, can read your library. The data
  folder is protected by your operating system account and, for sensitive items, by
  encryption (below); that is the whole model.
- Findings that need a modified build, a debugger, or administrator rights on the same machine.
- Features that do not exist yet (see "Coming next" in the README).
- Denial of service from a library you created yourself.

## Design summary

- **Local only.** No account, no telemetry, no listening network port. Nothing is sent unless you ask
  (the site-icon setting is off by default). The crash log stays on disk.
- **Storage:** SQLite with `secure_delete`, plus a blob folder; a single writer holds a lock file
  ([`docs/store.md`](docs/store.md)).
- **Sensitive items:** masked in the UI and excluded from history; the clipboard is cleared after use (specified in SPEC §5.7). Item payloads are encrypted with XChaCha20-Poly1305 under a
  random data key, wrapped by the Windows account (DPAPI) and optionally sealed by a master password (Argon2id). The envelope is bound to the item and format. Titles, tags and search text are not
  encrypted.
- **Untrusted input** (archives, importers) is read with hard size and count limits, never extracted to
  paths taken from the file, and checked before anything is written; imports are transactional. Hostile-input
  and property tests cover the parsers ([`docs/format.md`](docs/format.md)).
- **Memory safety:** Rust. `unsafe` is confined to the Windows platform layer, each block commented.

Known limits, stated in [`docs/crypto.md`](docs/crypto.md): no recovery if the Windows key binding is lost;
plaintext can remain in process memory while an item is shown, and in disk blocks that file systems or
SSDs do not overwrite (use BitLocker); a program running as you can read what you can read.

Status: the crypto and parsers are covered by automated tests and written reviews
([`docs/reviews/`](docs/reviews/)). The Windows-specific parts (DPAPI, clipboard handling, paste) were
built on Linux and checked on a real Windows PC only in part, and nothing has had an external audit.

## Single instance and the raise signal

One process per Windows logon session: a named mutex `Local\Snipdeck-<app id>` decides which
launch owns the tray icon and the hotkeys; a second launch sets a named event in the same `Local\`
namespace and exits, and the first instance shows the Panel. `Local\` objects are per logon
session, so another user on the same PC can neither see nor signal them. The event carries no data,
so the worst a same-user process can do is show the Panel.
