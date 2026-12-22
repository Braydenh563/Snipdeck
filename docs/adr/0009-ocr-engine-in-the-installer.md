# ADR-0009: The OCR engine ships in the installer

- Status: Accepted (2026-12-22, owner: "I just dont want the user to have to download an ocr engine so it has to be vendored
  or something else"). Supersedes ADR-0004.

## Decision
One engine, inside the installer: PaddleOCR PP-OCRv6 models (tiny detection, small recognition; Apache-2.0) run by the
pure-Rust `rten` runtime in a short-lived second process. No download, no Windows language pack, no second engine.
Plan and measurements: `docs/design/ocr.md`. A Windows spike (slice 0) must confirm it before the build starts.

## Consequences
The installer grows by about 21 MB (budget 15 MB to 36 MB). Every app language works offline, with one known gap: `¡` is not in the
model's character set. The models are
kept in the repository and checked by hash. Idle memory does not change, because the engine runs only while it reads.
