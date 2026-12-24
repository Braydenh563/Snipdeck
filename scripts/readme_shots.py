#!/usr/bin/env python3
"""Frames 2x renders of the goldens into the README screenshots in docs/images.

Render first (any test failures from the 2x scale are expected and ignored):

    SNIPDECK_SHOT_SCALE=2 SNIPDECK_SHOTS_DIR=/tmp/shots \\
        cargo test -p snipdeck-ui --no-fail-fast -- --test-threads=4
    pip install pillow pyoxipng
    python3 scripts/readme_shots.py /tmp/shots

Also writes the Microsoft Store screenshots to docs/images/store/: the same framed shots, scaled
down if they do not fit and centred on an opaque 1920x1080 canvas (the Store wants at least
1366x768; the README shots are narrower or shorter than that). They are never scaled up.

Each shot gets rounded corners, a hairline border and a soft shadow on a transparent
background, so it sits well on GitHub's light and dark pages. The hero image composes the
Main window with the Panel and the Picker in front of it.
"""

import io
import sys
from pathlib import Path

import oxipng  # pip install pyoxipng
from PIL import Image, ImageDraw, ImageFilter

OUT = Path(__file__).resolve().parent.parent / "docs" / "images"
STORE_OUT = OUT / "store"
RADIUS = 20  # 10 logical px at 2x
PAD = 48  # room for the shadow

# README name -> golden name (rendered as <golden>-light.png / <golden>-dark.png).
SHOTS = {
    "main": "main",
    "main-tile": "main-tile",
    "panel": "panel",
    "picker": "picker",
    "fill": "fill",
    "editor": "item-editor-text",
    "settings": "settings",
    "editor-tools": "item-editor-text-tools",
}

# These goldens exist in the light theme only.
LIGHT_ONLY = {"editor-tools"}


def rounded(im: Image.Image, dark: bool) -> Image.Image:
    im = im.convert("RGBA")
    mask = Image.new("L", im.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, im.width - 1, im.height - 1), RADIUS, fill=255)
    im.putalpha(mask)
    border = (255, 255, 255, 40) if dark else (0, 0, 0, 38)
    ImageDraw.Draw(im).rounded_rectangle(
        (0, 0, im.width - 1, im.height - 1), RADIUS, outline=border, width=2
    )
    return im


def shadow(size, dark: bool) -> Image.Image:
    w, h = size
    sh = Image.new("RGBA", (w + 2 * PAD, h + 2 * PAD), (0, 0, 0, 0))
    ImageDraw.Draw(sh).rounded_rectangle(
        (PAD, PAD + 12, PAD + w, PAD + h + 12), RADIUS, fill=(0, 0, 0, 150 if dark else 70)
    )
    return sh.filter(ImageFilter.GaussianBlur(22))


def framed(im: Image.Image, dark: bool) -> Image.Image:
    win = rounded(im, dark)
    canvas = shadow(win.size, dark)
    canvas.alpha_composite(win, (PAD, PAD))
    return canvas


STORE_SIZE = (1920, 1080)  # at least the Store's 1366x768 minimum
STORE_MARGIN = 64
STORE_SHOTS = ("main", "panel", "picker", "fill", "editor", "settings")
STORE_BACKGROUND = {"light": (238, 241, 246, 255), "dark": (22, 24, 29, 255)}


