# Snipdeck promo: shot list

Three cuts from one timeline, built by one command: `python3 scripts/promo_video.py` (see its docstring; `--list` prints
this shot list with timings and the audio sync points; `--only wide|square|tall`; `--stills DIR` writes a review frame
per clip; `--shots DIR` reuses renders; `--music PATH`; `--no-audio`). `scripts/release_shots.sh` runs it after the
screenshots. Deterministic: the same renders give the same frames and the same audio.

| Output | Size | Length | Notes |
|---|---|---|---|
| `snipdeck-promo.mp4` | 1920x1080 | 107.9 s | the story below; H.264 high, yuv420p, 30 fps, +faststart, AAC 192k 48 kHz stereo |
| `snipdeck-promo-square.mp4` | 1080x1080 | 105.0 s | same story, re-framed for a feed |
| `snipdeck-promo-vertical.mp4` | 1080x1920 | 40.4 s | best moments only: search, panel, fill, unlock, light/dark, languages |
| `snipdeck-promo.gif` | 640 px wide (fitted to stay under 8 MB) | about 32 s | teaser of the clips marked `gif`; under 8 MB |
| `snipdeck-promo-poster.png` | 1920x1080 | | the library window with the tagline |

Outputs over 5 MB are gitignored (`docs/promo/.gitignore`); commit only the script and this file.

## Rules
- Every picture is a real Snipdeck render at 2x (the golden harness). Sequences (typing, the fill form, unlock, the six
  languages) are promo-only scenes in `crates/snipdeck-ui/tests/promo_scenes.rs`: they render real app states one after
  another and add no goldens (they do nothing unless `SNIPDECK_SHOTS_DIR` is set).
- Overlays are drawn on top of the frames and read as overlays: the cursor with click ripples, the highlight ring with a
  callout, the light/dark divider, the language badges, the lower thirds. No UI is mocked.
- Not shown, because the harness renders states and cannot show it honestly: the global hotkey, pasting into another
  app, real clipboard capture, Windows Hello, and the Styles tab (the golden fixture fills its rows with placeholder
  symbols, not styled letters, so a clip of it would claim something the frame does not show). The film says what the app does; it does not stage another program.
- No other brand's name, logo or UI. The closing card names no store (there is no Store listing yet) and shows the
  GitHub link from the README; it says "Free and open source", matching the GPL-3.0 licence.
- Motion language: easeInOutCubic camera moves (zoom and pan onto the control in play, never snapping), easeOutCubic for
  arrivals, easeInCubic for exits; transitions are push, zoom-through, wipe and dissolve; every clip starts on a beat of
  the music. Type is IBM Plex Sans (the app's own), accent is the DESIGN.md blue.

## Shot list (wide cut; seconds from the start)
| Time | Clip | In | Content and caption |
|---|---|---|---|
| 0.0-3.6 | Title | cut | icon, "Snipdeck", "Your snippets, one click from any app" |
| 2.9-9.9 | Problem | dissolve | kinetic type: Same address. Same reply. Same link, again. There is a better way. |
| 9.7-12.5 | 01 Capture | dissolve | card: Copy it once. Snipdeck keeps it. |
| 12.0-16.6 | Panel, Recent | push | ring and callout on "what you just copied" |
| 16.0-19.6 | Item editor | dissolve | Or write one yourself, in seconds. |
| 19.4-22.2 | 02 Find and paste | dissolve | card |
| 21.7-27.1 | Library search | push | cursor clicks the search box, then "inv" is typed (key ticks); the list narrows |
| 26.9-32.3 | Panel search | zoom | same, in the Panel |
| 32.0-34.8 | 03 Organise | dissolve | card |
| 34.3-38.7 | Lists | wipe | Lists keep every kind of snippet in order. |
| 38.3-41.9 | Nested lists | push | Nest them as deep as you like. |
| 41.1-44.9 | Tags | push | the tag manager: tags cut across lists |
| 44.6-47.4 | 04 Templates | dissolve | card |
| 46.9-51.3 | Template editor | push | Mark a blank with braces. |
| 50.9-57.9 | Fill form | zoom | five real states of the form being filled; cursor ends on Paste |
| 57.7-60.5 | 05 Symbols | dissolve | card |
| 60.0-63.4 | Emoji | wipe | |
| 62.9-66.1 | Kaomoji | push | |
| 68.6-71.4 | 06 Private | dissolve | card |
| 70.9-74.7 | Locked item | push | Sensitive items are masked and locked. |
| 74.3-79.3 | Unlock | zoom | password typed (dots), cursor clicks Unlock |
| 78.9-81.7 | 07 Your way | dissolve | card |
| 81.1-87.7 | Light / dark | push | split screen, divider sweeps across the same window |
| 87.4-90.4 | High contrast | wipe | |
| 89.7-97.5 | Languages | push, dissolve | Deutsch, Francais, Espanol, Portugues, Japanese, Chinese: the real translated window, badges name each |
| 97.1-103.5 | Montage | dissolve | six tiles rise in: library, Panel, templates, symbols, dark, lists and tags |
| 102.9-107.9 | End card | dissolve | icon, tagline, "Download for Windows", Free and open source, repo link |

Timings are generated: `python3 scripts/promo_video.py --list` is authoritative. The square cut drops the tags clip
and re-frames each clip; the vertical cut is the title, a short problem card, the four sequences (search, panel, fill,
unlock), light/dark, the first language and the end card, with the window kept whole beside or above the captions.

## Audio
Original, synthesised by `scripts/promo_audio.py` (numpy only), deterministic and seeded. No third-party track is used or
sampled. The music and effects are original work of the Snipdeck project, owned by the project and released with it under
the repository licence (GPL-3.0). If the owner prefers a licensed track, `--music PATH` replaces only the bed; the
effects and the ducking stay. (NCS and similar libraries were not used: their licences do not clearly cover a product
promo or store use.)
- Bed: 105 BPM, A minor (Am F C G), a soft detuned pad, a plucked eighth-note arpeggio with a dotted echo, sub bass,
  four-on-the-floor kick, off-beat hats. Sections follow the film: intro (pad), build from chapter 01 (arpeggio, hats),
  drop at chapter 02 (kick, bass), breakdown two bars before the montage (kick out, riser), montage, outro.
- Every clip starts on a beat of the 105 BPM grid, so cuts land on the music.
- Effects, placed from the timeline: a click on each cursor click, a whoosh centred on each push, zoom or wipe, a pop
  when a callout or language badge appears, key ticks on typed text, a riser into the montage, a resolve chord on the
  end card.
- Mix: the bed ducks under the effects and pumps lightly with the kick; 1.2 s fade in, 2.2 s fade out; two-pass
  `loudnorm` to -14 LUFS with a 15 kHz low-pass and a -3 dBFS limiter before AAC, so the decoded true peak stays under -1 dBTP; AAC 192k, 48 kHz stereo. The square and vertical cuts get their
  own mix built from the same generator and their own timelines, so every cut has its own sync points.
- Check it: `python3 scripts/promo_video.py --list` prints the sync points (seconds) for each cut; the script prints
  the ebur128 summary (integrated loudness, range, true peak) after each render. `--audio-only` re-mixes and re-muxes
  the soundtrack onto existing renders without redrawing frames; `--music PATH` replaces only the bed.

## Tooling
- Needs ffmpeg (6.1 here; `apt-get install -y ffmpeg`), Pillow and numpy.
- Render time is mostly compositing: about 3,200 frames for the master, split over four processes.
- Review stills: `--stills DIR` writes one frame per clip, in the middle of the clip.
