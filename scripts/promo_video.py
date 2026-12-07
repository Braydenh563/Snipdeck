#!/usr/bin/env python3
"""Builds the promo video (docs/promo/script.md) from the app's own 2x test renders.

One command, from the repo root:

    python3 scripts/promo_video.py                      # render goldens at 2x, compose, encode
    python3 scripts/promo_video.py --shots /tmp/shots   # reuse renders already there

Steps: (1) `cargo test -p snipdeck-ui` with SNIPDECK_SHOT_SCALE=2 SNIPDECK_SHOTS_DIR (as readme_shots.py
documents; test failures from the 2x scale are ignored); (2) a timeline of clips (title card, real app renders
with an eased camera that pushes onto the feature the caption names, end card) is drawn frame by frame; (3) ffmpeg
encodes, through a pipe, three files in docs/promo/:

    snipdeck-promo.mp4          1920x1080, H.264 yuv420p, 30 fps, +faststart
    snipdeck-promo-square.mp4   1080x1080, same encode, re-framed on each feature (social feeds)
    snipdeck-promo.gif          small teaser of the 16:9 cut (aim under 8 MB)

Only real Snipdeck renders appear: no mocked UI, no other brand. No audio; add music only if licence-free, and
credit it in docs/promo/script.md.

Needs: python3 with pillow, ffmpeg on PATH (`apt-get install -y ffmpeg`; Windows: `winget install ffmpeg`).
Output over 5 MB is gitignored (docs/promo/.gitignore); commit only the script and storyboard.
Env: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1.
"""

import argparse
import math
import os
import shutil
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs" / "promo"
FONTS = ROOT / "crates" / "snipdeck-ui" / "fonts"
ICON = ROOT / "assets" / "logo" / "snipdeck.ico"
FPS = 30
SS = 2  # the stage is drawn at 2x so a camera push never upsamples past the 2x renders
T_X = 0.5  # seconds of overlap between two clips (the transition)

# DESIGN.md palette: warm paper and ink, one blue accent.
BG = {"light": ((245, 243, 241), (222, 220, 216)), "dark": ((32, 30, 27), (17, 15, 13))}
INK = {"light": (23, 22, 19), "dark": (235, 233, 231)}
ACCENT = (40, 112, 212)  # blue-600
ACCENT_SOFT = (116, 172, 255)  # blue-400, readable on the dark card
CARD = (23, 22, 19)  # lower-third panel: neutral-850, reads on light and dark stages
CARD_EDGE = (62, 60, 57)
TAGLINE = "Your snippets, one click from any app"  # README tagline


@dataclass(frozen=True)
class Fmt:
    """One output shape. Everything below is in output pixels of this format."""

    name: str
    w: int
    h: int
    pad: int  # empty space kept around the window in the wide view
    band: int  # space under the window kept for the lower third in the wide view
    cap: int  # caption type size
    kick: int  # kicker type size
    margin: int  # lower-third inset from the left and bottom edges
    max_zoom: float


WIDE = Fmt("wide", 1920, 1080, pad=90, band=190, cap=50, kick=24, margin=84, max_zoom=2.2)
SQUARE = Fmt("square", 1080, 1080, pad=44, band=250, cap=46, kick=23, margin=48, max_zoom=2.6)

# ---- timeline -------------------------------------------------------------------------------------------------
# A Shot is (render name, theme, seconds, focus). `focus` is the part of the render the caption names, as fractions
# (x0, y0, x1, y1) of the window; the camera eases onto it. None keeps the wide view. A Beat groups Shots under one
# animated lower-third caption. `wipe` swaps light for dark in place instead of cross-fading.


@dataclass(frozen=True)
class Shot:
    name: str
    theme: str
    secs: float
    focus: tuple[float, float, float, float] | None = None
    wipe: bool = False  # transition into this shot is a left-to-right theme wipe (same framing as the last shot)
    keep: bool = False  # start already on `focus` (continues the previous shot's framing)


