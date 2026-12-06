# release-shots (branch claude/release-shots, PR targets claude/compassionate-pascal-pod8ux)
## Rerun (one command, after polish-2 lands)
    CARGO_BUILD_JOBS=1 scripts/release_shots.sh      # renders at 2x, frames docs/images + docs/images/store, builds docs/promo mp4/gif
Detached: `setsid nohup scripts/release_shots.sh > /tmp/logs/shots.log 2>&1 &`. Needs pillow, pyoxipng (auto-installed), ffmpeg.
## Done
- scripts/release_shots.sh wrapper; promo_video.py uses CARGO_BUILD_JOBS=1.
## Next
- 2x render running (/tmp/shots, log /tmp/logs/render.log); then readme_shots.py /tmp/shots, promo_video.py --shots /tmp/shots.
- Check each shot vs README/guide/store captions and docs/promo/script.md; view crops at 1x; gate --changed; PR with ## Review (Opus-medium ux-auditor); message hub.
## Blocked
- none
