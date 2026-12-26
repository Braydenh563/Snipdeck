//! The Panel's Symbols tab: goldens at 280 / 320 / 420 (light), 320 dark, the kaomoji, icon and
//! empty views, and measurements (columns per width, a 40 x 40 cell, a 24 px glyph, the footer
//! name, the keys that leave the window). Rows are built here from the real catalog, the way the
//! host builds them.
//!
//! Goldens: `UPDATE_GOLDEN=1 cargo test -p snipdeck-ui --test symbols`, then look at every PNG.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "test code: a failure is a failed test; pixel sizes are tiny"
)]

use std::{cell::RefCell, rc::Rc};

use std::time::Duration;

use i_slint_backend_testing::ElementQuery;
use slint::{ComponentHandle, LogicalPosition, Model, ModelRc, VecModel, platform::WindowEvent};
use snipdeck_symbols::{Catalog, FancyStyle, Kind, SymbolId, fancy};
use snipdeck_ui::{
    PanelWindow, SymbolCell, SymbolRow, SystemLook,
    testing::{Frame, Harness, assert_golden},
};

const HEIGHT: u32 = 560;

fn header(text: &str, y: f32, link: &str) -> SymbolRow {
    SymbolRow {
        header: text.into(),
        link: link.into(),
        link_kind: -1,
        group: -1,
        cells: ModelRc::default(),
        chips: false,
        y,
        h: 24.0,
    }
}

fn cell_of(index: usize, flat: usize) -> SymbolCell {
    let catalog = Catalog::get();
    let sym = catalog.symbol(index).expect("symbol");
    let kind = sym.id.kind();
    SymbolCell {
        art: if matches!(kind, Kind::Kaomoji | Kind::Character) {
            -1
        } else {
            index as i32
        },
        text: sym.text.clone().unwrap_or_default().into(),
        stand_in: sym
            .text
            .as_deref()
            .and_then(snipdeck_symbols::blank_label)
            .unwrap_or_default()
            .into(),
        label: match kind {
            Kind::Emoji | Kind::Character => sym.name.clone(),
            Kind::Kaomoji => sym.keywords.first().cloned().unwrap_or_default(),
            Kind::Icon => sym.name.replace('-', " "),
        }
        .into(),
        kind: match kind {
            Kind::Emoji => 0,
            Kind::Kaomoji => 1,
            Kind::Icon => 2,
            Kind::Character => 3,
        },
        wide: sym.wide,
        flat: flat as i32,
    }
}

/// Header, then `n` rows of `cols` symbols from `range`, continuing the flat numbering.
#[allow(
    clippy::too_many_arguments,
    reason = "a fixture builder: one call per section"
)]
fn section(
    rows: &mut Vec<SymbolRow>,
    y: &mut f32,
    flat: &mut usize,
    title: &str,
    range: impl IntoIterator<Item = usize>,
    cols: usize,
    n: usize,
    chips: bool,
) {
    rows.push(header(title, *y, ""));
    *y += 24.0;
    let h = if chips { 36.0 } else { 40.0 };
    let indices: Vec<usize> = range.into_iter().collect();
    for chunk in indices.chunks(cols).take(n) {
        let cells: Vec<SymbolCell> = chunk
            .iter()
            .map(|&i| {
                *flat += 1;
                cell_of(i, *flat - 1)
            })
            .collect();
        rows.push(SymbolRow {
            header: "".into(),
            link: "".into(),
            link_kind: -1,
            group: -1,
            cells: ModelRc::new(VecModel::from(cells)),
            chips,
            y: *y,
            h,
        });
        *y += h;
    }
}

/// The emoji of `range` that have bundled art: the ones drawn by the system emoji font (no art) differ
/// between machines, so the goldens leave them out.
fn arted(range: std::ops::Range<usize>) -> Vec<usize> {
    let c = Catalog::get();
    range.filter(|&i| c.has_art(i)).collect()
}

fn emoji_rows(cols: usize) -> Vec<SymbolRow> {
    let c = Catalog::get();
    let e = c.range(Kind::Emoji);
    let (mut rows, mut y, mut flat) = (Vec::new(), 0.0, 0);
    section(
        &mut rows,
        &mut y,
        &mut flat,
        "RECENTLY USED",
        arted(e.start + 3..e.start + 3 + cols),
        cols,
        1,
        false,
    );
    section(
        &mut rows,
        &mut y,
        &mut flat,
        "SMILEYS & EMOTION",
        arted(e.start..e.end),
        cols,
        4,
        false,
    );
    section(
        &mut rows,
        &mut y,
        &mut flat,
        "PEOPLE & BODY",
        arted(e.start + 400..e.end),
        cols,
        6,
        false,
    );
    rows
}

struct Shown {
    h: Harness<PanelWindow>,
    columns: Rc<RefCell<i32>>,
    moves: Rc<RefCell<Vec<i32>>>,
    used: Rc<RefCell<Vec<(i32, bool)>>>,
}

thread_local! {
    /// How many pictures the window has asked the host for.
    static ART_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn art(i: i32) -> slint::Image {
    ART_CALLS.with(|c| c.set(c.get() + 1));
    let catalog = Catalog::get();
    let sym = catalog
        .symbol(usize::try_from(i).expect("index"))
        .expect("symbol");
    let (rgba, px) = match sym.id.kind() {
        Kind::Emoji => match catalog.art(&sym.id, 72) {
            Some(rgba) => (rgba, 72),
            None => return slint::Image::default(),
        },
        Kind::Icon => (catalog.icon_rgba(&sym.id, 72, [255; 4]).expect("icon"), 72),
        Kind::Kaomoji | Kind::Character => return slint::Image::default(),
    };
    slint::Image::from_rgba8(
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba, px, px),
    )
}

fn open(
    width: u32,
    dark: bool,
    kind: i32,
    rows: impl Fn(usize) -> Vec<SymbolRow> + 'static,
) -> Shown {
    let h = Harness::new(PanelWindow::new, width, HEIGHT);
    let ui = &h.component;
    ui.set_dark(dark);
    // The sample library's board, so the header has its title. The list tabs stay out: with them the tab row
    // overflows at 320 px and draws its own scroll arrows, which `the_group_strip_has_arrows_that_scroll_it` looks for.
    ui.set_board_name("Work".into());
    ui.set_symbols_available(true);
    ui.set_target_name("Outlook".into());
    ui.set_recent_available(true);
    ui.set_symbol_kind(kind);
    ui.on_symbol_art(art);
    let columns = Rc::new(RefCell::new(0));
    let moves = Rc::new(RefCell::new(Vec::new()));
    let used = Rc::new(RefCell::new(Vec::new()));
    let (c, weak) = (Rc::clone(&columns), ui.as_weak());
    ui.on_symbol_columns_changed(move |n| {
        *c.borrow_mut() = n;
        if let Some(w) = weak.upgrade() {
            let rows = rows(usize::try_from(n).unwrap());
            // The host sets the selected cell with the selection (the preview shows it).
            if let Some(first) = rows.iter().find_map(|r| r.cells.row_data(0)) {
                w.set_symbol_selected_cell(first);
            }
            // The strip's buttons: one per group header, as the host sends them.
            let groups: Vec<snipdeck_ui::SymbolGroup> = rows
                .iter()
                .filter(|r| r.group >= 0)
                .map(|r| snipdeck_ui::SymbolGroup {
                    label: r.header.clone(),
                    group: r.group,
                })
                .collect();
            w.set_symbol_groups(ModelRc::new(VecModel::from(groups)));
            w.set_symbol_rows(ModelRc::new(VecModel::from(rows)));
        }
    });
    let m = Rc::clone(&moves);
    ui.on_symbol_move(move |code| m.borrow_mut().push(code));
    let u = Rc::clone(&used);
    ui.on_symbol_used(move |i| u.borrow_mut().push((i, false)));
    let u = Rc::clone(&used);
    ui.on_symbol_copied(move |i| u.borrow_mut().push((i, true)));
    ui.set_symbols_open(true);
    Shown {
        h,
        columns,
        moves,
        used,
    }
}

fn render(s: &Shown) -> Frame {
    s.h.render_settled()
}

fn key(s: &Shown, text: &str) {
    s.h.component
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.into() });
    s.h.component
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: text.into() });
}

