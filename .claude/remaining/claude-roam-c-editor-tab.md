# claude/roam-c-editor-tab

Done: B (palette under a resting pointer): test seen failing (Enter ran "Keyboard shortcuts", the third row), fix written
in command-palette.slint, not yet seen passing.
A cause found: the item editor's form counts a wrapped Text as one line in `form.preferred-height`, so content-height is
short; at 2.25x the last control sits below the viewport at the scroll end, takes focus on Tab press and loses it on
release. Test `item_editor_scrolls_to_its_real_end_at_225` written.
Next: see the A test fail on the unfixed editors.slint; add `min-height: self.preferred-height` to the wrapped texts
(check with "More options" open too: FormField helpers); CHANGELOG; fmt, clippy, checks.sh, codemap.
Blocked: nothing. Note: snipdeck-ui builds only with the swapfile from docs/HANDOVER.md switched on.
