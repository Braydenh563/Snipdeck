"""The promo poster set: Store art, Store screenshots, the GitHub social preview and the README banners.

Called by `scripts/promo_video.py` (`--posters` builds just these; a normal full render builds them too) from the same
2x test renders as the films, with the films' look: the themed gradient, IBM Plex Sans, the rounded window with a soft
shadow. Written to docs/promo/posters/ (see docs/promo/README.md for where each file goes):

    store-hero-{dark,light}.png        3840x2160  Store "Super hero art": no text, no UI, nothing key in the bottom third
    store-poster-{dark,light}.png      1440x2160  Store "Poster art": name in the upper two-thirds, lower third empty
    store-box-{dark,light}.png         2160x2160  Store "Box art": same rule
    store-screenshot-NN-<name>.png     3840x2160  Store screenshots: the window large, a benefit headline, bottom quarter free
    github-social-preview.png          1280x640   repository Settings > Social preview (under 1 MB)
    readme-banner-{light,dark}.png     1280x400   top of the README
"""

import hashlib
import json
import math
import random
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

import promo_video as pv

ROOT = pv.ROOT
PALETTE = json.loads((ROOT / "design" / "tokens" / "palette.json").read_text())["primitives"]
HUES = ("blue", "teal", "green", "amber", "orange", "rose", "violet")  # the list colours of DESIGN.md
PAPER = (251, 250, 247)  # neutral-0
SOCIAL_MAX = 1_000_000  # GitHub: social preview under 1 MB

# (output stem, render name, theme, kicker, headline lines, caption). Each headline says what the window does for you,
# in words the user guide backs (docs/user-guide.md); three lines each, so all seven share one text column.
SCREENSHOTS = (
    ("main", "main", "light", "Main window", ("Organise", "everything", "in one place"),
     "Boards, lists, tags and colour labels in one window."),
    ("panel", "panel", "dark", "Panel", ("Your snippets,", "one click from", "any app"),
     "Click an item to paste it into the app you were in."),
    ("picker", "picker", "light", "Picker", ("Search", "every board", "at your caret"),
     "Press Ctrl+Shift+Space, type, then Enter to paste."),
    ("editor", "item-editor-text", "dark", "Snippet editor", ("Save text, code,", "links, images", "and files"),
     "Pick a kind, fill in the fields, press Ctrl+S."),
    ("fill", "fill", "light", "Templates", ("Templates", "that ask for", "the details"),
     "Names, dates and choices, with a live preview."),
    ("symbols", "symbols-emoji-320", "dark", "Symbols", ("Emoji, kaomoji", "and symbols", "built in"),
     "Search, then click one to paste it into any app."),
    ("settings", "settings", "light", "Settings", ("Your shortcuts,", "theme and", "language"),
     "Light or dark, seven languages, accent colours."),
)


def hue(name: str, step: int) -> tuple:
    h = PALETTE[f"{name}-{step}"]
    h = h["hex"] if isinstance(h, dict) else h
    return tuple(int(h.lstrip("#")[i:i + 2], 16) for i in (0, 2, 4))


def neutral(step: int) -> tuple:
    return hue("neutral", step)


USED: dict[str, str] = {}  # render file -> sha256, for the manifest


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load(shots: Path, name: str, theme: str) -> Image.Image:
    for p in (shots / f"{name}-{theme}.png", shots / f"{name}.png"):
        if p.exists():
            USED[p.name] = sha(p)
            return Image.open(p).convert("RGBA")
    sys.exit(f"missing render {name}-{theme}.png in {shots}")


def save(im: Image.Image, path: Path, size: tuple[int, int], limit: int | None = None) -> None:
    assert im.size == size, f"{path.name}: {im.size} is not {size}"
    im.convert("RGB").save(path, optimize=True)
    if limit and path.stat().st_size >= limit:  # still a real, lossless PNG, just fewer colours
        im.convert("RGB").quantize(256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).save(path, optimize=True)
    print(f"  {path.name}  {size[0]}x{size[1]}  {path.stat().st_size / 1e3:.0f} KB")


# ---- building blocks -------------------------------------------------------------------------------------------
def dither(im: Image.Image, seed: int = 1) -> Image.Image:
    """Break the 8-bit gradient steps (banding) with +-1 level of fixed-seed noise; the same pixels every run."""
    a = np.asarray(im.convert("RGB")).astype(np.int16)
    n = np.random.default_rng(seed).integers(-1, 2, a.shape[:2], dtype=np.int16)[..., None]
    return Image.fromarray(np.clip(a + n, 0, 255).astype(np.uint8)).convert("RGBA")


