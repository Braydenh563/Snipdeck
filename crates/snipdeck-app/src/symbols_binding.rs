//! The Symbols tab in the Panel window: turns [`crate::symbols_panel::Grid`]
//! into the window's rows, keeps the selection and the picture cache. No controller here: the
//! binding passes in the recents and the language, and runs the uses itself.

use std::{cell::RefCell, collections::HashMap};

use slint::{Global, ModelRc, SharedString, VecModel};
use snipdeck_core::text_tools::FindOpts;
use snipdeck_symbols::{Catalog, Kind, Lang, SymbolId};
use snipdeck_ui::{self as ui, symbol_nav};

use crate::{
    styles_editor::StylesEditor,
    symbols_panel::{self, Grid, Title},
};

/// Pixel size of the art asked of the catalog (its native size: no resampling); 72 px stays sharp at 300% scale.
const ART_PX: u32 = 72;
/// Most pictures kept before the cache starts over.
const ART_CACHE_MAX: usize = 1200;
/// The ink icons are drawn in before the theme colours them (`colorize` keeps the alpha).
const ICON_INK: [u8; 4] = [255, 255, 255, 255];

/// The text colour of the theme (`text.primary`), for an icon copied or saved as a picture.
#[must_use]
pub const fn ink(dark: bool) -> [u8; 4] {
    if dark {
        [0xEB, 0xE9, 0xE7, 0xFF]
    } else {
        [0x17, 0x16, 0x13, 0xFF]
    }
}

/// What the tab is showing: kind, query, selection and the grid they make.
#[derive(Default)]
pub struct Glue {
    inner: RefCell<Inner>,
    art: RefCell<HashMap<usize, slint::Image>>,
}

#[derive(Default)]
struct Inner {
    tab: i32,
    query: String,
    selected: usize,
    columns: usize,
    grid: Grid,
    top_ticks: i32,
    top_row: i32,
    lang: Option<Lang>,
    /// The Styles tab's text for each row (empty on the other tabs).
    styled: Vec<String>,
    /// The Styles tab's multi-line text, its selection and Undo.
    editor: StylesEditor,
    /// Bumped each time the host puts a selection in the field.
    select_ticks: i32,
}

impl Glue {
    /// The tab was opened: a clean search query (the Styles text is kept), the first cell selected.
    pub fn opened(&self, w: &ui::PanelWindow, recents: &[SymbolId], lang: Lang) {
        // The folded names of the UI language are built now, not on the first key (TOOLS-61).
        Catalog::get().prepare(lang);
        {
            let mut s = self.inner.borrow_mut();
            // Text typed in Styles survives a switch to another tab and back (blind 4, M5).
            // The Styles text is its own state: it survives a close and reopen on any tab, and a tab switch.
            s.query.clear();
            s.selected = 0;
        }
        self.rebuild(w, recents, lang);
    }

    /// The search text changed.
    pub fn query(&self, w: &ui::PanelWindow, query: &str, recents: &[SymbolId], lang: Lang) {
        {
            let mut s = self.inner.borrow_mut();
            // Two fields, two states: the box on Styles is the text to restyle, on the other tabs a filter.
            if s.tab == symbols_panel::STYLES_TAB {
                s.editor.typed(query);
            } else {
                query.clone_into(&mut s.query);
            }
            s.selected = 0;
        }
        self.rebuild(w, recents, lang);
    }

    /// A kind tab was chosen.
    pub fn kind(&self, w: &ui::PanelWindow, tab: i32, recents: &[SymbolId], lang: Lang) {
        {
            let mut s = self.inner.borrow_mut();
            s.tab = tab.clamp(0, symbols_panel::STYLES_TAB);
            s.selected = 0;
        }
        self.rebuild(w, recents, lang);
        // The box now holds the Styles text again: the view puts back the selection it had (the swap of text clamped
        // it) when the kind changes, without taking the keyboard from the kind row.
        let s = self.inner.borrow();
        if s.tab == symbols_panel::STYLES_TAB {
            let sel = s.editor.selection();
            w.set_symbol_select_from(i32::try_from(sel.start).unwrap_or(0));
            w.set_symbol_select_to(i32::try_from(sel.end).unwrap_or(0));
        }
    }