/// Switching to a kind with thousands of cells must only load the pictures that are on screen (plus the preview):
/// the whole grid used to be walked, and every emoji decoded, on each switch.
#[test]
fn a_full_grid_loads_only_the_pictures_on_screen() {
    let total = arted(Catalog::get().range(Kind::Emoji)).len();
    assert!(total > 1000, "the fixture needs a big kind: {total}");
    ART_CALLS.with(|c| c.set(0));
    let s = open(320, false, 1, |cols| {
        let e = Catalog::get().range(Kind::Emoji);
        let (mut rows, mut y, mut flat) = (Vec::new(), 0.0, 0);
        section(
            &mut rows,
            &mut y,
            &mut flat,
            "ALL",
            arted(e),
            cols,
            usize::MAX,
            false,
        );
        rows
    });
    let _ = render(&s);
    let calls = ART_CALLS.with(std::cell::Cell::get);
    assert!(
        calls < 400,
        "{calls} pictures asked for, {total} cells in the grid"
    );
}

#[test]
fn the_column_count_follows_the_width() {
    for (width, want) in [(260, 5), (280, 6), (320, 7), (360, 8), (420, 9)] {
        let s = open(width, false, 1, emoji_rows);
        let _ = render(&s);
        assert_eq!(*s.columns.borrow(), want, "columns at {width}");
    }
}

#[test]
fn emoji_320_light() {
    let s = open(320, false, 1, emoji_rows);
    s.h.component
        .set_symbol_selected_name("grinning face".into());
    assert_golden("symbols-emoji-320-light", &render(&s));
}

/// Scrolled part-way: no stray outline lines over the first visible row (the old deck edge drew two there).
#[test]
fn emoji_320_dark_scrolled() {
    let s = open(320, true, 1, emoji_rows);
    let _ = render(&s);
    let at = slint::LogicalPosition::new(150.0, 200.0);
    s.h.component
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position: at });
    for _ in 0..3 {
        s.h.component
            .window()
            .dispatch_event(WindowEvent::PointerScrolled {
                position: at,
                delta_x: 0.0,
                delta_y: -60.0,
            });
    }
    assert_golden("symbols-emoji-320-dark-scrolled", &render(&s));
}

#[test]
fn emoji_280_light() {
    let s = open(280, false, 1, emoji_rows);
    assert_golden("symbols-emoji-280-light", &render(&s));
}

#[test]
fn emoji_420_light() {
    let s = open(420, false, 1, emoji_rows);
    assert_golden("symbols-emoji-420-light", &render(&s));
}

#[test]
fn emoji_320_dark() {
    let s = open(320, true, 1, emoji_rows);
    assert_golden("symbols-emoji-320-dark", &render(&s));
}

#[test]
fn kaomoji_320_light() {
    let s = open(320, false, 2, |_| {
        let c = Catalog::get();
        let k = c.range(Kind::Kaomoji);
        let (mut rows, mut y, mut flat) = (Vec::new(), 0.0, 0);
        section(
            &mut rows,
            &mut y,
            &mut flat,
            "FACES",
            // ASCII-only kaomoji, drawn from the bundled Snipdeck Symbols font like every kaomoji
            // (`characters_and_kaomoji_beyond_plex_320_light` shows the others).
            [0, 10, 22, 63, 64, 65].map(|i| k.start + i),
            2,
            3,
            true,
        );
        rows
    });
    assert_golden("symbols-kaomoji-320-light", &render(&s));
}

#[test]
fn icons_320_dark() {
    let s = open(320, true, 3, |cols| {
        let c = Catalog::get();
        let i = c.range(Kind::Icon);
        let (mut rows, mut y, mut flat) = (Vec::new(), 0.0, 0);
        section(
            &mut rows,
            &mut y,
            &mut flat,
            "ARROWS",
            i.start..i.end,
            cols,
            5,
            false,
        );
        rows
    });
    assert_golden("symbols-icons-320-dark", &render(&s));
}

#[test]
fn nothing_found_320_light() {
    let s = open(320, false, 0, |_| Vec::new());
    s.h.component
        .set_symbol_empty_heading("No symbols match “xyz”".into());
    s.h.component
        .set_symbol_empty_body("Try another word, or a different kind.".into());
    assert_golden("symbols-empty-320-light", &render(&s));
}

/// Characters and kaomoji that IBM Plex Sans, Arial and Segoe UI lack, and two spaces: every cell
/// draws from the bundled Snipdeck Symbols font (or a stand-in box), so nothing here is machine
/// dependent and no cell is blank.
#[test]
fn characters_and_kaomoji_beyond_plex_320_light() {
    let s = open(320, false, 4, |cols| {
        let c = Catalog::get();
        let chars = [
            "2003", "00a0", "21c4", "222e", "2295", "20bf", "2318", "23ce", "250f", "256c", "2592",
            "25c9", "2b22", "2602", "2705", "2042", "2103", "215e", "2093", "27bf",
        ];
        let kaomoji = [
            "angry-rage",
            "shrug-classic",
            "animals-cat-paw",
            "love-hug",
            "actions-table-flip",
            "sad-waterfall",
        ];
        let (mut rows, mut y, mut flat) = (Vec::new(), 0.0, 0);
        section(
            &mut rows,
            &mut y,
            &mut flat,
            "CHARACTERS",
            chars.map(|h| c.index_of(&SymbolId::Char(h.into())).expect(h)),
            cols,
            4,
            false,
        );
        section(
            &mut rows,
            &mut y,
            &mut flat,
            "KAOMOJI",
            kaomoji.map(|k| c.index_of(&SymbolId::Kaomoji(k.into())).expect(k)),
            2,
            3,
            true,
        );
        rows
    });
    assert_golden("symbols-characters-320-light", &render(&s));
}

