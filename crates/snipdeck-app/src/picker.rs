//! The Picker's state (SPEC 5.2, DESIGN.md §5 Picker): search over every board and list, the
//! scope (all, the board the Panel shows, pinned), and the keyboard selection. Pure data: the
//! binding copies it into the `PickerWindow`, and the controller turns "use row N" into a use.
//!
//! Like the Panel, matching runs in memory over title, tags and the start of the content.

use std::collections::HashMap;
use std::rc::Rc;

use crate::{
    index_cache::{IndexCache, Snapshot},
    search_mark::{self, Marks},
};
use snipdeck_core::search::{BodyMatches, Query};
use snipdeck_core::{BoardId, Item, ItemId, ItemKind, ListAccent, ListId, TagId};
use snipdeck_store::{BoardRepo, ItemRepo, ListRepo, TagRepo, TriggerRepo};

/// How many results the Picker shows (the window scrolls past nine).
pub const RESULT_LIMIT: usize = 50;

/// What a search covers. Tab cycles through these in this order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Scope {
    /// Every board.
    #[default]
    All,
    /// The board the Panel was showing when the Picker opened.
    Board,
    /// The list the Panel was showing when the Picker opened.
    List,
    /// Pinned items, on any board.
    Pinned,
    /// Items that have been used at least once, most recent first when nothing is typed.
    Recent,
    /// Items carrying one tag; the tag is chosen with [`PickerModel::next_tag`].
    Tag,
}

/// One result row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The item.
    pub id: ItemId,
    /// What it holds.
    pub kind: ItemKind,
    /// Masked and locked in the card.
    pub sensitive: bool,
    /// The title, or the first line of the preview when the item has none.
    pub title: String,
    /// The text preview; shown masked for sensitive items.
    pub preview: String,
    /// The board it lives on.
    pub board: String,
    /// The list it lives in.
    pub list: String,
    /// The list's colour, if it has one.
    pub accent: Option<ListAccent>,
    /// In a search: where the query matched (shared-look spec decision 3).
    pub marks: Marks,
}

/// Where an item lives: positions into the cache's snapshot, so opening the Picker copies no item.
struct Place {
    /// Index of the item in [`Snapshot::all`](crate::index_cache::Snapshot::all).
    item: usize,
    /// Index of its board in [`Snapshot::boards`](crate::index_cache::Snapshot::boards), and of its list in that board's lists.
    board_at: usize,
    list_at: usize,
}

/// The Picker's state.
pub struct PickerModel {
    /// Every live item, in library order (board, list, manual order).
    places: Vec<Place>,
    /// The library as the cache read it (the items and the names the rows show).
    snapshot: Rc<Snapshot>,
    /// Position in `places` of each item: built once when the Picker opens, not on every key.
    positions: HashMap<ItemId, usize>,
    /// Positions in `places` with nothing typed (used last first, then most used): sorted once.
    recent_order: Vec<usize>,
    /// Positions in `places` of what was used in the program in front, used last first: listed
    /// ahead of `recent_order` while nothing is typed.
    here: Vec<usize>,
    /// The items whose full content holds each word of the query (the store's full-text index).
    body: BodyMatches,
    /// The board the Panel showed when the Picker opened (the "This board" scope).
    board: Option<BoardId>,
    /// The list the Panel showed when the Picker opened (the "This list" scope).
    list: Option<ListId>,
    /// The search found more than [`RESULT_LIMIT`] items and the rest were cut.
    more: bool,
    /// The tags some item carries, by name: what the tag scope steps through.
    tags: Vec<(TagId, String)>,
    /// The tag the tag scope covers (one of `tags`), once chosen.
    tag: Option<TagId>,
    query: String,
    scope: Scope,
    /// Positions in `places` of the current results, best first.
    results: Vec<usize>,
    /// The tag that matched, for the results where one did (by position in `places`).
    tag_hits: HashMap<usize, String>,
    selected: usize,
}

impl std::fmt::Debug for PickerModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PickerModel")
            .field("scope", &self.scope)
            .field("results", &self.results.len())
            .finish_non_exhaustive()
    }
}