@dataclass(frozen=True)
class Beat:
    kicker: str
    caption: str
    shots: tuple[Shot, ...]


BEATS = [
    Beat("YOUR LIBRARY", "Everything you retype, one click away.", (
        Shot("main", "light", 3.4, (0.0, 0.1, 1.0, 0.9)),
        Shot("main-tile", "light", 2.6, (0.0, 0.1, 1.0, 0.9)),
    )),
    Beat("CAPTURE", "Copy it once. Snipdeck keeps it.", (
        Shot("panel-recent-rows", "light", 4.2, (0.0, 0.0, 1.0, 0.7)),
    )),
    Beat("THE PANEL", "Open it anywhere, pick, and it pastes.", (
        Shot("panel", "light", 3.0, (0.0, 0.0, 1.0, 0.6)),
        Shot("panel-suggest", "light", 3.0, (0.0, 0.0, 1.0, 0.6)),
    )),
    Beat("TEMPLATES", "Templates ask for the blanks, then fill them in.", (
        Shot("item-editor-template", "light", 3.2, (0.0, 0.2, 1.0, 0.8)),
        Shot("fill", "light", 3.0, (0.0, 0.0, 1.0, 0.8)),
    )),
    Beat("SYMBOLS", "Symbols, kaomoji and characters, searchable.", (
        Shot("symbols-emoji-420", "light", 2.6, (0.0, 0.0, 1.0, 0.7)),
        Shot("symbols-characters-320", "light", 2.6, (0.0, 0.0, 1.0, 0.7)),
    )),
    Beat("BOARDS AND LISTS", "Boards and lists keep it all in order.", (
        Shot("main-group", "light", 2.6, (0.0, 0.0, 0.6, 1.0)),
        Shot("main-nested-groups", "light", 2.6, (0.0, 0.0, 0.6, 1.0)),
    )),
    Beat("KEYBOARD FIRST", "Every action has a key. Mouse optional.", (
        Shot("palette", "light", 3.6, (0.1, 0.0, 0.9, 0.7)),
    )),
    Beat("YOUR LOOK", "Light, dark and high contrast.", (
        Shot("main", "light", 1.6),
        Shot("main", "dark", 1.8, wipe=True),
        Shot("main-nested-groups-high-contrast", "light", 2.2),
    )),
]
TITLE_SECS, END_SECS = 3.4, 4.6


# ---- helpers --------------------------------------------------------------------------------------------------
def clamp01(x: float) -> float:
    return 0.0 if x < 0 else 1.0 if x > 1 else x


def ease_io(x: float) -> float:  # easeInOutCubic: slow start, slow stop
    x = clamp01(x)
    return 4 * x * x * x if x < 0.5 else 1 - (-2 * x + 2) ** 3 / 2


def ease_out(x: float) -> float:  # easeOutCubic: arrives softly
    return 1 - (1 - clamp01(x)) ** 3


def ease_in(x: float) -> float:
    return clamp01(x) ** 3


def font(size: int, weight: str = "Regular") -> ImageFont.FreeTypeFont:
    """The app's own IBM Plex Sans, so the type matches the UI; system fonts only if the files are gone."""
    names = [str(FONTS / f"IBMPlexSans-{weight}.ttf"), "DejaVuSans.ttf"]
    for n in names:
        try:
            return ImageFont.truetype(n, size)
        except OSError:
            continue
    return ImageFont.load_default(size)


def gradient(theme: str, size: tuple[int, int]) -> Image.Image:
    top, bot = BG[theme]
    ramp = Image.linear_gradient("L").resize(size)
    return Image.composite(Image.new("RGB", size, bot), Image.new("RGB", size, top), ramp)


