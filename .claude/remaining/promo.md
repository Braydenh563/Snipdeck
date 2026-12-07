# promo
Scope (hub, 2nd message): 75-120 s story in chapters; flows (typing search, fill form, unlock, languages); cursor + ripples,
rings/spotlights/callouts, split screens, montage; push/zoom-through/wipe transitions; outputs 16:9 master, 1:1, 9:16 (30-45 s),
GIF <8 MB, poster PNG; one deterministic command; script.md as shot list. PR into claude/compassionate-pascal-pod8ux.
- done: branch claude/promo-video-pro; v1 engine pushed; tests/promo_scenes.rs written (promo-only, needs SNIPDECK_SHOTS_DIR)
- next: build selected test bins -> /tmp/snipdeck-shots; engine v2 (overlays, chapters, montage, 3 formats, poster, gif);
  tune coords by viewing frames; script.md; gate; PR; independent frame check (subagent); copy outputs to scratchpad; message hub
- blocked: none (full `cargo test -p snipdeck-ui` takes >1 h at 1 job: build only the needed --test bins)