impl PickerModel {
    /// Reads the whole library through `cache` (read again only when the library changed since).
    /// `board` is the board the Panel shows, for the "This board" scope. Starts with an empty
    /// query, the All scope and the first row selected. Builds the search index if it is not built
    /// yet, so the first key does not.
    ///
    /// # Errors
    ///
    /// Any store error.
    pub fn load_cached<S>(
        store: &S,
        board: Option<BoardId>,
        cache: &IndexCache,
    ) -> snipdeck_store::Result<Self>
    where
        S: BoardRepo + ListRepo + ItemRepo + TagRepo + TriggerRepo,
    {
        let snapshot = cache.snapshot(store)?;
        let mut by_list: HashMap<ListId, Vec<usize>> = HashMap::new();
        for (n, item) in snapshot.all.iter().enumerate() {
            by_list.entry(item.list_id).or_default().push(n);
        }
        let mut places = Vec::with_capacity(snapshot.all.len());
        for (board_at, (_, lists)) in snapshot.boards.iter().enumerate() {
            for (list_at, l) in lists.iter().enumerate() {
                for item in by_list.remove(&l.id).unwrap_or_default() {
                    places.push(Place {
                        item,
                        board_at,
                        list_at,
                    });
                }
            }
        }
        let positions = places
            .iter()
            .enumerate()
            .map(|(n, p)| (snapshot.all[p.item].id, n))
            .collect();
        // Nothing typed: what was used most recently first, then most used, then library order.
        let mut recent_order: Vec<usize> = (0..places.len()).collect();
        recent_order.sort_by_key(|n| {
            let item = &snapshot.all[places[*n].item];
            (
                std::cmp::Reverse(item.last_used_at),
                std::cmp::Reverse(item.use_count),
            )
        });
        let carried: std::collections::HashSet<TagId> = snapshot
            .all
            .iter()
            .flat_map(|item| item.tags.iter().copied())
            .collect();
        // `TagRepo::tags` answers by name, ignoring case.
        let tags = store
            .tags()?
            .into_iter()
            .filter(|t| carried.contains(&t.id))
            .map(|t| (t.id, t.name.as_str().to_owned()))
            .collect();
        let mut model = Self {
            places,
            positions,
            recent_order,
            here: Vec::new(),
            snapshot,
            body: BodyMatches::default(),
            board,
            list: None,
            more: false,
            tags,
            tag: None,
            query: String::new(),
            scope: Scope::All,
            results: Vec::new(),
            tag_hits: HashMap::new(),
            selected: 0,
        };
        model.search();
        // The Picker is opened to search: the index is built now, inside the open budget, and
        // not at the first key (audit 2026-12-20 A3-3). A no-op when the Panel's idle warm-up
        // or an earlier search already built it.
        cache.warm();
        Ok(model)
    }

    fn item(&self, place: &Place) -> &Item {
        &self.snapshot.all[place.item]
    }

    fn board_of(&self, place: &Place) -> &snipdeck_core::Board {
        &self.snapshot.boards[place.board_at].0
    }

    fn list_of(&self, place: &Place) -> &snipdeck_core::List {
        &self.snapshot.boards[place.board_at].1[place.list_at]
    }

    fn in_scope(&self, place: &Place) -> bool {
        match self.scope {
            Scope::All => true,
            Scope::Board => Some(self.board_of(place).id) == self.board,
            Scope::List => Some(self.list_of(place).id) == self.list,
            Scope::Pinned => snipdeck_core::ViewFilter::pinned_only().matches(
                self.item(place),
                false,
                &snipdeck_core::TagTree::default(),
            ),
            Scope::Recent => self.item(place).last_used_at.is_some(),
            Scope::Tag => self
                .tag
                .is_some_and(|tag| self.item(place).tags.contains(&tag)),
        }
    }

    fn search(&mut self) {
        let in_scope = |n: &usize| self.in_scope(&self.places[*n]);
        let mut tag_hits = HashMap::new();
        self.results = if self.query.trim().is_empty() {
            // The Recent scope is a history: it stays in the order things were used.
            let here: &[usize] = if self.scope == Scope::Recent {
                &[]
            } else {
                &self.here
            };
            here.iter()
                .chain(self.recent_order.iter().filter(|n| !here.contains(n)))
                .copied()
                .filter(in_scope)
                .collect()
        } else {
            self.snapshot
                .index()
                .query(&Query::parse(&self.query), &self.body, self.places.len())
                .iter()
                .filter_map(|hit| {
                    let n = self.positions.get(&hit.id).copied()?;
                    if let Some(tag) = &hit.tag {
                        tag_hits.insert(n, tag.clone());
                    }
                    Some(n)
                })
                .filter(in_scope)
                .collect()
        };
        self.tag_hits = tag_hits;
        self.more = self.results.len() > RESULT_LIMIT;
        self.results.truncate(RESULT_LIMIT);
        self.selected = 0;
    }

