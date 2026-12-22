# Text from pictures (OCR): plan

Owner, 2026-12-22: "plan ocr, I just dont want the user to have to download an ocr engine so it has to be vendored or
something else". Status: planned, after 1.0 (`docs/V1-PLAN.md`). Engine decision: ADR-0009. Nothing here is built yet.

## Recommendation

Ship the engine and its models inside the installer. Nothing is downloaded, ever, and it works offline.

- **Models:** PaddleOCR PP-OCRv6, Apache-2.0: `tiny` detection (finds the lines) and `small` recognition (reads them).
- **Runtime:** `rten` 0.28 (MIT or Apache-2.0), pure Rust, loads the published ONNX files as they are. No DLL, no C toolchain.
- **Cost:** about 21 MB more in the installer. The budget goes from 15 MB to 36 MB.

## Why not the others

| Option | Installer | App languages covered | Verdict |
|---|---|---|---|
| **PP-OCRv6 tiny det + small rec** | about +21 MB | all seven | **chosen** |
| PP-OCRv6 tiny + tiny | about +7 MB | six: no Japanese kana in its character set | fallback if size matters more than Japanese |
| PP-OCRv6 small + small | about +27 MB | all seven | no better in our test, slower to detect |
| PP-OCRv5 mobile (det + CJK rec + Latin rec) | 29 MB of models, uncompressed | all seven, two recognisers to choose between | older, bigger |
| `ocrs` models | 12 MB, uncompressed | Latin alphabet only (its README) | no Japanese or Chinese |
| `Windows.Media.Ocr` | 0 | only languages whose Windows pack is installed | the user may have to install a pack, which the owner ruled out |

Windows' own OCR is not kept as a second engine: two engines give two sets of results and bugs for the same picture.

## Measured (2026-12-22)

Throwaway test program, Linux cloud VM, 4 virtual CPUs, text drawn by us at 14 and 20 px, light and dark, 32 pictures.

| | tiny + tiny | **tiny + small** | small + small |
|---|---|---|---|
| Models, as shipped / after xz | 6.2 / 5.6 MB | 22.9 / 19.7 MB | 31.0 / 25.5 MB |
| Wrong characters: English, German, Spanish, Chinese | 0 to 0.7 % | 0 to 0.7 % | 0 to 0.7 % |
| Code | 1.1 % | 0.9 % | 0.6 % |
| French | 2.8 % | 2.5 % | 2.8 % |
| Portuguese | 3.1 % | 0 % | 0 % |
| Japanese | 71.8 % | 0.6 % | 0.6 % |
| Full 1920x1080 page, 40 full lines | 2.0 s | 5.7 s | 5.8 s |
| Peak memory over the whole run | 264 MB | 282 MB | 383 MB |
| Memory still held after dropping the models | 58 MB | 129 MB | 78 MB |

- Two small pictures timed with tiny + small: 134 ms (357x97) and 265 ms (642x190), after the models are loaded (27 ms).
- The runtime adds 4.8 MB to a stripped program, 1.3 MB after xz.
- Errors seen: curly quotes come back straight (most of the French count), one `ボ` read as `ポ`, a space lost in a phone
  number. `¡` is not in the character set at all. The score ignores leading spaces: code indentation must be rebuilt
  from the line positions.
- **Not measured:** Windows, ClearType text, 125 to 225 % scaling, photos, handwriting, tables, rotated or vertical text,
  Arm, old CPUs without AVX2. The text was clean, so expect more errors on real pictures. Slice 0 covers these.

## What the user sees

1. **Copy text from a picture** (first slice). An Image item gets "Copy text" in its menus; the result opens in a small
   review box, editable, with **Copy** and **Save as snippet**. Nothing is stored until Save.
2. **Copy text from the screen.** A shortcut and a "Copy text from screen" action start Windows' own region picker through
   the existing `ScreenClipFlow` (`crates/snipdeck-app/src/screen_clip.rs`), then open the same review box. No overlay of
   our own is needed. Windows puts the picture on the clipboard: Snipdeck keeps this one out of its Recent list and saves
   nothing, but Windows' clipboard history and the Snipping Tool's own auto-save may keep a copy (to check in slice 0;
   the Help text says so).
3. **Find pictures by their text** (later, off by default). Snipdeck reads saved pictures in the background and search
   matches the text.

States: reading (after 300 ms, with Cancel), no text found, picture too large, failed. All are announced to screen readers.
The shortcut starts unset; Settings > Shortcuts shows it.

## How it is built

- New crate `snipdeck-ocr`: `read(&Rgb image, &cancel) -> Lines { text, box, confidence }`. No UI, no Windows code, so it is
  tested on Linux CI. It replaces the planned `snipdeck-ocr-rapid`; there is no engine trait with one implementation.
- **Runs in a short-lived second process** (`snipdeck.exe --ocr`, picture in and text out over pipes). Reason: after the
  models were dropped the test still held 129 MB, and the app's idle budget is 40 MB. A crash or a hang on a bad picture
  also cannot take the app down. The app ends the process on Cancel, on a 30 s timeout and on exit.
- Models live in the repository (`assets/ocr/`, about 23 MB), checked against a SHA-256 in the build and in the installer
  check. One commit, changed only when the model changes. The Apache-2.0 notice goes in the third-party notices.
- Pixels go to the child only through the pipe: no temporary file. Text read from a Sensitive picture stays Sensitive: masked
  in the review box until revealed, **Copy** uses the Sensitive clipboard write (kept out of history, cleared after the
  usual time), **Save** makes a Sensitive item, locking closes the box, and it is never logged or indexed.
- Input limits: OCR gets its own pixel cap, set in slice 0 and large enough for a two-monitor 4K capture (16.6 million
  pixels; the editor's 16 Mpx cap is for previews only). Large pictures are cut into tiles both ways, never shrunk until
  unreadable.

## Slices (one PR each)

| # | Slice | Done when |
|---|---|---|
| 0 | Spike on Windows: a small test program the owner runs on real screenshots (100, 150 and 225 %) | error rate, time, memory and installer size are written here; go or no-go |
| 1 | `snipdeck-ocr` crate: detect, order lines, rebuild indentation, read, tile, cancel | golden pictures in seven languages stay under a fixed error rate on CI |
| 2 | Second process, limits, timeout, model hashes, installer and notices | killed, hung and corrupt-input tests pass; idle memory unchanged |
| 3 | "Copy text" on Image items, review box | keyboard and screen-reader audit; goldens, light and dark |
| 4 | Copy text from the screen, shortcut, Help and tips in seven languages. `ScreenClipFlow` changes: arrival and timeout become different steps, the picture is read and passed on, the Panel does not reopen, and that clipboard change is skipped by Recent | flow tests with a fixed clock; playtest step passed by the owner |
| 5 | Search inside pictures, opt-in | own design first: storage, re-index, Sensitive items |

## Owner's choice

Installer size: **+21 MB with Japanese (recommended)**, or +7 MB without it.

## Sources

- Models and licence: huggingface.co/PaddlePaddle/PP-OCRv6_tiny_det_onnx, huggingface.co/PaddlePaddle/PP-OCRv6_small_rec_onnx
  (SHA-256 of the files tested: `193bab7a04fca699a6c82e6abb5b81bdb28177f0abd4062552b04908dafb19f8`,
  `5435fd747c9e0efe15a96d0b378d5bd157e9492ed8fd80edf08f30d02fa24634`)
- Runtime: crates.io/crates/rten
- Windows OCR and its language packs: learn.microsoft.com/uwp/api/windows.media.ocr.ocrengine
- `ocrs`: github.com/robertknight/ocrs
