#!/usr/bin/env python3
"""Measures the poster set against the Store and GitHub rules; exits 1 on any failure.

    python3 scripts/promo_posters_check.py docs/promo/posters

Per file: pixel size and file size; that the free zone (the bottom third of Store art, the bottom quarter of Store
screenshots) holds no content, found as hard edges (a step over 6 levels between neighbouring pixels; the soft gradient,
glow and window shadows have none); and the WCAG contrast of each text block (needs 4.5:1), measured as the colour of the
pixels farthest from the median background colour inside a fixed rectangle. The rectangles follow the layouts in
promo_posters.py: move them with it.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

MB = 1_000_000
# glob -> (size, max bytes, free zone starts at this fraction of the height or None, [(label, text rectangle x0,y0,x1,y1)])
SPEC = {
    "store-hero-*.png": ((3840, 2160), 50 * MB, 2 / 3, []),
    "store-poster-*.png": ((1440, 2160), 50 * MB, 2 / 3, [("name", (500, 100, 1340, 330)), ("tagline", (100, 345, 1340, 520))]),
    "store-box-*.png": ((2160, 2160), 50 * MB, 2 / 3, [("name", (1000, 120, 2100, 390)), ("tagline", (100, 440, 2060, 570))]),
    # tall narrow windows (panel, fill, symbols, settings) have the caption beside them, the rest above
    "store-screenshot-*-panel.png": ((3840, 2160), 50 * MB, 3 / 4, [("caption", (290, 500, 1450, 1100))]),
    "store-screenshot-*-fill.png": ((3840, 2160), 50 * MB, 3 / 4, [("caption", (290, 500, 1450, 1100))]),
    "store-screenshot-*-symbols.png": ((3840, 2160), 50 * MB, 3 / 4, [("caption", (290, 500, 1450, 1100))]),
    "store-screenshot-*-settings.png": ((3840, 2160), 50 * MB, 3 / 4, [("caption", (290, 500, 1450, 1100))]),
    "store-screenshot-*-main.png": ((3840, 2160), 50 * MB, 3 / 4, [("caption", (300, 100, 3540, 270))]),
    "store-screenshot-*-picker.png": ((3840, 2160), 50 * MB, 3 / 4, [("caption", (300, 100, 3540, 270))]),
    "store-screenshot-*-editor.png": ((3840, 2160), 50 * MB, 3 / 4, [("caption", (300, 100, 3540, 270))]),
    "github-social-preview.png": ((1280, 640), 1 * MB, None, [("name", (205, 200, 590, 310)), ("tagline", (72, 330, 560, 450))]),
    "readme-banner-*.png": ((1280, 400), 50 * MB, None, [("name", (185, 100, 560, 185)), ("tagline", (72, 205, 560, 310))]),
}


def lum(c: np.ndarray) -> float:
    c = c / 255.0
    c = np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
    return float(0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2])


def contrast(a: np.ndarray, b: np.ndarray) -> float:
    la, lb = sorted((lum(a), lum(b)), reverse=True)
    return (la + 0.05) / (lb + 0.05)


def text_contrast(px: np.ndarray, rect: tuple) -> float:
    x0, y0, x1, y1 = rect
    r = px[y0:y1, x0:x1].reshape(-1, 3).astype(float)
    bg = np.median(r, axis=0)
    d = np.abs(r - bg).sum(axis=1)
    k = max(10, int(len(d) * 0.003))
    fg = r[np.argsort(d)[-k:]].mean(axis=0)
    return contrast(fg, bg)


def edges_in(px: np.ndarray, y0: int) -> int:
    z = px[y0:].astype(int)
    dx = np.abs(np.diff(z, axis=1)).max(axis=2) > 6
    dy = np.abs(np.diff(z, axis=0)).max(axis=2) > 6
    return int(dx.sum() + dy.sum())


def main() -> int:
    d = Path(sys.argv[1])
    bad = 0
    seen: set[Path] = set()
    for pat, (size, cap, free, texts) in SPEC.items():
        for p in sorted(d.glob(pat)):
            seen.add(p)
            im = Image.open(p)
            notes = []
            if im.size != size:
                notes.append(f"size {im.size} != {size}")
            if im.mode not in ("RGB", "L"):
                notes.append(f"mode {im.mode} (no transparency allowed)")
            if p.stat().st_size >= cap:
                notes.append(f"{p.stat().st_size} bytes >= {cap}")
            px = np.asarray(im.convert("RGB"))
            if "screenshot" in p.name:  # the Store: no extremely light or dark colours (backdrop, read at the corners)
                y = lum(px[5, 5].astype(float)) ** 0.5 * 255
                if not 40 <= y <= 215:
                    notes.append(f"backdrop too {'dark' if y < 40 else 'light'} ({y:.0f})")
            line = f"{p.name:44} {im.size[0]}x{im.size[1]} {p.stat().st_size / 1e3:7.0f} KB"
            if "screenshot" in p.name:
                line += f"  bg {lum(px[5, 5].astype(float)) ** 0.5 * 255:.0f}"
            if free is not None:
                n = edges_in(px, round(im.height * free))
                line += f"  free-zone edges {n}"
                if n:
                    notes.append(f"{n} edge pixels below y={round(im.height * free)}")
            for label, rect in texts:
                c = text_contrast(px, rect)
                line += f"  {label} {c:.1f}:1"
                if c < 4.5:
                    notes.append(f"{label} contrast {c:.2f} < 4.5")
            print(("FAIL " if notes else "ok   ") + line + ("   <- " + "; ".join(notes) if notes else ""))
            bad += bool(notes)
    extra = sorted(set(d.glob("*.png")) - seen)
    for p in extra:
        print(f"note {p.name}: no rule for this file")
    n = sum(1 for _ in seen)
    shots = len(list(d.glob("store-screenshot-*.png")))
    if not 5 <= shots <= 8:
        print(f"FAIL {shots} Store screenshots (5-8 wanted)")
        bad += 1
    print(f"{n} files, {bad} failing")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
