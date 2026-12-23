//! The Panel's state (DESIGN.md §5 Panel): which board and list are shown, the rows, the search,
//! the keyboard selection and what a click will do. Pure data: the UI layer copies it into Slint
//! models and translates the footer and use-label variants.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::{
    group_walk::GroupWalk,
    index_cache::{IndexCache, Snapshot},
    main_window::SelectMode,
    search_mark,
};
use snipdeck_core::search::{BodyMatches, Query};
use snipdeck_core::{
    Board, BoardId, GroupId, Item, ItemId, ItemKind, ItemLabel, List, ListAccent, ListIcon, ListId,
};
use snipdeck_platform::{
    keys::{PasteRule, builtin_paste_rules},
    route::{Policy, Route, Target, decide_with},
};
use snipdeck_store::{BoardRepo, GroupRepo, GroupRun, ItemRepo, ListRepo, TagRepo, TriggerRepo};

/// How many search results the Panel shows.
const SEARCH_LIMIT: usize = 50;

/// One colour of a palette list: its item, the title the item shows and its colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteItem {
    /// The item.
    pub id: ItemId,
    /// The title the row shows (the item's title, or its first line when it has none).
    pub title: String,
    /// The colour.
    pub colour: snipdeck_colour::Rgba8,
}

/// One row of the item list.
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent row flags the view shows, not a state machine"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The item.
    pub id: ItemId,
    /// The quick-use number 1 to 9 for the first nine rows, 0 for the rest.
    pub number: u8,
    /// What the item holds, for its leading element.
    pub kind: ItemKind,
    /// Masked and locked in the card.
    pub sensitive: bool,
    /// The title, or the first line of the preview when the item has none.
    pub title: String,
    /// The text preview; empty for sensitive items.
    pub preview: String,
    /// In a palette list, for a colour item: its RGB and HSL in words, shown under the title in
    /// place of the hex (the title and the swatch already say it). The preview stays the hex.
    pub subtitle: Option<String>,
    /// In mixed views (search): the list the item lives in.
    pub list: Option<ListLabel>,
    /// In a search: the first match of the query in the title, as the text before it and the match.
    pub title_mark: Option<(String, String)>,
    /// In a search: the first match of the query in the first line of the preview, as the text
    /// before it, the match and the text after it (the line is cut to a window around the match).
    /// Never set for a sensitive item.
    pub preview_mark: Option<(String, String, String)>,
    /// In a search: the name of the tag that matched, when the title and the preview did not
    /// show the match. Never set for a sensitive item.
    pub tag_hit: Option<String>,
    /// Shown in the pinned strip too.
    pub pinned: bool,
    /// The names of the item's tags, alphabetical; none for a sensitive item. Said with the row, not drawn.
    pub tags: Vec<String>,
    /// The item's colour label.
    pub label: Option<ItemLabel>,
    /// In the multi-selection (Ctrl+click, Shift+click, Ctrl+A).
    pub marked: bool,
    /// Delete mode: the item is in the Trash and the row shows "Deleted · Undo" in its place until
    /// the mode ends. Only the controller sets it.
    pub deleted_pending: bool,
    /// The item keeps HTML or RTF next to its text: the row shows a "Formatted" mark.
    pub formatted: bool,
    /// The row is a group's header, not an item (its `id` is the group's, never an item's).
    pub header: Option<GroupHeader>,
    /// How many groups the row sits in (a header: how many it is nested in): the Panel indents
    /// by it. 0: at the top level.
    pub depth: usize,
}

impl Row {
    /// The item is a member of a group shown above it.
    #[must_use]
    pub fn grouped(&self) -> bool {
        self.header.is_none() && self.depth > 0
    }

    /// An item row a click can use, edit or mark: not a header, not "Deleted · Undo".
    #[must_use]
    pub fn is_item(&self) -> bool {
        self.header.is_none() && !self.deleted_pending
    }
}

/// What a group's header row shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupHeader {
    /// The group.
    pub group: GroupId,
    /// Its name.
    pub name: String,
    /// How many items it holds (collapsed or not).
    pub count: usize,
    /// The items are hidden under the header.
    pub collapsed: bool,
    /// The group's colour, if it has one (the Main window shows it as a dot).
    pub colour: Option<snipdeck_core::ListAccent>,
    /// How many groups it is nested in (0: at the top level). The Main window indents by it.
    pub depth: usize,
}

/// A list's name and accent, shown on rows in mixed views.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListLabel {
    /// The name of the board the list is on (search results say "Board · List").
    pub board: String,
    /// The list's name.
    pub name: String,
    /// Its colour, if it has one.
    pub accent: Option<ListAccent>,
}

/// A tab of the list bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    /// The list.
    pub id: ListId,
    /// Its name.
    pub name: String,
    /// Its colour.
    pub accent: Option<ListAccent>,
    /// Its icon.
    pub icon: Option<ListIcon>,
    /// The list currently shown.
    pub active: bool,
    /// The list is a palette: its colours show as a strip of swatches.
    pub palette: bool,
}

/// The Target footer, before translation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Footer {
    /// "Pastes into **Outlook** · New message".
    PastesInto {
        /// A readable app name.
        app: String,
        /// The window title, possibly empty.
        title: String,
    },
    /// "Copies to clipboard".
    Copies,
}

/// The use label on a hovered or focused card, before translation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UseLabel {
    /// "Paste ↵".
    Paste,
    /// "Copy ↵".
    Copy,
}

/// The Panel's state.
#[derive(Debug)]
pub struct PanelModel {
    boards: Vec<Board>,
    board: Option<BoardId>,
    lists: Vec<List>,
    list: Option<ListId>,
    items: Vec<Item>,
    /// The shown list's groups (empty when it is not in manual order: a group needs its order).
    groups: Vec<GroupRun>,
    /// Every item, the boards and the index, as read when the library last changed.
    all: Rc<Snapshot>,
    list_labels: HashMap<ListId, ListLabel>,
    cache: IndexCache,
    query: String,
    /// The items whose full content holds each word of the query (the store's full-text
    /// index), read when the query is set and when the library is read again.
    body: BodyMatches,
    selected: usize,
    /// The multi-selection, as Main's `pick-mode` keeps one: the items marked with Ctrl+click,
    /// Shift+click, Ctrl+A or Shift+Up/Down. Separate from the keyboard cursor `selected`.
    marked: HashSet<ItemId>,
    /// Where a Shift+click or Shift+arrow range starts.
    anchor: Option<ItemId>,
    target: Option<Target>,
    policy: Policy,
    /// The paste key of each program (Settings > Programs). Until the controller sets them
    /// ([`set_paste_rules`](Self::set_paste_rules)) the built-in ones.
    paste_rules: Vec<PasteRule>,
    /// Delete mode: the rows deleted in it that still show as "Deleted · Undo". They belong to
    /// one list and sit after the row that was above them (see [`Ghost`]).
    ghosts: Vec<Ghost>,
    /// The rows of the last [`PanelModel::rows`], dropped by every change that alters them
    /// (query, marks, ghosts; a reload builds a new model). A model is read several times per
    /// act (selection, marks, targets), so the rows are built once.
    rows_cache: RefCell<Option<Rc<Vec<Row>>>>,
    /// How many times the rows were built (for tests).
    rows_built: Cell<usize>,
}

/// Drops the cached rows when a changing method returns.
struct RowsChanging<'a>(&'a RefCell<Option<Rc<Vec<Row>>>>);

impl Drop for RowsChanging<'_> {
    fn drop(&mut self) {
        self.0.take();
    }
}

/// A row deleted in Delete mode. The item is in the Trash; the row stays in
/// [`PanelModel::rows`] (flagged `deleted_pending`) so the shown index and the model index are
/// one and the same, until the mode ends or the shown list changes.
#[derive(Debug, Clone)]
struct Ghost {
    /// The list the row was in: ghosts of other lists are not shown.
    list: ListId,
    /// The row that was shown above it (a live row or another ghost); `None` = it was first.
    after: Option<ItemId>,
    /// The row as it was.
    row: Row,
    /// The history step that Undo takes back.
    step: Option<u64>,
}

/// `line`, the first line of an untitled item, as its name: a template's without the placeholder syntax ("Dear …,").
/// A line that is only placeholders stays as it is, for "… …" would name nothing.
#[must_use]
pub(crate) fn untitled_name(kind: ItemKind, line: &str) -> String {
    if kind == ItemKind::Template {
        let name = crate::toast::hide_placeholders(line);
        if name.chars().any(char::is_alphanumeric) {
            return name;
        }
    }
    line.to_owned()
}

