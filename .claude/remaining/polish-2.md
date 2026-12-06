# Polish 2 worker (claude/polish-2, base claude/compassionate-pascal-pod8ux; hub session_01NKjURvsEA3dFnaaLRKtoag)

## Done
- Merged the base and claude/polish-1 (PR #140) in.
- Trash: a trashed picture gets its thumbnail (`TrashEntry.sensitive`, `MainModel::trashed_image_stamp`, `main_thumbnail`).

## Next (tests written, fix pending a red run)
- Toast reserve measured from the toast (panel.slint `toast-reserve`); test `polish_2.rs`.
- L11 jump scroll-back; test `l11_a_jump_is_not_scrolled_back_to_the_field` (blind4_lows.rs).
- Low #12: the fill form gives the month grid's height back; test in `fill_window.rs`. Plan: an out property
  `calendar-open` on TemplateFillWindow; `refit` keeps a floor that only rises while no grid is open.
- Then: polish-2's unbuilt commits (M6, Recent 10, bindings 7, right-click cursor, M11 keys) green; focus back to the
  opener when a Panel menu closes by Escape; HC tile ring test in Main; the wide sweep.

## Blocked
- The "Carry to Fable polish" section named in the brief is not in `.claude/now.md` on any branch; asked the hub.
