#!/usr/bin/env bash
# One command: render the goldens at 2x, frame the README/user-guide/Store screenshots, build the promo video.
#   scripts/release_shots.sh [SHOTS_DIR]     (default /tmp/snipdeck-shots; emptied first)
# Writes docs/images/*.png, docs/images/store/*.png (tracked) and docs/promo/snipdeck-promo{,-square,-vertical}.mp4, .gif and -poster.png (gitignored).
# Needs: python3 with pillow, numpy and pyoxipng (installed here if missing), ffmpeg on PATH.
set -euo pipefail
cd "$(dirname "$0")/.."
shots="${1:-/tmp/snipdeck-shots}"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}" SNIPDECK_SHOT_SCALE=2
python3 -c 'import PIL, oxipng, numpy' 2>/dev/null || python3 -m pip install -q pillow numpy pyoxipng
command -v ffmpeg >/dev/null || { echo "ffmpeg missing: apt-get install -y ffmpeg" >&2; exit 1; }
rm -rf "$shots"; mkdir -p "$shots"
# Failures at 2x are expected (the goldens are 1x); the renders are written before the compare.
SNIPDECK_SHOTS_DIR="$shots" cargo test -p snipdeck-ui --no-fail-fast --locked -- --test-threads=4 || true
python3 scripts/readme_shots.py "$shots"
python3 scripts/promo_video.py --shots "$shots" --stills "$shots/stills"