/// What a card shows for `item`: its title and the preview under it. An untitled item takes the
/// first line of its text (past a greeting) as the title, so the preview then holds the lines after it and the
/// card does not say the same line twice.
#[must_use]
pub(crate) fn card_texts(item: &Item) -> (String, String) {
    // A colour card paints its swatch from the preview, so that stays whole.
    let is_colour = crate::colour_words::swatch_of_kind(item.kind, &item.preview, item.sensitive).1;
    if !item.title.trim().is_empty() || is_colour {
        let title = if item.title.trim().is_empty() {
            item.preview.lines().next().unwrap_or_default().to_owned()
        } else {
            item.title.clone()
        };
        return (title, item.preview.clone());
    }
    // A greeting line ("Hi,") does not name the card: the first line after it does.
    let at = snipdeck_core::title_line_index(&item.preview);
    let mut lines = item.preview.lines().skip(at);
    let title = untitled_name(item.kind, lines.next().unwrap_or_default());
    let rest = lines.collect::<Vec<_>>().join("\n");
    (title, rest)
}

impl PanelModel {
    /// Loads the Panel for `board` and `list` (the first of each when `None` or no longer
    /// present), reading the library through `cache` (read again only when the library changed
    /// since). The model keeps a handle on `cache` for its own reloads.
    ///
    /// # Errors
    ///
    /// Any store error.
    pub fn load_cached<S>(
        store: &S,
        board: Option<BoardId>,
        list: Option<ListId>,
        cache: &IndexCache,
    ) -> snipdeck_store::Result<Self>
    where
        S: BoardRepo + ListRepo + ItemRepo + TagRepo + TriggerRepo + GroupRepo,
    {
        let snapshot = cache.snapshot(store)?;
        let boards: Vec<Board> = snapshot.boards.iter().map(|(b, _)| b.clone()).collect();
        let board = board
            .filter(|id| boards.iter().any(|b| b.id == *id))
            .or_else(|| boards.first().map(|b| b.id));
        let lists = board
            .and_then(|id| snapshot.boards.iter().find(|(b, _)| b.id == id))
            .map_or_else(Vec::new, |(_, lists)| lists.clone());
        let list = list
            .filter(|id| lists.iter().any(|l| l.id == *id))
            .or_else(|| lists.first().map(|l| l.id));
        let items = match list {
            Some(id) => store.items(id)?,
            None => Vec::new(),
        };
        let groups = match list {
            Some(id) => store.groups_of(id)?,
            None => Vec::new(),
        };
        let list_labels = snapshot
            .boards
            .iter()
            .flat_map(|(b, lists)| lists.iter().map(move |l| (b, l)))
            .map(|(b, l)| {
                (
                    l.id,
                    ListLabel {
                        board: b.name.as_str().to_owned(),
                        name: l.name.as_str().to_owned(),
                        accent: l.accent,
                    },
                )
            })
            .collect();
        Ok(Self {
            boards,
            board,
            lists,
            list,
            items,
            groups,
            all: snapshot,
            list_labels,
            cache: cache.clone(),
            query: String::new(),
            body: BodyMatches::default(),
            selected: 0,
            ghosts: Vec::new(),
            rows_cache: RefCell::default(),
            rows_built: Cell::new(0),
            marked: HashSet::new(),
            anchor: None,
            target: None,
            policy: Policy::default(),
            paste_rules: builtin_paste_rules(),
        })
    }

    /// Loads the library again after it changed (a use counted, an item edited), keeping the
    /// board, list, search, selection, Target and policy.
    ///
    /// # Errors
    ///
    /// Any store error; the model is left as it was.
    pub fn refresh<S>(&mut self, store: &S) -> snipdeck_store::Result<()>
    where
        S: BoardRepo + ListRepo + ItemRepo + TagRepo + TriggerRepo + GroupRepo,
    {
        // The selection follows its item, not its row number: a sort or an edit may move the item.
        let keep = self.selected();
        self.reload(store, self.board, self.list, true)?;
        if let Some(id) = keep {
            self.select_item(id);
        }
        Ok(())
    }

    /// Shows `list` of the current board. The search ends and the selection returns to the
    /// first row (switching lists leaves the board-wide search, DESIGN.md §5).
    ///
    /// # Errors
    ///
    /// Any store error; the model is left as it was.
    pub fn select_list<S>(&mut self, store: &S, list: ListId) -> snipdeck_store::Result<()>
    where
        S: BoardRepo + ListRepo + ItemRepo + TagRepo + TriggerRepo + GroupRepo,
    {
        self.reload(store, self.board, Some(list), false)
    }

    /// Shows `board` and its first list, ending the search.
    ///
    /// # Errors
    ///
    /// Any store error; the model is left as it was.
    pub fn select_board<S>(&mut self, store: &S, board: BoardId) -> snipdeck_store::Result<()>
    where
        S: BoardRepo + ListRepo + ItemRepo + TagRepo + TriggerRepo + GroupRepo,
    {
        self.reload(store, Some(board), None, false)
    }

    fn reload<S>(
        &mut self,
        store: &S,
        board: Option<BoardId>,
        list: Option<ListId>,
        keep_search: bool,
    ) -> snipdeck_store::Result<()>
    where
        S: BoardRepo + ListRepo + ItemRepo + TagRepo + TriggerRepo + GroupRepo,
    {
        let mut next = Self::load_cached(store, board, list, &self.cache)?;
        next.target = self.target.take();
        next.policy = std::mem::take(&mut self.policy);
        if keep_search {
            next.query = std::mem::take(&mut self.query);
            if next.searching() {
                next.body = store.search(&Query::parse(&next.query))?;
            }
            next.selected = self.selected;
            // A refresh (an item added, moved, trashed) keeps the marks of items still shown here:
            // in a search, those of every list.
            let here: HashSet<ItemId> = next.items.iter().map(|i| i.id).collect();
            let searching = next.searching();
            let marked = self
                .marked
                .iter()
                .copied()
                .filter(|i| here.contains(i) || (searching && next.all.item(*i).is_some()))
                .collect();
            next.marked = marked;
            next.anchor = self.anchor.filter(|a| next.marked.contains(a));
        }
        if keep_search && next.list == self.list {
            next.ghosts = std::mem::take(&mut self.ghosts);
        }
        *self = next;
        Ok(())
    }

    /// The boards, in order.
    #[must_use]
    pub fn boards(&self) -> &[Board] {
        &self.boards
    }

    /// The board shown.
    #[must_use]
    pub fn board(&self) -> Option<BoardId> {
        self.board
    }

    /// The tabs of the shown board's lists.
    #[must_use]
    pub fn tabs(&self) -> Vec<Tab> {
        self.lists
            .iter()
            .map(|l| Tab {
                id: l.id,
                name: l.name.as_str().to_owned(),
                accent: l.accent,
                icon: l.icon,
                active: Some(l.id) == self.list,
                palette: l.view == snipdeck_core::ListView::Palette,
            })
            .collect()
    }

    /// The list shown, if the board has one.
    #[must_use]
    pub fn list(&self) -> Option<&List> {
        self.lists.iter().find(|l| Some(l.id) == self.list)
    }

    /// The shown list orders itself (not manual) and no search runs: a move is refused, but the
    /// refusal offers to switch the list to manual order.
    #[must_use]
    pub fn sorts_itself(&self) -> bool {
        !self.searching() && self.list().is_some_and(|l| !l.sort.is_manual())
    }

    /// Whether a search is active.
    #[must_use]
    pub fn searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// Whether the rows can be arranged by hand: the shown list is in manual order and no
    /// search is running.
    #[must_use]
    pub fn reorderable(&self) -> bool {
        !self.searching() && self.list().is_some_and(|l| l.sort.is_manual())
    }

    /// The shown list's items in manual order.
    #[must_use]
    pub fn manual_order(&self) -> Vec<ItemId> {
        self.items.iter().map(|i| i.id).collect()
    }

    /// The names the search suggestions are made of (shared with the Picker's, built the first
    /// time they are asked for).
    #[must_use]
    pub fn suggest_index(&self) -> Rc<crate::search_suggest::Index> {
        self.all.suggest()
    }

    /// Sets the search text and looks its words up in the full content (the store's full-text
    /// index); the selection returns to the first row.
    ///
    /// # Errors
    ///
    /// Any store error from the lookup; the text is kept and only the in-memory fields match.
    pub fn set_query<S: ItemRepo>(&mut self, store: &S, query: &str) -> snipdeck_store::Result<()> {
        query.clone_into(&mut self.query);
        self.selected = 0;
        self.clear_marks();
        self.body = BodyMatches::default();
        if self.searching() {
            self.body = store.search(&Query::parse(&self.query))?;
        }
        Ok(())
    }

    /// Item `id` as the library snapshot holds it, without a store read.
    #[must_use]
    pub fn item(&self, id: ItemId) -> Option<&Item> {
        self.all.item(id).map(|i| &**i)
    }