    /// Lists `items` (used last first in the program in front) ahead of the rest while nothing
    /// is typed. Ids no longer in the library are passed over.
    #[must_use]
    pub fn with_used_here(mut self, items: &[ItemId]) -> Self {
        self.here = items
            .iter()
            .filter_map(|id| self.positions.get(id).copied())
            .collect();
        self.search();
        self
    }

    /// Sets the list the "This list" scope covers (the one the Panel shows).
    #[must_use]
    pub fn with_list(mut self, list: Option<ListId>) -> Self {
        self.list = list;
        self.search();
        self
    }

    /// Whether results were cut at [`RESULT_LIMIT`].
    #[must_use]
    pub const fn more(&self) -> bool {
        self.more
    }

    /// The list the "This list" scope covers.
    #[must_use]
    pub const fn list(&self) -> Option<ListId> {
        self.list
    }

    /// Whether the "This list" scope has a list to cover.
    #[must_use]
    pub const fn has_list(&self) -> bool {
        self.list.is_some()
    }

    /// The names the search suggestions are made of.
    #[must_use]
    pub fn suggest_index(&self) -> Rc<crate::search_suggest::Index> {
        self.snapshot.suggest()
    }

    /// Sets the search text and looks its words up in the full content (the store's full-text
    /// index); the selection returns to the first row.
    ///
    /// # Errors
    ///
    /// Any store error from the lookup; the text is kept and only the in-memory fields match.
    pub fn set_query<S: ItemRepo>(&mut self, store: &S, query: &str) -> snipdeck_store::Result<()> {
        query.clone_into(&mut self.query);
        self.body = BodyMatches::default();
        let looked_up = if self.query.trim().is_empty() {
            Ok(())
        } else {
            store
                .search(&Query::parse(&self.query))
                .map(|body| self.body = body)
        };
        self.search();
        looked_up
    }

    /// Sets the scope; the selection returns to the first row. The tag scope opens on the tag it
    /// had, or on the first one.
    pub fn set_scope(&mut self, scope: Scope) {
        self.scope = scope;
        if scope == Scope::Tag && !self.tags.iter().any(|(id, _)| Some(*id) == self.tag) {
            self.tag = self.tags.first().map(|(id, _)| *id);
        }
        self.search();
    }

    /// Whether any item carries a tag, so the tag scope has something to cover.
    #[must_use]
    pub fn has_tags(&self) -> bool {
        !self.tags.is_empty()
    }

    /// The tag the tag scope covers, to open on again.
    #[must_use]
    pub const fn tag(&self) -> Option<TagId> {
        self.tag
    }

    /// Chooses the tag the tag scope covers (ignored when no item carries it).
    pub fn set_tag(&mut self, tag: Option<TagId>) {
        if tag.is_some_and(|t| self.tags.iter().any(|(id, _)| *id == t)) {
            self.tag = tag;
            self.search();
        }
    }

    /// The tag's name, or nothing when none is chosen.
    #[must_use]
    pub fn tag_name(&self) -> &str {
        self.tags
            .iter()
            .find(|(id, _)| Some(*id) == self.tag)
            .map_or("", |(_, name)| name.as_str())
    }

    /// Steps the tag scope to the next tag (`dir` 1) or the one before (`dir` -1), wrapping.
    pub fn next_tag(&mut self, dir: isize) {
        let n = self.tags.len();
        if n == 0 {
            return;
        }
        let at = self
            .tags
            .iter()
            .position(|(id, _)| Some(*id) == self.tag)
            .unwrap_or(0);
        let step = if dir < 0 { n - 1 } else { 1 };
        self.tag = Some(self.tags[(at + step) % n].0);
        self.search();
    }

    /// The search text.
    #[must_use]
    pub fn query(&self) -> &str {
        &self.query
    }

    /// What the search covers.
    #[must_use]
    pub fn scope(&self) -> Scope {
        self.scope
    }

