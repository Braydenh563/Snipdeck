# release-shots (branch claude/release-shots, PR targets claude/compassionate-pascal-pod8ux)
## Rerun (one command; after polish-2 lands)
    CARGO_BUILD_JOBS=1 scripts/release_shots.sh     # renders goldens at 2x, frames docs/images + docs/images/store, builds docs/promo mp4/gif
Detached: `setsid nohup scripts/release_shots.sh > /tmp/logs/shots.log 2>&1 < /dev/null &`, then wait in the foreground (a session that idles loses its container).
Needs pillow, pyoxipng (auto-installed), ffmpeg. Unchanged pictures are not rewritten (readme_shots.py compares pixels), so `git status` shows only real changes.
Memory: the snipdeck-ui lib compile peaks ~14 GB and was OOM-killed twice at 1 job on this 16 GB box. Fix used: `fallocate -l 12G /tmp/swapf; chmod 600 /tmp/swapf; mkswap /tmp/swapf; swapon /tmp/swapf` before the build. Warm target dir: /tmp/target-shots (CARGO_TARGET_DIR).
After a rerun: check by eye (1x crops) the changed images; update README captions if a panel changed; the stills land in <shots>/stills.
## Done
- All README/Store shots regenerated from current goldens. Only the item editor shots changed (polish-1: Text tools / More options). Fixed: Settings cut now lands in a row gap (was clipping the Accent colour row); editor-tools blank middle squeezed (was 540 px empty); README item-editor caption (Image/File only on a new item; sensitive switch is under More options).
- Promo: beat 1 used a "Deleted 2 items" toast under the caption "Copy it once": now `panel-recent-rows`. Beat 4 used the snippet Picker, not symbols: now `symbols-*` renders, cropped below a blank Panel header (CROP_TOP).
- Promo captions now use the app's IBM Plex Sans; beat 0 opens on the populated Main (not the empty state). README captions for hero, tile and Settings reworded to match the pictures.
- Video 58 s, mp4 ~10 MB, gif ~4.4 MB, both gitignored (docs/promo/.gitignore); no GIF is tracked, so none is committed.
## Next
- After polish-2: rerun the command above, view the changed images, adjust.
- Fixture gap (not fixed, would touch ~10 goldens): crates/snipdeck-ui/tests/symbols.rs builds the Panel without a board name, so the Symbols goldens show a blank board title. When the fixture sets one, drop CROP_TOP in promo_video.py and its note in docs/promo/script.md.
## Review findings left as fixture issues (not fixed here; they touch goldens and polish-2 may change them)
- Sample data: Panel tab "Email replies" lists code, link, password and PDF items; picker labels (Personal · Logins, Work · Links) disagree with Main; sidebar "All items 42" vs footer "8 items", Recent 0.
- Fill golden: template is `invoice {Number} ... {Date}` but the form asks Name/Company/Tone/Due date/Notes; the preview drops the number and signs "Snipdeck".
- editor-tools golden: a code item sits in List "Email replies". Item editor header is an empty bar with only Preview.
- Natural scroll clips (Panel row 6, template placeholder list, emoji grid) were judged acceptable.
## Blocked
- none
