#!/usr/bin/env python3
"""Builds crates/snipdeck-ui/fonts/noto/SnipdeckSymbols-Regular.ttf, the font of the symbol cells.

  python3 scripts/symbols_font.py            download (cached), subset, merge, write the font
  python3 scripts/symbols_font.py --list     print which source font draws each code point

Why: the software renderer shapes text with parley. A cell's font stack is the named family, then
Arial and Segoe UI (fontique's SansSerif and SystemUi on Windows), then one system fallback chosen
per *script* from a sample of that script, never per character. Arrows, maths, box drawing and
shapes are script Common, which parley shapes as Latin, so the fallback is a Latin font and every
symbol that IBM Plex Sans, Arial and Segoe UI lack is drawn as a blank. One merged font that holds
every glyph the catalogue needs makes the cells draw the same on every machine.

The font holds exactly the printable code points of the Characters and Kaomoji catalogues
(`crates/snipdeck-symbols/data`) plus printable ASCII, each taken from the first source below that
has it. Sources are Noto fonts (SIL OFL 1.1; Noto Sans JP and KR reserve the name "Source", which
this font does not use), pinned by SHA-256; variable
ones are instanced at Regular. Needs fontTools (`pip install fonttools`).
"""
import argparse
import hashlib
import io
import pathlib
import sys
import unicodedata
import urllib.request
import zlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
DATA = ROOT / "crates" / "snipdeck-symbols" / "data"
OUT = ROOT / "crates" / "snipdeck-ui" / "fonts" / "noto" / "SnipdeckSymbols-Regular.ttf"
FAMILY = "Snipdeck Symbols"
BASE = "https://raw.githubusercontent.com/google/fonts/main/ofl/"
# (file, path under BASE, sha256). Order is priority: the first source with a glyph supplies it.
SOURCES = [
    ("NotoSans", "notosans/NotoSans%5Bwdth,wght%5D.ttf", "bfb7bb691513f12e734dc346c03a03f784912432d7e3fa8e56efcf906fe86b3d"),
    ("NotoSansMono", "notosansmono/NotoSansMono%5Bwdth,wght%5D.ttf", "2cb2adb378a8f574213e23df697050b83c54c27df465a2015552740b2769a081"),
    ("NotoSansMath", "notosansmath/NotoSansMath-Regular.ttf", "3f495fe933c06786e4d5f6d86b8ee70b6753a68ee3b9d87528726de0f6e2c47d"),
    ("NotoSansSymbols", "notosanssymbols/NotoSansSymbols%5Bwght%5D.ttf", "f7e7e04b4a24b6c78893d50cbfd2b2f6cae49617ab047bfef668d252adb128f7"),
    ("NotoSansSymbols2", "notosanssymbols2/NotoSansSymbols2-Regular.ttf", "7d5fb73b7ca67a6798101741f5d280a3d016a56a197afcd4199dbb57b4b82a21"),
    ("NotoEmoji", "notoemoji/NotoEmoji%5Bwght%5D.ttf", "de6c18832938afc99caf132b39d6a30a19bac7f2e812e28db2535b4608d27551"),
    ("NotoSansJP", "notosansjp/NotoSansJP%5Bwght%5D.ttf", "c2f3b4d463500a2ddcd3849cded1fceeb9fd6d1c32e6cbecd568453ba50fc68f"),
    ("NotoSansKR", "notosanskr/NotoSansKR%5Bwght%5D.ttf", "194018e6b2b293a7964f037b25c0249ce1418bc9ab3c971060a03aa57861e252"),
    ("NotoSansRunic", "notosansrunic/NotoSansRunic-Regular.ttf", "615b6c1166a8c51816dc1536784acbf486547e3bed03dbfdd70910e10066793b"),
    ("NotoSansThai", "notosansthai/NotoSansThai%5Bwdth,wght%5D.ttf", "5a1c559bb539583c8a1fd99d1c5b9491e5e14478c9cd2bd0970d5c3096cc9ef8"),
    ("NotoSansKannada", "notosanskannada/NotoSansKannada%5Bwdth,wght%5D.ttf", "cca4f3b3a8cb12fb261f1b43baf5d2f7f59d90fe123d41f0065ed3a183997ec9"),
    ("NotoSansGeorgian", "notosansgeorgian/NotoSansGeorgian%5Bwdth,wght%5D.ttf", "dc591156f36842d38996c4a7a17fee9bb58e45da3e2cac7a31b7d33de700adb9"),
    ("NotoSansCanadianAboriginal", "notosanscanadianaboriginal/NotoSansCanadianAboriginal%5Bwght%5D.ttf", "81b0f7e7ca48b28e343bb6a523a066743acedfbb29f374cbe4501e6d5f08f7af"),
    ("NotoSansArabic", "notosansarabic/NotoSansArabic%5Bwdth,wght%5D.ttf", "63111b5b2e074dd48cc67692e0a2726d86ee94c1c37fe8598257b7b4e87e869e"),
    ("NotoSansGujarati", "notosansgujarati/NotoSansGujarati%5Bwdth,wght%5D.ttf", "9901d8552f1dd5d2c50dbd4caa6f6e174e74e8264f06594ab259ae6e7b1ac428"),
    ("NotoSansOriya", "notosansoriya/NotoSansOriya%5Bwdth,wght%5D.ttf", "910342275d619081b896b4ed25fd9ad6ff320c25591b810de1fcc4beb153ba82"),
]
# Box drawing and block elements come from the monospaced font, so the lines meet across cells.
PREFER = {cp: "NotoSansMono" for cp in range(0x2500, 0x25A0)}
# Blank by nature: the cell shows a label instead (snipdeck_symbols::blank_label), no glyph needed.
BLANK = {"Zs", "Zl", "Zp", "Cc", "Cf", "Mn", "Me"}