    /// The results, best first, at most [`RESULT_LIMIT`].
    #[must_use]
    pub fn rows(&self) -> Vec<Entry> {
        self.results
            .iter()
            .map(|n| {
                let p = &self.places[*n];
                let item = self.item(p);
                let (title, preview) = crate::panel::card_texts(item);
                Entry {
                    id: item.id,
                    kind: item.kind,
                    sensitive: item.sensitive,
                    marks: search_mark::marks(
                        &title,
                        &preview,
                        item.sensitive,
                        self.tag_hits.get(n).map(String::as_str),
                        &self.query,
                    ),
                    title,
                    preview,
                    board: self.board_of(p).name.as_str().to_owned(),
                    list: self.list_of(p).name.as_str().to_owned(),
                    accent: self.list_of(p).accent,
                }
            })
            .collect()
    }

    /// The item in result row `index`.
    #[must_use]
    pub fn item_at(&self, index: usize) -> Option<ItemId> {
        self.results
            .get(index)
            .map(|n| self.item(&self.places[*n]).id)
    }

    /// The item for quick-use number `n` (1 to 9).
    #[must_use]
    pub fn quick_use(&self, n: u8) -> Option<ItemId> {
        if !(1..=9).contains(&n) {
            return None;
        }
        self.item_at(usize::from(n) - 1)
    }

    /// The keyboard-selected row (0 when there are no results).
    #[must_use]
    pub fn selected(&self) -> usize {
        self.selected.min(self.results.len().saturating_sub(1))
    }