def text_layer(text: str, f: ImageFont.FreeTypeFont, fill: tuple, tracking: float = 0.0) -> Image.Image:
    """Tight RGBA layer of one line of text; `tracking` adds pixels between letters (small caps kickers)."""
    if tracking:
        widths = [f.getlength(c) + tracking for c in text]
        w = math.ceil(sum(widths))
    else:
        w = math.ceil(f.getlength(text))
    asc, desc = f.getmetrics()
    layer = Image.new("RGBA", (w + 4, asc + desc + 4), fill[:3] + (0,))
    d = ImageDraw.Draw(layer)
    if tracking:
        x = 2.0
        for c, cw in zip(text, widths):
            d.text((x, 2), c, font=f, fill=fill)
            x += cw
    else:
        d.text((2, 2), text, font=f, fill=fill)
    return layer


def with_alpha(layer: Image.Image, a: float) -> Image.Image:
    if a >= 0.999:
        return layer
    out = layer.copy()
    out.putalpha(layer.getchannel("A").point(lambda v: int(v * a)))
    return out


def paste(canvas: Image.Image, layer: Image.Image, xy: tuple[float, float], a: float = 1.0) -> None:
    if a <= 0.003:
        return
    canvas.alpha_composite(with_alpha(layer, a), (round(xy[0]), round(xy[1])))


def wrap(text: str, f: ImageFont.FreeTypeFont, max_w: int) -> list[str]:
    lines, cur = [], ""
    for word in text.split():
        trial = f"{cur} {word}".strip()
        if cur and f.getlength(trial) > max_w:
            lines.append(cur)
            cur = word
        else:
            cur = trial
    return lines + [cur]


# ---- clips: anything with a duration and a frame(t) ----------------------------------------------------------
class Stage:
    """A render on its themed backdrop, drawn at SS x with room around it so the camera can travel."""

    def __init__(self, im: Image.Image, theme: str, fmt: Fmt):
        self.fmt, self.theme = fmt, theme
        w, h = fmt.w, fmt.h
        area_w, area_h = w - 2 * fmt.pad, h - fmt.pad - fmt.band
        k = min(area_w / im.width, area_h / im.height, 1.3)
        ww, wh = round(im.width * k), round(im.height * k)
        # window rectangle on the wide view, in output pixels (canvas has `m` extra on every side)
        self.m = (round(w * 0.25), round(h * 0.25))
        wx = self.m[0] + (w - ww) // 2
        wy = self.m[1] + fmt.pad + (area_h - wh) // 2
        self.win = (wx, wy, wx + ww, wy + wh)
        cw, ch = w + 2 * self.m[0], h + 2 * self.m[1]
        canvas = gradient(theme, (cw * SS, ch * SS)).convert("RGBA")
        win = im.convert("RGBA").resize((ww * SS, wh * SS), Image.LANCZOS)
        r = 14 * SS
        pad = 90 * SS
        sh = Image.new("RGBA", (win.width + 2 * pad, win.height + 2 * pad), (0, 0, 0, 0))
        ImageDraw.Draw(sh).rounded_rectangle(
            (pad, pad + 16 * SS, pad + win.width, pad + win.height + 16 * SS), r,
            fill=(0, 0, 0, 170 if theme == "dark" else 70))
        sh = sh.filter(ImageFilter.GaussianBlur(30 * SS))
        mask = Image.new("L", win.size, 0)
        ImageDraw.Draw(mask).rounded_rectangle((0, 0, win.width - 1, win.height - 1), r, fill=255)
        win.putalpha(mask)
        sh.alpha_composite(win, (pad, pad))
        canvas.alpha_composite(sh, (wx * SS - pad, wy * SS - pad))
        self.img = canvas.convert("RGB")

    def view(self, cx: float, cy: float, width: float) -> Image.Image:
        """Output frame for a camera centred on canvas point (cx, cy), `width` canvas pixels wide."""
        f = self.fmt
        vh = width * f.h / f.w
        cw, ch = f.w + 2 * self.m[0], f.h + 2 * self.m[1]
        x0 = min(max(cx - width / 2, 0), cw - width)
        y0 = min(max(cy - vh / 2, 0), ch - vh)
        box = (x0 * SS, y0 * SS, (x0 + width) * SS, (y0 + vh) * SS)
        return self.img.resize((f.w, f.h), Image.LANCZOS, box=box)

    def focus_cam(self, focus: tuple[float, float, float, float] | None) -> tuple[float, float, float]:
        """(cx, cy, width) that frames `focus`, keeping it above the lower third."""
        f = self.fmt
        wide = (self.m[0] + f.w / 2, self.m[1] + f.h / 2, float(f.w))
        if focus is None:
            return wide
        wx0, wy0, wx1, wy1 = self.win
        fx0, fx1 = wx0 + focus[0] * (wx1 - wx0), wx0 + focus[2] * (wx1 - wx0)
        fy0, fy1 = wy0 + focus[1] * (wy1 - wy0), wy0 + focus[3] * (wy1 - wy0)
        need_w = max((fx1 - fx0) * 1.1, (fy1 - fy0) * 1.18 * f.w / f.h)
        width = min(max(need_w, f.w / f.max_zoom), f.w)
        vh = width * f.h / f.w
        # focus sits in the upper part of the frame: the lower third covers the bottom ~22%
        return ((fx0 + fx1) / 2, (fy0 + fy1) / 2 + 0.08 * vh, width)