def store_shot(framed_im: Image.Image, theme: str) -> Image.Image:
    """`framed_im` centred on the Store canvas, scaled down (never up) to leave a margin."""
    box = (STORE_SIZE[0] - 2 * STORE_MARGIN, STORE_SIZE[1] - 2 * STORE_MARGIN)
    im = framed_im.copy()
    if im.width > box[0] or im.height > box[1]:
        im.thumbnail(box, Image.LANCZOS)
    canvas = Image.new("RGBA", STORE_SIZE, STORE_BACKGROUND[theme])
    canvas.alpha_composite(im, ((STORE_SIZE[0] - im.width) // 2, (STORE_SIZE[1] - im.height) // 2))
    return canvas


def trim_settings(im: Image.Image) -> Image.Image:
    # The Settings render is tall; show the top, which holds the everyday options. The cut aims
    # at 1300 px (2x) and moves to the middle of the nearest gap between two rows (a run of
    # one-colour rows, scrollbar excluded), so no row is clipped when the page above changes.
    target = 1300
    rgb = im.convert("RGB")
    best = None
    start = None
    for y in range(max(0, target - 160), min(rgb.height, target + 160) + 1):
        blank = y < rgb.height and len(rgb.crop((0, y, rgb.width - 40, y + 1)).getcolors(maxcolors=2) or ()) == 1
        if blank and start is None:
            start = y
        elif not blank and start is not None:
            if y - start >= 8 and (best is None or abs((y + start) // 2 - target) < abs(best - target)):
                best = (y + start) // 2
            start = None
    cut = best if best is not None else target
    return im.crop((0, 0, im.width, min(im.height, cut)))


def squeeze_blank(im: Image.Image, keep: int = 48) -> Image.Image:
    """Shortens the longest run of one-colour rows to `keep` px (2x), for a tall render with a blank middle."""
    rgb = im.convert("RGB")
    best, start = (0, 0), None
    for y in range(rgb.height + 1):
        blank = y < rgb.height and len(rgb.crop((0, y, rgb.width, y + 1)).getcolors(maxcolors=2) or ()) == 1
        if blank and start is None:
            start = y
        elif not blank and start is not None:
            best = max(best, (y - start, start))
            start = None
    run, at = best
    if run <= keep * 2:
        return im
    out = Image.new(im.mode, (im.width, im.height - run + keep))
    out.paste(im.crop((0, 0, im.width, at + keep // 2)), (0, 0))
    out.paste(im.crop((0, at + run - keep // 2, im.width, im.height)), (0, at + keep // 2))
    return out


def hero(src: Path, theme: str) -> Image.Image | None:
    try:
        main = Image.open(src / f"main-{theme}.png")
        panel = Image.open(src / f"panel-{theme}.png")
        picker = Image.open(src / f"picker-{theme}.png")
    except FileNotFoundError:
        return None
    dark = theme == "dark"
    m, p, k = framed(main, dark), framed(panel, dark), framed(picker, dark)
    w = m.width + p.width // 2
    h = max(m.height + k.height // 3, p.height + 80)
    out = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    out.alpha_composite(m, (0, 0))
    out.alpha_composite(k, (m.width // 2 - k.width // 2, m.height - (2 * k.height) // 3))
    out.alpha_composite(p, (w - p.width, 80))
    return out


def same_pixels(im: Image.Image, path: Path) -> bool:
    if not path.exists():
        return False
    old = Image.open(path).convert("RGBA")
    # tobytes, not getbbox(): on RGBA, getbbox() looks at alpha only and calls any opaque change "unchanged".
    return old.size == im.size and old.tobytes() == im.convert("RGBA").tobytes()


def save(im: Image.Image, path: Path) -> None:
    # An unchanged picture is left alone, so a rerun does not churn the repo with recompressed bytes.
    if same_pixels(im, path):
        print(f"{path.relative_to(OUT.parent.parent)}  unchanged")
        return
    # Lossless: a 256-colour palette flattens the light theme's selection tint into the page.
    buf = io.BytesIO()
    im.save(buf, "PNG")
    path.write_bytes(oxipng.optimize_from_memory(buf.getvalue(), level=4))
    print(f"{path.relative_to(OUT.parent.parent)}  {im.size}  {path.stat().st_size // 1024} KB")


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    src = Path(sys.argv[1])
    OUT.mkdir(parents=True, exist_ok=True)
    missing = []
    for name, golden in SHOTS.items():
        for theme in ("light",) if name in LIGHT_ONLY else ("light", "dark"):
            f = src / f"{golden}-{theme}.png"
            if not f.exists():
                missing.append(f.name)
                continue
            im = Image.open(f)
            if name == "settings":
                im = trim_settings(im)
            elif name == "editor-tools":
                im = squeeze_blank(im)
            shot = framed(im, theme == "dark")
            save(shot, OUT / f"{name}-{theme}.png")
            if name in STORE_SHOTS:
                STORE_OUT.mkdir(parents=True, exist_ok=True)
                save(store_shot(shot, theme), STORE_OUT / f"{name}-{theme}.png")
    for theme in ("light", "dark"):
        h = hero(src, theme)
        if h is not None:
            save(h, OUT / f"hero-{theme}.png")
    if missing:
        print("missing renders:", ", ".join(missing))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