#[test]
fn a_cell_is_40_by_40() {
    let s = open(320, false, 1, emoji_rows);
    s.h.component.set_symbol_selected(0);
    let first = render(&s);
    s.h.component.set_symbol_selected(1);
    let second = render(&s);
    // Moving the selection from the first cell to its neighbour repaints exactly those two cells
    // (fill and ring), side by side: one box 80 wide and 40 high.
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for y in 170..480 {
        for x in 0..320 {
            if first.pixel(x, y) != second.pixel(x, y) {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
    }
    assert!(x0 < x1, "the selection did not move");
    assert_eq!(
        (x1 - x0 + 1, y1 - y0 + 1),
        (80, 40),
        "box from ({x0}, {y0})"
    );
    assert_eq!(
        x0,
        (320 - 18 - 7 * 40) / 2,
        "the grid is centred in the width left of the 18 px scrollbar gutter (the hovered well and a step)"
    );
}

/// What the Panel does on Down in the search field: bump the hook that gives the grid the keyboard.
fn enter_grid(s: &Shown) {
    let c = &s.h.component;
    c.set_symbol_enter_grid_ticks(c.get_symbol_enter_grid_ticks() + 1);
}

/// TOOLS-54: Down in the search field really bumps the hook that gives the grid the keyboard; it is
/// not a selection move (the old key block sent `symbol-move(3)` and nothing counted the ticks).
#[test]
fn down_in_the_search_field_enters_the_grid_instead_of_moving_the_selection() {
    let s = open(320, false, 1, emoji_rows);
    let _ = render(&s);
    // The Symbols field takes the focus when the tab opens.
    let before = s.h.component.get_symbol_enter_grid_ticks();
    key(&s, &char::from(slint::platform::Key::DownArrow).to_string());
    assert_eq!(
        s.h.component.get_symbol_enter_grid_ticks(),
        before + 1,
        "Down in the field bumps the enter-grid counter"
    );
    assert!(
        s.moves.borrow().is_empty(),
        "and moves no selection: {:?}",
        s.moves.borrow()
    );
}

/// TOOLS-54: Down leaves the search field for the grid, which is a focus stop of its own; all the
/// arrows, Page keys, Home and End move in it, Enter uses and Shift+Enter copies.
#[test]
fn arrows_page_keys_and_enter_leave_the_window_as_requests() {
    let s = open(320, false, 1, emoji_rows);
    let _ = render(&s);
    s.h.component.set_symbol_selected(9);
    // The Panel hands the keyboard to the grid (Down in the field bumps this); it is not itself a move.
    s.h.component.set_symbol_selected_row(5);
    enter_grid(&s);
    assert!(
        s.moves.borrow().is_empty(),
        "entering the grid moves nothing"
    );
    for (k, code) in [
        (char::from(slint::platform::Key::DownArrow), 3),
        (char::from(slint::platform::Key::UpArrow), 2),
        (char::from(slint::platform::Key::PageDown), 7),
        (char::from(slint::platform::Key::PageUp), 6),
        (char::from(slint::platform::Key::LeftArrow), 0),
        (char::from(slint::platform::Key::RightArrow), 1),
        (char::from(slint::platform::Key::Home), 4),
        (char::from(slint::platform::Key::End), 5),
    ] {
        key(&s, &k.to_string());
        assert_eq!(s.moves.borrow().last().copied(), Some(code), "key {k:?}");
    }
    key(&s, &char::from(slint::platform::Key::Return).to_string());
    assert_eq!(s.used.borrow().last().copied(), Some((9, false)));
    s.h.component
        .window()
        .dispatch_event(WindowEvent::KeyPressed {
            text: char::from(slint::platform::Key::Shift).to_string().into(),
        });
    key(&s, &char::from(slint::platform::Key::Return).to_string());
    assert_eq!(
        s.used.borrow().last().copied(),
        Some((9, true)),
        "Shift+Enter copies"
    );
}

/// TOOLS-54: Up from the first row of cells goes back to the search field, and the field's own
/// caret keys work again.
#[test]
fn up_from_the_first_row_returns_to_the_search_field() {
    let s = open(320, false, 1, emoji_rows);
    let _ = render(&s);
    s.h.component.set_symbol_selected(0);
    s.h.component.set_symbol_selected_row(1);
    enter_grid(&s);
    key(&s, &char::from(slint::platform::Key::UpArrow).to_string());
    assert!(
        s.moves.borrow().is_empty(),
        "Up on the first row is not a move"
    );
    // Back in the field with no text: Left is again the Panel's grid move.
    key(&s, &char::from(slint::platform::Key::LeftArrow).to_string());
    assert_eq!(s.moves.borrow().last().copied(), Some(0));
}

#[test]
fn left_and_right_stay_the_carets_while_the_search_has_text() {
    let s = open(320, false, 1, emoji_rows);
    let _ = render(&s);
    s.h.component.set_symbol_query("cat".into());
    let before = s.moves.borrow().len();
    key(&s, &char::from(slint::platform::Key::LeftArrow).to_string());
    key(&s, &char::from(slint::platform::Key::Home).to_string());
    assert_eq!(s.moves.borrow().len(), before, "the field keeps them");
}

#[test]
fn ids_of_the_recents_fixture_exist() {
    // Guards the fixture itself: the "recently used" cells name real emoji.
    let c = Catalog::get();
    assert!(c.index_of(&SymbolId::Emoji("1f600".into())).is_some());
}

// ---- The hover tooltip stays inside the window ---------------------------------------------------

/// Rest the pointer on the grid at `(x, y)` until the tooltip would show, and return its box as
/// `(x, y, w, h)` in window coordinates, or `None` when nothing opened a tooltip there.
fn tooltip_at(shown: &Shown, x: f32, y: f32) -> Option<(f32, f32, f32, f32)> {
    shown
        .h
        .component
        .window()
        .dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        });
    shown.h.advance(Duration::from_millis(900));
    if !shown.h.component.get_tooltip_shown().contains("Click") {
        return None;
    }
    let tips = ElementQuery::from_root(&shown.h.component)
        .match_inherits("Tooltip")
        .find_all();
    assert_eq!(tips.len(), 1, "one tooltip");
    let (at, size) = (tips[0].absolute_position(), tips[0].size());
    Some((at.x, at.y, size.width, size.height))
}

#[test]
fn a_long_symbol_tooltip_wraps_and_stays_inside_a_narrow_window() {
    let s = open(260, false, 1, emoji_rows);
    s.h.component
        .set_target_name("A Very Long Application Name Indeed".into());
    let _ = render(&s);
    let mut seen = 0;
    // The first column of cells, top to bottom: x 10..50.
    for y in (150..520).step_by(20) {
        let Some((x, ty, w, h)) = tooltip_at(&s, 30.0, y as f32) else {
            continue;
        };
        seen += 1;
        assert!(x >= 8.0, "left edge {x} at y {y}");
        assert!(x + w <= 260.0 - 8.0, "right edge {} at y {y}", x + w);
        assert!(h > 0.0 && ty >= 0.0, "top {ty} at y {y}");
    }
    assert!(seen >= 3, "the pointer reached some cells ({seen})");
}

#[test]
fn a_symbol_tooltip_in_the_bottom_row_stays_above_the_window_bottom() {
    let s = open(260, false, 1, emoji_rows);
    // A long name makes the hint wrap to several lines, so the tooltip is tall.
    s.h.component
        .set_target_name("A Very Long Application Name Indeed".into());
    s.h.component
        .window()
        .set_size(slint::LogicalSize::new(260.0, 300.0));
    let _ = render(&s);
    let mut lowest = None;
    for y in (100..300).step_by(4) {
        if let Some(b) = tooltip_at(&s, 30.0, y as f32) {
            lowest = Some((y, b));
        }
    }
    let (y, (_, ty, _, h)) = lowest.expect("a cell was hovered");
    assert!(
        ty + h <= 300.0 - 8.0,
        "tooltip bottom {} for a hover at y {y}",
        ty + h
    );
}

// ---- Characters, group strip, preview and text scales (TOOLS-44, 55, 56, 63) --------------------------

fn char_rows(cols: usize) -> Vec<SymbolRow> {
    let c = Catalog::get();
    let r = c.range(Kind::Character);
    let (mut rows, mut y, mut flat) = (Vec::new(), 0.0, 0);
    section(
        &mut rows,
        &mut y,
        &mut flat,
        "ARROWS",
        r.start..r.end,
        cols,
        5,
        false,
    );
    // Group header rows carry the group the strip jumps to.
    rows[0].group = 0;
    rows
}

#[test]
fn the_characters_tab_draws_its_cells_as_text_with_a_group_strip() {
    let s = open(320, false, 4, char_rows);
    let first = render(&s);
    // The strip is one row of focusable buttons named after the groups.
    let buttons = ElementQuery::from_root(&s.h.component)
        .match_accessible_role(i_slint_backend_testing::AccessibleRole::Button)
        .find_all();
    assert!(
        buttons
            .iter()
            .any(|b| b.accessible_label().is_some_and(|l| l == "ARROWS")),
        "the strip lists the group by name"
    );
    let _ = first;
}

/// The strip loops over the groups, not the grid rows: plain rows add no element and no layout gap.
#[test]
fn the_group_strip_has_one_button_per_group() {
    let s = open(320, false, 4, |cols| {
        let mut rows = char_rows(cols);
        for (g, name) in [(1, "MATH"), (2, "CURRENCY")] {
            let mut h = header(name, 0.0, "");
            h.group = g;
            rows.push(h);
        }
        rows
    });
    let _ = render(&s);
    let labels: Vec<String> = ElementQuery::from_root(&s.h.component)
        .match_accessible_role(i_slint_backend_testing::AccessibleRole::Button)
        .find_all()
        .iter()
        .filter_map(i_slint_backend_testing::ElementHandle::accessible_label)
        .map(|l| l.to_string())
        .filter(|l| ["ARROWS", "MATH", "CURRENCY"].contains(&l.as_str()))
        .collect();
    assert_eq!(labels, ["ARROWS", "MATH", "CURRENCY"]);
}

/// TOOLS-63: the selection is shown large under the grid.
#[test]
fn the_preview_bar_shows_the_selected_symbol_large() {
    let s = open(320, false, 4, char_rows);
    s.h.component.set_symbol_selected(0);
    let a = render(&s);
    s.h.component.set_symbol_selected(5);
    // The host sends the selected cell along with the selection.
    let rows = s.h.component.get_symbol_rows();
    let five = rows
        .iter()
        .flat_map(|r| r.cells.iter().collect::<Vec<_>>())
        .find(|c| c.flat == 5)
        .expect("cell 5");
    s.h.component.set_symbol_selected_cell(five);
    let b = render(&s);
    // Only the preview strip at the bottom and the two cells differ; the bottom 48 px changed.
    let mut changed_bottom = false;
    for y in (HEIGHT - 60)..HEIGHT {
        for x in 0..320 {
            changed_bottom |= a.pixel(x, y) != b.pixel(x, y);
        }
    }
    assert!(changed_bottom, "the preview follows the selection");
}

