# claude/a5-names-settings (M26 Settings built in steps)
Done: sections 1-8 of ui/settings.slint wrapped in `if root.body-built(N)`; 1 ms timer builds one section per tick; search and jump build all; fixture sets sections-built 9; tests/settings_lazy.rs written.
Next: compile (CARGO_BUILD_JOBS=1), run the 15 settings test binaries, bless goldens if scrollbar changes, fmt/clippy/doc/codemap, PR, reviewer pass.
Blocked: none (local build slow, slint crate uses 8 GB).
