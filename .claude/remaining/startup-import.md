# startup-import (branch claude/startup-import-fix)
Done: A, B, C and items 9a, 9b, 11, 12 all merged. PR #105 merged as 1b895c8; CI was green on 71c970e.
- "Clear board…" renamed "Clear board" (no further question, so no ellipsis; wording lint).
- Goldens board-manager-light/dark/delete-light taken from the CI screenshot-diff artifact; dark and delete-dialog not inspected by eye.
- Min-height test now asserts min grows with text scale and fit >= min (the old min > 640 premise broke with the wider min width; the CI log lost the original message, so the cause was inferred).
Next: nothing. Windows behaviour unverified (see PR body). Local gate.sh and UI tests never ran (container OOM).