    /// The window now fits `columns` cells across.
    pub fn columns(&self, w: &ui::PanelWindow, columns: i32, recents: &[SymbolId], lang: Lang) {
        let columns = usize::try_from(columns).unwrap_or(1).max(1);
        if self.inner.borrow().columns == columns {
            return;
        }
        {
            let mut s = self.inner.borrow_mut();
            s.columns = columns;
            // The same symbol stays selected through the new layout.
            s.selected = s.selected.min(s.grid.items.len().saturating_sub(1));
        }
        self.rebuild(w, recents, lang);
    }

    /// An arrow, Home, End or page key. Up from the first row leaves the selection where it is.
    pub fn mv(&self, w: &ui::PanelWindow, code: i32, page: usize) {
        let Some(mv) = symbol_nav::Move::from_code(code) else {
            return;
        };
        {
            let mut s = self.inner.borrow_mut();
            let Some(next) =
                symbol_nav::navigate(&s.grid.nav, s.grid.items.len(), s.selected, mv, page)
            else {
                return;
            };
            s.selected = next;
        }
        self.push_selection(w);
    }

    /// A cell was chosen with the pointer.
    pub fn select(&self, w: &ui::PanelWindow, flat: i32) {
        let flat = usize::try_from(flat).unwrap_or(0);
        {
            let mut s = self.inner.borrow_mut();
            s.selected = flat.min(s.grid.items.len().saturating_sub(1));
        }
        self.push_selection(w);
    }

    /// A group button of the emoji strip: the group goes to the top and its first cell is selected.
    pub fn group(&self, w: &ui::PanelWindow, group: i32) {
        {
            let mut s = self.inner.borrow_mut();
            let Some(Some((row, first))) = usize::try_from(group)
                .ok()
                .and_then(|g| s.grid.groups.get(g).copied())
            else {
                return;
            };
            s.selected = first;
            s.top_row = i32::try_from(row).unwrap_or(-1);
            s.top_ticks += 1;
        }
        self.push_selection(w);
        let s = self.inner.borrow();
        w.set_symbol_top_row(s.top_row);
        w.set_symbol_top_ticks(s.top_ticks);
    }

    /// The symbol in cell `flat`.
    #[must_use]
    pub fn id_at(&self, flat: i32) -> Option<SymbolId> {
        let flat = usize::try_from(flat).ok()?;
        let index = *self.inner.borrow().grid.items.get(flat)?;
        Some(Catalog::get().symbol(index)?.id.clone())
    }

    // ---- The Styles tab's editor --------------------------------------------------------------------------------

    /// The field's selection changed: the style rows preview the selected part (or all the text).
    pub fn style_selection(&self, w: &ui::PanelWindow, from: i32, to: i32) {
        let changed = {
            let mut s = self.inner.borrow_mut();
            if s.tab != symbols_panel::STYLES_TAB {
                return;
            }
            // The rows show the previewed text only: a caret move that leaves it as it was (no selection before or
            // after) rebuilds nothing (audit 4, recent 5: every arrow key made 14 styled copies of a long text).
            let before = s.editor.preview().to_owned();
            s.editor.select(index(from), index(to));
            before != s.editor.preview()
        };
        if changed {
            self.rebuild(w, &[], self.lang());
        }
    }

    /// Row `flat` (a style, or Plain) was chosen: the selection, or all the text, is written in it. Whether it changed.
    pub fn style_apply(&self, w: &ui::PanelWindow, flat: i32) -> bool {
        let sel = self.inner.borrow_mut().editor.apply(index(flat));
        if let Some(sel) = sel {
            self.put_back(w, sel);
            true
        } else {
            // Nothing changed (Plain on plain text): the caret and selection still go back to the field.
            let sel = self.inner.borrow().editor.selection();
            self.put_selection(w, &sel);
            false
        }
    }

    /// Undo the last style, replace or Replace all.
    pub fn style_undo(&self, w: &ui::PanelWindow) {
        let sel = self.inner.borrow_mut().editor.undo();
        if let Some(sel) = sel {
            self.put_back(w, sel);
        }
    }

