# promo
Scope (hub msgs 2-4): 75-120 s chaptered story, real app frames only, promo-only scenes (tests/promo_scenes.rs), motion design,
outputs 16:9 / 1:1 / 9:16 + GIF <8 MB + poster, original generated audio (scripts/promo_audio.py), one deterministic command.
PR #162 into claude/compassionate-pascal-pod8ux (not main). Never merge. Styles clip stays out until the font-fallback PR merges.
- done: engine + audio, all outputs (wide 97.6 s, square 94.7 s, tall 38.1 s, gif, poster), review round 2 PASS.
  Polish round (hub msg 4): footer fade under captions (Stage.fade_foot), main-group focus ends in a toolbar gap (0.715, 0.8),
  tall search focus (0.24..0.725), tall Light/Dark + language clips zoomed to sidebar and list (focus 0.552 / 0.52 wide).
- next: finish full re-render, square/tall sync check, fresh independent check on the changed shots, gate --changed, commit,
  update PR body Review (no open items), message hub with the new head sha
- blocked: none. Not shown (cannot be honest headless): global hotkey, paste into other apps, clipboard capture live, Windows Hello.
