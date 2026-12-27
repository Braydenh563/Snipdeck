# ADR-0004: OS-native OCR, optional RapidOCR pack

- Status: Superseded by ADR-0009 (2026-12-22): nothing may be downloaded by the user

## Decision
Default OCR = `Windows.Media.Ocr` (macOS: Vision). Optional **RapidOCR** backend (ONNX via `ort`) downloaded on demand as a signed, hash-verified pack. Behind an `OcrEngine` trait.

## Consequences
Zero installer cost by default; better accuracy available for those who want it; no ML shipped unless chosen.
