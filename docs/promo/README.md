# Promo files: what goes where

Everything here is built from the app's own 2x test renders by `python3 scripts/promo_video.py`
(`--posters` builds only the images, without cargo if you pass `--shots DIR`). The final films are committed in
`docs/promo/video/` (each under 25 MB; `docs/promo/.gitignore` has the exception; a local build writes to `docs/promo/`
and stays ignored); the poster set is committed in `docs/promo/posters/`, with the eight renders it was built from in
`docs/promo/posters-src/`, so it can be rebuilt and improved without the 40-minute cargo render.

## Films (`docs/promo/video/`)

| File | Goes to |
|---|---|
| `snipdeck-promo.mp4` (1920x1080) | Store trailer; GitHub release / README (drag into an issue or release to host it) |
| `snipdeck-promo-square.mp4`, `snipdeck-promo-vertical.mp4` | social feeds and shorts |
| `snipdeck-promo.gif` (fitted to stay under 8 MB) | README |
| `snipdeck-promo-poster.png` (1920x1080) | Store trailer thumbnail / video poster |

## Images (`docs/promo/posters/`)

| File | Size | Goes to |
|---|---|---|
| `store-hero-dark.png`, `store-hero-light.png` | 3840x2160 | Store listing > Store logos and art > **Super hero art** (16:9). No text or UI; nothing key in the bottom third |
| `store-poster-dark.png`, `store-poster-light.png` | 1440x2160 | Store > **Poster art** (2:3). Name in the upper two-thirds, lower third empty |
| `store-box-dark.png`, `store-box-light.png` | 2160x2160 | Store > **Box art** (1:1). Same rule |
| `store-screenshot-01-main.png` ... `-07-settings.png` | 3840x2160 | Store > **Screenshots** (5-8; upload in order, mixed light and dark). The real window large on the right of a mid-tone backdrop (the Store asks for no extreme light or dark) with a soft accent light; a shared left text column (window name, three-line benefit headline, one-line caption) centred on the window; windows end above y=1560 (bottom quarter empty). Headlines are in `SCREENSHOTS`; reuse them in the caption text field |
| `github-social-preview.png` | 1280x640, under 1 MB | GitHub > repo **Settings > General > Social preview** |
| `readme-banner-light.png`, `readme-banner-dark.png` | 1280x400 | optional, in addition to the README hero (`docs/images/hero-*.png`, which stays as is); not added to `README.md` yet |

README banner markup, if wanted (commit the two files first, for instance under `docs/images/`; keep the hero where it is):

```html
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme-banner-dark.png">
  <img src="docs/images/readme-banner-light.png" alt="Snipdeck: your snippets, one click from any app" width="100%">
</picture>
```

Store 1:1 (300x300 app tile) is `docs/images/store-logo-300.png`; the 1920x1080 Store screenshots in `docs/images/store/` are a plain-backdrop alternative.

## Reproduce and improve (nothing here needs starting over)

Everything that makes the images is in the repo: the scripts, the eight 2x renders they use (`posters-src/`), the
resulting PNGs and a manifest.

0. **Quick rebuild** (10 s, python3 + pillow only): `python3 scripts/promo_video.py --shots docs/promo/posters-src --posters`.
   Needed only when the app's look changes:
1. **Renders** (the only slow step, ~40 min at one cargo job): `scripts/release_shots.sh` or, by hand,
   `SNIPDECK_SHOT_SCALE=2 SNIPDECK_SHOTS_DIR=/tmp/snipdeck-shots CARGO_BUILD_JOBS=1 cargo test -p snipdeck-ui --no-fail-fast --locked -- --test-threads=4`
   (golden-compare failures at 2x are expected; the renders are written first).
   In a ~16 GB container rustc is OOM-killed on `snipdeck-ui` (it peaks near 14 GB, with or without codegen-units=1):
   add swap first (`fallocate -l 16G /swapfile; chmod 600 /swapfile; mkswap /swapfile; swapon /swapfile`) and set
   `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0`. That built it.
2. **Posters**: `python3 scripts/promo_video.py --shots /tmp/snipdeck-shots --posters`, then copy the renders named in the
   manifest's `inputs` into `docs/promo/posters-src/` (a new window needs a line in `SCREENSHOTS`).
   A full `scripts/promo_video.py` run builds them too. The result is deterministic.
3. **Check**: `python3 scripts/promo_posters_check.py docs/promo/posters` measures every file against the Store rules
   (pixel size, file size, bottom-third / bottom-quarter emptiness, text contrast) and exits non-zero on a failure.
4. **Compare**: `docs/promo/posters.manifest.json` (tracked) lists the render files used (sha256) and each output's sha256, so a
   rebuild shows exactly what changed.

Where to change things in `scripts/promo_posters.py`: `SCREENSHOTS` (which windows, theme, headline, caption), `screenshot()` / `shot_text()` and the `SHOT_*` layout constants, `hero()` / `fan()` /
`note_card()` (the abstract card art), `poster()` / `box()` / `social()` / `banner()` (layouts), `backdrop()` (gradient and
glow). Colours, fonts, the tagline and the window look come from `scripts/promo_video.py` and `design/tokens/palette.json`, so
the stills follow the films. Store rules used (Microsoft Learn, checked 2026-12): super hero art 3840x2160 with no title text and
nothing key in the bottom third; poster 1440x2160 and box 2160x2160 with the title in the upper two-thirds and none in the lower
third; screenshots 3840x2160 PNG, 1-8 of them, key content in the top three quarters, no extra logos or marketing text.
