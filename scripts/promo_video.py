#!/usr/bin/env python3
"""Builds the promo films (docs/promo/script.md) from the app's own 2x test renders.

One command, from the repo root (deterministic: the same renders give the same frames):

    python3 scripts/promo_video.py                      # render the scenes at 2x, compose, encode
    python3 scripts/promo_video.py --shots /tmp/shots   # reuse renders already there
    python3 scripts/promo_video.py --only tall          # one cut: wide | square | tall
    python3 scripts/promo_video.py --list               # print the shot list with timings

Steps: (1) `cargo test -p snipdeck-ui` with SNIPDECK_SHOT_SCALE=2 SNIPDECK_SHOTS_DIR (as scripts/release_shots.sh
does; the promo-only sequences come from crates/snipdeck-ui/tests/promo_scenes.rs); (2) a timeline of clips (title,
chapter cards, real app renders under an eased camera, split screens, a closing montage, end card) is drawn frame by
frame, in parallel segments; (3) ffmpeg encodes each cut. Written to docs/promo/:

    snipdeck-promo.mp4           1920x1080 master, H.264 high, yuv420p, 30 fps, +faststart
    snipdeck-promo-square.mp4    1080x1080 cut for feeds, re-framed on each feature
    snipdeck-promo-vertical.mp4  1080x1920 short of the best moments
    snipdeck-promo.gif           teaser of the master (under 8 MB)
    snipdeck-promo-poster.png    poster frame

Everything on screen is a real Snipdeck render. The overlays (cursor, click ripples, rings, spotlights, callout
labels, split-screen divider) are drawn on top and are meant to read as overlays; no UI is mocked. No audio.

Needs: python3 with pillow, ffmpeg on PATH (`apt-get install -y ffmpeg`; Windows: `winget install ffmpeg`).
Output over 5 MB is gitignored (docs/promo/.gitignore); commit only the script and storyboard.
Env: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1.
"""

import argparse
import math
import multiprocessing as mp
import os
import shutil
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs" / "promo"
FONTS = ROOT / "crates" / "snipdeck-ui" / "fonts"
ICON = ROOT / "assets" / "logo" / "snipdeck.ico"
FPS = 30
SS = 2  # the stage is drawn at 2x so a camera push never upsamples past the 2x renders

# DESIGN.md palette: warm paper and ink, one blue accent.
BG = {"light": ((245, 243, 241), (222, 220, 216)), "dark": ((32, 30, 27), (17, 15, 13)), "ink": ((26, 24, 22), (14, 13, 11))}
INK = {"light": (23, 22, 19), "dark": (235, 233, 231)}
GREY = {"light": (93, 90, 87), "dark": (160, 158, 154)}
ACCENT = (40, 112, 212)  # blue-600
ACCENT_SOFT = (116, 172, 255)  # blue-400, readable on dark
CARD = (23, 22, 19)  # lower-third panel: neutral-850, reads on light and dark stages
CARD_EDGE = (62, 60, 57)
TAGLINE = "Your snippets, one click from any app"  # README tagline


# ---- formats --------------------------------------------------------------------------------------------------
@dataclass(frozen=True)
class Fmt:
    """One output shape. Sizes are output pixels of this format."""

    name: str
    w: int
    h: int
    pad: int  # empty space beside the window in the wide view
    top: int  # reserved above the window in the wide view
    band: int  # reserved under the window (the lower third lives here)
    cap: int  # caption type size
    kick: int  # kicker type size
    mx: int  # lower-third inset from the left edge
    mb: int  # lower-third inset from the bottom edge
    max_zoom: float
    head: int  # headline type size on chapter cards


WIDE = Fmt("wide", 1920, 1080, pad=90, top=0, band=190, cap=50, kick=24, mx=84, mb=84, max_zoom=2.4, head=132)
SQUARE = Fmt("square", 1080, 1080, pad=44, top=0, band=250, cap=44, kick=22, mx=48, mb=56, max_zoom=2.8, head=104)
TALL = Fmt("tall", 1080, 1920, pad=36, top=170, band=620, cap=46, kick=23, mx=48, mb=300, max_zoom=3.0, head=112)
FORMATS = {f.name: f for f in (WIDE, SQUARE, TALL)}
OUTFILE = {"wide": "snipdeck-promo.mp4", "square": "snipdeck-promo-square.mp4", "tall": "snipdeck-promo-vertical.mp4"}


# ---- easing and drawing helpers ------------------------------------------------------------------------------
def clamp01(x: float) -> float:
    return 0.0 if x < 0 else 1.0 if x > 1 else x


def ease_io(x: float) -> float:  # easeInOutCubic: the camera, dividers, transitions
    x = clamp01(x)
    return 4 * x * x * x if x < 0.5 else 1 - (-2 * x + 2) ** 3 / 2


def ease_out(x: float) -> float:  # easeOutCubic: things arriving
    return 1 - (1 - clamp01(x)) ** 3


def ease_in(x: float) -> float:  # easeInCubic: things leaving
    return clamp01(x) ** 3


def lerp(a: float, b: float, u: float) -> float:
    return a + (b - a) * u


def font(size: float, weight: str = "Regular") -> ImageFont.FreeTypeFont:
    """The app's own IBM Plex Sans, so the type matches the UI; system fonts only if the files are gone."""
    for n in (str(FONTS / f"IBMPlexSans-{weight}.ttf"), "DejaVuSans.ttf"):
        try:
            return ImageFont.truetype(n, round(size))
        except OSError:
            continue
    return ImageFont.load_default(round(size))


def cjk_font(size: float) -> ImageFont.FreeTypeFont:
    """A system face with Japanese and Chinese glyphs for the language badges (Plex has none)."""
    for n in ("/usr/share/fonts/truetype/fonts-japanese-gothic.ttf", "NotoSansCJK-Regular.ttc", "msgothic.ttc", "YuGothM.ttc",
              "msyh.ttc", "wqy-zenhei.ttc", "DejaVuSans.ttf"):
        try:
            return ImageFont.truetype(n, round(size))
        except OSError:
            continue
    return font(size, "SemiBold")


def gradient(theme: str, size: tuple[int, int]) -> Image.Image:
    top, bot = BG[theme]
    ramp = Image.linear_gradient("L").resize(size)
    return Image.composite(Image.new("RGB", size, bot), Image.new("RGB", size, top), ramp)


def text_layer(text: str, f: ImageFont.FreeTypeFont, fill: tuple, tracking: float = 0.0) -> Image.Image:
    """Tight RGBA layer of one line of text; `tracking` adds pixels between letters (small-caps kickers)."""
    widths = [f.getlength(c) + tracking for c in text] if tracking else [f.getlength(text)]
    asc, desc = f.getmetrics()
    layer = Image.new("RGBA", (math.ceil(sum(widths)) + 6, asc + desc + 6), fill[:3] + (0,))
    d = ImageDraw.Draw(layer)
    if tracking:
        x = 3.0
        for c, cw in zip(text, widths):
            d.text((x, 3), c, font=f, fill=fill)
            x += cw
    else:
        d.text((3, 3), text, font=f, fill=fill)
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