    /// Reset: every style comes off the selection, or off all the text (one Undo step).
    pub fn style_reset(&self, w: &ui::PanelWindow) {
        let sel = self.inner.borrow_mut().editor.reset();
        if let Some(sel) = sel {
            self.put_back(w, sel);
        }
    }

    /// Select the next (or previous) match of `find`.
    pub fn find_step(&self, w: &ui::PanelWindow, find: &str, flags: i32, forward: bool) {
        let sel = self
            .inner
            .borrow_mut()
            .editor
            .step(find, FindOpts::from_bits(flags), forward);
        if let Some(sel) = sel {
            self.put_selection(w, &sel);
        }
    }

    /// Replace the match at the selection (or the next one), then select the one after it.
    pub fn replace_one(&self, w: &ui::PanelWindow, find: &str, with: &str, flags: i32) {
        let done =
            self.inner
                .borrow_mut()
                .editor
                .replace_one(find, with, FindOpts::from_bits(flags));
        if done {
            let sel = self.inner.borrow().editor.selection();
            self.put_back(w, sel);
        }
    }

    /// Replace every match of `find`.
    pub fn replace_all(&self, w: &ui::PanelWindow, find: &str, with: &str, flags: i32) {
        let done =
            self.inner
                .borrow_mut()
                .editor
                .replace_all(find, with, FindOpts::from_bits(flags));
        if done {
            let sel = self.inner.borrow().editor.selection();
            self.put_back(w, sel);
        }
    }

    /// The whole text of the Styles editor.
    #[must_use]
    pub fn text(&self) -> String {
        self.inner.borrow().editor.text().to_owned()
    }