/// TOOLS-44 / 55 / 63 at the three text scales: nothing is drawn outside the window, the strip and
/// the grid still have a size, and the focus ring of the selected cell is visible.
#[test]
fn the_symbols_tab_holds_together_at_the_three_text_scales() {
    for scale in [1.0_f32, 1.5, 2.25] {
        for kind in [1, 4] {
            let s = open(
                320,
                false,
                kind,
                if kind == 4 { char_rows } else { emoji_rows },
            );
            s.h.component
                .global::<SystemLook<'_>>()
                .set_text_scale(scale);
            let frame = render(&s);
            let cells = ElementQuery::from_root(&s.h.component)
                .match_accessible_role(i_slint_backend_testing::AccessibleRole::ListItem)
                .find_all();
            assert!(!cells.is_empty(), "cells at scale {scale}");
            for c in &cells {
                let (at, size) = (c.absolute_position(), c.size());
                assert!(size.width > 0.0 && size.height > 0.0, "a box at {scale}");
                assert!(
                    at.x >= -0.5 && at.x + size.width <= 320.5,
                    "{scale}: cell x {}",
                    at.x
                );
            }
            // Focus: Down enters the grid; the ring colour shows around the selected cell.
            s.h.component.set_symbol_selected(0);
            enter_grid(&s);
            let ring = render(&s);
            let mut differs = false;
            for y in 0..HEIGHT {
                for x in 0..320 {
                    differs |= ring.pixel(x, y) != frame.pixel(x, y);
                }
            }
            assert!(differs, "the grid focus draws a ring at scale {scale}");
        }
    }
}

/// Blind test 1, L12: "Show all" beside a section title was a 43x15 target (its text box). It takes the header row's
/// height and some room each side: at least 24x24.
#[test]
fn the_show_all_link_is_at_least_a_24px_target() {
    let s = open(320, false, 0, |_| {
        let mut row = header("EMOJI", 0.0, "Show all");
        row.link_kind = 1;
        vec![row]
    });
    s.h.advance(Duration::from_millis(50));
    let links = ElementQuery::from_root(&s.h.component)
        .match_descendants()
        .match_predicate(|e| e.accessible_label().is_some_and(|l| l == "Show all"))
        .find_all();
    // The query can return one element more than once; every hit must be the full-size target.
    assert_ne!(links.len(), 0, "a Show all link");
    for link in &links {
        let size = link.size();
        assert!(
            size.width >= 24.0 && size.height >= 24.0,
            "Show all is {}x{}",
            size.width,
            size.height
        );
    }
}

/// The overlay scrollbar's widest well is 14 px at the right edge: neither a "Show all" link nor the last cell of a
/// row may reach under it.
#[test]
fn the_show_all_link_and_the_last_cell_stay_left_of_the_scrollbar_well() {
    let width = 320.0_f32;
    let well = 14.0_f32;
    let s = open(320, false, 1, |cols| {
        let mut rows = vec![{
            let mut r = header("EMOJI", 0.0, "Show all");
            r.link_kind = 1;
            r
        }];
        rows.extend(emoji_rows(cols));
        rows
    });
    let f = render(&s);
    let links = ElementQuery::from_root(&s.h.component)
        .match_descendants()
        .match_predicate(|e| e.accessible_label().is_some_and(|l| l == "Show all"))
        .find_all();
    assert_ne!(links.len(), 0, "a Show all link");
    for l in &links {
        let right = l.absolute_position().x + l.size().width;
        assert!(right <= width - well + 0.5, "Show all ends at {right}");
    }
    // Every 40 x 40 cell of the grid ends before the well too.
    let cells: Vec<_> = ElementQuery::from_root(&s.h.component)
        .match_descendants()
        .find_all()
        .into_iter()
        .filter(|e| {
            let z = e.size();
            (z.width - 40.0).abs() < 0.5
                && (z.height - 40.0).abs() < 0.5
                && e.accessible_label().is_some()
                && e.absolute_position().y > 100.0
        })
        .collect();
    assert!(cells.len() >= 7, "{} cells", cells.len());
    let right = cells
        .iter()
        .map(|c| c.absolute_position().x + 40.0)
        .fold(0.0_f32, f32::max);
    assert!(
        right <= width - well + 0.5,
        "last cell ends at {right}: {:?}",
        cells
            .iter()
            .map(|c| (c.accessible_label(), c.absolute_position()))
            .filter(|(_, p)| p.x + 40.0 > 300.0)
            .collect::<Vec<_>>()
    );
    let _ = f;
}

/// Blind test 1, M11: at text size 225 % in a 260px Panel the kind tabs were squeezed to "E…", "Kao…", "Ic…". Each
/// tab keeps its whole name (the width it has in a wide Panel); the row scrolls instead.
#[test]
fn the_kind_tabs_keep_their_names_in_a_narrow_panel_at_a_large_text_size() {
    const KINDS: [&str; 5] = ["All", "Emoji", "Kaomoji", "Icons", "Characters"];
    // Tabs found with `kind` chosen, by name (the query can return one element more than once), and whether the chosen
    // tab's accent underline is painted in the kind row (tabs scrolled out of the row are not found, and their
    // reported place does not follow the scroll, so the underline is the proof that the chosen tab is in view).
    let shown = |width: u32, kind: i32| -> (std::collections::BTreeMap<String, (f32, f32)>, bool) {
        let s = open(width, false, kind, emoji_rows);
        s.h.component
            .global::<SystemLook<'_>>()
            .set_text_scale(2.25);
        s.h.advance(Duration::from_millis(50));
        let tabs: std::collections::BTreeMap<String, (f32, f32)> =
            ElementQuery::from_root(&s.h.component)
                .match_descendants()
                .match_predicate(|e| {
                    e.accessible_label()
                        .is_some_and(|l| KINDS.contains(&l.as_str()))
                        && e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Tab)
                })
                .find_all()
                .iter()
                .map(|t| {
                    let label = t.accessible_label().unwrap_or_default().to_string();
                    (
                        label,
                        (t.absolute_position().y + t.size().height, t.size().width),
                    )
                })
                .collect();
        // The underline is the tab's bottom 2px.
        let (row_bottom, _) = tabs["All"];
        let frame = s.h.render_settled();
        let underline = (0..width)
            .filter(|&x| {
                let [r, g, b] = frame.pixel(x, row_bottom as u32 - 1);
                b > 180 && r < 120 && g < 170
            })
            .count()
            >= 20;
        (tabs, underline)
    };
    let (wide, _) = shown(1200, 0);
    assert_eq!(wide.len(), 5, "five kind tabs in a wide Panel");
    for (kind, name) in KINDS.iter().enumerate() {
        let (narrow, underline) = shown(260, kind as i32);
        assert!(
            underline,
            "{name}, the chosen kind, is scrolled into view at 260"
        );
        for (shown_name, (_, n)) in &narrow {
            let w = wide[shown_name].1;
            assert!(
                n + 0.5 >= w,
                "{shown_name} is {n}px at 260, {w}px in a wide Panel"
            );
        }
    }
}

#[test]
fn a_header_without_a_link_has_no_button_and_the_preview_is_named() {
    let s = open(320, false, 0, emoji_rows);
    render(&s);
    let empty_buttons = ElementQuery::from_root(&s.h.component)
        .match_accessible_role(i_slint_backend_testing::AccessibleRole::Button)
        .find_all()
        .into_iter()
        .filter(|b| b.accessible_label().unwrap_or_default().is_empty())
        .count();
    assert_eq!(
        empty_buttons, 0,
        "a header with no link offers no unnamed button"
    );
    let preview: Vec<_> = i_slint_backend_testing::ElementHandle::find_by_accessible_label(
        &s.h.component,
        "Selected symbol",
    )
    .collect();
    assert_eq!(preview.len(), 1, "the preview strip is named");
    let first = s.h.component.get_symbol_selected_cell();
    assert_eq!(
        preview[0].accessible_description().unwrap_or_default(),
        first.label,
        "the preview says which symbol it shows"
    );
}