def wrap(text: str, f: ImageFont.FreeTypeFont, max_w: float) -> list[str]:
    lines, cur = [], ""
    for word in text.split():
        trial = f"{cur} {word}".strip()
        if cur and f.getlength(trial) > max_w:
            lines.append(cur)
            cur = word
        else:
            cur = trial
    return lines + [cur]


def pill(text: str, f: ImageFont.FreeTypeFont, fill: tuple, ink: tuple, px: int, py: int, outline: tuple | None = None) -> Image.Image:
    lab = text_layer(text, f, ink + (255,))
    k = 3
    w, h = lab.width + 2 * px, lab.height + 2 * py
    big = Image.new("RGBA", (w * k, h * k), (0, 0, 0, 0))
    ImageDraw.Draw(big).rounded_rectangle((0, 0, w * k - 1, h * k - 1), h * k // 2, fill=fill + (255,),
                                          outline=outline + (255,) if outline else None, width=k)
    out = big.resize((w, h), Image.LANCZOS)
    out.alpha_composite(lab, (px, py))
    return out


# ---- stage: one real render on its themed backdrop, drawn at SS x with room for the camera ---------------------
class Stage:
    def __init__(self, im: Image.Image, theme: str, fmt: Fmt):
        self.fmt, self.theme = fmt, theme
        w, h = fmt.w, fmt.h
        area_w, area_h = w - 2 * fmt.pad, h - fmt.top - fmt.band
        k = min(area_w / im.width, area_h / im.height, 1.3)
        ww, wh = round(im.width * k), round(im.height * k)
        self.m = (round(w * 0.25), round(h * 0.25))  # canvas margin on every side
        wx = self.m[0] + (w - ww) // 2
        wy = self.m[1] + fmt.top + (area_h - wh) // 2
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

    def view(self, cam: tuple[float, float, float]) -> tuple[Image.Image, tuple[float, float, float]]:
        """Output frame for a camera (cx, cy, width) in canvas pixels; also returns the clamped (x0, y0, width)."""
        f = self.fmt
        cx, cy, width = cam
        vh = width * f.h / f.w
        cw, ch = f.w + 2 * self.m[0], f.h + 2 * self.m[1]
        x0 = min(max(cx - width / 2, 0), cw - width)
        y0 = min(max(cy - vh / 2, 0), ch - vh)
        box = (x0 * SS, y0 * SS, (x0 + width) * SS, (y0 + vh) * SS)
        return self.img.resize((f.w, f.h), Image.LANCZOS, box=box), (x0, y0, width)

    def wide_cam(self) -> tuple[float, float, float]:
        return (self.m[0] + self.fmt.w / 2, self.m[1] + self.fmt.h / 2, float(self.fmt.w))

    def focus_cam(self, focus: tuple[float, float, float, float] | None) -> tuple[float, float, float]:
        """Camera that frames `focus` (fractions of the window), keeping it above the lower third."""
        f = self.fmt
        if focus is None:
            return self.wide_cam()
        wx0, wy0, wx1, wy1 = self.win
        fx0, fx1 = wx0 + focus[0] * (wx1 - wx0), wx0 + focus[2] * (wx1 - wx0)
        fy0, fy1 = wy0 + focus[1] * (wy1 - wy0), wy0 + focus[3] * (wy1 - wy0)
        need_w = max((fx1 - fx0) * 1.1, (fy1 - fy0) * 1.18 * f.w / f.h)
        width = min(max(need_w, f.w / f.max_zoom), f.w)
        vh = width * f.h / f.w
        lift = 0.16 if f.name == "tall" else 0.08  # the lower third covers the bottom of the frame
        return ((fx0 + fx1) / 2, (fy0 + fy1) / 2 + lift * vh, width)

    def to_screen(self, p: tuple[float, float], vp: tuple[float, float, float]) -> tuple[float, float]:
        """Window-fraction point -> output pixel under the viewport `vp`."""
        wx0, wy0, wx1, wy1 = self.win
        k = self.fmt.w / vp[2]
        return ((wx0 + p[0] * (wx1 - wx0) - vp[0]) * k, (wy0 + p[1] * (wy1 - wy0) - vp[1]) * k)


# ---- overlays: drawn over the real frame, in window fractions, in clip-local seconds ----------------------------
@dataclass(frozen=True)
class Ring:
    """A highlight ring (accent, soft glow) round a region, with an optional callout label."""

    box: tuple[float, float, float, float]
    t0: float
    t1: float
    label: str = ""
    side: str = "below"  # where the label sits: below, above, right, left


@dataclass(frozen=True)
class Spot:
    """Dims everything but `box`."""

    box: tuple[float, float, float, float]
    t0: float
    t1: float


@dataclass(frozen=True)
class Cursor:
    """A drawn pointer gliding through waypoints (t, x, y); `clicks` are times that ripple."""

    path: tuple[tuple[float, float, float], ...]
    clicks: tuple[float, ...] = ()


@dataclass(frozen=True)
class Badge:
    """A screen-space label pill at the top (language names)."""

    text: str
    t0: float
    t1: float
    pos: str = "tl"  # tl, tr


def _a_window(t: float, t0: float, t1: float, fin: float = 0.3, fout: float = 0.3) -> float:
    if t < t0 or t > t1:
        return 0.0
    return min(ease_out((t - t0) / fin), 1 - ease_in((t - (t1 - fout)) / fout))


def _live(o, t: float) -> bool:
    if isinstance(o, Cursor):
        return o.path[0][0] - 0.3 <= t <= o.path[-1][0] + 0.9
    return o.t0 <= t <= o.t1


CURSOR_PTS = [(0, 0), (0, 17), (4.2, 13.2), (7.2, 20.0), (9.8, 18.9), (6.9, 12.2), (12.2, 12.2)]


def _cursor_pos(c: Cursor, t: float) -> tuple[float, float]:
    path = c.path
    if t <= path[0][0]:
        return path[0][1], path[0][2]
    for (ta, xa, ya), (tb, xb, yb) in zip(path, path[1:]):
        if t <= tb:
            u = ease_io((t - ta) / max(1e-6, tb - ta))
            dx, dy = xb - xa, yb - ya
            arc = math.sin(math.pi * u) * 0.035  # a slight curve, like a hand
            return xa + dx * u - dy * arc, ya + dy * u + dx * arc
    return path[-1][1], path[-1][2]