def backdrop(theme: str, size: tuple[int, int], glow: float = 0.0, at: tuple[float, float] = (0.5, 0.35)) -> Image.Image:
    """The promo gradient, with an optional soft blue light behind the subject."""
    im = pv.gradient(theme, size).convert("RGBA")
    if glow:
        w, h = size
        layer = Image.new("RGBA", (w // 4, h // 4), (0, 0, 0, 0))
        r = min(w, h) // 4 * 0.9
        cx, cy = at[0] * w / 4, at[1] * h / 4
        ImageDraw.Draw(layer).ellipse((cx - r, cy - r, cx + r, cy + r), fill=pv.ACCENT + (round(255 * glow),))
        layer = layer.filter(ImageFilter.GaussianBlur(r / 2.2)).resize(size, Image.BICUBIC)
        im.alpha_composite(layer)
    return dither(im)


SHOT_BG = {"light": ((204, 212, 227), (188, 198, 216)), "dark": ((52, 62, 80), (38, 46, 62))}  # mid-tones: the Store asks for no extreme light or dark


SHOT_PAGE = {"light": SHOT_BG["light"], "dark": ((74, 86, 108), (58, 68, 88))}  # screenshots: dark lifted so dark windows separate


def mid_backdrop(theme: str, size: tuple[int, int], bg: dict = SHOT_BG) -> Image.Image:
    top, bot = bg[theme]
    ramp = Image.linear_gradient("L").resize(size)
    return dither(Image.composite(Image.new("RGB", size, bot), Image.new("RGB", size, top), ramp))


def rounded_mask(size: tuple[int, int], r: float) -> Image.Image:
    k = 3
    m = Image.new("L", (size[0] * k, size[1] * k), 0)
    ImageDraw.Draw(m).rounded_rectangle((0, 0, size[0] * k - 1, size[1] * k - 1), r * k, fill=255)
    return m.resize(size, Image.LANCZOS)


def drop(canvas: Image.Image, layer: Image.Image, xy: tuple[int, int], blur: float, dy: float, alpha: int) -> None:
    """Soft shadow under `layer` (its own alpha as the shape), then the layer."""
    pad = round(blur * 3)
    sh = Image.new("RGBA", (layer.width + 2 * pad, layer.height + 2 * pad), (0, 0, 0, 0))
    sh.paste((0, 0, 0, alpha), (pad, pad + round(dy)), layer.getchannel("A"))
    canvas.alpha_composite(sh.filter(ImageFilter.GaussianBlur(blur)), (xy[0] - pad, xy[1] - pad))
    canvas.alpha_composite(layer, xy)


def window_layer(im: Image.Image, width: int) -> Image.Image:
    """A real render at `width`, with the stage's rounded corners (14 px per 1920 of frame, scaled with the window)."""
    h = round(im.height * width / im.width)
    w = im.resize((width, h), Image.LANCZOS)
    r = max(8, width * 0.0075)
    w.putalpha(rounded_mask(w.size, r))
    edge = Image.new("RGBA", w.size, (0, 0, 0, 0))  # a hairline so a dark window still reads on a dark page
    ImageDraw.Draw(edge).rounded_rectangle((0, 0, w.width - 1, w.height - 1), r, outline=(255, 255, 255, 46), width=max(1, round(width / 1400)))
    w.alpha_composite(edge)
    return w


def fit(im: Image.Image, box: tuple[int, int, int, int], max_scale: float = 1.0) -> tuple[Image.Image, tuple[int, int]]:
    """The window scaled to sit centred inside `box` (x0, y0, x1, y1); never past `max_scale` of the 2x render."""
    bw, bh = box[2] - box[0], box[3] - box[1]
    k = min(bw / im.width, bh / im.height, max_scale)
    lay = window_layer(im, round(im.width * k))
    return lay, (box[0] + (bw - lay.width) // 2, box[1] + (bh - lay.height) // 2)


def centred(canvas: Image.Image, layer: Image.Image, y: float, cx: float | None = None) -> float:
    canvas.alpha_composite(layer, (round((cx if cx is not None else canvas.width / 2) - layer.width / 2), round(y)))
    return y + layer.height


def text_block(lines: list[str], f, fill: tuple, gap: float = 0.0) -> Image.Image:
    layers = [pv.text_layer(s, f, fill + (255,)) for s in lines]
    out = Image.new("RGBA", (max(x.width for x in layers), round(sum(x.height for x in layers) + gap * (len(layers) - 1))), (0, 0, 0, 0))
    y = 0.0
    for x in layers:
        out.alpha_composite(x, ((out.width - x.width) // 2, round(y)))
        y += x.height + gap
    return out


def note_card(w: int, h: int, accent: str, dark: bool, seed: int) -> Image.Image:
    """An abstract index card: a list tab in one hue, a title bar and a few lines. Not a screenshot of anything."""
    rng = random.Random(seed)
    k = 2
    W, H = w * k, h * k
    card = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(card)
    d.rounded_rectangle((0, 0, W - 1, H - 1), 26 * k, fill=PAPER + (255,))  # card stock on either backdrop
    ink, strong, tab = neutral(300), neutral(700), hue(accent, 600)
    d.rounded_rectangle((W * 0.07, H * 0.09, W * 0.07 + W * 0.2, H * 0.09 + H * 0.075), H * 0.04, fill=tab + (255,))
    d.rounded_rectangle((W * 0.07, H * 0.25, W * (0.07 + rng.choice((0.5, 0.58, 0.44))), H * 0.25 + H * 0.07), H * 0.035, fill=strong + (255,))
    for i in range(4):
        y = H * (0.42 + 0.13 * i)
        d.rounded_rectangle((W * 0.07, y, W * (0.07 + rng.uniform(0.38, 0.86)), y + H * 0.045), H * 0.0225, fill=ink + (255,))
    d.rounded_rectangle((W * 0.78, H * 0.76, W * 0.93, H * 0.9), H * 0.04, fill=hue(accent, 200) + (255,))
    card = card.resize((w, h), Image.LANCZOS)
    card.putalpha(rounded_mask((w, h), 26))
    return card


def fan(canvas: Image.Image, centre: tuple[float, float], card: tuple[int, int], span: float, spread: float, dark: bool, n: int = 5, seed: int = 3) -> None:
    """Note cards fanned out behind the subject, the middle one upright; the outer ones tuck behind it."""
    mid = (n - 1) / 2
    order = sorted(range(n), key=lambda i: -abs(i - mid))  # outer cards first, the middle one on top
    for i in order:
        t = (i - mid) / mid if mid else 0
        c = note_card(card[0], card[1], HUES[(i * 2 + seed) % len(HUES)], dark, seed + i)
        big = Image.new("RGBA", (card[0] * 2, card[1] * 2), (0, 0, 0, 0))
        big.alpha_composite(c, (card[0] // 2, card[1] // 2))
        rot = big.rotate(-t * spread, resample=Image.BICUBIC, expand=False)
        x = centre[0] + t * span - rot.width / 2
        y = centre[1] + abs(t) ** 2 * card[1] * 0.42 - rot.height / 2
        drop(canvas, rot, (round(x), round(y)), card[0] * 0.04, card[1] * 0.03, 150 if dark else 80)


# ---- the posters -----------------------------------------------------------------------------------------------
def hero(theme: str) -> Image.Image:
    """Store super hero art 3840x2160: no title, no UI. Fanned cards and the app icon, held in the upper two-thirds (y < 1440)."""
    size = (3840, 2160)
    dark = theme == "dark"
    im = backdrop(theme, size, 0.2 if dark else 0.1, (0.5, 0.33))
    fan(im, (1920, 540), (936, 630), 1116, 13, dark, n=9)  # outer cards stay 190+ px (5%) from the sides
    icon = pv._icon(660)
    drop(im, icon, (1920 - 330, 560 - 330), 44, 26, 130)
    return im


def poster(shots: Path, theme: str) -> Image.Image:
    """Store poster art 1440x2160: icon and name on one row, the tagline, then the main window; all above y=1440."""
    size = (1440, 2160)
    dark = theme == "dark"
    im = backdrop(theme, size, 0.18 if dark else 0.08, (0.5, 0.3))
    ink, grey = pv.INK[theme], pv.GREY[theme]
    icon = pv._icon(150)
    word = pv.text_layer("Snipdeck", pv.font(150, "SemiBold"), ink + (255,))
    gap = 28
    x0 = (1440 - (icon.width + gap + word.width)) // 2
    im.alpha_composite(icon, (x0, 120))
    im.alpha_composite(word, (x0 + icon.width + gap, 120 + (icon.height - word.height) // 2))
    tf = pv.font(58)
    y = centred(im, text_block(pv.wrap(pv.TAGLINE, tf, 1000), tf, grey, 8), 120 + icon.height + 50) + 70
    win, xy = fit(load(shots, "main", theme), (110, round(y), 1330, 1400), 1.0)
    drop(im, win, xy, 36, 18, 150 if dark else 70)
    return im


def box(shots: Path, theme: str) -> Image.Image:
    """Store box art 2160x2160: the same, wider; everything above y=1440."""
    size = (2160, 2160)
    dark = theme == "dark"
    im = backdrop(theme, size, 0.18 if dark else 0.08, (0.5, 0.3))
    ink, grey = pv.INK[theme], pv.GREY[theme]
    icon = pv._icon(230)
    word = pv.text_layer("Snipdeck", pv.font(210, "SemiBold"), ink + (255,))
    gap = 44
    x0 = (2160 - (icon.width + gap + word.width)) // 2
    im.alpha_composite(icon, (x0, 130))
    im.alpha_composite(word, (x0 + icon.width + gap, 130 + (icon.height - word.height) // 2))
    tf = pv.font(78)
    tag = pv.text_layer(pv.TAGLINE, tf, grey + (255,))
    y = centred(im, tag, 130 + icon.height + 52) + 70
    win, xy = fit(load(shots, "main", theme), (140, round(y), 2020, 1400), 1.0)
    drop(im, win, xy, 44, 22, 150 if dark else 70)
    return im


# Store screenshot layout (3840x2160), shared by all seven: a text column on the left, the window on the right, both
# centred on SHOT_CY. The bottom quarter stays empty (the window ends by y=1560, the check's limit is 1620).
SHOT_TEXT_X, SHOT_TEXT_W = 240, 1120
SHOT_WIN = (1580, 130, 3680, 1580)  # the window's box (top 6% to just above the free quarter), left aligned beside the text
# A wide window too big for the box at full height (the Main window) keeps the full height and bleeds off the right edge.
SHOT_CY = (SHOT_WIN[1] + SHOT_WIN[3]) // 2
SHOT_KICK = {"light": hue("blue", 700), "dark": hue("blue", 300)}
SHOT_CAP = {"light": neutral(700), "dark": neutral(200)}


def shot_text(theme: str, kicker: str, headline: tuple[str, ...], caption: str) -> Image.Image:
    """Kicker (the window's name, small caps in the accent), a three-line headline and a two-line caption, left aligned."""
    kf, hf, cf = pv.font(72, "SemiBold"), pv.font(150, "SemiBold"), pv.font(88)
    cap = pv.wrap(caption, cf, SHOT_TEXT_W)
    assert len(headline) == 3 and len(cap) == 2, (headline, cap)
    assert all(hf.getlength(t) <= SHOT_TEXT_W for t in headline), headline
    rows = [(pv.text_layer(kicker.upper(), kf, SHOT_KICK[theme] + (255,), tracking=8), 92)]
    rows += [(pv.text_layer(t, hf, pv.INK[theme] + (255,)), 172) for t in headline]
    rows[-1] = (rows[-1][0], 250)
    rows += [(pv.text_layer(t, cf, SHOT_CAP[theme] + (255,)), 120) for t in cap]
    h = sum(lead for _, lead in rows[:-1]) + rows[-1][0].height
    out = Image.new("RGBA", (SHOT_TEXT_W + 40, h), (0, 0, 0, 0))
    y = 0
    for lay, lead in rows:
        out.alpha_composite(lay, (0, y))
        y += lead
    return out


def screenshot(shots: Path, render: str, theme: str, kicker: str, headline: tuple[str, ...], caption: str) -> Image.Image:
    """Store screenshot 3840x2160: the real window large on the right (up to 2x the 2x render, left aligned to the text) with a soft accent light
    behind it, the text column on the left; both centred on the same line."""
    size = (3840, 2160)
    dark = theme == "dark"
    shot = load(shots, render, theme)
    full_h = SHOT_WIN[3] - SHOT_WIN[1]
    if SHOT_WIN[0] + shot.width * full_h / shot.height > size[0]:
        win, xy = window_layer(shot, round(shot.width * full_h / shot.height)), (SHOT_WIN[0], SHOT_WIN[1])
    else:
        win, (_, y) = fit(shot, SHOT_WIN, 2.0)
        xy = (SHOT_WIN[0], y)
    im = mid_backdrop(theme, size, SHOT_PAGE)
    cx, cy = xy[0] + win.width / 2, xy[1] + win.height / 2
    glow = Image.new("RGBA", (size[0] // 4, size[1] // 4), (0, 0, 0, 0))
    r = max(win.width, win.height) / 4 * 0.62
    ImageDraw.Draw(glow).ellipse((cx / 4 - r, cy / 4 - r, cx / 4 + r, cy / 4 + r), fill=pv.ACCENT + (64 if dark else 46,))
    im.alpha_composite(glow.filter(ImageFilter.GaussianBlur(r / 2)).resize(size, Image.BICUBIC))
    im = dither(im, 2)  # the glow adds its own banding
    txt = shot_text(theme, kicker, headline, caption)
    im.alpha_composite(txt, (SHOT_TEXT_X, SHOT_CY - txt.height // 2))
    drop(im, win, xy, 60, 34, 170 if dark else 90)
    return im


def tag_lines(f, max_w: float) -> list[str]:
    """The tagline on one line if it fits, else broken after the comma: 'Your snippets,' / 'one click from any app'."""
    if f.getlength(pv.TAGLINE) <= max_w:
        return [pv.TAGLINE]
    head, tail = pv.TAGLINE.split(", ", 1)
    return [head + ",", tail]


def lockup(im: Image.Image, theme: str, x: int, y: int | None, icon: int, name: int, tag: int, max_w: int) -> int:
    """Icon, name and tagline, left aligned from x; y=None centres the block vertically. Returns the y below it."""
    ink, grey = pv.INK[theme], pv.GREY[theme]
    tf = pv.font(tag)
    lines = [pv.text_layer(t, tf, grey + (255,)) for t in tag_lines(tf, max_w)]
    lead = round(tag * 1.3)
    gap = round(icon * 0.3)
    if y is None:
        block = icon + gap + lead * (len(lines) - 1) + lines[-1].height
        y = (im.height - block) // 2
    ic = pv._icon(icon)
    im.alpha_composite(ic, (x, y))
    word = pv.text_layer("Snipdeck", pv.font(name, "SemiBold"), ink + (255,))
    im.alpha_composite(word, (x + icon + round(icon * 0.22), y + (icon - word.height) // 2))
    ty = y + icon + gap
    for lay in lines:
        im.alpha_composite(lay, (x - 3, ty))
        ty += lead
    return ty


def social(shots: Path) -> Image.Image:
    """GitHub social preview 1280x640: name, tagline and the main window."""
    size = (1280, 640)
    im = mid_backdrop("dark", size)  # lifted, so the dark window does not melt into the page
    lockup(im, "dark", 72, None, 100, 84, 40, 470)
    win, xy = fit(load(shots, "main", "dark"), (620, 90, 1210, 550), 1.0)  # text and window centred as a pair
    drop(im, win, xy, 22, 12, 190)
    return im


def banner(shots: Path, theme: str) -> Image.Image:
    """README banner 1280x400: name and tagline left, the main window bleeding off the bottom right."""
    size = (1280, 400)
    im = mid_backdrop("dark", size) if theme == "dark" else backdrop(theme, size, 0.08, (0.8, 0.5))
    lockup(im, theme, 72, None, 84, 70, 34, 470)
    win = window_layer(load(shots, "main", theme), 680)
    drop(im, win, (560, 64), 22, 12, 170 if theme == "dark" else 70)
    return im


def write_manifest(out: Path, manifest: Path) -> None:
    """What went in and what came out, so a later run can be compared byte for byte. No dates, no paths: the same
    renders and tool versions give the same file."""
    data = {
        "tool": "scripts/promo_posters.py (run through scripts/promo_video.py --posters)",
        "pillow": Image.__version__ if hasattr(Image, "__version__") else __import__("PIL").__version__,
        "fonts": "crates/snipdeck-ui/fonts/IBMPlexSans-{Regular,Medium,SemiBold}.ttf",
        "inputs": dict(sorted(USED.items())),
        "outputs": {p.name: {"sha256": sha(p), "bytes": p.stat().st_size} for p in sorted(out.glob("*.png"))},
    }
    manifest.write_text(json.dumps(data, indent=2) + "\n")
    print(f"  manifest -> {manifest.relative_to(ROOT) if manifest.is_relative_to(ROOT) else manifest}")


def build(shots: Path, out: Path) -> None:
    out.mkdir(parents=True, exist_ok=True)
    USED.clear()
    print("posters ->", out)
    for theme in ("dark", "light"):
        save(hero(theme), out / f"store-hero-{theme}.png", (3840, 2160))
        save(poster(shots, theme), out / f"store-poster-{theme}.png", (1440, 2160))
        save(box(shots, theme), out / f"store-box-{theme}.png", (2160, 2160))
    for i, (stem, render, theme, *words) in enumerate(SCREENSHOTS, 1):
        save(screenshot(shots, render, theme, *words), out / f"store-screenshot-{i:02d}-{stem}.png", (3840, 2160))
    save(social(shots), out / "github-social-preview.png", (1280, 640), SOCIAL_MAX)
    for theme in ("light", "dark"):
        save(banner(shots, theme), out / f"readme-banner-{theme}.png", (1280, 400))
    write_manifest(out, ROOT / "docs" / "promo" / "posters.manifest.json")
