#!/usr/bin/env python3
"""Builds the promo video (docs/promo/script.md) from the app's own 2x test renders.

One command, from the repo root:

    python3 scripts/promo_video.py            # render goldens at 2x, compose, encode
    python3 scripts/promo_video.py --shots /tmp/shots   # reuse renders already there

Steps: (1) `cargo test -p snipdeck-ui` with SNIPDECK_SHOT_SCALE=2 SNIPDECK_SHOTS_DIR (as
readme_shots.py documents; test failures from the 2x scale are ignored); (2) each beat becomes a frame
sequence at 1920x1080 (slow push-in, cross-fades, one caption line); (3) ffmpeg encodes
docs/promo/snipdeck-promo.mp4 (H.264, yuv420p, 30 fps) and a short GIF.

Needs: python3 with pillow, ffmpeg on PATH (`apt-get install -y ffmpeg`; Windows: `winget install ffmpeg`).
Output over 5 MB is gitignored (docs/promo/.gitignore); commit only the script and storyboard.
No audio. Add music only if licence-free, and credit it in docs/promo/script.md.
Env: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1.
"""

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs" / "promo"
W, H, FPS = 1920, 1080, 30
XFADE = 0.5  # seconds of cross-fade between stills
CAPTION_H = 150  # reserved band at the bottom
STAGE = (W - 160, H - CAPTION_H - 60)  # where a window may sit

# Palette follows DESIGN.md loosely: a calm paper tone and ink, no third-party branding.
BG = {"light": ((236, 240, 246), (214, 222, 235)), "dark": ((26, 29, 36), (14, 16, 21))}
INK = {"light": (28, 33, 43), "dark": (240, 243, 248)}

# (caption, seconds, [(golden name, theme)]): seconds are split evenly over the stills.
BEATS = [
    ("Everything you retype, one click away.", 5, [("main", "light"), ("main-tile", "light")]),
    ("Copy it once. Snipdeck keeps it.", 9, [("panel-recent-rows", "light"), ("main", "light")]),
    ("Open the Panel anywhere, pick, and it pastes.", 9, [("panel", "light"), ("panel-suggest", "light")]),
    ("Templates ask for the blanks, then fill them in.", 8, [("item-editor-template", "light"), ("fill", "light")]),
    ("Symbols, kaomoji and characters, searchable.", 6, [("symbols-emoji-420", "light"), ("symbols-characters-320", "light")]),
    ("Boards and lists keep it all in order.", 7, [("main-group", "light"), ("main-nested-groups", "light")]),
    ("Every action has a key. Mouse optional.", 5, [("palette", "light"), ("panel-cards", "light")]),
    ("Light, dark and high contrast.", 5, [("main", "dark"), ("main-nested-groups-high-contrast", "light")]),
]
# Rows (2x px) cut off the top of a render. The Symbols goldens are built without a board name, so their
# Panel header shows a blank title; the video starts below the header instead.
CROP_TOP = {"symbols-emoji-420": 128, "symbols-characters-320": 128}
END_CARD = ("Snipdeck", "Your snippets, on a sticky note.", 4)


FONTS = ROOT / "crates" / "snipdeck-ui" / "fonts"


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    """The app's own IBM Plex Sans, so the captions match the UI; system fonts only if the files are gone."""
    names = [str(FONTS / ("IBMPlexSans-SemiBold.ttf" if bold else "IBMPlexSans-Regular.ttf"))]
    names += ["DejaVuSans-Bold.ttf" if bold else "DejaVuSans.ttf", "NotoSans-Regular.ttf"]
    for n in names:
        try:
            return ImageFont.truetype(n, size)
        except OSError:
            continue
    return ImageFont.load_default(size)


def background(theme: str) -> Image.Image:
    top, bot = BG[theme]
    col = Image.linear_gradient("L").resize((W, H))
    return Image.composite(Image.new("RGB", (W, H), bot), Image.new("RGB", (W, H), top), col)


def shadowed(win: Image.Image, theme: str) -> Image.Image:
    win = win.convert("RGBA")
    pad = 60
    sh = Image.new("RGBA", (win.width + 2 * pad, win.height + 2 * pad), (0, 0, 0, 0))
    r = 20
    ImageDraw.Draw(sh).rounded_rectangle(
        (pad, pad + 14, pad + win.width, pad + win.height + 14), r, fill=(0, 0, 0, 150 if theme == "dark" else 80)
    )
    sh = sh.filter(ImageFilter.GaussianBlur(26))
    mask = Image.new("L", win.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, win.width - 1, win.height - 1), r, fill=255)
    win.putalpha(mask)
    sh.alpha_composite(win, (pad, pad))
    return sh


def fit(im: Image.Image) -> Image.Image:
    """Scale to the stage (up to 1.25x so small windows are readable, never blurry past that)."""
    k = min(STAGE[0] / im.width, STAGE[1] / im.height, 1.25)
    return im.resize((max(1, round(im.width * k)), max(1, round(im.height * k))), Image.LANCZOS)