def _draw_cursor(d: ImageDraw.ImageDraw, stage: Stage, vp, c: Cursor, t: float, S: int) -> None:
    a = min(ease_out((t - (c.path[0][0] - 0.3)) / 0.3), 1 - ease_in((t - (c.path[-1][0] + 0.5)) / 0.4))
    if a <= 0:
        return
    px, py = stage.to_screen(_cursor_pos(c, t), vp)
    press = min([1.0] + [0.84 + 0.16 * clamp01(abs(t - ck - 0.04) / 0.14) for ck in c.clicks if abs(t - ck - 0.04) < 0.14])
    s = (2.1 if stage.fmt.h <= 1080 else 2.6) * press * S
    pts = [(px * S + x * s, py * S + y * s) for x, y in CURSOR_PTS]
    d.polygon([(x + 3 * S, y + 4 * S) for x, y in pts], fill=(0, 0, 0, round(70 * a)))
    d.polygon(pts, fill=(251, 250, 247, round(255 * a)), outline=(23, 22, 19, round(255 * a)), width=2 * S)
    for ck in c.clicks:
        p = (t - ck) / 0.6
        if 0 <= p <= 1:
            for lag, wd in ((0.0, 4), (0.18, 2)):
                q = clamp01(p - lag)
                if 0 < q < 1:
                    r = (10 + 56 * ease_out(q)) * S
                    d.ellipse((px * S - r, py * S - r, px * S + r, py * S + r), outline=ACCENT_SOFT + (round(230 * (1 - q) * a),), width=wd * S)
            r0 = 8 * S * (1 - clamp01(p * 4))
            if r0 > 0:
                d.ellipse((px * S - r0, py * S - r0, px * S + r0, py * S + r0), fill=ACCENT_SOFT + (140,))