    /// The pinned items of the shown board's lists, as rows.
    #[must_use]
    pub fn pinned(&self) -> Vec<Row> {
        let in_board: HashSet<ListId> = self.lists.iter().map(|l| l.id).collect();
        self.all
            .pinned
            .iter()
            .filter(|i| in_board.contains(&i.list_id))
            .map(|i| self.row(i, 0, false, None))
            .collect()
    }

    /// The rows to show: the search results, or the shown list in its sort order. Built once
    /// per change: the same [`Rc`] comes back until the query, marks or ghosts change.
    #[must_use]
    pub fn rows(&self) -> Rc<Vec<Row>> {
        if let Some(rows) = &*self.rows_cache.borrow() {
            return Rc::clone(rows);
        }
        let rows = Rc::new(self.build_rows());
        self.rows_built.set(self.rows_built.get() + 1);
        *self.rows_cache.borrow_mut() = Some(Rc::clone(&rows));
        rows
    }

    /// How many times [`PanelModel::rows`] built the rows (for tests).
    #[must_use]
    pub fn rows_built(&self) -> usize {
        self.rows_built.get()
    }

    fn build_rows(&self) -> Vec<Row> {
        if !self.searching() {
            let mut rows = self.list_rows();
            self.place_ghosts(&mut rows);
            return rows;
        }
        let found = self
            .all
            .index()
            .query(&Query::parse(&self.query), &self.body, SEARCH_LIMIT);
        let hits: Vec<(&Item, Option<&str>)> = found
            .iter()
            .filter_map(|hit| {
                let item: &Item = self.all.item(hit.id)?;
                Some((item, hit.tag.as_deref()))
            })
            .collect();
        let manual = self.list().is_some_and(|l| l.sort.is_manual());
        let mut rows = Vec::new();
        let mut shown: Vec<GroupId> = Vec::new();
        let mut number = 0;
        for (item, tag) in &hits {
            let run = if manual {
                self.group_of(item.id)
                    .filter(|r| !shown.contains(&r.group.id))
            } else {
                None
            };
            let Some(run) = run else {
                if !manual || self.group_of(item.id).is_none() {
                    rows.push(self.row(item, number, true, *tag));
                    number += 1;
                }
                continue;
            };
            // A match inside a group: the group's header (open) with all its matches below it,
            // even when the group is folded.
            shown.push(run.group.id);
            let mine: Vec<&(&Item, Option<&str>)> = hits
                .iter()
                .filter(|(i, _)| run.items.contains(&i.id))
                .collect();
            let mut header = Self::header_row(run, 0);
            header.header = header.header.map(|h| GroupHeader {
                count: mine.len(),
                collapsed: false,
                ..h
            });
            rows.push(header);
            for (member, tag) in mine {
                let mut row = self.row(member, number, true, *tag);
                row.depth = 1;
                rows.push(row);
                number += 1;
            }
        }
        rows
    }

    /// The shown list's rows: items, with a header above each group (the group's items are
    /// left out while it is collapsed). Quick numbers count item rows only. A list that orders
    /// itself shows no groups: a group is a run of the manual order.
    fn list_rows(&self) -> Vec<Row> {
        let manual = self.list().is_some_and(|l| l.sort.is_manual());
        let mut walk = GroupWalk::new(if manual { &self.groups } else { &[] });
        let mut rows = Vec::new();
        let mut number = 0;
        for item in self.list_items() {
            // A folded group hides the groups nested in it, and a nested group shows its header
            // below its parent's.
            let step = walk.step(item.id);
            for (run, depth) in step.headers {
                rows.push(Self::header_row(run, depth));
            }
            if step.hidden {
                continue;
            }
            let mut row = self.row(item, number, false, None);
            row.depth = step.depth;
            rows.push(row);
            number += 1;
        }
        rows
    }

    /// The header row of `run`.
    fn header_row(run: &GroupRun, depth: usize) -> Row {
        Row {
            id: ItemId::from_uuid(*run.group.id.as_uuid()),
            number: 0,
            kind: ItemKind::Text,
            sensitive: false,
            title: run.group.name.as_str().to_owned(),
            preview: String::new(),
            list: None,
            title_mark: None,
            preview_mark: None,
            subtitle: None,
            tag_hit: None,
            pinned: false,
            tags: Vec::new(),
            label: None,
            marked: false,
            deleted_pending: false,
            formatted: false,
            header: Some(GroupHeader {
                group: run.group.id,
                name: run.group.name.as_str().to_owned(),
                count: run.run.len(),
                collapsed: run.group.collapsed,
                colour: run.group.colour,
                depth,
            }),
            depth,
        }
    }

    /// The group whose header is shown at row `index`.
    #[must_use]
    pub fn group_at(&self, index: usize) -> Option<GroupRun> {
        let header = self.rows().get(index)?.header.clone()?;
        self.groups
            .iter()
            .find(|r| r.group.id == header.group)
            .cloned()
    }

    /// The shown list's groups.
    #[must_use]
    pub fn groups(&self) -> &[GroupRun] {
        &self.groups
    }

    /// The group item `id` belongs to, if any.
    #[must_use]
    pub fn group_of(&self, id: ItemId) -> Option<&GroupRun> {
        self.groups.iter().find(|r| r.items.contains(&id))
    }

