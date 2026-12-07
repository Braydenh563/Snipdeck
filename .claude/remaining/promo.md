# promo
Scope (hub msgs 2-5): 75-120 s chaptered story, real app frames only, promo-only scenes (tests/promo_scenes.rs), motion design,
outputs 16:9 / 1:1 / 9:16 + GIF <8 MB + poster, original generated audio (scripts/promo_audio.py), one deterministic command.
PR #162 into claude/compassionate-pascal-pod8ux (not main). Never merge. Styles clip stays out until the font-fallback PR merges.
- done: engine + audio, all outputs (wide 97.6 s, square 94.7 s, tall 40.4 s, gif 5.7 MB, poster); polish round (captions vs footers,
  toolbar crops, tall zoom, pill clearance, honest tall captions); sync verified for square/tall; 3 independent review rounds PASS;
  base d943c7f merged; gate --changed passes (merged tree); pushed; PR Review has no open items.
- next: hub merges (never merge unasked); re-add the Styles clip only when the hub says the font fix merged.
- blocked: none. Not shown (cannot be honest headless): global hotkey, paste into other apps, clipboard capture live, Windows Hello.