def draw_overlays(im: Image.Image, stage: Stage, vp, overlays: tuple, t: float) -> Image.Image:
    live = [o for o in overlays if _live(o, t)]
    if not live:
        return im
    f = stage.fmt
    S = 2
    layer = Image.new("RGBA", (f.w * S, f.h * S), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    pills: list[tuple[Image.Image, tuple[float, float], float]] = []
    spot = None
    for o in live:
        if isinstance(o, Spot):
            a = _a_window(t, o.t0, o.t1, 0.4, 0.4)
            x0, y0 = stage.to_screen(o.box[:2], vp)
            x1, y1 = stage.to_screen(o.box[2:], vp)
            m = Image.new("L", (f.w, f.h), round(150 * a))
            ImageDraw.Draw(m).rounded_rectangle((x0 - 10, y0 - 10, x1 + 10, y1 + 10), 16, fill=0)
            spot = m.filter(ImageFilter.GaussianBlur(10))
        elif isinstance(o, Ring):
            a = _a_window(t, o.t0, o.t1)
            if a <= 0:
                continue
            x0, y0 = stage.to_screen(o.box[:2], vp)
            x1, y1 = stage.to_screen(o.box[2:], vp)
            grow = 14 * (1 - ease_out((t - o.t0) / 0.45))  # the ring settles in from slightly larger
            pulse = 0.5 + 0.5 * math.sin((t - o.t0) * 2 * math.pi / 1.4)
            for width, alpha in ((int((9 + 3 * pulse) * S), 55), (int(4 * S), 255)):
                d.rounded_rectangle(((x0 - 8 - grow) * S, (y0 - 8 - grow) * S, (x1 + 8 + grow) * S, (y1 + 8 + grow) * S),
                                    int(14 * S), outline=ACCENT_SOFT + (round(alpha * a),), width=width)
            if o.label:
                lab = pill(o.label, font(26, "SemiBold"), ACCENT, (255, 255, 255), 18, 8)
                cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
                gap = 22 + grow
                pos = {"below": (cx - lab.width / 2, y1 + gap), "above": (cx - lab.width / 2, y0 - gap - lab.height),
                       "right": (x1 + gap, cy - lab.height / 2), "left": (x0 - gap - lab.width, cy - lab.height / 2)}[o.side]
                pills.append((lab, (min(max(pos[0], 16), f.w - lab.width - 16), min(max(pos[1], 16), f.h - lab.height - 16)), a))
        elif isinstance(o, Badge):
            a = _a_window(t, o.t0, o.t1, 0.25, 0.25)
            ft = cjk_font(32) if any(ord(ch) > 0x2E80 for ch in o.text) else font(32, "SemiBold")
            lab = pill(o.text, ft, CARD, (251, 250, 247), 26, 10, outline=CARD_EDGE)
            x = 48 if o.pos == "tl" else f.w - lab.width - 48
            pills.append((lab, (x, 48 - (1 - a) * 14), a))
        elif isinstance(o, Cursor):
            _draw_cursor(d, stage, vp, o, t, S)
    base = im.convert("RGBA")
    if spot is not None:
        base = Image.composite(Image.new("RGBA", base.size, (8, 8, 10, 255)), base, spot)
    base.alpha_composite(layer.resize((f.w, f.h), Image.LANCZOS))
    for lab, pos, a in pills:
        paste(base, lab, pos, a)
    return base.convert("RGB")


# ---- clips --------------------------------------------------------------------------------------------------
@dataclass
class Clip:
    """Anything with a duration and a frame(t). `trans` is how it arrives: dissolve, wipe, push, zoom, up or cut."""

    secs: float
    trans: str = "dissolve"
    over: float = 0.5  # seconds it overlaps the clip before it
    caption: "Caption | None" = None
    gif: bool = False  # part of the GIF teaser

    def free(self) -> None:
        pass


@dataclass
class ShotClip(Clip):
    """One or more real renders (a sequence) on the stage under an eased camera, with overlays."""

    frames: tuple = ()  # ((render name, theme), ...)
    times: tuple = ()  # seconds each frame holds (sums to secs)
    focus: tuple | None = None
    start_focus: tuple | None = None  # where the camera starts; None = the wide view
    overlays: tuple = ()
    hold: bool = False  # keep the previous framing (start on `focus`)
    shots: Path = Path()
    fmt: Fmt = WIDE
    _stages: dict = field(default_factory=dict, repr=False)
    _size: tuple | None = field(default=None, repr=False)

    def _path(self, name: str, theme: str) -> Path:
        f = self.shots / f"{name}-{theme}.png"
        if not f.exists():
            f = self.shots / f"{name}.png"  # themeless renders (high contrast, promo sequences)
        if not f.exists():
            sys.exit(f"missing render {f.name}: re-run without --shots, or fix the timeline")
        return f

    def stage(self, i: int) -> Stage:
        if i not in self._stages:
            name, theme = self.frames[i]
            im = Image.open(self._path(name, theme)).convert("RGB")
            if len(self.frames) > 1:
                im = self._uniform(im)
            self._stages[i] = Stage(im, theme, self.fmt)
        return self._stages[i]

    def _uniform(self, im: Image.Image) -> Image.Image:
        """A sequence keeps one window size: shorter renders are extended with their own bottom edge colour."""
        if self._size is None:
            sizes = [Image.open(self._path(n, th)).size for n, th in self.frames]
            self._size = (max(s[0] for s in sizes), max(s[1] for s in sizes))
        if im.size == self._size:
            return im
        out = Image.new("RGB", self._size, im.getpixel((im.width // 2, im.height - 1)))
        out.paste(im, (0, 0))
        return out

    def free(self) -> None:
        self._stages.clear()

    def index_at(self, t: float) -> int:
        acc = 0.0
        for i, dur in enumerate(self.times):
            acc += dur
            if t < acc:
                return i
        return len(self.frames) - 1

    def frame(self, t: float) -> Image.Image:
        st = self.stage(self.index_at(t) if len(self.frames) > 1 else 0)
        goal = st.focus_cam(self.focus)
        start = goal if self.hold else st.focus_cam(self.start_focus)
        u = ease_io((t - 0.12) / max(0.1, min(1.6, self.secs * 0.55)))
        cam = (lerp(start[0], goal[0], u), lerp(start[1], goal[1], u),
               math.exp(lerp(math.log(start[2]), math.log(goal[2]), u)) * (1 - 0.03 * ease_io(t / self.secs)))  # slow push
        im, vp = st.view(cam)
        return draw_overlays(im, st, vp, self.overlays, t)


@dataclass
class SplitClip(Clip):
    """Two renders of the same window side by side, a divider sweeping across (light | dark)."""

    a: tuple = ()
    b: tuple = ()
    focus: tuple | None = None
    labels: tuple = ("", "")
    path: tuple = ((0.0, 1.0), (1.4, 0.5), (3.2, 0.5), (4.8, 0.0))  # (t, divider position 0..1)
    shots: Path = Path()
    fmt: Fmt = WIDE
    _stages: list = field(default_factory=list, repr=False)

    def free(self) -> None:
        self._stages.clear()

    def _load(self) -> None:
        if self._stages:
            return
        for name, theme in (self.a, self.b):
            f = self.shots / f"{name}-{theme}.png"
            if not f.exists():
                f = self.shots / f"{name}.png"
            if not f.exists():
                sys.exit(f"missing render {f.name}")
            self._stages.append(Stage(Image.open(f).convert("RGB"), theme, self.fmt))

    def frame(self, t: float) -> Image.Image:
        self._load()
        f = self.fmt
        sa, sb = self._stages
        goal, start = sa.focus_cam(self.focus), sa.wide_cam()
        u = ease_io((t - 0.1) / max(0.1, self.secs * 0.45))
        cam = (lerp(start[0], goal[0], u), lerp(start[1], goal[1], u), math.exp(lerp(math.log(start[2]), math.log(goal[2]), u)))
        ia, _ = sa.view(cam)
        ib, _ = sb.view(cam)
        pos = self.path[-1][1]
        for (ta, pa), (tb, pb) in zip(self.path, self.path[1:]):
            if t <= tb:
                pos = lerp(pa, pb, ease_io((t - ta) / (tb - ta))) if t >= ta else pa
                break
        x = round(f.w * pos)
        im = ib.copy()  # a is the left side, b the right side
        im.paste(ia.crop((0, 0, x, f.h)), (0, 0))
        im = im.convert("RGBA")
        d = ImageDraw.Draw(im)
        if 0 < x < f.w:
            d.rectangle((x - 2, 0, x + 1, f.h), fill=(251, 250, 247, 255))
            r, cy = 26, f.h * 0.46
            d.ellipse((x - r, cy - r, x + r, cy + r), fill=(251, 250, 247, 255), outline=(23, 22, 19, 255), width=2)
            for dx in (-9, 9):
                d.polygon([(x + dx * 1.1, cy), (x + dx * 0.4, cy - 7), (x + dx * 0.4, cy + 7)], fill=(23, 22, 19, 255))
        vis = clamp01((pos - 0.25) / 0.1) * clamp01((0.75 - pos) / 0.1)
        for i, text in enumerate(self.labels):
            if text and vis > 0:
                lab = pill(text, font(30, "SemiBold"), CARD, (251, 250, 247), 26, 10, outline=CARD_EDGE)
                cx = f.w * pos / 2 if i == 0 else f.w * (pos + 1) / 2
                paste(im, lab, (cx - lab.width / 2, 48 + (1 - ease_out(vis)) * -12), vis)
        return im.convert("RGB")


@dataclass
class KineticCard(Clip):
    """Large type, words sliding up one after another, on a dark card. lines: (text, weight, colour, size factor)."""

    lines: tuple = ()
    num: str = ""  # a chapter number, set small above
    sub: str = ""
    fmt: Fmt = WIDE
    _rows: list = field(default_factory=list, repr=False)
    _starts: list = field(default_factory=list, repr=False)

    def _layout(self) -> None:
        f = self.fmt
        self._mx = 160 if f.name == "wide" else 72
        max_w = f.w - 2 * self._mx
        delay = 0.15
        rows, starts, y = [], [], 0.0  # row: (y, [(layer, x, delay)], group)
        if self.num:
            lab = text_layer(self.num, font(f.head * 0.34, "Medium"), ACCENT_SOFT + (255,), tracking=f.head * 0.05)
            rows.append((y, [(lab, 0.0, 0.0)], -1))
            y += lab.height + 26
        for gi, (text, weight, col, kz) in enumerate(self.lines):
            fnt = font(f.head * kz, weight)
            colour = {"ink": INK["dark"], "grey": GREY["dark"], "accent": ACCENT_SOFT}[col]
            asc, desc = fnt.getmetrics()
            starts.append(delay)
            for ln in wrap(text, fnt, max_w):
                words, x = [], 0.0
                for w in ln.split(" "):
                    words.append((text_layer(w, fnt, colour + (255,)), x, delay))
                    x += fnt.getlength(w + " ")
                    delay += 0.11
                rows.append((y, words, gi))
                y += (asc + desc) * 1.02
            y += 12
            delay += 0.2
        if self.sub:
            sub = text_layer(self.sub, font(f.head * 0.3), GREY["dark"] + (255,))
            rows.append((y + 8, [(sub, 0.0, delay)], -2))
            y += sub.height + 8
        self._rows, self._starts, self._total = rows, starts, y

    def frame(self, t: float) -> Image.Image:
        if not self._rows:
            self._layout()
        f = self.fmt
        c = gradient("ink", (f.w, f.h)).convert("RGBA")
        top = (f.h - self._total) / 2
        for y, words, g in self._rows:
            dim = 1.0
            if g >= 0 and g + 1 < len(self._starts):
                dim = 1 - 0.6 * ease_io((t - self._starts[g + 1]) / 0.5)  # the previous line steps back
            for lay, x, d0 in words:
                p = ease_out((t - d0) / 0.55)
                paste(c, lay, (self._mx + x - 3, top + y + (1 - p) * f.head * 0.45), p * dim)
        if self.num:  # a thin accent rule grows over the number
            ImageDraw.Draw(c).rectangle((self._mx, top - 30, self._mx + ease_io((t - 0.1) / 0.9) * 120, top - 26), fill=ACCENT + (255,))
        return c.convert("RGB")


def _icon(px: int) -> Image.Image:
    ico = Image.open(ICON)
    ico.size = (256, 256)
    return ico.convert("RGBA").resize((px, px), Image.LANCZOS)


@dataclass
class TitleClip(Clip):
    fmt: Fmt = WIDE

    def __post_init__(self) -> None:
        f = self.fmt
        self.icon = _icon(round(min(f.h * 0.2, f.w * 0.3)))
        self.word = text_layer("Snipdeck", font(min(f.h * 0.115, f.w * 0.17), "SemiBold"), INK["light"] + (255,))
        tf = font(min(f.h * 0.043, f.w * 0.05))
        self.tag = [text_layer(s, tf, GREY["light"] + (255,)) for s in wrap(TAGLINE, tf, f.w * 0.84)]
        self.bg = gradient("light", (f.w, f.h)).convert("RGBA")

    def frame(self, t: float) -> Image.Image:
        f = self.fmt
        c = self.bg.copy()
        parts = [(self.icon, 0.0, 34), (self.word, 0.25, 14)] + [(s, 0.55 + 0.1 * i, 6) for i, s in enumerate(self.tag)]
        y = (f.h - sum(p[0].height + p[2] for p in parts)) / 2 - f.h * 0.02
        for layer, delay, gap in parts:
            p = ease_out((t - delay) / 0.9)
            paste(c, layer, ((f.w - layer.width) / 2, y + (1 - p) * 26 - 8 * ease_io(t / self.secs)), p)
            y += layer.height + gap
        return c.convert("RGB")


@dataclass
class EndClip(Clip):
    fmt: Fmt = WIDE

    def __post_init__(self) -> None:
        f = self.fmt
        tall = f.name == "tall"
        self.icon = _icon(210 if tall else round(f.h * 0.14))
        self.word = text_layer("Snipdeck", font(118 if tall else f.h * 0.1, "SemiBold"), INK["dark"] + (255,))
        tf = font(44 if tall else f.h * 0.04)
        self.tag = [text_layer(x, tf, GREY["dark"] + (255,)) for x in wrap(TAGLINE, tf, f.w * 0.84)]
        label = text_layer("Download for Windows", font(48 if tall else f.h * 0.043, "SemiBold"), (255, 255, 255, 255))
        px, py = (56, 30) if tall else (round(f.h * 0.05), round(f.h * 0.026))
        k = 3
        w, h = label.width + 2 * px, label.height + 2 * py
        btn = Image.new("RGBA", (w * k, h * k), (0, 0, 0, 0))
        ImageDraw.Draw(btn).rounded_rectangle((0, 0, w * k - 1, h * k - 1), h * k // 2, fill=ACCENT + (255,))
        self.btn = btn.resize((w, h), Image.LANCZOS)
        self.btn.alpha_composite(label, (px, py))
        fs = font(32 if tall else f.h * 0.03)
        self.sub = text_layer("Free and open source  ·  Windows 10 and 11", fs, GREY["dark"] + (255,))
        self.url = text_layer("github.com/Braydenh563/Snipdeck", fs, ACCENT_SOFT + (255,))
        self.bg = gradient("dark", (f.w, f.h)).convert("RGBA")

    def frame(self, t: float) -> Image.Image:
        f = self.fmt
        c = self.bg.copy()
        parts = [(self.icon, 0.0, 30), (self.word, 0.2, 10)] + [(s, 0.45 + 0.1 * i, 6) for i, s in enumerate(self.tag)]
        parts[-1] = (parts[-1][0], parts[-1][1], round(f.h * 0.05))
        parts += [(self.btn, 0.95, 26), (self.sub, 1.25, 8), (self.url, 1.4, 0)]
        y = (f.h - (sum(p[0].height + p[2] for p in parts) - parts[-1][2])) / 2
        for layer, delay, gap in parts:
            p = ease_out((t - delay) / 0.8)
            paste(c, layer, ((f.w - layer.width) / 2, y + (1 - p) * 22 - 6 * ease_io(t / self.secs)), p)
            y += layer.height + gap
        return c.convert("RGB")


@dataclass
class MontageClip(Clip):
    """The closing grid: real renders cropped into tiles that rise in one after another."""

    tiles: tuple = ()  # ((render name, theme, crop box fractions, label), ...)
    title: str = "Everything you paste, in one small deck."
    shots: Path = Path()
    fmt: Fmt = WIDE
    cols: int = 3
    _built: list = field(default_factory=list, repr=False)

    def free(self) -> None:
        self._built.clear()

    def _build(self) -> None:
        f = self.fmt
        rows = math.ceil(len(self.tiles) / self.cols)
        gap = 28 if f.name == "wide" else 22
        self._top = round(f.h * 0.22) if f.name == "wide" else round(f.h * 0.2)
        self._mx = round(f.w * 0.06)
        tw = (f.w - 2 * self._mx - gap * (self.cols - 1)) // self.cols
        label_h = 46
        th = (f.h - self._top - round(f.h * 0.06) - gap * (rows - 1) - rows * label_h) // rows
        for i, (name, theme, crop, label) in enumerate(self.tiles):
            p = self.shots / f"{name}-{theme}.png"
            p = p if p.exists() else self.shots / f"{name}.png"
            if not p.exists():
                sys.exit(f"missing render {p.name}")
            im = Image.open(p).convert("RGB")
            im = im.crop((round(crop[0] * im.width), round(crop[1] * im.height), round(crop[2] * im.width), round(crop[3] * im.height)))
            k = max(tw / im.width, th / im.height)  # cover the tile
            im = im.resize((max(tw, round(im.width * k)), max(th, round(im.height * k))), Image.LANCZOS).crop((0, 0, tw, th)).convert("RGBA")
            m = Image.new("L", (tw * 3, th * 3), 0)
            ImageDraw.Draw(m).rounded_rectangle((0, 0, tw * 3 - 1, th * 3 - 1), 16 * 3, fill=255)
            im.putalpha(m.resize((tw, th), Image.LANCZOS))
            tile = Image.new("RGBA", (tw, th + label_h), (0, 0, 0, 0))
            tile.alpha_composite(im, (0, 0))
            tile.alpha_composite(text_layer(label, font(26 if f.name == "wide" else 24, "Medium"), INK["dark"] + (255,)), (4, th + 8))
            self._built.append((tile, (self._mx + (i % self.cols) * (tw + gap), self._top + (i // self.cols) * (th + label_h + gap))))
        self._head = text_layer(self.title, font(f.head * 0.4, "SemiBold"), INK["dark"] + (255,))

    def frame(self, t: float) -> Image.Image:
        if not self._built:
            self._build()
        f = self.fmt
        c = gradient("ink", (f.w, f.h)).convert("RGBA")
        p = ease_out(t / 0.8)
        paste(c, self._head, (self._mx - 3, self._top * 0.4 + (1 - p) * 20), p)
        for i, (tile, (x, y)) in enumerate(self._built):
            q = ease_out((t - (0.35 + 0.16 * i)) / 0.7)
            if q <= 0:
                continue
            s = 0.94 + 0.06 * q
            sized = tile.resize((round(tile.width * s), round(tile.height * s)), Image.LANCZOS)
            sh = Image.new("RGBA", (sized.width + 80, sized.height + 80), (0, 0, 0, 0))
            ImageDraw.Draw(sh).rounded_rectangle((40, 50, 40 + sized.width, 50 + sized.height - 40), 16, fill=(0, 0, 0, 120))
            sh = sh.filter(ImageFilter.GaussianBlur(14))
            ox, oy = x + (tile.width - sized.width) / 2, y + (tile.height - sized.height) / 2 + (1 - q) * 30
            paste(c, sh, (ox - 40, oy - 40), q)
            paste(c, sized, (ox, oy), q)
        return c.convert("RGB")


# ---- lower-third captions ------------------------------------------------------------------------------------
@dataclass(frozen=True)
class Caption:
    kicker: str
    text: str


class LowerThird:
    """Kicker + caption on a dark card with an accent edge; slides up and fades in, then fades and drops out."""

    IN, OUT = 0.5, 0.3

    def __init__(self, cap: Caption, fmt: Fmt, t_in: float, t_out: float):
        self.t_in, self.t_out, self.fmt = t_in, t_out, fmt
        fc, fk = font(fmt.cap, "SemiBold"), font(fmt.kick, "Medium")
        lines = wrap(cap.text, fc, fmt.w - 2 * fmt.mx - 2 * 40 - 16 - 30)
        kick = text_layer(cap.kicker, fk, ACCENT_SOFT + (255,), tracking=fmt.kick * 0.16)
        rows = [text_layer(ln, fc, (251, 250, 247, 255)) for ln in lines]
        gap = round(fmt.cap * 0.1)
        tw = max([r.width for r in rows] + [kick.width])
        th = kick.height + 6 + sum(r.height for r in rows) + gap * (len(rows) - 1)
        px, py, bar = 40, 26, 6
        w, h = tw + 2 * px + bar + 10, th + 2 * py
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
        self.pos = (fmt.mx, fmt.h - fmt.mb - h)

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


# ---- the timeline: one list, filtered per cut -----------------------------------------------------------------
# Window fractions below refer to the render's own window (x0, y0, x1, y1), 0..1.
def timeline(fmt: Fmt, shots: Path) -> list[Clip]:
    """Every clip of the film for `fmt`. Steps tagged with a cut name appear in those cuts only."""
    def S(frames, secs, focus=None, **kw):
        return ShotClip(secs=secs, frames=tuple(frames), focus=focus, shots=shots, fmt=fmt, **kw)

    def one(name, theme="light"):
        return ((name, theme),)

    def card(num, head, sub=""):
        return KineticCard(secs=2.8, lines=((head, "SemiBold", "ink", 0.8),), num=num, sub=sub, fmt=fmt, over=0.4)

    seq = lambda prefix, n: tuple((f"{prefix}-{i:02d}", "light") for i in range(n))  # noqa: E731
    clips: list[tuple[set, Clip]] = []

    def add(only: str, clip: Clip) -> None:
        clips.append((set(only.split()), clip))

    ALL = "wide square tall"
    WS = "wide square"
    add(ALL, TitleClip(secs=3.6, fmt=fmt, trans="cut", over=0.0))
    # --- the problem ---
    add(WS, KineticCard(secs=7.0, fmt=fmt, lines=(
        ("Same address.", "SemiBold", "ink", 0.62), ("Same reply.", "SemiBold", "ink", 0.62),
        ("Same link, again.", "SemiBold", "ink", 0.62), ("There is a better way.", "SemiBold", "accent", 0.62))))
    add("tall", KineticCard(secs=4.6, fmt=fmt, lines=(
        ("Same reply.", "SemiBold", "ink", 0.8), ("Same link, again.", "SemiBold", "ink", 0.8),
        ("There is a better way.", "SemiBold", "accent", 0.8))))
    # --- 01 capture ---
    add(WS, card("01  CAPTURE", "Copy it once.", "Snipdeck keeps it."))
    add(WS, S(one("panel-recent-rows"), 4.6, (0.0, 0.0, 1.0, 0.62), trans="push",
              caption=Caption("CAPTURE", "Copy it once. Snipdeck keeps it."),
              overlays=(Ring((0.03, 0.12, 0.97, 0.46), 1.3, 4.3, "Recent: what you just copied", "below"),)))
    add(WS, S(one("item-editor-text"), 3.6, (0.0, 0.0, 1.0, 0.8), caption=Caption("CAPTURE", "Or write one yourself, in seconds.")))
    # --- 02 find and paste ---
    add(WS, card("02  FIND AND PASTE", "A few letters.", "Then it is in."))
    add(ALL, S(seq("promo-search-main", 4), 5.4, (0.0, 0.0, 1.0, 0.8), trans="push", gif=True, times=(1.3, 0.5, 0.5, 3.1),
               caption=Caption("SEARCH", "Type a few letters. The list narrows."),
               overlays=(Cursor(((0.0, 0.9, 0.55), (1.0, 0.45, 0.06)), clicks=(1.05,)),)))
    add(ALL, S(seq("promo-search-panel", 4), 5.4, (0.0, 0.0, 1.0, 0.7), trans="zoom", gif=True, times=(1.2, 0.55, 0.55, 3.1),
               caption=Caption("THE PANEL", "Open it anywhere, pick, and it pastes.")))
    # --- 03 organise ---
    add(WS, card("03  ORGANISE", "Lists, boards and tags.", "Everything has its place."))
    add(WS, S(one("main-group"), 4.4, (0.0, 0.0, 0.62, 1.0), trans="wipe", caption=Caption("LISTS", "Lists keep every kind of snippet in order.")))
    add(WS, S(one("main-nested-groups"), 3.6, (0.0, 0.0, 0.62, 1.0), trans="push", caption=Caption("LISTS", "Nest them as deep as you like.")))
    add("wide", S(one("main-sidebar-nested-tags"), 3.8, (0.0, 0.0, 0.5, 0.9), trans="push",
                  caption=Caption("TAGS", "Tags cut across lists, in a tree of their own.")))
    # --- 04 templates ---
    add(WS, card("04  TEMPLATES", "Fill in the blanks.", "Then it pastes the finished text."))
    add(WS, S(one("item-editor-template"), 4.4, (0.0, 0.1, 1.0, 0.85), trans="push", caption=Caption("TEMPLATES", "Mark a blank with braces. That is all.")))
    add(ALL, S(seq("promo-fill", 5), 7.0, FULL, trans="zoom", gif=True, times=(1.0, 1.1, 1.1, 1.3, 2.5),
               caption=Caption("TEMPLATES", "Templates ask for the blanks, then fill them in.")))
    # --- 05 symbols and styles ---
    add(WS, card("05  SYMBOLS AND STYLES", "Symbols, kaomoji,", "characters and fancy text."))
    add(WS, S(one("symbols-emoji-420"), 3.4, (0.0, 0.0, 1.0, 0.8), trans="wipe", caption=Caption("SYMBOLS", "Emoji and symbols, searchable.")))
    add(WS, S(one("symbols-kaomoji-320"), 3.2, (0.0, 0.0, 1.0, 0.75), trans="push", caption=Caption("SYMBOLS", "Kaomoji for every mood.")))
    add(WS, S(one("symbols-styles-320"), 3.4, (0.0, 0.0, 1.0, 0.75), trans="push", caption=Caption("STYLES", "Bold, script, small caps: styled text anywhere.")))
    # --- 06 private ---
    add(WS, card("06  PRIVATE", "Passwords stay hidden.", "Locked behind your own password."))
    add(WS, S(one("item-editor-sensitive-locked"), 3.8, (0.0, 0.0, 1.0, 0.9), trans="push", caption=Caption("PRIVACY", "Sensitive items are masked and locked.")))
    add(ALL, S(seq("promo-unlock", 3), 5.0, FULL, trans="zoom", gif=True, times=(1.4, 1.6, 2.0),
               caption=Caption("PRIVACY", "Unlock with a password, or Windows Hello.")))
    # --- 07 looks and languages ---
    add(WS, card("07  YOUR WAY", "Your look. Your language."))
    add(ALL, SplitClip(secs=6.6, a=("main", "light"), b=("main", "dark"), focus=FULL, labels=("Light", "Dark"), shots=shots, fmt=fmt,
                       trans="push", gif=True, caption=Caption("LOOKS", "Light, dark, and high contrast.")))
    add(WS, S(one("main-nested-groups-high-contrast"), 3.0, FULL, trans="wipe", caption=Caption("LOOKS", "High contrast for every window.")))
    langs = (("de", "Deutsch"), ("fr", "Français"), ("es", "Español"), ("pt-BR", "Português"), ("ja", "日本語"), ("zh-Hans", "简体中文"))
    for i, (tag, label) in enumerate(langs):
        add(ALL if i == 0 else WS, S(((f"promo-lang-{tag}-00", "light"),), 1.9 if i == 0 else 1.5, FULL, gif=i < 3,
                                     trans="push" if i == 0 else "dissolve", over=0.5 if i == 0 else 0.2, hold=i > 0,
                                     caption=Caption("LANGUAGES", "Six languages. Switch any time.") if i == 0 else None,
                                     overlays=(Badge(label, 0.2, 1.7 if i == 0 else 1.4),)))
    # --- the close ---
    add(WS, MontageClip(secs=6.4, fmt=fmt, shots=shots, over=0.6, cols=3 if fmt.name == "wide" else 2, tiles=(
        ("main", "light", (0, 0, 1, 1), "Your library"), ("panel", "light", (0, 0, 1, 0.7), "The Panel"),
        ("item-editor-template", "light", (0, 0, 1, 1), "Templates"), ("symbols-emoji-420", "light", (0, 0, 1, 1), "Symbols"),
        ("main", "dark", (0, 0, 1, 1), "Dark mode"), ("main-nested-groups", "light", (0, 0, 1, 1), "Lists and tags"))))
    add(ALL, EndClip(secs=5.0, fmt=fmt, over=0.6))
    return [c for only, c in clips if fmt.name in only]


FULL = (0.0, 0.0, 1.0, 1.0)


@dataclass
class Placed:
    clip: Clip
    start: float

    @property
    def end(self) -> float:
        return self.start + self.clip.secs


def place(clips: list[Clip], fmt: Fmt) -> tuple[list[Placed], list[LowerThird], float]:
    placed: list[Placed] = []
    t = 0.0
    for c in clips:
        p = Placed(c, t - (c.over if placed else 0.0))
        placed.append(p)
        t = p.end
    thirds = []
    for i, p in enumerate(placed):
        if p.clip.caption:
            nxt = placed[i + 1].start if i + 1 < len(placed) else p.end
            thirds.append(LowerThird(p.clip.caption, fmt, p.start + p.clip.over + 0.15, nxt - 0.45))
    return placed, thirds, placed[-1].end


# ---- compositing ---------------------------------------------------------------------------------------------
def wipe_mask(fmt: Fmt, p: float) -> Image.Image:
    """Soft-edged mask: white left of a front sweeping left to right."""
    edge = round(fmt.w * 0.12)
    x = round(-edge + (fmt.w + 2 * edge) * ease_io(p))
    m = Image.new("L", (fmt.w, fmt.h), 0)
    ramp = Image.linear_gradient("L").transpose(Image.ROTATE_270).resize((edge, fmt.h))  # white left, black right
    m.paste(255, (0, 0, max(0, min(fmt.w, x)), fmt.h))
    m.paste(ramp, (x, 0))
    return m


def transition(kind: str, a: Image.Image, b: Image.Image, p: float, fmt: Fmt) -> Image.Image:
    e = ease_io(p)
    w, h = fmt.w, fmt.h
    if kind == "wipe":
        return Image.composite(b, a, wipe_mask(fmt, p))
    if kind == "push":  # a leaves to the left as b arrives from the right
        out = Image.new("RGB", (w, h))
        dx = round(w * e)
        out.paste(a, (-dx, 0))
        out.paste(b, (w - dx, 0))
        return out
    if kind == "zoom":  # zoom through a into b: a rushes at the camera, b settles from close
        def crop(im, z):
            return im.resize((w, h), Image.BICUBIC, box=((w - w / z) / 2, (h - h / z) / 2, (w + w / z) / 2, (h + h / z) / 2))
        return Image.blend(crop(a, 1 + 0.5 * e), crop(b, 1 + 0.5 * (1 - e)), clamp01((e - 0.25) / 0.5))
    return Image.blend(a, b, e)  # dissolve


def frame_at(placed: list[Placed], thirds: list[LowerThird], fmt: Fmt, t: float) -> Image.Image:
    live = [p for p in placed if p.start <= t < p.end] or [placed[-1]]
    if len(live) == 1:
        im = live[0].clip.frame(t - live[0].start)
    else:
        a, b = live[0], live[-1]
        pr = clamp01((t - b.start) / max(1e-6, b.clip.over))
        im = transition(b.clip.trans, a.clip.frame(t - a.start), b.clip.frame(t - b.start), pr, fmt)
    for lt in thirds:
        im = lt.draw(im, t)
    for p in placed:
        if t >= p.end + 0.6:
            p.clip.free()
    return im


# ---- workers and encoding ------------------------------------------------------------------------------------
_CTX: dict = {}


def encoder(fmt: Fmt, out: Path, faststart: bool = True) -> subprocess.Popen:
    cmd = ["ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{fmt.w}x{fmt.h}",
           "-r", str(FPS), "-i", "-", "-an",
           "-vf", "scale=out_color_matrix=bt709:out_range=tv:flags=lanczos,format=yuv420p",
           "-c:v", "libx264", "-profile:v", "high", "-preset", "slow", "-crf", "18", "-g", str(FPS * 2), "-bf", "2",
           "-x264-params", "scenecut=0:open-gop=0",
           "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv",
           "-r", str(FPS)] + (["-movflags", "+faststart"] if faststart else []) + [str(out)]
    return subprocess.Popen(cmd, stdin=subprocess.PIPE)


def _segment(args: tuple) -> str:
    """Render frames [a, b) of the prepared timeline and encode them to one mp4 segment."""
    idx, a, b, tmp = args
    fmt, placed, thirds = _CTX["fmt"], _CTX["placed"], _CTX["thirds"]
    out = os.path.join(tmp, f"seg{idx:03d}.mp4")
    enc = encoder(fmt, Path(out), faststart=False)
    for i in range(a, b):
        enc.stdin.write(frame_at(placed, thirds, fmt, i / FPS).tobytes())
    enc.stdin.close()
    if enc.wait() != 0:
        sys.exit("ffmpeg failed")
    return out


def render(fmt: Fmt, shots: Path, out: Path, stills: Path | None, jobs: int) -> tuple[float, list[Placed]]:
    placed, thirds, total = place(timeline(fmt, shots), fmt)
    n = round(total * FPS)
    _CTX.update(fmt=fmt, placed=placed, thirds=thirds)
    if stills:
        stills.mkdir(parents=True, exist_ok=True)
        for p in placed:  # one review frame in the middle of every clip
            t = p.start + p.clip.secs * 0.62
            frame_at(placed, thirds, fmt, t).save(stills / f"{fmt.name}-{t:06.2f}s.png")
            for q in placed:
                q.clip.free()
    with tempfile.TemporaryDirectory(prefix="snipdeck-seg-") as tmp:
        cuts = [round(n * k / jobs) for k in range(jobs + 1)]
        # each segment starts on a key frame (closed GOP), so they join without a re-encode
        with mp.get_context("fork").Pool(jobs) as pool:
            segs = pool.map(_segment, [(i, cuts[i], cuts[i + 1], tmp) for i in range(jobs)], chunksize=1)
        lst = Path(tmp) / "list.txt"
        lst.write_text("".join(f"file '{s}'\n" for s in segs))
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", str(lst), "-c", "copy",
                        "-movflags", "+faststart", str(out)], check=True)
    return total, placed


def make_gif(mp4: Path, gif: Path, windows: list[tuple[float, float]]) -> None:
    """A teaser cut from the marked clips of the master, shrunk until it is under 8 MB."""
    sel = "+".join(f"between(t,{a:.2f},{b:.2f})" for a, b in windows)
    for width, fps, colours in ((720, 12, 128), (640, 12, 96), (560, 10, 96), (480, 10, 64), (400, 8, 64)):
        vf = (f"select='{sel}',setpts=N/FRAME_RATE/TB,fps={fps},scale={width}:-1:flags=lanczos,split[a][b];"
              f"[a]palettegen=max_colors={colours}:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle")
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", str(mp4), "-vf", vf, "-loop", "0", str(gif)], check=True)
        if gif.stat().st_size < 7.6e6:
            return
    print(f"warning: the GIF is {gif.stat().st_size / 1e6:.1f} MB even at the smallest setting")


def poster(shots: Path, out: Path) -> None:
    clip = ShotClip(secs=1.0, frames=(("main", "light"),), focus=None, shots=shots, fmt=WIDE)
    third = LowerThird(Caption("SNIPDECK", TAGLINE), WIDE, 0.0, 99.0)
    third.IN = 0.01
    third.draw(clip.frame(0.9), 0.5).save(out)


def render_shots(shots: Path) -> None:
    env = dict(os.environ, SNIPDECK_SHOT_SCALE="2", SNIPDECK_SHOTS_DIR=str(shots))
    for k, v in (("CARGO_PROFILE_DEV_DEBUG", "0"), ("CARGO_PROFILE_TEST_DEBUG", "0"),
                 ("CARGO_INCREMENTAL", "0"), ("CARGO_BUILD_JOBS", "1")):
        env.setdefault(k, v)
    shots.mkdir(parents=True, exist_ok=True)
    # Failures at 2x are expected (goldens are 1x); the renders are written before the compare.
    subprocess.run(["cargo", "test", "-p", "snipdeck-ui", "--no-fail-fast", "--locked", "--", "--test-threads=4"],
                   cwd=ROOT, env=env, check=False)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--shots", type=Path, help="directory of 2x renders to reuse (skips cargo)")
    ap.add_argument("--stills", type=Path, help="also write one review frame per clip here")
    ap.add_argument("--only", choices=tuple(FORMATS), help="render just one cut")
    ap.add_argument("--out", type=Path, default=OUT, help="output directory (default docs/promo)")
    ap.add_argument("--jobs", type=int, default=min(4, os.cpu_count() or 1), help="parallel segments")
    ap.add_argument("--list", action="store_true", help="print the shot list with timings and exit")
    args = ap.parse_args()
    if not shutil.which("ffmpeg"):
        sys.exit("ffmpeg not found: apt-get install -y ffmpeg")
    shots = args.shots
    if shots is None and not args.list:
        shots = Path(tempfile.mkdtemp(prefix="snipdeck-shots-"))
        render_shots(shots)
    shots = shots or Path("/nonexistent")
    args.out.mkdir(parents=True, exist_ok=True)
    for name in [args.only] if args.only else list(FORMATS):
        fmt = FORMATS[name]
        if args.list:
            placed, _, total = place(timeline(fmt, shots), fmt)
            print(f"== {name} {fmt.w}x{fmt.h}  {total:.1f} s")
            for p in placed:
                c = p.clip
                what = ", ".join(n for n, _ in getattr(c, "frames", ())) or type(c).__name__
                cap = f"   [{c.caption.kicker}: {c.caption.text}]" if c.caption else ""
                print(f"{p.start:7.2f} {p.end:7.2f}  {type(c).__name__:12} {c.trans:8} {what}{cap}")
            continue
        mp4 = args.out / OUTFILE[name]
        total, placed = render(fmt, shots, mp4, args.stills, args.jobs)
        print(f"{name}: {total:.1f} s  {mp4.name}  {mp4.stat().st_size / 1e6:.1f} MB")
        if name == "wide":
            windows = [(p.start + p.clip.over * 0.5, p.end - 0.1) for p in placed if p.clip.gif]
            gif = args.out / "snipdeck-promo.gif"
            make_gif(mp4, gif, windows)
            print(f"gif: {sum(b - a for a, b in windows):.1f} s  {gif.stat().st_size / 1e6:.1f} MB")
            poster(shots, args.out / "snipdeck-promo-poster.png")
    return 0


if __name__ == "__main__":
    sys.exit(main())