    /// Puts the "Deleted · Undo" rows of the shown list back, each after the row that was above it.
    /// A ghost whose item is back (Undo from a toast, Ctrl+Z) is not shown twice.
    fn place_ghosts(&self, rows: &mut Vec<Row>) {
        if self.ghosts.is_empty() {
            return;
        }
        let live: HashSet<ItemId> = rows.iter().map(|r| r.id).collect();
        let pending: Vec<&Ghost> = self
            .ghosts
            .iter()
            .filter(|g| Some(g.list) == self.list && !live.contains(&g.row.id))
            .collect();
        if pending.is_empty() {
            return;
        }
        let ghost_row = |g: &Ghost| {
            let mut row = g.row.clone();
            row.deleted_pending = true;
            row.marked = false;
            row.number = 0;
            row
        };
        // The ghosts that sit after each row (or first), newest last. One merge pass instead of
        // an insert per ghost: select-all and delete leaves thousands.
        let mut after: HashMap<Option<ItemId>, Vec<&Ghost>> = HashMap::new();
        for g in &pending {
            after.entry(g.after).or_default().push(g);
        }
        let mut placed: HashSet<ItemId> = HashSet::new();
        let mut merged: Vec<Row> = Vec::with_capacity(rows.len() + pending.len());
        // Several ghosts after the same row stack newest first (each one went in right below
        // the row, ahead of the earlier ones); a ghost after a ghost follows it at once.
        #[allow(
            clippy::items_after_statements,
            reason = "local to the merge it serves"
        )]
        fn emit(
            key: Option<ItemId>,
            after: &mut HashMap<Option<ItemId>, Vec<&Ghost>>,
            merged: &mut Vec<Row>,
            placed: &mut HashSet<ItemId>,
            ghost_row: &dyn Fn(&Ghost) -> Row,
        ) {
            let Some(group) = after.remove(&key) else {
                return;
            };
            for g in group.into_iter().rev() {
                merged.push(ghost_row(g));
                placed.insert(g.row.id);
                emit(Some(g.row.id), after, merged, placed, ghost_row);
            }
        }
        emit(None, &mut after, &mut merged, &mut placed, &ghost_row);
        for row in rows.drain(..) {
            let id = row.id;
            merged.push(row);
            emit(Some(id), &mut after, &mut merged, &mut placed, &ghost_row);
        }
        // Its neighbour is gone (moved away): the row goes last.
        for g in pending.iter().filter(|g| !placed.contains(&g.row.id)) {
            merged.push(ghost_row(g));
        }
        *rows = merged;
    }

    /// Delete mode: the shown row `index` (a live one) was just trashed; it keeps showing as
    /// "Deleted · Undo" (`step` is what takes the delete back). Call before the refresh.
    pub fn add_ghost(&mut self, index: usize, step: Option<u64>) {
        let _changing = RowsChanging(&self.rows_cache);
        self.rows_cache.take();
        if self.searching() {
            return;
        }
        let (Some(list), rows) = (self.list, self.rows()) else {
            return;
        };
        let Some(row) = rows.get(index).filter(|r| r.is_item()) else {
            return;
        };
        let after = index.checked_sub(1).and_then(|i| rows.get(i)).map(|r| r.id);
        let ghost = Ghost {
            list,
            after,
            row: row.clone(),
            step,
        };
        self.ghosts.retain(|g| g.row.id != ghost.row.id);
        self.ghosts.push(ghost);
    }

    /// The history step of the ghost of item `id` (`Some(None)`: it had none), if there is one.
    #[must_use]
    pub fn ghost_step(&self, id: ItemId) -> Option<Option<u64>> {
        self.ghosts.iter().find(|g| g.row.id == id).map(|g| g.step)
    }

    /// Forgets the ghost of item `id`.
    pub fn remove_ghost(&mut self, id: ItemId) {
        let _changing = RowsChanging(&self.rows_cache);
        self.rows_cache.take();
        self.ghosts.retain(|g| g.row.id != id);
    }

    /// Forgets every "Deleted · Undo" row (the mode ended).
    pub fn clear_ghosts(&mut self) {
        let _changing = RowsChanging(&self.rows_cache);
        self.rows_cache.take();
        self.ghosts.clear();
    }

    /// The index of the live row nearest to `at` (itself, else the next, else the previous one).
    fn nearest_live(rows: &[Row], at: usize) -> Option<usize> {
        let at = at.min(rows.len().checked_sub(1)?);
        (at..rows.len())
            .find(|&i| !rows[i].deleted_pending)
            .or_else(|| (0..at).rev().find(|&i| !rows[i].deleted_pending))
    }

    /// `delta` live rows from `from`, stopping at the ends; "Deleted · Undo" rows are stepped over.
    fn step_live(rows: &[Row], from: usize, delta: isize) -> usize {
        let mut at = from;
        let dir: isize = if delta < 0 { -1 } else { 1 };
        for _ in 0..delta.unsigned_abs() {
            let mut next = at.checked_add_signed(dir);
            while let Some(n) = next.filter(|n| *n < rows.len()) {
                if !rows[n].deleted_pending {
                    at = n;
                    break;
                }
                next = n.checked_add_signed(dir);
            }
        }
        at
    }

    /// The shown list's items in its sort order, whatever the search says.
    fn list_items(&self) -> Vec<&Item> {
        let mut items: Vec<&Item> = self.items.iter().collect();
        if let Some(list) = self.list() {
            list.sort.apply(&mut items);
        }
        items
    }

    /// The ids of the shown list's items in its sort order, ignoring any search (the order
    /// "paste next" walks).
    #[must_use]
    pub fn list_item_ids(&self) -> Vec<ItemId> {
        self.list_items().iter().map(|i| i.id).collect()
    }

    /// The colour items of the shown list as `(id, title, colour)`, in its sort order, when the
    /// list is a palette (none otherwise). Built from the list's items, not its rows, so a
    /// collapsed group and a search leave it whole. Sensitive and non-colour items add none.
    #[must_use]
    pub fn palette_items(&self) -> Vec<PaletteItem> {
        if !self
            .list()
            .is_some_and(|l| l.view == snipdeck_core::ListView::Palette)
        {
            return Vec::new();
        }
        self.list_items()
            .into_iter()
            .filter(|i| !i.sensitive && matches!(i.kind, ItemKind::Text | ItemKind::Code))
            .filter_map(|i| {
                let colour = snipdeck_colour::literal(&i.preview)?;
                Some(PaletteItem {
                    id: i.id,
                    title: card_texts(i).0,
                    colour,
                })
            })
            .collect()
    }

    /// The colours of [`palette_items`](Self::palette_items) as red, green, blue, alpha.
    #[must_use]
    pub fn palette_colours(&self) -> Vec<[u8; 4]> {
        self.palette_items()
            .into_iter()
            .map(|p| [p.colour.r, p.colour.g, p.colour.b, p.colour.a])
            .collect()
    }

    /// The words under a colour item's title in a palette list (none elsewhere).
    fn palette_subtitle(&self, item: &Item) -> Option<String> {
        // Only the shown palette's own colours: a pinned chip or a search hit from another list is
        // not in the strip, so the Palette menu (which acts on the shown list) is not its menu.
        if item.sensitive
            || !matches!(item.kind, ItemKind::Text | ItemKind::Code)
            || !self
                .list()
                .is_some_and(|l| l.view == snipdeck_core::ListView::Palette && l.id == item.list_id)
        {
            return None;
        }
        snipdeck_colour::literal(&item.preview).map(snipdeck_colour::words)
    }

    fn row(&self, item: &Item, position: usize, mixed: bool, hit_tag: Option<&str>) -> Row {
        let (title, preview) = card_texts(item);
        let marks = if mixed {
            search_mark::marks(&title, &preview, item.sensitive, hit_tag, &self.query)
        } else {
            search_mark::Marks::default()
        };
        Row {
            id: item.id,
            number: u8::try_from(position + 1)
                .ok()
                .filter(|n| *n <= 9)
                .unwrap_or(0),
            kind: item.kind,
            sensitive: item.sensitive,
            title,
            subtitle: self.palette_subtitle(item),
            preview,
            title_mark: marks.title,
            preview_mark: marks.preview,
            tag_hit: marks.tag,
            list: mixed
                .then(|| self.list_labels.get(&item.list_id).cloned())
                .flatten(),
            pinned: item.pinned,
            tags: if item.sensitive {
                Vec::new()
            } else {
                self.all.tag_names(item)
            },
            label: item.label,
            marked: self.marked.contains(&item.id),
            deleted_pending: false,
            formatted: self.all.rich.contains(&item.id),
            header: None,
            depth: 0,
        }
    }

    /// The keyboard-selected row.
    #[must_use]
    pub fn selected(&self) -> Option<ItemId> {
        let rows = self.rows();
        Self::nearest_live(&rows, self.selected)
            .map(|i| &rows[i])
            .filter(|r| r.header.is_none())
            .map(|r| r.id)
    }

    /// The position of the keyboard-selected row in [`rows`](Self::rows).
    #[must_use]
    pub fn selected_position(&self) -> Option<usize> {
        Self::nearest_live(&self.rows(), self.selected)
    }

    /// Puts the keyboard cursor on shown row `at` (a header included).
    pub fn select_row(&mut self, at: usize) {
        self.selected = at;
    }

    /// Puts the selection on item `id` if it is among the rows shown.
    pub fn select_item(&mut self, id: ItemId) {
        if let Some(at) = self.rows().iter().position(|r| r.id == id) {
            self.selected = at;
        }
    }

    /// Moves the selection by `delta` rows, stopping at the ends.
    pub fn move_selection(&mut self, delta: isize) {
        let rows = self.rows();
        let Some(from) = Self::nearest_live(&rows, self.selected) else {
            self.selected = 0;
            return;
        };
        self.selected = Self::step_live(&rows, from, delta);
    }

    /// Applies a click or key on row `index` to the multi-selection (the model Main's `pick-mode`
    /// uses): replace, toggle, or extend from the anchor. The keyboard cursor follows. An index
    /// past the end is ignored.
    pub fn mark(&mut self, index: usize, mode: SelectMode) {
        let _changing = RowsChanging(&self.rows_cache);
        self.rows_cache.take();
        let rows = self.rows();
        if rows.get(index).is_none_or(|r| !r.is_item()) {
            return;
        }
        let ids: Vec<ItemId> = rows.iter().map(|r| r.id).collect();
        let id = ids[index];
        match mode {
            SelectMode::Replace => {
                self.marked = HashSet::from([id]);
                self.anchor = Some(id);
            }
            SelectMode::Toggle => {
                if !self.marked.remove(&id) {
                    self.marked.insert(id);
                }
                self.anchor = Some(id);
            }
            SelectMode::Extend => {
                let from = self
                    .anchor
                    .and_then(|a| ids.iter().position(|i| *i == a))
                    .unwrap_or(self.selected);
                let (lo, hi) = (from.min(index), from.max(index));
                self.marked = rows[lo..=hi]
                    .iter()
                    .filter(|r| r.is_item())
                    .map(|r| r.id)
                    .collect();
                if self.anchor.is_none() {
                    self.anchor = ids.get(from).copied();
                }
            }
        }
        self.selected = index;
    }

    /// Shift+Down / Shift+Up: moves the cursor by `delta` rows and extends the selection to it
    /// from the anchor (the cursor row when nothing is marked yet).
    pub fn extend_marks(&mut self, delta: isize) {
        let rows = self.rows();
        let Some(at) = Self::nearest_live(&rows, self.selected) else {
            return;
        };
        if self.marked.is_empty() {
            self.mark(at, SelectMode::Replace);
        }
        self.mark(Self::step_live(&rows, at, delta), SelectMode::Extend);
    }

    /// Ctrl+A: marks every row shown.
    pub fn mark_all(&mut self) {
        let _changing = RowsChanging(&self.rows_cache);
        self.rows_cache.take();
        let rows: Vec<Row> = self
            .rows()
            .iter()
            .filter(|r| r.is_item())
            .cloned()
            .collect();
        self.marked = rows.iter().map(|r| r.id).collect();
        self.anchor = rows.first().map(|r| r.id);
    }

    /// Esc: marks nothing.
    pub fn clear_marks(&mut self) {
        let _changing = RowsChanging(&self.rows_cache);
        self.rows_cache.take();
        self.marked.clear();
        self.anchor = None;
    }

    /// How many rows are marked.
    #[must_use]
    pub fn marked_count(&self) -> usize {
        self.rows().iter().filter(|r| r.marked).count()
    }

    /// The marked items in row order.
    #[must_use]
    pub fn marked_ids(&self) -> Vec<ItemId> {
        self.rows()
            .iter()
            .filter(|r| r.marked)
            .map(|r| r.id)
            .collect()
    }

    /// What an action on row `index` applies to: the marked rows when `index` is one of them,
    /// else just that row.
    #[must_use]
    pub fn targets(&self, index: usize) -> Vec<ItemId> {
        let rows = self.rows();
        match rows.get(index) {
            Some(row) if !row.is_item() => Vec::new(),
            Some(row) if row.marked => rows.iter().filter(|r| r.marked).map(|r| r.id).collect(),
            Some(row) => vec![row.id],
            None => Vec::new(),
        }
    }

    /// The row for quick-use number `n` (1 to 9), if the list has it.
    #[must_use]
    pub fn quick_use(&self, n: u8) -> Option<ItemId> {
        if !(1..=9).contains(&n) {
            return None;
        }
        self.rows()
            .iter()
            .find(|r| r.number == n && !r.deleted_pending)
            .map(|r| r.id)
    }

    /// Records the window that had focus before the Panel was clicked.
    pub fn set_target(&mut self, target: Option<Target>) {
        self.target = target;
    }

    /// The search text.
    #[must_use]
    pub fn query(&self) -> &str {
        &self.query
    }

    /// The window recorded by [`set_target`](Self::set_target).
    #[must_use]
    pub fn target(&self) -> Option<&Target> {
        self.target.as_ref()
    }

    /// Sets the apps that never receive an auto-paste.
    pub fn set_policy(&mut self, policy: Policy) {
        self.policy = policy;
    }

    /// Sets the paste key of each program (`Settings::paste_rules`); programs without one get
    /// `Ctrl+V`.
    pub fn set_paste_rules(&mut self, rules: Vec<PasteRule>) {
        self.paste_rules = rules;
    }

    /// What a click would do now.
    #[must_use]
    pub fn route(&self) -> Route {
        decide_with(self.target.as_ref(), &self.policy, &self.paste_rules)
    }

    /// "Paste" when a click pastes, "Copy" otherwise.
    #[must_use]
    pub fn use_label(&self) -> UseLabel {
        match self.route() {
            Route::Paste { .. } => UseLabel::Paste,
            Route::Copy(_) => UseLabel::Copy,
        }
    }

    /// The footer: where a click goes.
    #[must_use]
    pub fn footer(&self) -> Footer {
        match (&self.route(), &self.target) {
            (Route::Paste { .. }, Some(t)) => Footer::PastesInto {
                app: friendly_app_name(&t.app),
                title: t.title.clone(),
            },
            _ => Footer::Copies,
        }
    }
}