class ShotClip:
    def __init__(self, shot: Shot, fmt: Fmt, shots: Path, wide_first: bool):
        self.shot, self.fmt, self.secs = shot, fmt, shot.secs
        self.shots, self.stage = shots, None

    def load(self) -> None:
        s = self.shot
        f = self.shots / f"{s.name}-{s.theme}.png"
        if not f.exists():
            f = self.shots / f"{s.name}.png"  # themeless renders (high contrast)
        if not f.exists():
            sys.exit(f"missing render {f.name}: re-run without --shots, or fix BEATS")
        self.stage = Stage(Image.open(f).convert("RGB"), s.theme, self.fmt)

    def free(self) -> None:
        self.stage = None

    def frame(self, t: float) -> Image.Image:
        if self.stage is None:
            self.load()
        st, s = self.stage, self.shot
        goal = st.focus_cam(s.focus)
        start = goal if s.keep or s.wipe else st.focus_cam(None)
        if s.focus is None:
            start = goal
        # eased move over the first 60% of the shot, then a very slow push so nothing ever freezes
        u = ease_io((t - 0.15) / max(0.1, self.secs * 0.6))
        cx = start[0] + (goal[0] - start[0]) * u
        cy = start[1] + (goal[1] - start[1]) * u
        wd = math.exp(math.log(start[2]) + (math.log(goal[2]) - math.log(start[2])) * u)
        wd *= 1 - 0.035 * ease_io(t / self.secs)
        return st.view(cx, cy, wd)


class TitleClip:
    secs = TITLE_SECS

    def __init__(self, fmt: Fmt):
        self.fmt = fmt
        ico = Image.open(ICON)
        ico.size = (256, 256)
        self.icon = ico.convert("RGBA").resize((round(fmt.h * 0.2),) * 2, Image.LANCZOS)
        self.word = text_layer("Snipdeck", font(round(fmt.h * 0.115), "SemiBold"), INK["light"] + (255,))
        self.tag = text_layer(TAGLINE, font(round(fmt.h * 0.043), "Regular"), (93, 90, 87, 255))
        self.bg = gradient("light", (fmt.w, fmt.h)).convert("RGBA")

    def frame(self, t: float) -> Image.Image:
        f = self.fmt
        c = self.bg.copy()
        stack_h = self.icon.height + 34 + self.word.height + 14 + self.tag.height
        y = (f.h - stack_h) / 2 - f.h * 0.02
        parts = [(self.icon, 0.0), (self.word, 0.25), (self.tag, 0.55)]
        for layer, delay in parts:
            p = ease_out((t - delay) / 0.9)
            drift = 8 * ease_io(t / self.secs)
            paste(c, layer, ((f.w - layer.width) / 2, y + (1 - p) * 26 - drift), p)
            y += layer.height + (34 if layer is self.icon else 14)
        return c.convert("RGB")