    /// Whether Undo has a state to bring back.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.inner.borrow().editor.can_undo()
    }

    fn lang(&self) -> Lang {
        self.inner.borrow().lang.unwrap_or(Lang::En)
    }

    /// The editor's text changed here: the field shows it, `sel` is selected, the rows follow.
    fn put_back(&self, w: &ui::PanelWindow, sel: std::ops::Range<usize>) {
        let text = self.inner.borrow().editor.text().to_owned();
        w.set_symbol_query(text.as_str().into());
        self.put_selection(w, &sel);
        self.rebuild(w, &[], self.lang());
    }

    fn put_selection(&self, w: &ui::PanelWindow, sel: &std::ops::Range<usize>) {
        let ticks = {
            let mut s = self.inner.borrow_mut();
            s.editor.select(sel.start, sel.end);
            s.select_ticks = s.select_ticks.wrapping_add(1);
            s.select_ticks
        };
        w.set_symbol_select_from(i32::try_from(sel.start).unwrap_or(0));
        w.set_symbol_select_to(i32::try_from(sel.end).unwrap_or(0));
        w.set_symbol_select_ticks(ticks);
    }

    /// The format and the text (the selection, or all of it, as plain letters) of Formatted row `flat` of the Styles
    /// tab; `None` for any other row or tab.
    pub fn formatted_at(&self, flat: i32) -> Option<(snipdeck_symbols::TextFormat, String)> {
        let s = self.inner.borrow();
        if s.tab != symbols_panel::STYLES_TAB {
            return None;
        }
        let format = crate::styles_editor::format_of_row(usize::try_from(flat).ok()?)?;
        Some((format, s.editor.format_text()))
    }

    /// The styled text in row `flat` of the Styles tab; `None` on any other tab.
    #[must_use]
    pub fn styled_at(&self, flat: i32) -> Option<String> {
        let s = self.inner.borrow();
        if s.tab != symbols_panel::STYLES_TAB {
            return None;
        }
        s.styled.get(usize::try_from(flat).ok()?).cloned()
    }

    /// The picture of catalog entry `index` (an empty image when it has none).
    #[must_use]
    pub fn art(&self, index: i32) -> slint::Image {
        let Ok(index) = usize::try_from(index) else {
            return slint::Image::default();
        };
        if let Some(image) = self.art.borrow().get(&index) {
            return image.clone();
        }
        let image = load_art(index).unwrap_or_default();
        let mut cache = self.art.borrow_mut();
        if cache.len() >= ART_CACHE_MAX {
            cache.clear();
        }
        cache.insert(index, image.clone());
        image
    }

    fn rebuild(&self, w: &ui::PanelWindow, recents: &[SymbolId], lang: Lang) {
        w.set_symbol_can_undo(self.can_undo());
        {
            let s = self.inner.borrow();
            w.set_symbol_can_reset(s.editor.can_reset());
            w.set_symbol_reset_selection(s.editor.has_selection());
        }
        let rows = {
            let mut s = self.inner.borrow_mut();
            if s.columns == 0 {
                s.columns = 7;
            }
            s.lang = Some(lang);
            if s.tab == symbols_panel::STYLES_TAB {
                (s.grid, s.styled) = symbols_panel::build_styles(s.editor.preview());
            } else {
                s.grid =
                    symbols_panel::build(Catalog::get(), s.tab, &s.query, lang, recents, s.columns);
                s.styled.clear();
            }
            s.selected = s.selected.min(s.grid.items.len().saturating_sub(1));
            let t = ui::SymbolTexts::get(w);
            if s.tab == symbols_panel::STYLES_TAB {
                style_rows(&s.grid, &s.styled, &t)
            } else {
                rows_of(&s.grid, &t, lang)
            }
        };
        let tab = self.inner.borrow().tab;
        // The box shows the Styles text on Styles, the search word on the other tabs; `query` is the filter only.
        let shown = {
            let s = self.inner.borrow();
            if tab == symbols_panel::STYLES_TAB {
                s.editor.text().to_owned()
            } else {
                s.query.clone()
            }
        };
        let query = self.inner.borrow().query.clone();
        let t = ui::SymbolTexts::get(w);
        let empty = self.inner.borrow().grid.items.is_empty();
        let groups: Vec<ui::SymbolGroup> = rows
            .iter()
            .filter(|r| r.group >= 0)
            .map(|r| ui::SymbolGroup {
                label: r.header.clone(),
                group: r.group,
            })
            .collect();
        w.set_symbol_groups(ModelRc::new(VecModel::from(groups)));
        w.set_symbol_rows(ModelRc::new(VecModel::from(rows)));
        w.set_symbol_kind(tab);
        if w.get_symbol_query() != shown.as_str() {
            w.set_symbol_query(shown.as_str().into());
        }
        let styles = tab == symbols_panel::STYLES_TAB;
        w.set_symbol_empty_heading(if styles && empty {
            t.invoke_styles_empty()
        } else if empty && !query.is_empty() {
            t.invoke_no_match(query.as_str().into())
        } else {
            SharedString::new()
        });
        w.set_symbol_empty_body(if styles && empty {
            t.invoke_styles_empty_body()
        } else if empty && !query.is_empty() {
            t.invoke_no_match_body()
        } else {
            SharedString::new()
        });
        self.push_selection_with(w, lang);
    }

    fn push_selection(&self, w: &ui::PanelWindow) {
        let lang = self.inner.borrow().lang.unwrap_or(Lang::En);
        self.push_selection_with(w, lang);
    }

    fn push_selection_with(&self, w: &ui::PanelWindow, lang: Lang) {
        let s = self.inner.borrow();
        let row = s
            .grid
            .row_of(s.selected)
            .and_then(|r| i32::try_from(r).ok());
        w.set_symbol_selected(i32::try_from(s.selected).unwrap_or(0));
        w.set_symbol_selected_row(row.unwrap_or(-1));
        let t = ui::SymbolTexts::get(w);
        let styles = s.tab == symbols_panel::STYLES_TAB;
        let name = s
            .grid
            .items
            .get(s.selected)
            .map(|&i| {
                if styles {
                    style_name(i, &t)
                } else {
                    label_of(i, lang)
                }
            })
            .unwrap_or_default();
        w.set_symbol_selected_name(name.into());
        let cell = if styles {
            style_cell(s.selected, &s.styled, &t)
        } else {
            s.grid
                .items
                .get(s.selected)
                .and_then(|&i| cell_of(i, s.selected, false, &t, lang))
        };
        w.set_symbol_selected_cell(cell.unwrap_or(ui::SymbolCell {
            art: -1,
            text: SharedString::new(),
            stand_in: SharedString::new(),
            label: SharedString::new(),
            kind: 0,
            wide: false,
            flat: -1,
        }));
    }
}

