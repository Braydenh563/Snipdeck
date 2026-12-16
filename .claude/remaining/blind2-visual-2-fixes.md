# blind2-visual-2 review fixes
Done: 1 row-tip-up slot; 2 sensitive guard (+LEAK test); 3 direct-move test (finding: List/Compact tip covers the next row); 4 DESIGN/now.md 200-char preview; 5 DeckEdge test replaced by a pixel check in tests/panel.rs; 6 All lists accessible-expanded (+test); 7 tab strip clamps and re-reveals the current tab on width change (+test); 8 panel_window left-edge assert.
Next: clippy workspace result (running), then final report.
Blocked: -
Notes: item 1's test passed before the fix too (the headless backend delivers the row's give-back before the action's report); kept as a regression guard. Item 7: the Flickable already clamps a widened strip; the narrowing re-reveal is the real fix.