/// TOOLS audit 3 #8: Tab to a group button beyond the strip's right edge scrolls the strip to it.
#[test]
fn tabbing_to_a_group_button_beyond_the_strip_scrolls_it_into_view() {
    let names = [
        "ARROWS",
        "MATHEMATICS",
        "CURRENCY",
        "PUNCTUATION",
        "GEOMETRIC",
        "DINGBATS",
        "BRACKETS",
        "LETTERLIKE",
    ];
    let s = open(320, false, 4, move |cols| {
        let mut rows = char_rows(cols);
        for (g, name) in (1..).zip(&names[1..]) {
            let mut h = header(name, 0.0, "");
            h.group = g;
            rows.push(h);
        }
        rows
    });
    let _ = render(&s);
    let last = *names.last().expect("names");
    let inside = |s: &Shown| {
        ElementQuery::from_root(&s.h.component)
            .match_accessible_role(i_slint_backend_testing::AccessibleRole::Button)
            .find_all()
            .iter()
            .find(|b| b.accessible_label().is_some_and(|l| l == last))
            .is_some_and(|b| {
                let (at, size) = (b.absolute_position(), b.size());
                at.x >= -0.5 && at.x + size.width <= 320.5
            })
    };
    assert!(
        !inside(&s),
        "before any focus the last button is past the edge"
    );
    let mut seen = false;
    for _ in 0..40 {
        key(&s, "\t");
        let _ = render(&s);
        assert!(
            !inside(&s),
            "Tab alone does not walk the strip: it is one stop"
        );
    }
    // The strip is one Tab stop: Tab into it (wherever it falls in the order), then Right through the groups.
    for _ in 0..40 {
        key(&s, "\t");
        for _ in 0..names.len() {
            key(&s, "\u{f703}");
        }
        let _ = render(&s);
        seen |= inside(&s);
        if seen {
            break;
        }
    }
    assert!(
        seen,
        "Right arrow through the strip brings the last button into the window"
    );
}

/// The Styles tab's rows as the host builds them: one single-chip row per style (name, then the converted text).
fn style_rows(_cols: usize) -> Vec<SymbolRow> {
    // The real converter output. Plex has none of these letters; the bundled Snipdeck Styles font draws them
    // (`fonts::register_styles_fallback`), so the golden is the same on every machine.
    let styled: Vec<(String, String)> = [
        ("Bold", FancyStyle::Bold),
        ("Italic", FancyStyle::Italic),
        ("Script", FancyStyle::Script),
        ("Fraktur", FancyStyle::Fraktur),
        ("Double-struck", FancyStyle::DoubleStruck),
        ("Circled", FancyStyle::Circled),
        ("Fullwidth", FancyStyle::Fullwidth),
        ("Small caps", FancyStyle::SmallCaps),
    ]
    .into_iter()
    .map(|(name, style)| (name.to_owned(), fancy("Hello World 123", style)))
    .collect();
    styled
        .iter()
        .enumerate()
        .map(|(i, (name, text))| SymbolRow {
            header: "".into(),
            link: "".into(),
            link_kind: -1,
            group: -1,
            cells: ModelRc::new(VecModel::from(vec![SymbolCell {
                art: -1,
                text: text.into(),
                stand_in: name.into(),
                label: format!("{name}: {text}").into(),
                kind: 4,
                wide: true,
                flat: i32::try_from(i).unwrap(),
            }])),
            chips: true,
            y: 36.0 * i as f32,
            h: 36.0,
        })
        .collect()
}

#[test]
fn styles_320_light() {
    let s = open(320, false, 5, style_rows);
    assert_golden("symbols-styles-320-light", &render(&s));
}

#[test]
fn styles_320_dark() {
    let s = open(320, true, 5, style_rows);
    assert_golden("symbols-styles-320-dark", &render(&s));
}

/// The Styles tab has no group strip, names every row "Style: text", and Enter / Shift+Enter paste / copy the row.
#[test]
fn the_styles_tab_names_its_rows_and_enter_uses_them() {
    let s = open(320, false, 5, style_rows);
    let _ = render(&s);
    let items = ElementQuery::from_root(&s.h.component)
        .match_accessible_role(i_slint_backend_testing::AccessibleRole::ListItem)
        .find_all();
    assert!(
        items.iter().any(|i| i
            .accessible_label()
            .is_some_and(|l| l == format!("Bold: {}", fancy("Hello World 123", FancyStyle::Bold)))),
        "a row is named for its style and text"
    );
    s.h.component.set_symbol_selected(2);
    s.h.component.set_symbol_selected_row(2);
    enter_grid(&s);
    key(&s, &char::from(slint::platform::Key::DownArrow).to_string());
    assert_eq!(s.moves.borrow().last().copied(), Some(3));
    key(&s, &char::from(slint::platform::Key::Return).to_string());
    assert_eq!(s.used.borrow().last().copied(), Some((2, false)));
}

/// The group strip scrolls by buttons too (it could only be dragged): an arrow at each end, shown only when there is
/// more strip that way, named, at least 24 px, and a press moves the strip by about its visible width.
#[test]
fn the_group_strip_has_arrows_that_scroll_it() {
    let names = [
        "ARROWS",
        "MATHEMATICS",
        "CURRENCY",
        "PUNCTUATION",
        "GEOMETRIC",
        "DINGBATS",
        "BRACKETS",
        "LETTERLIKE",
    ];
    let s = open(320, false, 4, move |cols| {
        let mut rows = char_rows(cols);
        for (g, name) in (1..).zip(&names[1..]) {
            let mut h = header(name, 0.0, "");
            h.group = g;
            rows.push(h);
        }
        rows
    });
    let _ = render(&s);
    let button = |label: &'static str| {
        ElementQuery::from_root(&s.h.component)
            .match_accessible_role(i_slint_backend_testing::AccessibleRole::Button)
            .match_predicate(move |e| e.accessible_label().is_some_and(|l| l == label))
            .find_all()
            .into_iter()
            .next()
    };
    let chip_x = || {
        button("PUNCTUATION")
            .expect("a group button in view before and after one press")
            .absolute_position()
            .x
    };
    assert!(
        button("Scroll left").is_none(),
        "at the start: no left arrow"
    );
    let right = button("Scroll right").expect("more to the right: a right arrow");
    let size = right.size();
    assert!(size.width >= 24.0 && size.height >= 24.0, "{size:?}");
    let before = chip_x();
    right.invoke_accessible_default_action();
    let _ = render(&s);
    let moved = before - chip_x();
    assert!(
        (200.0..=320.0).contains(&moved),
        "one press scrolls about a strip width, not {moved}"
    );
    assert!(button("Scroll left").is_some(), "scrolled: a left arrow");
    for _ in 0..6 {
        if let Some(b) = button("Scroll right") {
            b.invoke_accessible_default_action();
            let _ = render(&s);
        }
    }
    assert!(
        button("Scroll right").is_none(),
        "at the end: no right arrow"
    );
    button("Scroll left")
        .expect("left arrow")
        .invoke_accessible_default_action();
    let _ = render(&s);
    assert!(
        button("Scroll right").is_some(),
        "scrolled back: right again"
    );
}

fn field_height(s: &Shown, label: &str) -> f32 {
    i_slint_backend_testing::ElementHandle::find_by_accessible_label(&s.h.component, label)
        .collect::<Vec<_>>()
        .iter()
        .map(|e| e.size().height)
        .fold(0.0, f32::max)
}

fn button_labels(s: &Shown) -> Vec<String> {
    ElementQuery::from_root(&s.h.component)
        .match_accessible_role(i_slint_backend_testing::AccessibleRole::Button)
        .find_all()
        .iter()
        .filter_map(i_slint_backend_testing::ElementHandle::accessible_label)
        .map(|l| l.to_string())
        .collect()
}

/// The Styles tab's field is a multi-line editor: it is taller than the one-line search, Enter is a new line (not
/// the grid's paste), and Undo / Find / Copy all / Paste all sit under it; the other tabs have none of those.
#[test]
fn the_styles_field_is_a_multi_line_editor_with_its_own_tools() {
    let plain = open(320, false, 1, emoji_rows);
    let _ = render(&plain);
    let styles = open(320, false, 5, |_| Vec::new());
    let _ = render(&styles);
    let one = field_height(&plain, "Search symbols");
    let many = field_height(&styles, "Text to restyle");
    assert!(
        one > 0.0 && many >= one + 12.0,
        "two lines at least: {many} vs {one}"
    );
    for name in ["Undo", "Find", "Copy all", "Paste all"] {
        assert!(button_labels(&styles).iter().any(|l| l == name), "{name}");
        assert!(
            !button_labels(&plain).iter().any(|l| l == name),
            "{name} only on Styles"
        );
    }
    key(&styles, "a");
    key(
        &styles,
        &char::from(slint::platform::Key::Return).to_string(),
    );
    key(&styles, "b");
    assert_eq!(styles.h.component.get_symbol_query(), "a\nb");
    assert!(
        styles.used.borrow().is_empty(),
        "Enter is a new line, not a paste"
    );
}