/// The names people know for programs whose file name does not say it. Keys are lower case, no
/// extension.
const KNOWN_APPS: &[(&str, &str)] = &[
    ("winword", "Word"),
    ("excel", "Excel"),
    ("powerpnt", "PowerPoint"),
    ("onenote", "OneNote"),
    ("msedge", "Microsoft Edge"),
    ("chrome", "Google Chrome"),
    ("code", "Visual Studio Code"),
    ("devenv", "Visual Studio"),
    ("explorer", "File Explorer"),
    ("ms-teams", "Microsoft Teams"),
    ("teams", "Microsoft Teams"),
    ("wt", "Windows Terminal"),
    ("cmd", "Command Prompt"),
    ("powershell", "PowerShell"),
    ("pwsh", "PowerShell"),
    ("mspaint", "Paint"),
    ("wordpad", "WordPad"),
    ("idea64", "IntelliJ IDEA"),
    // Every Store app runs inside this one host, so its name says nothing about the app.
    ("applicationframehost", "Windows app"),
];

/// `OUTLOOK.EXE` becomes `Outlook`, `WINWORD.EXE` `Word`, `WindowsTerminal.exe` `Windows
/// Terminal`; `notepad++.exe` becomes `Notepad++`. The names above are listed by hand; any other
/// program says its own name through its version resource's `FileDescription` (read on Windows,
/// see `snipdeck_platform::app_names`), and only one that gives none is named from its file name.
#[must_use]
pub fn friendly_app_name(exe: &str) -> String {
    let file = exe.rsplit(['\\', '/']).next().unwrap_or(exe);
    let stem = match file.len().checked_sub(4) {
        Some(at) if file.is_char_boundary(at) && file[at..].eq_ignore_ascii_case(".exe") => {
            &file[..at]
        }
        _ => file,
    };
    let lower = stem.to_lowercase();
    if let Some((_, known)) = KNOWN_APPS.iter().find(|(key, _)| *key == lower) {
        return (*known).to_owned();
    }
    if let Some(described) = snipdeck_platform::app_names::lookup(exe) {
        return described;
    }
    let mixed = stem.chars().any(char::is_lowercase) && stem.chars().any(char::is_uppercase);
    if mixed {
        // `WindowsTerminal` is already cased by its maker: only split the words.
        let mut out = String::new();
        let mut previous_lower = false;
        for c in stem.chars() {
            if previous_lower && c.is_uppercase() {
                out.push(' ');
            }
            previous_lower = c.is_lowercase();
            out.push(c);
        }
        let mut chars = out.chars();
        return chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect()
        });
    }
    let mut chars = stem.chars();
    chars.next().map_or_else(String::new, |first| {
        first
            .to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::Library as _;
    use snipdeck_core::{Content, Format, Formats, Inline, Name, Placement, Sort, Tag, Timestamp};
    use snipdeck_platform::route::Focus;
    use snipdeck_store::Store;
    use snipdeck_store::TrashRepo as _;

    fn at() -> Timestamp {
        "2026-10-17T09:00:00Z".parse().expect("timestamp")
    }

    #[test]
    fn an_untitled_card_is_named_by_the_line_after_its_greeting() {
        let mut item = Item::new(ListId::generate(), String::new(), ItemKind::Text, at());
        item.preview = "Hi,\n\nThanks, your invoice is paid.\nBest".to_owned();
        let (title, rest) = card_texts(&item);
        assert_eq!(title, "Thanks, your invoice is paid.");
        assert_eq!(rest, "Best");
    }

    #[test]
    fn an_untitled_template_is_named_without_its_placeholder_syntax() {
        let named = |kind, preview: &str| {
            let mut item = Item::new(ListId::generate(), String::new(), kind, at());
            item.preview = preview.to_owned();
            card_texts(&item).0
        };
        let line = "Your order {field:Order|42} ships {date}";
        assert_eq!(named(ItemKind::Template, line), "Your order … ships …");
        // Nothing would be left to tell it by.
        assert_eq!(named(ItemKind::Template, "{date} {time}"), "{date} {time}");
        // In any other kind the brackets are the text.
        assert_eq!(named(ItemKind::Text, line), line);
        assert_eq!(named(ItemKind::Code, "fn a() {}"), "fn a() {}");
    }

    struct Fixture {
        store: Store,
        board: BoardId,
        replies: ListId,
        links: ListId,
    }

    fn fixture() -> Fixture {
        let mut store = Store::open_in_memory().expect("store");
        let board = Board::new(Name::new("Work").expect("name"), at());
        store.insert_board(&board, Placement::Last).expect("board");
        let mut replies = List::new(board.id, Name::new("Replies").expect("n"), at());
        replies.accent = Some(ListAccent::Teal);
        let links = List::new(board.id, Name::new("Links").expect("n"), at());
        store.insert_list(&replies, Placement::Last).expect("list");
        store.insert_list(&links, Placement::Last).expect("list");
        Fixture {
            store,
            board: board.id,
            replies: replies.id,
            links: links.id,
        }
    }

    #[derive(Clone, Copy)]
    enum Which {
        Replies,
        Links,
    }

    fn add_to(f: &mut Fixture, which: Which, title: &str, text: &str) -> ItemId {
        let list = match which {
            Which::Replies => f.replies,
            Which::Links => f.links,
        };
        let mut item = Item::new(list, title.into(), ItemKind::Text, at());
        item.preview = Item::preview_of(text, false);
        let content = Content::Inline(Inline::new(text.as_bytes().to_vec()).expect("inline"));
        let formats = Formats::new(vec![Format::Text(content)]).expect("formats");
        f.store
            .insert_item(&item, &formats, Placement::Last)
            .expect("insert");
        item.id
    }

    fn target(app: &str, focus: Focus) -> Target {
        Target {
            app: app.into(),
            title: "New message".into(),
            elevated: false,
            window: 0,
            focus,
        }
    }

    #[test]
    fn a_palette_list_gives_its_colours_whole_and_other_lists_give_none() {
        let mut f = fixture();
        let mut pal = List::new(f.board, Name::new("Brand").expect("n"), at());
        pal.view = snipdeck_core::ListView::Palette;
        f.store.insert_list(&pal, Placement::Last).expect("list");
        let put = |f: &mut Fixture, list: ListId, text: &str, sensitive: bool| {
            let mut item = Item::new(list, String::new(), ItemKind::Text, at());
            item.sensitive = sensitive;
            item.preview = if sensitive {
                String::new()
            } else {
                Item::preview_of(text, false)
            };
            let content = Content::Inline(Inline::new(text.as_bytes().to_vec()).expect("inline"));
            let formats = Formats::new(vec![Format::Text(content)]).expect("formats");
            f.store
                .insert_item(&item, &formats, Placement::Last)
                .expect("insert");
        };
        put(&mut f, pal.id, "#ff0000", false);
        put(&mut f, pal.id, "not a colour", false);
        put(&mut f, pal.id, "#00ff00", true);
        put(&mut f, pal.id, "#0000ff", false);
        let replies = f.replies;
        put(&mut f, replies, "#123456", false);
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        model.select_list(&f.store, f.replies).expect("select");
        assert!(model.palette_colours().is_empty(), "not a palette");
        model.select_list(&f.store, pal.id).expect("select");
        assert_eq!(
            model.palette_colours(),
            vec![[255, 0, 0, 255], [0, 0, 255, 255]],
            "colour items only, the sensitive one left out"
        );
        model.set_query(&f.store, "zzz").expect("query");
        assert_eq!(model.palette_colours().len(), 2, "a search leaves it whole");
    }

    // PERF-5: the rows are built once per change, however many times the controller asks.
    #[test]
    fn the_rows_are_built_once_until_the_query_marks_or_ghosts_change() {
        let mut f = fixture();
        for n in 0..30 {
            add_to(&mut f, Which::Replies, &format!("Item {n}"), "text");
        }
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        for _ in 0..5 {
            let _ = model.rows();
            let _ = model.selected();
            let _ = model.selected_position();
            let _ = model.marked_count();
            let _ = model.marked_ids();
        }
        assert_eq!(model.rows_built(), 1);
        assert!(Rc::ptr_eq(&model.rows(), &model.rows()));
        model.move_selection(1);
        assert_eq!(model.rows_built(), 1, "a selection move changes no row");
        model.mark(2, SelectMode::Replace);
        assert!(model.rows()[2].marked, "the new mark shows");
        // One build inside `mark` (it reads the rows to find the item), one after it.
        assert_eq!(model.rows_built(), 3);
        model.set_query(&f.store, "Item 1").unwrap();
        assert!(model.rows().len() < 30, "the search narrowed the rows");
        assert_eq!(model.rows_built(), 4);
        model.set_query(&f.store, "").unwrap();
        model.mark_all();
        assert!(model.rows().iter().all(|r| r.marked));
        model.clear_marks();
        assert!(model.rows().iter().all(|r| !r.marked));
        model.add_ghost(3, None);
        assert_eq!(model.rows().iter().filter(|r| r.deleted_pending).count(), 0);
    }

    // PERF-6: ghosts merge in one pass and keep the order the one-by-one insert gave: the newest
    // directly below its row, a ghost after a ghost right behind it, a lost neighbour last.
    #[test]
    fn moving_the_selection_builds_no_rows_and_hands_out_the_same_rows() {
        let mut f = fixture();
        for n in 0..40 {
            add_to(&mut f, Which::Replies, &format!("Item {n}"), "text");
        }
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        let first = model.rows();
        let built = model.rows_built();
        for _ in 0..10 {
            model.move_selection(1);
        }
        model.move_selection(-3);
        assert_eq!(model.rows_built(), built, "a cursor move builds no rows");
        assert!(
            Rc::ptr_eq(&first, &model.rows()),
            "and the rows are the same ones"
        );
        assert_eq!(model.selected(), Some(model.rows()[7].id));
    }

    #[test]
    fn ghosts_are_merged_below_their_rows_in_one_pass() {
        let mut f = fixture();
        let ids: Vec<ItemId> = (0..4)
            .map(|n| add_to(&mut f, Which::Replies, &format!("Item {n}"), "text"))
            .collect();
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        let row = |model: &PanelModel, at: usize| model.rows()[at].clone();
        let ghost = |after: Option<ItemId>, row: Row| Ghost {
            list: f.replies,
            after,
            row,
            step: None,
        };
        let (first, second, third) = (row(&model, 0), row(&model, 1), row(&model, 2));
        // g1 and g2 both after live row 3 (g2 newest); g3 after g1; g4's neighbour is gone.
        let stray = |id: ItemId| {
            let mut r = first.clone();
            r.id = id;
            r
        };
        let (g1, g2, g3, g4) = (
            stray(ItemId::generate()),
            stray(ItemId::generate()),
            stray(ItemId::generate()),
            stray(ItemId::generate()),
        );
        model.ghosts = vec![
            ghost(Some(ids[3]), g1.clone()),
            ghost(Some(ids[3]), g2.clone()),
            ghost(Some(g1.id), g3.clone()),
            ghost(Some(ItemId::generate()), g4.clone()),
            ghost(None, third.clone()),
            ghost(Some(first.id), second.clone()),
        ];
        model.rows_cache.take();
        let order: Vec<ItemId> = model.rows().iter().map(|r| r.id).collect();
        // `third` and `second` are live rows already, so their ghosts are not shown twice.
        assert_eq!(
            order,
            [ids[0], ids[1], ids[2], ids[3], g2.id, g1.id, g3.id, g4.id]
        );
        assert_eq!(model.rows().iter().filter(|r| r.deleted_pending).count(), 4);
    }

    #[test]
    fn it_shows_the_first_board_and_list_with_numbered_rows() {
        let mut f = fixture();
        for n in 0..11 {
            add_to(&mut f, Which::Replies, &format!("Item {n}"), "text");
        }
        let model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        assert_eq!(model.board(), Some(f.board));
        let tabs = model.tabs();
        assert_eq!(tabs.len(), 2);
        assert!(tabs[0].active && !tabs[1].active);
        assert_eq!(tabs[0].accent, Some(ListAccent::Teal));
        let rows = model.rows();
        assert_eq!(rows.len(), 11);
        assert_eq!(rows[0].number, 1);
        assert_eq!(rows[8].number, 9);
        assert_eq!(rows[9].number, 0, "items 10+ have an empty gutter");
        assert!(
            rows.iter().all(|r| r.list.is_none()),
            "no list label inside one list"
        );
    }

    #[test]
    fn a_missing_hint_falls_back_to_the_first() {
        let f = fixture();
        let model = PanelModel::load_cached(
            &f.store,
            Some(BoardId::generate()),
            Some(ListId::generate()),
            &IndexCache::new(),
        )
        .expect("model");
        assert_eq!(model.board(), Some(f.board));
        assert_eq!(model.list().map(|l| l.id), Some(f.replies));
        let other = PanelModel::load_cached(&f.store, None, Some(f.links), &IndexCache::new())
            .expect("model");
        assert_eq!(other.list().map(|l| l.id), Some(f.links));
    }

    #[test]
    fn an_untitled_item_shows_its_first_preview_line() {
        let mut f = fixture();
        add_to(&mut f, Which::Replies, "", "first line\nsecond line");
        let rows = PanelModel::load_cached(&f.store, None, None, &IndexCache::new())
            .expect("model")
            .rows();
        assert_eq!(rows[0].title, "first line");
    }

    #[test]
    fn an_untitled_item_shows_its_text_once() {
        let mut f = fixture();
        add_to(&mut f, Which::Replies, "", "first line\nsecond line");
        add_to(&mut f, Which::Replies, "", "only line");
        add_to(&mut f, Which::Replies, "Named", "body line");
        let rows = PanelModel::load_cached(&f.store, None, None, &IndexCache::new())
            .expect("model")
            .rows();
        let shown: Vec<(&str, &str)> = rows
            .iter()
            .map(|r| (r.title.as_str(), r.preview.as_str()))
            .collect();
        assert!(shown.contains(&("first line", "second line")), "{shown:?}");
        assert!(shown.contains(&("only line", "")), "{shown:?}");
        assert!(shown.contains(&("Named", "body line")), "{shown:?}");
    }

    // A25 guard: the index is built inside the first load (measured well under 50 ms, so it is
    // not deferred). Whatever happens to that timing later, a search typed the moment the model
    // exists must find the library, never an empty "not ready yet" result.
    #[test]
    fn a_search_before_the_index_is_ready_still_finds() {
        let mut f = fixture();
        let id = add_to(&mut f, Which::Replies, "Thanks", "Thanks for your email");
        let cache = IndexCache::new();
        assert_eq!(
            cache.rebuilds(),
            0,
            "nothing is built before the first load"
        );
        let mut model = PanelModel::load_cached(&f.store, None, None, &cache).expect("model");
        model.set_query(&f.store, "thank").unwrap();
        let rows = model.rows();
        assert_eq!(rows.first().map(|r| r.id), Some(id));
    }

    #[test]
    fn search_spans_lists_and_labels_each_row_with_its_list() {
        let mut f = fixture();
        add_to(&mut f, Which::Replies, "Thanks", "Thanks for your email");
        let link = add_to(&mut f, Which::Links, "Docs", "https://example.com/thanks");
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        model.set_query(&f.store, "docs").unwrap();
        let rows = model.rows();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, link);
        assert_eq!(
            rows[0].list.as_ref().map(|l| l.name.as_str()),
            Some("Links")
        );
        assert_eq!(
            rows[0].title_mark,
            Some((String::new(), "Docs".into())),
            "the match in the title is marked, in the title's own case"
        );
        assert!(
            rows[0].list.as_ref().is_some_and(|l| !l.board.is_empty()),
            "a result says which board it lives on"
        );
        model.set_query(&f.store, "   ").unwrap();
        assert!(!model.searching());
        assert!(
            model
                .rows()
                .iter()
                .all(|r| r.list.is_none() && r.title_mark.is_none())
        );
    }

    #[test]
    fn a_search_marks_the_preview_and_names_a_tag_only_when_just_the_tag_matched() {
        let mut f = fixture();
        let both = add_to(
            &mut f,
            Which::Replies,
            "Greeting",
            "Hello, Invoice 7 is due",
        );
        let tagged = add_to(&mut f, Which::Replies, "Other", "nothing here");
        let secret = add_to(&mut f, Which::Replies, "Key", "Invoice secret");
        let tag = Tag::new(Name::new("invoice").expect("name"));
        f.store.insert_tag(&tag).expect("tag");
        for id in [tagged, secret] {
            let mut item = f.store.item(id).expect("item");
            item.tags.insert(tag.id);
            if id == secret {
                item.sensitive = true;
                item.preview.clear();
            }
            f.store.update_item(&item, None).expect("update");
        }
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        model.set_query(&f.store, "invoice").unwrap();
        let rows = model.rows();
        let row = |id| rows.iter().find(|r| r.id == id).expect("row");
        assert_eq!(
            row(both).preview_mark,
            Some(("Hello, ".into(), "Invoice".into(), " 7 is due".into()))
        );
        assert_eq!(row(both).tag_hit, None);
        assert_eq!(row(tagged).preview_mark, None);
        assert_eq!(row(tagged).tag_hit.as_deref(), Some("invoice"));
        assert_eq!(
            row(secret).preview_mark,
            None,
            "a sensitive row shows no mark"
        );
        assert_eq!(row(secret).tag_hit, None, "nor the tag that matched");
        model.set_query(&f.store, "").unwrap();
        assert!(
            model
                .rows()
                .iter()
                .all(|r| r.preview_mark.is_none() && r.tag_hit.is_none())
        );
    }

    #[test]
    fn a_row_carries_its_tag_names_alphabetically_and_a_sensitive_row_none() {
        let mut f = fixture();
        let plain = add_to(&mut f, Which::Replies, "Plain", "nothing");
        let tagged = add_to(&mut f, Which::Replies, "Tagged", "text");
        let secret = add_to(&mut f, Which::Replies, "Key", "hunter2");
        let tags: Vec<Tag> = ["sql", "Billing", "meeting"]
            .iter()
            .map(|n| Tag::new(Name::new(n).expect("name")))
            .collect();
        for t in &tags {
            f.store.insert_tag(t).expect("tag");
        }
        for id in [tagged, secret] {
            let mut item = f.store.item(id).expect("item");
            item.tags.extend(tags.iter().map(|t| t.id));
            item.sensitive = id == secret;
            if item.sensitive {
                item.preview.clear();
            }
            f.store.update_item(&item, None).expect("update");
        }
        let model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        let rows = model.rows();
        let row = |id| rows.iter().find(|r| r.id == id).expect("row");
        assert_eq!(row(tagged).tags, ["Billing", "meeting", "sql"]);
        assert_eq!(row(plain).tags, Vec::<String>::new());
        assert_eq!(
            row(secret).tags,
            Vec::<String>::new(),
            "a sensitive row says no tags"
        );
    }

    #[test]
    fn selection_stops_at_the_ends_and_resets_on_a_new_query() {
        let mut f = fixture();
        let a = add_to(&mut f, Which::Replies, "A", "a");
        let b = add_to(&mut f, Which::Replies, "B", "b");
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        assert_eq!(model.selected(), Some(a));
        model.move_selection(5);
        assert_eq!(model.selected(), Some(b));
        model.move_selection(-9);
        assert_eq!(model.selected(), Some(a));
        model.move_selection(1);
        model.set_query(&f.store, "a").unwrap();
        assert_eq!(model.selected(), Some(a));
        assert_eq!(model.quick_use(1), Some(a));
        assert_eq!(model.quick_use(0), None);
        assert_eq!(model.quick_use(2), None);
    }

    #[test]
    fn a_most_used_list_puts_the_busiest_item_first() {
        let mut f = fixture();
        let quiet = add_to(&mut f, Which::Replies, "Quiet", "q");
        let busy = add_to(&mut f, Which::Replies, "Busy", "b");
        for _ in 0..3 {
            f.store.record_use(busy, at()).expect("use");
        }
        f.store.record_use(quiet, at()).expect("use");
        let mut list = f.store.list(f.replies).expect("list");
        list.sort = Sort::MOST_USED;
        f.store.update_list(&list).expect("update");
        let rows = PanelModel::load_cached(&f.store, None, None, &IndexCache::new())
            .expect("model")
            .rows();
        assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), [busy, quiet]);
    }

    /// M19: a refresh (an edit saved, an item moved) keeps the selection on the same item even when the
    /// list's sort order moves it.
    #[test]
    fn a_refresh_keeps_the_selection_on_the_same_item_when_the_sort_moves_it() {
        let mut f = fixture();
        let a = add_to(&mut f, Which::Replies, "A", "a");
        let b = add_to(&mut f, Which::Replies, "B", "b");
        let c = add_to(&mut f, Which::Replies, "C", "c");
        for (id, uses) in [(a, 3), (b, 2), (c, 1)] {
            for _ in 0..uses {
                f.store.record_use(id, at()).expect("use");
            }
        }
        let mut list = f.store.list(f.replies).expect("list");
        list.sort = Sort::MOST_USED;
        f.store.update_list(&list).expect("update");
        let mut model =
            PanelModel::load_cached(&f.store, Some(f.board), Some(f.replies), &IndexCache::new())
                .expect("model");
        model.select_item(b);
        assert_eq!(model.selected(), Some(b));
        for _ in 0..5 {
            f.store.record_use(c, at()).expect("use");
        }
        model.refresh(&f.store).expect("refresh");
        assert_eq!(model.rows()[0].id, c, "the sort moved C to the top");
        assert_eq!(model.selected(), Some(b), "the selection stayed on B");
    }

    #[test]
    fn an_empty_panel_has_no_selection() {
        let store = Store::open_in_memory().expect("store");
        let mut model =
            PanelModel::load_cached(&store, None, None, &IndexCache::new()).expect("model");
        assert!(model.rows().is_empty() && model.tabs().is_empty());
        model.move_selection(1);
        assert_eq!(model.selected(), None);
    }

    #[test]
    fn pinned_items_of_the_board_are_listed_across_lists() {
        let mut f = fixture();
        let id = add_to(&mut f, Which::Links, "Docs", "x");
        let mut item = f.store.item(id).expect("item");
        item.pinned = true;
        f.store.update_item(&item, None).expect("update");
        let model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        assert_eq!(model.pinned().len(), 1);
        assert!(model.pinned()[0].pinned);
    }

    #[test]
    fn the_footer_and_use_label_follow_the_target() {
        let f = fixture();
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        assert_eq!(model.footer(), Footer::Copies);
        assert_eq!(model.use_label(), UseLabel::Copy);
        model.set_target(Some(target("OUTLOOK.EXE", Focus::Caret)));
        assert_eq!(
            model.footer(),
            Footer::PastesInto {
                app: "Outlook".into(),
                title: "New message".into()
            }
        );
        assert_eq!(model.use_label(), UseLabel::Paste);
        model.set_target(Some(target("OUTLOOK.EXE", Focus::None)));
        assert_eq!(model.use_label(), UseLabel::Copy);
        model.set_target(Some(target("OUTLOOK.EXE", Focus::Caret)));
        model.set_policy(Policy {
            no_paste_apps: vec!["outlook.exe".into()],
        });
        assert_eq!(model.footer(), Footer::Copies);
    }

    #[test]
    fn a_programs_own_paste_key_decides_the_route() {
        use snipdeck_platform::keys::PasteKey;
        let f = fixture();
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        model.set_target(Some(target("wt.exe", Focus::Caret)));
        let key = |model: &PanelModel| match model.route() {
            Route::Paste { key } => Some(key),
            Route::Copy(_) => None,
        };
        assert_eq!(key(&model), Some(PasteKey::CtrlV), "nothing says otherwise");
        model.set_paste_rules(vec![PasteRule {
            exe: "WT.exe".into(),
            key: PasteKey::CtrlShiftV,
        }]);
        assert_eq!(key(&model), Some(PasteKey::CtrlShiftV));
        // The built-in terminals are rules in the settings, not a second table.
        model.set_target(Some(target("mintty.exe", Focus::Caret)));
        assert_eq!(key(&model), Some(PasteKey::CtrlV));
    }

    #[test]
    fn select_list_switches_lists_and_ends_the_search() {
        let mut f = fixture();
        add_to(&mut f, Which::Replies, "Thanks", "thanks");
        let docs = add_to(&mut f, Which::Links, "Docs", "https://example.com");
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        model.set_target(Some(target("OUTLOOK.EXE", Focus::Caret)));
        model.set_query(&f.store, "thanks").unwrap();
        model.select_list(&f.store, f.links).expect("select");
        assert_eq!(model.list().map(|l| l.id), Some(f.links));
        assert!(!model.searching());
        assert_eq!(
            model.rows().iter().map(|r| r.id).collect::<Vec<_>>(),
            [docs]
        );
        assert_eq!(model.use_label(), UseLabel::Paste, "the Target survives");
        assert!(model.tabs()[1].active);
    }

    #[test]
    fn select_board_shows_that_boards_first_list() {
        let mut f = fixture();
        let other = Board::new(Name::new("Home").expect("name"), at());
        f.store
            .insert_board(&other, Placement::Last)
            .expect("board");
        let list = List::new(other.id, Name::new("Chores").expect("n"), at());
        f.store.insert_list(&list, Placement::Last).expect("list");
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        model.select_board(&f.store, other.id).expect("select");
        assert_eq!(model.board(), Some(other.id));
        assert_eq!(model.list().map(|l| l.id), Some(list.id));
        assert_eq!(model.tabs().len(), 1);
    }

    #[test]
    fn refresh_keeps_the_view_but_sees_new_data() {
        let mut f = fixture();
        let a = add_to(&mut f, Which::Replies, "A", "alpha");
        let b = add_to(&mut f, Which::Replies, "B", "beta");
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        model.set_policy(Policy {
            no_paste_apps: vec!["x.exe".into()],
        });
        model.move_selection(1);
        assert_eq!(model.selected(), Some(b));
        let mut list = f.store.list(f.replies).expect("list");
        list.sort = Sort::MOST_USED;
        f.store.update_list(&list).expect("update");
        f.store.record_use(a, at()).expect("use");
        model.refresh(&f.store).expect("refresh");
        assert_eq!(
            model.rows().iter().map(|r| r.id).collect::<Vec<_>>(),
            [a, b]
        );
        assert_eq!(
            model.selected_position(),
            Some(1),
            "the selection stays put"
        );
        model.set_query(&f.store, "alp").unwrap();
        model.refresh(&f.store).expect("refresh");
        assert!(model.searching(), "the search survives a refresh");
        assert_eq!(model.selected_position(), Some(0));
    }

    #[test]
    fn friendly_names_drop_the_extension_and_fix_the_case() {
        assert_eq!(friendly_app_name("OUTLOOK.EXE"), "Outlook");
        assert_eq!(friendly_app_name("notepad++.exe"), "Notepad++");
        assert_eq!(friendly_app_name("C:\\Windows\\notepad.exe"), "Notepad");
        assert_eq!(friendly_app_name(""), "");
    }

    #[test]
    fn friendly_names_are_the_ones_people_know() {
        // PANEL-15: the file stem alone gave "Winword", "Msedge", "Windowsterminal".
        for (exe, name) in [
            ("WINWORD.EXE", "Word"),
            ("POWERPNT.EXE", "PowerPoint"),
            ("msedge.exe", "Microsoft Edge"),
            ("WindowsTerminal.exe", "Windows Terminal"),
            ("ApplicationFrameHost.exe", "Windows app"),
            ("ms-teams.exe", "Microsoft Teams"),
            ("explorer.Exe", "File Explorer"),
            ("Slack.exe", "Slack"),
            ("MyCoolApp.exe", "My Cool App"),
            ("C:\\Program Files\\Mozilla\\firefox.exe", "Firefox"),
        ] {
            assert_eq!(friendly_app_name(exe), name, "{exe}");
        }
    }

    #[test]
    fn a_programs_own_name_beats_the_one_made_from_its_file_name() {
        // Not in the table: before the platform has read it, the name is made from the file.
        assert_eq!(friendly_app_name("zzacmetool.exe"), "Zzacmetool");
        snipdeck_platform::app_names::remember(r"C:\Acme\ZzAcmeTool.exe", "Acme Toolbox 2");
        assert_eq!(friendly_app_name("zzacmetool.exe"), "Acme Toolbox 2");
        assert_eq!(
            friendly_app_name(r"D:\other\ZZACMETOOL.EXE"),
            "Acme Toolbox 2"
        );
        // The hand-written names stay first: a Store app's host says nothing about the app.
        snipdeck_platform::app_names::remember(
            "ApplicationFrameHost.exe",
            "Application Frame Host",
        );
        assert_eq!(friendly_app_name("ApplicationFrameHost.exe"), "Windows app");
    }

    fn five(f: &mut Fixture) -> Vec<ItemId> {
        (0..5)
            .map(|n| add_to(f, Which::Replies, &format!("Item {n}"), "text"))
            .collect()
    }

    #[test]
    fn ctrl_click_toggles_and_shift_click_extends_from_the_anchor() {
        let mut f = fixture();
        let ids = five(&mut f);
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        assert_eq!(model.marked_count(), 0);
        model.mark(1, SelectMode::Toggle);
        model.mark(3, SelectMode::Toggle);
        assert_eq!(model.marked_ids(), vec![ids[1], ids[3]]);
        model.mark(1, SelectMode::Toggle);
        assert_eq!(
            model.marked_ids(),
            vec![ids[3]],
            "a second Ctrl+click unmarks"
        );
        model.mark(0, SelectMode::Extend);
        assert_eq!(
            model.marked_ids(),
            ids[0..=1].to_vec(),
            "from the anchor (the last click, row 1) up to row 0"
        );
        assert!(model.rows()[1].marked);
    }

    #[test]
    fn shift_arrows_extend_from_the_cursor_row_and_stop_at_the_ends() {
        let mut f = fixture();
        let ids = five(&mut f);
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        model.extend_marks(1);
        model.extend_marks(1);
        assert_eq!(model.marked_ids(), ids[0..=2].to_vec());
        assert_eq!(model.selected(), Some(ids[2]));
        model.extend_marks(-1);
        assert_eq!(
            model.marked_ids(),
            ids[0..=1].to_vec(),
            "shrinks back toward the anchor"
        );
        for _ in 0..9 {
            model.extend_marks(1);
        }
        assert_eq!(model.marked_count(), 5);
    }

    #[test]
    fn select_all_and_clear_and_a_search_end_the_selection() {
        let mut f = fixture();
        five(&mut f);
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        model.mark_all();
        assert_eq!(model.marked_count(), 5);
        model.clear_marks();
        assert_eq!(model.marked_count(), 0);
        model.mark_all();
        model.set_query(&f.store, "Item 2").unwrap();
        assert_eq!(model.marked_count(), 0, "typing a query clears the marks");
    }

    #[test]
    fn an_action_on_a_marked_row_applies_to_all_marked_rows() {
        let mut f = fixture();
        let ids = five(&mut f);
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        model.mark(1, SelectMode::Toggle);
        model.mark(2, SelectMode::Toggle);
        assert_eq!(model.targets(2), vec![ids[1], ids[2]]);
        assert_eq!(model.targets(4), vec![ids[4]], "an unmarked row acts alone");
    }

    #[test]
    fn a_refresh_keeps_the_marks_of_items_still_shown() {
        let mut f = fixture();
        let ids = five(&mut f);
        let mut model =
            PanelModel::load_cached(&f.store, None, None, &IndexCache::new()).expect("model");
        model.mark(0, SelectMode::Toggle);
        model.mark(1, SelectMode::Toggle);
        f.store
            .atomically(|b| b.trash(snipdeck_store::Trashable::Item(ids[0]), at()))
            .expect("trash");
        model.refresh(&f.store).expect("refresh");
        assert_eq!(model.marked_ids(), vec![ids[1]]);
    }
}