def still_frame(win: Image.Image, theme: str, t: float, caption: str | None, alpha_in: float = 1.0) -> Image.Image:
    """One frame: the window slowly pushing in (t in 0..1), with the caption."""
    zoom = 1.0 + 0.04 * t
    w = win.resize((round(win.width * zoom), round(win.height * zoom)), Image.BICUBIC)
    canvas = background(theme).convert("RGBA")
    x = (W - w.width) // 2
    y = (H - CAPTION_H - w.height) // 2 + 10
    canvas.alpha_composite(w, (x, y))
    if caption:
        d = ImageDraw.Draw(canvas)
        f = font(52, bold=True)
        tw = d.textlength(caption, font=f)
        d.text(((W - tw) / 2, H - CAPTION_H + 30), caption, font=f, fill=INK[theme] + (255,))
    return canvas.convert("RGB")


def end_card(t: float) -> Image.Image:
    canvas = background("dark")
    d = ImageDraw.Draw(canvas)
    f1, f2 = font(150, True), font(56)
    for text, f, y in (("Snipdeck", f1, 400), ("Your snippets, on a sticky note.", f2, 620)):
        tw = d.textlength(text, font=f)
        d.text(((W - tw) / 2, y - 10 * t), text, font=f, fill=INK["dark"])
    return canvas


def render_shots(shots: Path) -> None:
    env = dict(os.environ, SNIPDECK_SHOT_SCALE="2", SNIPDECK_SHOTS_DIR=str(shots))
    for k, v in (("CARGO_PROFILE_DEV_DEBUG", "0"), ("CARGO_PROFILE_TEST_DEBUG", "0"),
                 ("CARGO_INCREMENTAL", "0"), ("CARGO_BUILD_JOBS", "1")):
        env.setdefault(k, v)
    shots.mkdir(parents=True, exist_ok=True)
    # Failures at 2x are expected (goldens are 1x); the renders are written before the compare.
    subprocess.run(["cargo", "test", "-p", "snipdeck-ui", "--no-fail-fast", "--locked", "--",
                    "--test-threads=4"], cwd=ROOT, env=env, check=False)


def load(shots: Path, name: str, theme: str) -> Image.Image:
    f = shots / f"{name}-{theme}.png"
    if not f.exists():
        f = shots / f"{name}.png"  # themeless renders (high contrast)
    if not f.exists():
        sys.exit(f"missing render {f.name}: re-run without --shots, or fix BEATS")
    im = Image.open(f).convert("RGB")
    top = CROP_TOP.get(name, 0)
    return shadowed(fit(im.crop((0, top, im.width, im.height))), theme)


def encode(frames: Path, out: Path) -> None:
    mp4 = out / "snipdeck-promo.mp4"
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", str(FPS), "-i", str(frames / "%05d.png"),
                    "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "20", "-preset", "slow",
                    "-movflags", "+faststart", str(mp4)], check=True)
    gif = out / "snipdeck-promo.gif"
    vf = "fps=10,scale=640:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=96[p];[b][p]paletteuse=dither=bayer"
    # The GIF is a 20 s teaser: the first 20 s of the video.
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-t", "20", "-i", str(mp4), "-vf", vf, str(gif)], check=True)
    for p in (mp4, gif):
        print(f"{p.relative_to(ROOT)}  {p.stat().st_size // 1024} KB")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--shots", type=Path, help="directory of 2x renders to reuse (skips cargo)")
    ap.add_argument("--stills", type=Path, help="also write one still per beat here")
    args = ap.parse_args()
    if not shutil.which("ffmpeg"):
        sys.exit("ffmpeg not found: apt-get install -y ffmpeg")
    shots = args.shots
    if shots is None:
        shots = Path(tempfile.mkdtemp(prefix="snipdeck-shots-"))
        render_shots(shots)
    OUT.mkdir(parents=True, exist_ok=True)
    n = 0
    with tempfile.TemporaryDirectory(prefix="snipdeck-frames-") as tmp:
        frames = Path(tmp)

        def emit(im: Image.Image) -> None:
            nonlocal n
            im.save(frames / f"{n:05d}.png", compress_level=1)
            n += 1

        prev: Image.Image | None = None  # last frame of the previous beat, for the cross-fade
        for bi, (caption, secs, stills) in enumerate(BEATS):
            per = round(secs * FPS / len(stills))
            fade = round(XFADE * FPS)
            for si, (name, theme) in enumerate(stills):
                win = load(shots, name, theme)
                for i in range(per):
                    im = still_frame(win, theme, i / max(1, per - 1), caption)
                    if prev is not None and i < fade:
                        im = Image.blend(prev, im, (i + 1) / fade)
                    emit(im)
                    if si == 0 and i == per // 2 and args.stills:
                        args.stills.mkdir(parents=True, exist_ok=True)
                        im.save(args.stills / f"beat{bi}.png")
                prev = im
        card_n = round(END_CARD[2] * FPS)
        for i in range(card_n):
            im = end_card(i / (card_n - 1))
            if prev is not None and i < 15:
                im = Image.blend(prev, im, (i + 1) / 15)
            emit(im)
        if args.stills:
            im.save(args.stills / "end.png")
        print(f"{n} frames, {n / FPS:.1f} s")
        encode(frames, OUT)
    return 0


if __name__ == "__main__":
    sys.exit(main())