/// The window's rows of the Styles tab.
fn style_rows(grid: &Grid, styled: &[String], t: &ui::SymbolTexts<'_>) -> Vec<ui::SymbolRow> {
    grid.rows
        .iter()
        .map(|row| ui::SymbolRow {
            header: SharedString::new(),
            link: SharedString::new(),
            link_kind: -1,
            group: -1,
            cells: ModelRc::new(VecModel::from(
                row.cells
                    .iter()
                    .filter_map(|c| style_cell(c.flat, styled, t))
                    .collect::<Vec<_>>(),
            )),
            chips: row.chips,
            y: row.y,
            h: row.h,
        })
        .collect()
}

/// The name of style `i` of `FancyStyle::ALL`, in the window's language.
fn style_name(i: usize, t: &ui::SymbolTexts<'_>) -> String {
    t.invoke_style_name(i32::try_from(i).unwrap_or(0)).into()
}

/// The cell of row `flat` of the Styles tab: the styled text, the style's name beside it.
fn style_cell(flat: usize, styled: &[String], t: &ui::SymbolTexts<'_>) -> Option<ui::SymbolCell> {
    let text = styled.get(flat)?;
    let name = style_name(flat, t);
    Some(ui::SymbolCell {
        art: -1,
        text: text.as_str().into(),
        stand_in: name.as_str().into(),
        label: t.invoke_style_label(name.into(), text.as_str().into()),
        kind: 4,
        wide: true,
        flat: i32::try_from(flat).unwrap_or(0),
    })
}

fn rows_of(grid: &Grid, t: &ui::SymbolTexts<'_>, lang: Lang) -> Vec<ui::SymbolRow> {
    grid.rows
        .iter()
        .map(|row| {
            let header = row.title.as_ref().map_or_else(String::new, |title| {
                title_text(title, t, lang).to_uppercase()
            });
            let link = row
                .link
                .map_or_else(String::new, |_| t.invoke_show_all().to_string());
            let cells: Vec<ui::SymbolCell> = row
                .cells
                .iter()
                .filter_map(|cell| cell_of(cell.index, cell.flat, cell.wide, t, lang))
                .collect();
            ui::SymbolRow {
                header: header.into(),
                link: link.into(),
                link_kind: row.link.map_or(-1, |k| match k {
                    Kind::Emoji => 1,
                    Kind::Kaomoji => 2,
                    Kind::Icon => 3,
                    Kind::Character => 4,
                }),
                group: match row.title {
                    Some(
                        Title::EmojiGroup(g)
                        | Title::KaomojiGroup(g)
                        | Title::IconCategory(g)
                        | Title::CharacterGroup(g),
                    ) => i32::try_from(g).unwrap_or(-1),
                    _ => -1,
                },
                cells: ModelRc::new(VecModel::from(cells)),
                chips: row.chips,
                y: row.y,
                h: row.h,
            }
        })
        .collect()
}

/// The window's cell for catalog entry `index`, numbered `flat` in reading order.
fn cell_of(
    index: usize,
    flat: usize,
    wide: bool,
    t: &ui::SymbolTexts<'_>,
    lang: Lang,
) -> Option<ui::SymbolCell> {
    let sym = Catalog::get().symbol(index)?;
    let kind = sym.id.kind();
    Some(ui::SymbolCell {
        // Kaomoji and characters are text; so is an emoji with no art (system style).
        art: if matches!(kind, Kind::Kaomoji | Kind::Character)
            || (kind == Kind::Emoji && !Catalog::get().has_art(index))
        {
            -1
        } else {
            i32::try_from(index).unwrap_or(-1)
        },
        text: sym.text.clone().unwrap_or_default().into(),
        // A space and the like draw nothing: the cell shows its short name instead.
        stand_in: sym
            .text
            .as_deref()
            .and_then(snipdeck_symbols::blank_label)
            .unwrap_or_default()
            .into(),
        label: if kind == Kind::Kaomoji {
            let (place, of) = kaomoji_place(index);
            t.invoke_kaomoji_label(label_of(index, lang).into(), place, of)
        } else {
            label_of(index, lang).into()
        },
        kind: match kind {
            Kind::Emoji => 0,
            Kind::Kaomoji => 1,
            Kind::Icon => 2,
            Kind::Character => 3,
        },
        wide,
        flat: i32::try_from(flat).unwrap_or(0),
    })
}