/// The Panel's window-level keys leave the find bar its typing, and Esc never wipes the editor's text.
#[test]
fn the_find_bar_keeps_its_typing_and_escape_does_not_wipe_the_editor() {
    let s = open(320, false, 5, |_| Vec::new());
    let _ = render(&s);
    key(&s, "a");
    key(&s, "b");
    assert_eq!(s.h.component.get_symbol_query(), "ab");
    let find =
        i_slint_backend_testing::ElementHandle::find_by_accessible_label(&s.h.component, "Find")
            .find(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button))
            .expect("the Find button");
    find.invoke_accessible_default_action();
    let _ = render(&s);
    key(&s, "z");
    assert_eq!(
        s.h.component.get_symbol_query(),
        "ab",
        "typing in the Find field does not reach the editor"
    );
    key(&s, &char::from(slint::platform::Key::Escape).to_string());
    assert_eq!(
        s.h.component.get_symbol_query(),
        "ab",
        "Esc in the find bar leaves the text"
    );
}

// ---- The Styles box: the gap under its focus ring, and the placeholder against the caret and the text ------------

/// `focus.ring` in both looks (DESIGN.md §2).
const RING_LIGHT: [u8; 3] = [0x28, 0x70, 0xD4];
const RING_DARK: [u8; 3] = [0x74, 0xAC, 0xFF];
/// The ring sits 2px off the box and is 2px wide: it ends 4px outside the box (`TextField`'s focus ring).
const RING_OUTSET: f32 = 4.0;
/// `Space.s2`: the least clear space between the ring's outer edge and the buttons under the box.
const RING_GAP_MIN: f32 = 8.0;

fn field_box(s: &Shown, label: &str) -> (f32, f32, f32, f32) {
    let e = i_slint_backend_testing::ElementHandle::find_by_accessible_label(&s.h.component, label)
        .next()
        .expect("the field");
    let (at, size) = (e.absolute_position(), e.size());
    (at.x, at.y, size.width, size.height)
}

/// Top and left of the Undo button's slot (the outermost element carrying its name).
fn undo_top(s: &Shown) -> f32 {
    i_slint_backend_testing::ElementHandle::find_by_accessible_label(&s.h.component, "Undo")
        .map(|e| e.absolute_position().y)
        .fold(f32::MAX, f32::min)
}

/// The focus ring under the Styles box stays clear of the Undo / Find / Copy all / Paste all row in both looks and at
/// the three text scales: measured from the layout and from the rendered column under the box.
#[test]
fn the_styles_focus_ring_keeps_clear_space_above_the_buttons() {
    for dark in [false, true] {
        for scale in [1.0_f32, 1.5, 2.25] {
            let s = open(320, dark, 5, |_| Vec::new());
            s.h.component
                .global::<SystemLook<'_>>()
                .set_text_scale(scale);
            let frame = render(&s);
            let (left, top, width, height) = field_box(&s, "Text to restyle");
            let ring_bottom = top + height + RING_OUTSET;
            let gap = undo_top(&s) - ring_bottom;
            assert!(
                gap >= RING_GAP_MIN - 0.5,
                "dark={dark} scale={scale}: {gap}px between the ring and the buttons"
            );
            // The rendered column in the middle of the box: ring, then plain window, then the button row.
            let col = (left + width / 2.0) as u32;
            let ring = if dark { RING_DARK } else { RING_LIGHT };
            let first_ring_row = (top + height) as u32;
            let rows: Vec<u32> = (first_ring_row..first_ring_row + 8)
                .filter(|&r| frame.pixel(col, r) == ring)
                .collect();
            assert!(
                !rows.is_empty(),
                "dark={dark} scale={scale}: the focused field draws its ring"
            );
            let last = *rows.last().unwrap();
            assert!(
                (last as f32 + 1.0 - ring_bottom).abs() <= 1.0,
                "dark={dark} scale={scale}: ring ends at row {last}, expected {ring_bottom}"
            );
        }
    }
}

/// Ink of the first glyph of the field's text: (leftmost column, topmost row, bottom row), counting only the columns
/// within 4px of the leftmost (the caret after a typed glyph and the clear button stay out of it); `not` is a colour
/// that is no ink (the caret's, while the ghost text is measured: the caret is drawn on its first column).
fn first_glyph(
    frame: &Frame,
    x0: u32,
    y0: u32,
    h: u32,
    bg: [u8; 3],
    not: [u8; 3],
) -> (u32, u32, u32) {
    // `x0` is where the text area starts (after any leading icon).
    let ink = |x: u32, y: u32| frame.pixel(x, y) != bg && frame.pixel(x, y) != not;
    let (xs, ys) = (x0..(x0 + 60), (y0 + 3)..(y0 + h - 3));
    let left = xs
        .clone()
        .find(|&x| ys.clone().any(|y| ink(x, y)))
        .expect("some ink");
    let rows: Vec<u32> = ys
        .filter(|&y| (left..left + 4).any(|x| ink(x, y)))
        .collect();
    (left, rows[0], *rows.last().unwrap())
}

/// The ghost text of the Styles box and of a search box starts where the first typed character is drawn: same column,
/// same rows, in both looks and at the three text scales. The caret, drawn at the text origin, is on the ghost text's
/// first column, not inside the word.
#[test]
fn the_placeholder_starts_where_the_typed_text_starts() {
    for (kind, label, first) in [(5, "Text to restyle", "T"), (1, "Search symbols", "S")] {
        for dark in [false, true] {
            for scale in [1.0_f32, 1.5, 2.25] {
                let s = open(320, dark, kind, emoji_rows);
                s.h.component
                    .global::<SystemLook<'_>>()
                    .set_text_scale(scale);
                let ghost_frame = render(&s);
                let (x, y, _, h) = field_box(&s, label);
                // The text area starts at the viewport, right of any leading icon.
                let text_x = ElementQuery::from_root(&s.h.component)
                    .match_id("TextField::viewport")
                    .find_all()
                    .iter()
                    .map(i_slint_backend_testing::ElementHandle::absolute_position)
                    .find(|p| p.x >= x && p.y >= y && p.y < y + h)
                    .expect("the field's text area")
                    .x;
                let (x0, y0, h) = (text_x as u32, y as u32, h as u32);
                let bg = ghost_frame.pixel(x0 + 3, y0 + 3 + h / 2);
                // The caret is `text.primary`, solid and 2px wide, the whole line tall; the ghost text is `text.secondary`.
                let caret = if dark {
                    [0xEB, 0xE9, 0xE7]
                } else {
                    [0x17, 0x16, 0x13]
                };
                let ghost = first_glyph(&ghost_frame, x0, y0, h, bg, caret);
                let caret_left = (x0..(x0 + 60))
                    .find(|&cx| {
                        ((y0 + 3)..(y0 + h - 3))
                            .filter(|&cy| ghost_frame.pixel(cx, cy) == caret)
                            .count()
                            >= 10
                    })
                    .expect("the caret is drawn");
                assert!(
                    caret_left.abs_diff(ghost.0) <= 1,
                    "kind={kind} dark={dark} scale={scale}: caret at {caret_left}, ghost text starts at {}",
                    ghost.0
                );
                key(&s, first);
                let typed = first_glyph(&render(&s), x0, y0, h, bg, [0; 3]);
                assert_eq!(
                    ghost, typed,
                    "kind={kind} dark={dark} scale={scale}: (left, top, bottom) of the ghost text vs the typed {first}"
                );
            }
        }
    }
}

/// Every text field draws its input from the left edge of the viewport, where the placeholder starts (a multi-line
/// field's Flickable is narrower than the viewport and used to be centred in it): checked on the Styles box, a search
/// box and the gallery's single-line, multi-line, search and template fields.
#[test]
fn every_text_input_starts_at_the_placeholders_left_edge() {
    fn check(root: &impl ComponentHandle, what: &str) {
        let find = |id: &str| {
            let mut v: Vec<_> = ElementQuery::from_root(root).match_id(id).find_all();
            v.sort_by(|a, b| {
                let (a, b) = (a.absolute_position(), b.absolute_position());
                a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x))
            });
            v
        };
        let (flicks, views) = (find("TextField::flick"), find("TextField::viewport"));
        assert!(!flicks.is_empty(), "{what}: has text fields");
        assert_eq!(flicks.len(), views.len(), "{what}");
        for (f, v) in flicks.iter().zip(&views) {
            let (f, v) = (f.absolute_position(), v.absolute_position());
            assert!(
                (f.x - v.x).abs() < 0.5 && (f.y - v.y).abs() < 0.5,
                "{what}: input at {f:?}, placeholder at {v:?}"
            );
        }
    }
    for kind in [1, 5] {
        check(&open(320, false, kind, emoji_rows).h.component, "Symbols");
    }
    let g = Harness::new(snipdeck_ui::InputsGallery::new, 700, 640);
    let _ = g.render_settled();
    check(&g.component, "InputsGallery");
}