def inflate(name):
    return zlib.decompress((DATA / name).read_bytes(), -15).decode()


def needed():
    """Printable code points of the Characters catalogue, every code point of the kaomoji, ASCII. A
    combining mark inside a kaomoji is kept (it draws on its base); a lone one is a blank."""
    cps = set(range(0x20, 0x7F)) | {0x25CC}  # ASCII, and the dotted circle a lone mark sits on
    for line in inflate("characters.tsv.z").splitlines():
        if line:
            cp = int(line.split("\t")[0], 16)
            if unicodedata.category(chr(cp)) not in BLANK:
                cps.add(cp)
    for line in inflate("kaomoji.tsv.z").splitlines():
        if line:
            for ch in line.split("\t")[1]:
                if unicodedata.category(ch) not in ("Cc", "Cf"):
                    cps.add(ord(ch))
    return cps


def fetch(cache, name, path, sha):
    file = cache / f"{name}.ttf"
    if not file.is_file() or hashlib.sha256(file.read_bytes()).hexdigest() != sha:
        cache.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(BASE + path) as r:
            body = r.read()
        got = hashlib.sha256(body).hexdigest()
        if got != sha:
            sys.exit(f"{name}: sha256 {got}, pinned {sha}: the upstream file changed; re-pin it here")
        file.write_bytes(body)
    return file


def regular(file):
    from fontTools.ttLib import TTFont
    from fontTools.ttLib.scaleUpem import scale_upem
    from fontTools.varLib import instancer

    font = TTFont(file)
    if "fvar" in font:
        axes = {a.axisTag: a for a in font["fvar"].axes}
        loc = {t: (400 if t == "wght" else 100 if t == "wdth" else a.defaultValue) for t, a in axes.items()}
        font = instancer.instantiateVariableFont(font, loc)
    if font["head"].unitsPerEm != 1000:
        scale_upem(font, 1000)
    return font


def subset(font, cps):
    from fontTools import subset as fts

    opts = fts.Options()
    opts.hinting = False
    opts.drop_tables += ["vhea", "vmtx", "VORG", "DSIG", "STAT", "MATH", "BASE", "JSTF", "GDEF", "GSUB", "GPOS", "kern"]
    opts.layout_features = []
    opts.notdef_outline = True
    opts.name_IDs = []
    sub = fts.Subsetter(opts)
    sub.populate(unicodes=sorted(cps))
    sub.subset(font)
    buf = io.BytesIO()
    font.save(buf)
    buf.seek(0)
    return buf


def plan(fonts, cps):
    """{source name: code points it supplies}, and the code points no source has."""
    take = {name: set() for name, _ in fonts}
    cmaps = {name: set(f.getBestCmap()) for name, f in fonts}
    missing = []
    for cp in sorted(cps):
        order = [PREFER[cp]] if cp in PREFER and cp in cmaps[PREFER[cp]] else []
        order += [n for n, _ in fonts if n not in order]
        src = next((n for n in order if cp in cmaps[n]), None)
        if src is None:
            missing.append(cp)
        else:
            take[src].add(cp)
    return take, missing


def rename(font):
    names = font["name"]
    names.names = []
    for nid, text in [
        (0, "Copyright 2022 The Noto Project Authors; Copyright 2013 Google LLC; Copyright 2014-2021 Adobe,"
            " with Reserved Font Name 'Source'. Subset and merged for Snipdeck: see OFL.txt beside this file."),
        (1, FAMILY),
        (2, "Regular"),
        (3, f"{FAMILY} Regular"),
        (4, f"{FAMILY} Regular"),
        (5, "Version 1.000"),
        (6, "SnipdeckSymbols-Regular"),
        (13, "This Font Software is licensed under the SIL Open Font License, Version 1.1."),
        (14, "https://openfontlicense.org"),
    ]:
        names.setName(text, nid, 3, 1, 0x409)
    font["OS/2"].usWeightClass = 400
    font["OS/2"].fsSelection = (font["OS/2"].fsSelection & ~0b1100001) | 0b1000000  # REGULAR
    font["head"].macStyle = 0
    # Same inputs, same bytes: a fixed timestamp (2026-01-01, seconds since 1904) instead of now.
    font.recalcTimestamp = False
    font["head"].created = font["head"].modified = 3850329600


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--list", action="store_true")
    ap.add_argument("--cache", type=pathlib.Path, default=pathlib.Path.home() / ".cache" / "snipdeck-symbols-font")
    a = ap.parse_args()
    from fontTools.merge import Merger
    from fontTools.ttLib import TTFont

    cps = needed()
    fonts = [(name, regular(fetch(a.cache, name, path, sha))) for name, path, sha in SOURCES]
    take, missing = plan(fonts, cps)
    if a.list:
        for name, got in take.items():
            print(name, len(got), "".join(chr(c) for c in sorted(got)))
    for cp in missing:
        print(f"no source draws U+{cp:04X} {unicodedata.name(chr(cp), '?')}")
    parts = [subset(font, take[name]) for name, font in fonts if take[name]]
    merged = Merger().merge(parts)
    rename(merged)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    merged.save(OUT)
    have = set(TTFont(OUT).getBestCmap())
    lost = sorted(cps - have - set(missing))
    if lost:
        sys.exit("the merge lost " + " ".join(f"U+{c:04X}" for c in lost))
    print(f"wrote {OUT.relative_to(ROOT)}: {len(have)} code points, {OUT.stat().st_size} bytes")
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main())