/// What a step that rebuilds the grid is given: the glue, the window, the recents and the language.
pub type Step<'a> = &'a dyn Fn(&Glue, &ui::PanelWindow, &[SymbolId], Lang);

fn title_text(title: &Title, t: &ui::SymbolTexts<'_>, lang: Lang) -> String {
    let catalog = Catalog::get();
    let group =
        |kind: Kind, g: usize| catalog.group_name(kind, u8::try_from(g).unwrap_or(u8::MAX), lang);
    match title {
        Title::Recent => t.invoke_recently_used().to_string(),
        Title::Kind(k) => t
            .invoke_kind_name(match k {
                Kind::Emoji => 0,
                Kind::Kaomoji => 1,
                Kind::Icon => 2,
                Kind::Character => 3,
            })
            .to_string(),
        Title::EmojiGroup(g) => t
            .invoke_emoji_group(i32::try_from(*g).unwrap_or(0))
            .to_string(),
        Title::KaomojiGroup(g) => group(Kind::Kaomoji, *g),
        Title::CharacterGroup(g) => group(Kind::Character, *g),
        Title::IconCategory(g) => capitalise(&group(Kind::Icon, *g)),
        Title::None => String::new(),
    }
}

fn capitalise(name: &str) -> String {
    let mut chars = name.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// The accessible name of a symbol: the emoji's name in the UI language, a kaomoji's first tag,
/// an icon's name with spaces.
#[must_use]
pub fn label_of(index: usize, lang: Lang) -> String {
    let catalog = Catalog::get();
    let Some(sym) = catalog.symbol(index) else {
        return String::new();
    };
    match sym.id.kind() {
        Kind::Emoji | Kind::Character => catalog.display_name(index, lang).to_owned(),
        Kind::Kaomoji => {
            let tag = sym.keywords.first().unwrap_or(&sym.name);
            catalog
                .term(tag, lang)
                .map_or_else(|| tag.clone(), str::to_owned)
        }
        Kind::Icon => catalog
            .term(&sym.name, lang)
            .map_or_else(|| sym.name.replace('-', " "), str::to_owned),
    }
}

/// A kaomoji's place in its group (1-based) and the size of the group: "cat, 3 of 10".
fn kaomoji_place(index: usize) -> (i32, i32) {
    // Worked out once for every kaomoji: a lookup per cell, not a walk of the whole kind per cell.
    static PLACES: std::sync::OnceLock<Vec<(i32, i32)>> = std::sync::OnceLock::new();
    let catalog = Catalog::get();
    let range = catalog.range(Kind::Kaomoji);
    let places = PLACES.get_or_init(|| {
        let mut seen: HashMap<_, i32> = HashMap::new();
        let mut places: Vec<(i32, i32)> = range
            .clone()
            .map(|i| {
                let n = seen.entry(catalog.symbol(i).map(|s| s.group)).or_insert(0);
                *n += 1;
                (*n, 0)
            })
            .collect();
        for (i, place) in range.clone().zip(places.iter_mut()) {
            place.1 = seen[&catalog.symbol(i).map(|s| s.group)];
        }
        places
    });
    index
        .checked_sub(range.start)
        .and_then(|i| places.get(i))
        .copied()
        .unwrap_or((0, 0))
}

fn load_art(index: usize) -> Option<slint::Image> {
    let catalog = Catalog::get();
    let sym = catalog.symbol(index)?;
    let (rgba, px) = match sym.id.kind() {
        Kind::Emoji => (catalog.art(&sym.id, ART_PX)?, ART_PX),
        Kind::Icon => (catalog.icon_rgba(&sym.id, ART_PX, ICON_INK)?, ART_PX),
        Kind::Kaomoji | Kind::Character => return None,
    };
    let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba, px, px);
    Some(slint::Image::from_rgba8(buffer))
}

/// A window offset as an index (negative counts as the start).
fn index(n: i32) -> usize {
    usize::try_from(n).unwrap_or(0)
}