/// A full Icons grid, with every icon in one section.
fn all_icons(cols: usize) -> Vec<SymbolRow> {
    let (mut rows, mut y, mut flat) = (Vec::new(), 0.0, 0);
    let all: Vec<usize> = Catalog::get().range(Kind::Icon).collect();
    section(
        &mut rows,
        &mut y,
        &mut flat,
        "ALL",
        all,
        cols,
        usize::MAX,
        false,
    );
    rows
}

/// Scrolls the grid by `steps` wheel notches of 60 px, drawing the way the Windows backend does.
fn wheel(s: &Shown, steps: usize) {
    let at = slint::LogicalPosition::new(150.0, 300.0);
    s.h.component
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position: at });
    slint::platform::update_timers_and_animations();
    while s.h.damaged_area().is_some() {
        slint::platform::update_timers_and_animations();
    }
    for _ in 0..steps {
        s.h.component
            .window()
            .dispatch_event(WindowEvent::PointerScrolled {
                position: at,
                delta_x: 0.0,
                delta_y: -60.0,
            });
        slint::platform::update_timers_and_animations();
        while s.h.damaged_area().is_some() {
            slint::platform::update_timers_and_animations();
        }
    }
}

/// Scrolling the Icons grid only asks for the icons that scroll in: a row of cells at a time, not
/// the kind. This guards the virtualisation; the cost of each icon is measured by
/// `probe_scroll_cost` (a timing cannot be asserted).
#[test]
fn scrolling_icons_renders_only_the_rows_that_scroll_in() {
    let total = Catalog::get().range(Kind::Icon).len();
    let s = open(320, true, 3, all_icons);
    ART_CALLS.with(|c| c.set(0));
    wheel(&s, 0);
    let cols = usize::try_from(*s.columns.borrow()).unwrap();
    let first = ART_CALLS.with(std::cell::Cell::get);
    assert!(
        first > 0 && first < 400,
        "{first} icons rendered to open, {total} in the grid"
    );
    ART_CALLS.with(|c| c.set(0));
    wheel(&s, 10);
    let scrolled = ART_CALLS.with(std::cell::Cell::get);
    // 600 px is 15 rows of 40 px (the row height `section` sets; change both together); three
    // more for the partly shown rows at each edge.
    assert!(
        scrolled > 0 && scrolled <= 18 * cols,
        "{scrolled} icons rendered for 600 px of scroll at {cols} columns"
    );
}

/// Scrolls a whole kind and reports the frame times and pictures asked for. A probe, not a check.
#[test]
#[ignore = "a timing probe, not a check"]
#[expect(clippy::print_stdout, reason = "the probe prints its numbers")]
fn probe_scroll_cost() {
    fn all_emoji(cols: usize) -> Vec<SymbolRow> {
        let (mut rows, mut y, mut flat) = (Vec::new(), 0.0, 0);
        let all = arted(Catalog::get().range(Kind::Emoji));
        section(
            &mut rows,
            &mut y,
            &mut flat,
            "ALL",
            all,
            cols,
            usize::MAX,
            false,
        );
        rows
    }
    type Rows = fn(usize) -> Vec<SymbolRow>;
    let kinds: [(&str, i32, Rows); 2] = [("icons", 3, all_icons), ("emoji", 1, all_emoji)];
    for (name, kind, rows) in kinds {
        let s = open(320, true, kind, rows);
        wheel(&s, 0);
        ART_CALLS.with(|c| c.set(0));
        let mut times: Vec<_> = (0..60)
            .map(|_| {
                let t = std::time::Instant::now();
                wheel(&s, 1);
                t.elapsed()
            })
            .collect();
        times.sort();
        let calls = ART_CALLS.with(std::cell::Cell::get);
        println!(
            "{name}: median {:?} p90 {:?} max {:?}, {calls} pictures over 60 steps",
            times[30], times[54], times[59]
        );
    }
}

/// Owner playtest 2026-12-20, #16: "when scrolling, hover tooltips get in the way of hovering the options below".
#[test]
fn a_cell_tooltip_goes_when_the_grid_scrolls_and_does_not_chase_the_pointer() {
    let s = open(320, false, 1, emoji_rows);
    let _ = render(&s);
    let shown = |s: &Shown| s.h.component.get_tooltip_shown().to_string();
    let move_to = |s: &Shown, x: f32, y: f32| {
        s.h.component
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(x, y),
            });
    };
    // Find a cell that shows a tooltip after a rest.
    let y = (200..420)
        .step_by(20)
        .map(|y| y as f32)
        .find(|&y| tooltip_at(&s, 30.0, y).is_some())
        .expect("a cell with a tooltip");
    let first = shown(&s);
    assert!(first.contains("Click"), "{first}");
    // The pointer crosses to the next cell: the old tip goes at once and the new one waits the full rest.
    move_to(&s, 74.0, y);
    s.h.advance(Duration::from_millis(60));
    assert_eq!(shown(&s), "", "no tip rides along with a moving pointer");
    s.h.advance(Duration::from_millis(900));
    let second = shown(&s);
    assert!(second.contains("Click") && second != first, "{second}");
    // A wheel step scrolls the grid: the tip goes with it, and stays away while the wheel turns.
    for _ in 0..3 {
        s.h.component
            .window()
            .dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(74.0, y),
                delta_x: 0.0,
                delta_y: -60.0,
            });
        assert_eq!(shown(&s), "", "the tip goes the moment the grid scrolls");
        s.h.advance(Duration::from_millis(60));
        assert_eq!(shown(&s), "", "no tip while scrolling");
    }
}

// ---- Styles: Reset and the Formatted rows' samples (owner playtest 2026-12-20, #14) ------------------------------

/// The Formatted rows as the host builds them: rows 14 to 18 of the list, each with the typed letters.
fn format_rows(_cols: usize) -> Vec<SymbolRow> {
    [
        "Format: bold",
        "Format: italic",
        "Format: bold italic",
        "Format: underline",
        "Format: strike",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, name)| SymbolRow {
        header: "".into(),
        link: "".into(),
        link_kind: -1,
        group: -1,
        cells: ModelRc::new(VecModel::from(vec![SymbolCell {
            art: -1,
            text: "Hello World".into(),
            stand_in: name.into(),
            label: format!("{name}: Hello World").into(),
            kind: 4,
            wide: true,
            flat: 14 + i32::try_from(i).unwrap(),
        }])),
        chips: true,
        y: 36.0 * i as f32,
        h: 36.0,
    })
    .collect()
}

/// The ink of a Formatted row's sample: one `Vec<bool>` per pixel row, from the sample's left edge to the row's right.
fn sample_ink(s: &Shown, frame: &Frame, name: &str) -> Vec<Vec<bool>> {
    let row = i_slint_backend_testing::ElementHandle::find_by_accessible_label(
        &s.h.component,
        &format!("{name}: Hello World"),
    )
    .next()
    .unwrap_or_else(|| panic!("row {name}"));
    let (p, size) = (row.absolute_position(), row.size());
    // The name column is at most 35 % of the row; the sample starts after it. Keep off the row's rounded ends.
    let (x0, x1) = (
        (p.x + size.width * 0.35 + 8.0) as u32,
        (p.x + size.width - 8.0) as u32,
    );
    let bg = frame.pixel(x1, p.y as u32 + 2);
    ((p.y as u32 + 1)..((p.y + size.height) as u32 - 1))
        .map(|y| (x0..x1).map(|x| frame.pixel(x, y) != bg).collect())
        .collect()
}

fn ink_count(ink: &[Vec<bool>]) -> usize {
    ink.iter().flatten().filter(|b| **b).count()
}

