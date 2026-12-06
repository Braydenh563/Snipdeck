# Snipdeck promo storyboard (about 54 s, 1920x1080, 30 fps, no audio)

Regenerate: `scripts/promo_video.py` (see its docstring). Each beat lists the renders it uses (golden names from
`crates/snipdeck-ui/tests/golden`, rendered at 2x) and one caption line. Edit `BEATS` in the script to match.

No music or voice-over. If a track is added later it must be licence-free and credited here. No other brand's
name, logo or UI appears; all pictures are Snipdeck's own renders.

| # | Beat | Time | Renders | Caption |
|---|------|------|---------|---------|
| 0 | Hook | 0-5 s | `main-empty-all`, `main` | Everything you retype, one click away. |
| 1 | Save from clipboard | 5-14 s | `panel-recent-rows`, `main` | Copy it once. Snipdeck keeps it. |
| 2 | Panel paste | 14-23 s | `panel`, `panel-suggest` | Open the Panel anywhere, pick, and it pastes. |
| 3 | Templates | 23-31 s | `item-editor-template`, `fill` | Templates ask for the blanks, then fill them in. |
| 4 | Symbols | 31-37 s | `symbols-emoji-420`, `symbols-characters-320` | Symbols, kaomoji and characters, searchable. |
| 5 | Boards and lists | 37-44 s | `main-group`, `main-nested-groups` | Boards and lists keep it all in order. |
| 6 | Keyboard first | 44-49 s | `palette`, `panel-cards` | Every action has a key. Mouse optional. |
| 7 | Themes and high contrast | 49-54 s | `main-dark`, `main-nested-groups-high-contrast` | Light, dark and high contrast. |
| 8 | End card | 54-58 s | none | Snipdeck. Your snippets, on a sticky note. |

Notes
- Beats 1 and 3 are stills of the states (the Panel's Recent list of what was copied; template then fill form), not live
  capture; the harness renders states, not real clipboard activity.
- Windows-only behaviour (global hotkey, paste into another app) is shown only as the app's own UI renders.
- The two Symbols renders are cropped below the Panel header (`CROP_TOP`): their test fixture has no board name, so
  the header title is blank. Drop the crop once the fixture sets one.
- Re-render after UI changes: the pipeline re-renders the goldens at 2x each run, so the video follows the app.

## Tooling
- Needs ffmpeg (installed in the cloud container with `apt-get install -y ffmpeg`; present as 6.1) and Pillow.
- Draft render: 58 s, 11 MB mp4 and 4 MB gif, both gitignored (over the 5 MB line); regenerate locally.
- `docs/promo/stills/` holds three draft stills for review.
