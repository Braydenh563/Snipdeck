# Promo files: what goes where

Everything here is built from the app's own 2x test renders by `python3 scripts/promo_video.py`
(`--posters` builds only the images, without cargo if you pass `--shots DIR`). Outputs are not committed;
build them, then upload.

## Films (`docs/promo/`)

| File | Goes to |
|---|---|
| `snipdeck-promo.mp4` (1920x1080) | Store trailer; GitHub release / README (drag into an issue or release to host it) |
| `snipdeck-promo-square.mp4`, `snipdeck-promo-vertical.mp4` | social feeds and shorts |
| `snipdeck-promo.gif` (under 8 MB) | README |
| `snipdeck-promo-poster.png` (1920x1080) | Store trailer thumbnail / video poster |

## Images (`docs/promo/posters/`)

| File | Size | Goes to |
|---|---|---|
| `store-hero-dark.png`, `store-hero-light.png` | 3840x2160 | Store listing > Store logos and art > **Super hero art** (16:9). No text or UI; nothing key in the bottom third |
| `store-poster-dark.png`, `store-poster-light.png` | 1440x2160 | Store > **Poster art** (2:3). Name in the upper two-thirds, lower third empty |
| `store-box-dark.png`, `store-box-light.png` | 2160x2160 | Store > **Box art** (1:1). Same rule |
| `store-screenshot-01-main.png` ... `-07-lists.png` | 3840x2160 | Store > **Screenshots** (5-8; upload in order, mixed light and dark). Real windows, captions in the top two-thirds, bottom quarter empty. Use the file names as a guide for the caption text field |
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