    /// Moves the selection by `delta` rows, stopping at the ends.
    pub fn move_selection(&mut self, delta: isize) {
        let last = self.results.len().saturating_sub(1);
        self.selected = self.selected().saturating_add_signed(delta).min(last);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;
    use snipdeck_core::{Content, Format, Formats, Inline, List, Name, Placement, Timestamp};
    use snipdeck_store::Store;

    fn now() -> Timestamp {
        "2026-10-18T09:00:00Z".parse().expect("timestamp")
    }

    fn model() -> (Store, PickerModel) {
        let store = demo::store(now()).expect("demo store");
        let work = store.boards().expect("boards")[0].id;
        let model =
            PickerModel::load_cached(&store, Some(work), &IndexCache::new()).expect("model");
        (store, model)
    }

    fn titles(model: &PickerModel) -> Vec<String> {
        model.rows().into_iter().map(|e| e.title).collect()
    }

    #[test]
    fn it_opens_on_every_item_of_every_board_with_where_each_lives() {
        let (_, m) = model();
        let rows = m.rows();
        assert_eq!(rows.len(), 11);
        assert_eq!((m.scope(), m.query(), m.selected()), (Scope::All, "", 0));
        let shopping = rows
            .iter()
            .find(|r| r.title == "Shopping list")
            .expect("row");
        assert_eq!(
            (shopping.board.as_str(), shopping.list.as_str()),
            ("Personal", "Errands")
        );
        assert_eq!(shopping.accent, Some(ListAccent::Green));
        let secret = rows
            .iter()
            .find(|r| r.title == "Server password")
            .expect("row");
        assert!(secret.sensitive);
    }

    #[test]
    fn with_no_query_what_was_used_most_recently_comes_first() {
        let (mut store, m) = model();
        let office = m
            .rows()
            .into_iter()
            .find(|r| r.title == "Office")
            .expect("row")
            .id;
        let thanks = m
            .rows()
            .into_iter()
            .find(|r| r.title == "Thanks, received")
            .expect("row")
            .id;
        store.record_use(office, now()).expect("use");
        store
            .record_use(thanks, "2026-10-18T09:05:00Z".parse().expect("time"))
            .expect("use");
        store
            .record_use(thanks, "2026-10-18T09:06:00Z".parse().expect("time"))
            .expect("use");
        let m = PickerModel::load_cached(&store, None, &IndexCache::new()).expect("model");
        assert_eq!(m.item_at(0), Some(thanks));
        assert_eq!(m.item_at(1), Some(office));
    }

    #[test]
    fn a_search_marks_the_match_and_no_query_marks_nothing() {
        let (store, mut m) = model();
        assert!(m.rows().iter().all(|r| r.marks == Marks::default()));
        m.set_query(&store, "shopping").unwrap();
        let rows = m.rows();
        assert_ne!(rows.len(), 0, "the picker shows rows");
        assert!(
            rows.iter().all(|r| r.marks.title.is_some()
                || r.marks.preview.is_some()
                || r.marks.tag.is_some()),
            "every hit shows where it matched"
        );
    }

    #[test]
    fn typing_searches_all_boards_and_resets_the_selection() {
        let (store, mut m) = model();
        m.move_selection(3);
        assert_eq!(m.selected(), 3);
        m.set_query(&store, "shopping").unwrap();
        assert_eq!(titles(&m), ["Shopping list"]);
        assert_eq!(m.selected(), 0);
        m.set_query(&store, "zzzzqq").unwrap();
        assert_eq!(m.rows(), Vec::new());
        assert_eq!(m.item_at(0), None);
        m.set_query(&store, "  ").unwrap();
        assert_eq!(m.rows().len(), 11);
    }

    #[test]
    fn scopes_narrow_the_search_to_the_board_or_the_pinned_items() {
        let (store, mut m) = model();
        m.set_scope(Scope::Board);
        assert_eq!(m.rows().len(), 10, "Work has ten items");
        assert!(m.rows().iter().all(|r| r.board == "Work"));
        m.set_scope(Scope::Pinned);
        let mut pinned = titles(&m);
        pinned.sort();
        assert_eq!(pinned, ["Home address", "Retry helper", "Thanks, received"]);

        // The scope applies to a query too.
        m.set_scope(Scope::Board);
        m.set_query(&store, "shopping").unwrap();
        assert!(m.rows().is_empty(), "Shopping list is on the other board");
        m.set_scope(Scope::All);
        assert_eq!(titles(&m), ["Shopping list"]);
        m.set_query(&store, "home").unwrap();
        m.set_scope(Scope::Pinned);
        assert_eq!(titles(&m), ["Home address"]);
    }

    #[test]
    fn the_recent_scope_holds_only_items_that_were_used_latest_first() {
        let mut store = demo::store(now()).expect("demo store");
        let work = store.boards().expect("boards")[0].id;
        let load = |s: &Store| PickerModel::load_cached(s, Some(work), &IndexCache::new());
        let mut m = load(&store).expect("model");
        m.set_scope(Scope::Recent);
        assert!(
            m.rows().is_empty(),
            "nothing has been used in a fresh library"
        );

        // Two uses, the later one second: it comes first.
        m.set_scope(Scope::All);
        let ids: Vec<_> = m.rows().iter().take(2).map(|r| r.id).collect();
        let earlier = now();
        let later: Timestamp = "2026-10-18T10:00:00Z".parse().expect("timestamp");
        store.record_use(ids[0], earlier).expect("use");
        store.record_use(ids[1], later).expect("use");
        let mut m = load(&store).expect("model");
        m.set_scope(Scope::Recent);
        let rows: Vec<_> = m.rows().iter().map(|r| r.id).collect();
        assert_eq!(rows, [ids[1], ids[0]]);

        // A query narrows inside the scope.
        m.set_query(&store, "zzzz-nothing").unwrap();
        assert!(m.rows().is_empty(), "no match, no rows");
    }

    #[test]
    fn the_tag_scope_holds_one_tag_and_cycles_through_the_tags_in_use() {
        use snipdeck_core::{Name, Tag};
        let mut store = demo::store(now()).expect("demo store");
        let work = store.boards().expect("boards")[0].id;
        let ids: Vec<_> = {
            let m =
                PickerModel::load_cached(&store, Some(work), &IndexCache::new()).expect("model");
            m.rows().iter().take(3).map(|r| r.id).collect()
        };
        let (beta, alpha, unused) = (
            Tag::new(Name::new("beta").expect("name")),
            Tag::new(Name::new("alpha").expect("name")),
            Tag::new(Name::new("zeta").expect("name")),
        );
        for tag in [&beta, &alpha, &unused] {
            store.insert_tag(tag).expect("tag");
        }
        for (id, tag) in [(ids[0], &beta), (ids[1], &alpha), (ids[2], &beta)] {
            let mut item = store.item(id).expect("item");
            item.tags.insert(tag.id);
            store.update_item(&item, None).expect("update");
        }
        let mut m =
            PickerModel::load_cached(&store, Some(work), &IndexCache::new()).expect("model");
        assert!(m.has_tags());
        // Tags in use, by name: alpha (one item), then beta (two); zeta carries nothing.
        m.set_scope(Scope::Tag);
        assert_eq!(m.tag_name(), "alpha");
        assert_eq!(m.rows().len(), 1);
        m.next_tag(1);
        assert_eq!(m.tag_name(), "beta");
        assert_eq!(m.rows().len(), 2);
        m.next_tag(1);
        assert_eq!(m.tag_name(), "alpha", "wraps around");
        m.next_tag(-1);
        assert_eq!(m.tag_name(), "beta", "and back");
        // A query narrows inside the tag.
        m.set_query(&store, "zzzz-nothing").unwrap();
        assert!(m.rows().is_empty(), "no row matches");
    }

    #[test]
    fn the_tag_scope_without_tags_in_use_is_empty() {
        let (_, mut m) = model();
        assert!(!m.has_tags());
        m.set_scope(Scope::Tag);
        assert_eq!(m.rows(), Vec::new());
        assert_eq!(m.tag_name(), "");
    }

    #[test]
    fn the_board_scope_without_a_board_is_empty() {
        let store = demo::store(now()).expect("demo store");
        let mut m = PickerModel::load_cached(&store, None, &IndexCache::new()).expect("model");
        m.set_scope(Scope::Board);
        assert_eq!(m.rows(), Vec::new());
    }

    #[test]
    fn the_selection_stops_at_both_ends_and_quick_use_counts_rows() {
        let (store, mut m) = model();
        m.move_selection(-4);
        assert_eq!(m.selected(), 0);
        m.move_selection(100);
        assert_eq!(m.selected(), 10);
        m.move_selection(-1);
        assert_eq!(m.selected(), 9);
        assert_eq!(m.quick_use(1), m.item_at(0));
        assert_eq!(m.quick_use(9), m.item_at(8));
        assert_eq!(m.quick_use(0), None);
        assert_eq!(m.quick_use(10), None);

        m.set_query(&store, "zzzzqq").unwrap();
        m.move_selection(5);
        assert_eq!(m.selected(), 0, "no results, no selection to move");
    }

    #[test]
    fn a_big_library_shows_the_best_fifty() {
        let mut store = Store::open_in_memory().expect("store");
        let board = snipdeck_core::Board::new(Name::new("B").expect("name"), now());
        store.insert_board(&board, Placement::Last).expect("board");
        let list = List::new(board.id, Name::new("L").expect("name"), now());
        store.insert_list(&list, Placement::Last).expect("list");
        for n in 0..(RESULT_LIMIT + 10) {
            let item = Item::new(list.id, format!("Snippet {n}"), ItemKind::Text, now());
            let content = Content::Inline(Inline::new(b"x".to_vec()).expect("inline"));
            let formats = Formats::new(vec![Format::Text(content)]).expect("formats");
            store
                .insert_item(&item, &formats, Placement::Last)
                .expect("item");
        }
        let mut m = PickerModel::load_cached(&store, Some(board.id), &IndexCache::new())
            .expect("model")
            .with_list(Some(list.id));
        assert_eq!(m.rows().len(), RESULT_LIMIT);
        m.set_query(&store, "snippet").unwrap();
        assert_eq!(m.rows().len(), RESULT_LIMIT);
        assert!(m.more());
        m.set_query(&store, "snippet 7").unwrap();
        assert!(!m.more(), "a narrower search fits");
        // PANEL-23: the list scope covers the list the Panel showed.
        m.set_query(&store, "").unwrap();
        m.set_scope(Scope::List);
        assert_eq!(m.rows().len(), RESULT_LIMIT);
    }

    #[test]
    fn the_list_scope_covers_the_panels_list_and_is_empty_without_one() {
        let (store, m) = model();
        let board = store.boards().expect("boards")[0].id;
        let lists = store.lists(board).expect("lists");
        let mut m = m.with_list(Some(lists[0].id));
        m.set_scope(Scope::List);
        let in_first = m.rows().len();
        assert!(in_first > 0 && in_first < 10, "one list of the Work board");
        assert!(m.rows().iter().all(|r| r.list == lists[0].name.as_str()));
        let mut none = m.with_list(None);
        none.set_scope(Scope::List);
        assert_eq!(none.rows(), Vec::new());
        assert!(!none.has_list());
    }
}