class EndClip:
    secs = END_SECS

    def __init__(self, fmt: Fmt):
        self.fmt = fmt
        ico = Image.open(ICON)
        ico.size = (256, 256)
        self.icon = ico.convert("RGBA").resize((round(fmt.h * 0.15),) * 2, Image.LANCZOS)
        self.word = text_layer("Snipdeck", font(round(fmt.h * 0.1), "SemiBold"), INK["dark"] + (255,))
        self.tag = text_layer(TAGLINE, font(round(fmt.h * 0.04), "Regular"), (160, 158, 154, 255))
        fb = font(round(fmt.h * 0.043), "SemiBold")
        label = text_layer("Download for Windows", fb, (255, 255, 255, 255))
        px, py = round(fmt.h * 0.05), round(fmt.h * 0.026)
        btn = Image.new("RGBA", (label.width + 2 * px, label.height + 2 * py), (0, 0, 0, 0))
        ImageDraw.Draw(btn).rounded_rectangle((0, 0, btn.width - 1, btn.height - 1), btn.height // 2, fill=ACCENT + (255,))
        btn.alpha_composite(label, (px, py))
        self.btn = btn
        fs = font(round(fmt.h * 0.03), "Regular")
        self.sub = text_layer("Free and open source  ·  Windows 10 and 11", fs, (160, 158, 154, 255))
        self.url = text_layer("github.com/Braydenh563/Snipdeck", fs, ACCENT_SOFT + (255,))
        self.bg = gradient("dark", (fmt.w, fmt.h)).convert("RGBA")

    def frame(self, t: float) -> Image.Image:
        f = self.fmt
        c = self.bg.copy()
        gaps = [(self.icon, 0.0, 30), (self.word, 0.2, 10), (self.tag, 0.45, round(f.h * 0.06)),
                (self.btn, 0.95, 26), (self.sub, 1.25, 8), (self.url, 1.4, 0)]
        total = sum(g[0].height + g[2] for g in gaps) - gaps[-1][2]
        y = (f.h - total) / 2
        for layer, delay, gap in gaps:
            p = ease_out((t - delay) / 0.8)
            drift = 6 * ease_io(t / self.secs)
            paste(c, layer, ((f.w - layer.width) / 2, y + (1 - p) * 22 - drift), p)
            y += layer.height + gap
        return c.convert("RGB")


# ---- lower-third captions ------------------------------------------------------------------------------------
class LowerThird:
    """Kicker + caption on a dark card with an accent edge; slides up and fades in, then fades and drops out."""

    IN, OUT = 0.5, 0.3

    def __init__(self, beat: Beat, fmt: Fmt, t_in: float, t_out: float):
        self.t_in, self.t_out = t_in, t_out
        self.fmt = fmt
        fc, fk = font(fmt.cap, "SemiBold"), font(fmt.kick, "Medium")
        inner = fmt.w - 2 * fmt.margin - 2 * 40 - 16 - 30
        lines = wrap(beat.caption, fc, inner)
        kick = text_layer(beat.kicker, fk, ACCENT_SOFT + (255,), tracking=fmt.kick * 0.16)
        rows = [text_layer(ln, fc, (251, 250, 247, 255)) for ln in lines]
        gap = round(fmt.cap * 0.1)
        tw = max([r.width for r in rows] + [kick.width])
        th = kick.height + 6 + sum(r.height for r in rows) + gap * (len(rows) - 1)
        px, py = 40, 26
        bar = 6  # accent bar on the left, inset from the rounded corner
        w, h = tw + 2 * px + bar + 10, th + 2 * py
        # card drawn at 3x and shrunk so the rounded corners and the border are clean
        k = 3
        card = Image.new("RGBA", (w * k, h * k), (0, 0, 0, 0))
        d = ImageDraw.Draw(card)
        d.rounded_rectangle((0, 0, w * k - 1, h * k - 1), 20 * k, fill=CARD + (238,), outline=CARD_EDGE + (255,), width=k)
        d.rounded_rectangle((26 * k, py * k, (26 + bar) * k, (h - py) * k), 3 * k, fill=ACCENT_SOFT + (255,))
        card = card.resize((w, h), Image.LANCZOS)
        x, y = 26 + bar + 22, py
        card.alpha_composite(kick, (x, y))
        y += kick.height + 6
        for r in rows:
            card.alpha_composite(r, (x, y))
            y += r.height + gap
        self.card = card
        self.pos = (fmt.margin, fmt.h - fmt.margin - h)

    def draw(self, canvas: Image.Image, t: float) -> Image.Image:
        if t < self.t_in or t > self.t_out + self.OUT:
            return canvas
        if t < self.t_in + self.IN:
            p = ease_out((t - self.t_in) / self.IN)
            a, dy = p, (1 - p) * 34
        elif t > self.t_out:
            p = ease_in((t - self.t_out) / self.OUT)
            a, dy = 1 - p, p * 14
        else:
            a, dy = 1.0, 0.0
        rgba = canvas.convert("RGBA")
        paste(rgba, self.card, (self.pos[0], self.pos[1] + dy), a)
        return rgba.convert("RGB")


# ---- timeline assembly ---------------------------------------------------------------------------------------
@dataclass
class Placed:
    clip: object
    start: float
    wipe: bool = False

    @property
    def end(self) -> float:
        return self.start + self.clip.secs


def build(fmt: Fmt, shots: Path) -> tuple[list[Placed], list[LowerThird], float]:
    placed: list[Placed] = []
    thirds: list[LowerThird] = []
    t = 0.0

    def add(clip, wipe=False):
        nonlocal t
        p = Placed(clip, t, wipe)
        placed.append(p)
        t = p.end - T_X
        return p

    add(TitleClip(fmt))
    for beat in BEATS:
        first = None
        last = None
        for i, s in enumerate(beat.shots):
            prev_same = placed[-1].clip.shot if isinstance(placed[-1].clip, ShotClip) else None
            keep = s.wipe or (prev_same is not None and prev_same.name == s.name)
            p = add(ShotClip(Shot(s.name, s.theme, s.secs, s.focus, s.wipe, keep), fmt, shots, i == 0), s.wipe)
            first, last = first or p, p
        thirds.append(LowerThird(beat, fmt, first.start + T_X + 0.1, last.end - T_X - 0.45))
    add(EndClip(fmt))
    return placed, thirds, placed[-1].end


def wipe_mask(fmt: Fmt, p: float) -> Image.Image:
    """Soft-edged mask: white left of a front sweeping left to right."""
    edge = round(fmt.w * 0.12)
    x = round(-edge + (fmt.w + 2 * edge) * ease_io(p))
    m = Image.new("L", (fmt.w, fmt.h), 0)
    ramp = Image.linear_gradient("L").transpose(Image.ROTATE_270).resize((edge, fmt.h))  # white left, black right
    m.paste(255, (0, 0, max(0, min(fmt.w, x)), fmt.h))
    m.paste(ramp, (x, 0))
    return m


def frame_at(placed: list[Placed], thirds: list[LowerThird], fmt: Fmt, t: float) -> Image.Image:
    live = [p for p in placed if p.start <= t < p.end] or [placed[-1]]
    if len(live) == 1:
        im = live[0].clip.frame(t - live[0].start)
    else:
        a, b = live[0], live[-1]
        im_a = a.clip.frame(t - a.start)
        im_b = b.clip.frame(t - b.start)
        p = clamp01((t - b.start) / T_X)
        if b.wipe:
            im = Image.composite(im_b, im_a, wipe_mask(fmt, p))
        else:
            im = Image.blend(im_a, im_b, ease_io(p))
    for lt in thirds:
        im = lt.draw(im, t)
    for p in placed:
        if t >= p.end + 0.5 and hasattr(p.clip, "free"):
            p.clip.free()
    return im


# ---- encoding ------------------------------------------------------------------------------------------------
def encoder(fmt: Fmt, out: Path) -> subprocess.Popen:
    cmd = ["ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{fmt.w}x{fmt.h}",
           "-r", str(FPS), "-i", "-", "-an",
           "-vf", "scale=out_color_matrix=bt709:out_range=tv:flags=lanczos,format=yuv420p",
           "-c:v", "libx264", "-profile:v", "high", "-preset", "slow", "-crf", "18", "-g", str(FPS * 2),
           "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv",
           "-r", str(FPS), "-movflags", "+faststart", str(out)]
    return subprocess.Popen(cmd, stdin=subprocess.PIPE)


def render(fmt: Fmt, shots: Path, out: Path, stills: Path | None) -> float:
    placed, thirds, total = build(fmt, shots)
    n = round(total * FPS)
    enc = encoder(fmt, out)
    still_at = {round(x * FPS) for x in (1.5, 8.0, 14.0, 20.0, 26.0, 32.0, 38.0, total - 1.5)} if stills else set()
    for i in range(n):
        im = frame_at(placed, thirds, fmt, i / FPS)
        enc.stdin.write(im.tobytes())
        if i in still_at:
            stills.mkdir(parents=True, exist_ok=True)
            im.save(stills / f"{fmt.name}-{i / FPS:05.1f}s.png")
    enc.stdin.close()
    if enc.wait() != 0:
        sys.exit("ffmpeg failed")
    return total


def make_gif(mp4: Path, gif: Path) -> None:
    """Small teaser: 12 fps, 640 wide, a shared 96-colour palette tuned for flat UI frames."""
    vf = ("fps=12,scale=640:-1:flags=lanczos,split[a][b];"
          "[a]palettegen=max_colors=96:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle")
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", str(mp4), "-vf", vf, "-loop", "0", str(gif)], check=True)


def render_shots(shots: Path) -> None:
    env = dict(os.environ, SNIPDECK_SHOT_SCALE="2", SNIPDECK_SHOTS_DIR=str(shots))
    for k, v in (("CARGO_PROFILE_DEV_DEBUG", "0"), ("CARGO_PROFILE_TEST_DEBUG", "0"),
                 ("CARGO_INCREMENTAL", "0"), ("CARGO_BUILD_JOBS", "1")):
        env.setdefault(k, v)
    shots.mkdir(parents=True, exist_ok=True)
    # Failures at 2x are expected (goldens are 1x); the renders are written before the compare.
    subprocess.run(["cargo", "test", "-p", "snipdeck-ui", "--no-fail-fast", "--locked", "--",
                    "--test-threads=4"], cwd=ROOT, env=env, check=False)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--shots", type=Path, help="directory of 2x renders to reuse (skips cargo)")
    ap.add_argument("--stills", type=Path, help="also write frames at fixed timestamps here, for review")
    ap.add_argument("--only", choices=("wide", "square"), help="render just one cut (no GIF for square)")
    ap.add_argument("--out", type=Path, default=OUT, help="output directory (default docs/promo)")
    args = ap.parse_args()
    if not shutil.which("ffmpeg"):
        sys.exit("ffmpeg not found: apt-get install -y ffmpeg")
    shots = args.shots
    if shots is None:
        shots = Path(tempfile.mkdtemp(prefix="snipdeck-shots-"))
        render_shots(shots)
    args.out.mkdir(parents=True, exist_ok=True)
    outs = []
    if args.only in (None, "wide"):
        mp4 = args.out / "snipdeck-promo.mp4"
        total = render(WIDE, shots, mp4, args.stills)
        print(f"wide: {total:.1f} s")
        gif = args.out / "snipdeck-promo.gif"
        make_gif(mp4, gif)
        outs += [mp4, gif]
    if args.only in (None, "square"):
        sq = args.out / "snipdeck-promo-square.mp4"
        total = render(SQUARE, shots, sq, args.stills)
        print(f"square: {total:.1f} s")
        outs.append(sq)
    for p in outs:
        print(f"{p}  {p.stat().st_size / 1e6:.1f} MB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