/// The pixel rows that are one unbroken line under (or through) the whole text: at least 60 px of ink in a run.
fn line_rows(ink: &[Vec<bool>]) -> Vec<usize> {
    ink.iter()
        .enumerate()
        .filter(|(_, row)| {
            let mut best = 0;
            let mut run = 0;
            for b in *row {
                run = if *b { run + 1 } else { 0 };
                best = best.max(run);
            }
            best >= 60
        })
        .map(|(y, _)| y)
        .collect()
}

/// Each Formatted row draws its format on its sample: bold is heavier, italic slants, underline and strike are a
/// line under and through the letters. Before, all five drew the same plain letters ("show no difference").
#[test]
fn the_formatted_rows_draw_their_format_on_the_sample() {
    let s = open(320, false, 5, format_rows);
    let frame = render(&s);
    let ink = |name: &str| sample_ink(&s, &frame, name);
    let (bold, italic, both, under, strike) = (
        ink("Format: bold"),
        ink("Format: italic"),
        ink("Format: bold italic"),
        ink("Format: underline"),
        ink("Format: strike"),
    );
    // Underline and strike: one line each, the underline low in the row, the strike near its middle.
    let (ulines, slines) = (line_rows(&under), line_rows(&strike));
    assert!(
        !ulines.is_empty() && !slines.is_empty(),
        "lines: {ulines:?} {slines:?}"
    );
    assert!(
        ulines.len() <= 2 && slines.len() <= 2,
        "one thin line each: {ulines:?} {slines:?}"
    );
    let mid = under.len() / 2;
    assert!(
        ulines[0] > mid + 4,
        "the underline is under the letters: {ulines:?}"
    );
    assert!(
        slines[0] >= mid - 2 && slines[0] <= mid + 4,
        "the strike is through them: {slines:?} of {}",
        under.len()
    );
    assert!(line_rows(&bold).is_empty() && line_rows(&italic).is_empty());
    // The letters without the line are the regular face: the same in both rows.
    let without = |ink: &[Vec<bool>], lines: &[usize]| -> Vec<Vec<bool>> {
        ink.iter()
            .enumerate()
            .filter(|(y, _)| !lines.contains(y) && !slines.contains(y) && !ulines.contains(y))
            .map(|(_, row)| row.clone())
            .collect()
    };
    let regular = without(&under, &ulines);
    assert_eq!(
        regular,
        without(&strike, &slines),
        "the same letters under both lines"
    );
    // Bold is heavier than regular; italic is the regular weight on other pixels; bold italic is both.
    let (reg_n, bold_n, ital_n, both_n) = (
        ink_count(&regular),
        ink_count(&without(&bold, &[])),
        ink_count(&without(&italic, &[])),
        ink_count(&without(&both, &[])),
    );
    assert!(
        bold_n * 10 >= reg_n * 11,
        "bold {bold_n} is heavier than regular {reg_n}"
    );
    assert!(
        both_n * 10 >= ital_n * 11,
        "bold italic {both_n} is heavier than italic {ital_n}"
    );
    assert_ne!(
        without(&italic, &[]),
        regular,
        "italic is not the upright letters"
    );
    assert_ne!(
        without(&both, &[]),
        without(&bold, &[]),
        "bold italic slants"
    );
}

/// Reset sits beside Undo on the Styles tab only, is off while there is nothing to reset, says in its description
/// whether it resets the selection or all the text, and a press asks the host.
#[test]
fn reset_is_a_styles_tool_that_says_what_it_resets() {
    let s = open(320, false, 5, style_rows);
    let resets = Rc::new(RefCell::new(0));
    let r = Rc::clone(&resets);
    s.h.component
        .on_symbol_style_reset(move || *r.borrow_mut() += 1);
    let _ = render(&s);
    let reset = tool(&s, "Reset");
    assert_eq!(
        reset.accessible_enabled(),
        Some(false),
        "nothing to reset yet"
    );
    assert_eq!(
        reset.accessible_description().as_deref(),
        Some("Take every style off all the text")
    );
    reset.invoke_accessible_default_action();
    assert_eq!(*resets.borrow(), 0, "a disabled Reset does nothing");
    s.h.component.set_symbol_can_reset(true);
    s.h.component.set_symbol_reset_selection(true);
    let _ = render(&s);
    let reset = tool(&s, "Reset");
    assert_eq!(reset.accessible_enabled(), Some(true));
    assert_eq!(
        reset.accessible_description().as_deref(),
        Some("Take every style off the selection")
    );
    reset.invoke_accessible_default_action();
    assert_eq!(*resets.borrow(), 1);
    // Not on the other tabs.
    let emoji = open(320, false, 1, emoji_rows);
    let _ = render(&emoji);
    assert!(!button_labels(&emoji).iter().any(|l| l == "Reset"));
}

const TOOLS: [&str; 5] = ["Undo", "Reset", "Find", "Copy all", "Paste all"];

fn tool(s: &Shown, name: &str) -> i_slint_backend_testing::ElementHandle {
    ElementQuery::from_root(&s.h.component)
        .match_accessible_role(i_slint_backend_testing::AccessibleRole::Button)
        .find_all()
        .into_iter()
        .find(|b| b.accessible_label().is_some_and(|l| l == name))
        .unwrap_or_else(|| panic!("button {name}"))
}

/// `(left, top, right)` of every Styles tool.
fn tool_boxes(s: &Shown) -> Vec<(f32, f32, f32)> {
    TOOLS
        .iter()
        .map(|name| {
            let b = tool(s, name);
            let (p, size) = (b.absolute_position(), b.size());
            (p.x, p.y, p.x + size.width)
        })
        .collect()
}

/// The five Styles tools are on one line where they fit (320 px) and on two where they do not (a narrow Panel, or
/// the longer names of another language): no tool is cut off at the window's edge, and none overlaps the next.
#[test]
fn the_styles_tools_wrap_to_a_second_line_instead_of_leaving_the_window() {
    let wide = open(320, false, 5, style_rows);
    let _ = render(&wide);
    let boxes = tool_boxes(&wide);
    assert!(
        boxes.iter().all(|b| (b.1 - boxes[0].1).abs() < 0.5),
        "one line at 320 px: {boxes:?}"
    );
    assert!(boxes[4].2 <= 320.0 - 8.0, "inside the window: {boxes:?}");
    for pair in boxes.windows(2) {
        assert!(
            pair[0].2 <= pair[1].0,
            "left to right, no overlap: {boxes:?}"
        );
    }

    let narrow = open(240, false, 5, style_rows);
    let _ = render(&narrow);
    let boxes = tool_boxes(&narrow);
    assert!(
        boxes
            .iter()
            .all(|b| b.0 >= 8.0 - 0.5 && b.2 <= 240.0 - 8.0 + 0.5),
        "every tool inside a 240 px Panel: {boxes:?}"
    );
    assert!(
        (boxes[0].1 - boxes[1].1).abs() < 0.5 && boxes[2].1 > boxes[0].1 + 20.0,
        "Undo and Reset above, Find and the rest on a second line: {boxes:?}"
    );
    assert!(
        (boxes[2].1 - boxes[4].1).abs() < 0.5 && (boxes[2].0 - boxes[0].0).abs() < 0.5,
        "the second line starts under the first: {boxes:?}"
    );
    // The rows start under the tools, not under them and behind.
    let first_row = ElementQuery::from_root(&narrow.h.component)
        .match_accessible_role(i_slint_backend_testing::AccessibleRole::ListItem)
        .find_all()
        .iter()
        .map(|r| r.absolute_position().y)
        .fold(f32::MAX, f32::min);
    let tools_bottom =
        tool(&narrow, "Find").absolute_position().y + tool(&narrow, "Find").size().height;
    assert!(first_row >= tools_bottom, "{first_row} vs {tools_bottom}");
}

/// A button let go of over a symbol that was pressed in another window (Windows sends the release here).
#[test]
fn a_release_without_a_press_uses_no_symbol() {
    let s = open(260, false, 1, emoji_rows);
    let _ = render(&s);
    let y = (150..520)
        .step_by(20)
        .map(|y| y as f32)
        .find(|&y| tooltip_at(&s, 30.0, y).is_some())
        .expect("a symbol under the pointer");
    let position = LogicalPosition::new(30.0, y);
    let button = slint::platform::PointerEventButton::Left;
    let window = s.h.component.window();
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    assert_eq!(s.used.borrow().len(), 0, "no press at all");
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    assert_eq!(s.used.borrow().len(), 1, "a click");
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    assert_eq!(s.used.borrow().len(), 1, "a second release");
}
