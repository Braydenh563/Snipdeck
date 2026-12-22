//! The two halves of an import. A source (archive, folder, Ditto, ...) is first *decoded* into a
//! [`Decoded`]: a validated, owned plan that needs no library, so it can be built on a worker
//! thread. It is then either [previewed](Decoded::preview) (read-only: nothing is written) or
//! [applied](Decoded::apply) in one short transaction on the thread that owns the library.
//!
//! Duplicates are decided against a set of content hashes, [`Known`]: the caller passes one
//! read from a snapshot (so the slow pass over the library happens off the UI thread) or `None`
//! to read it from the library at hand.

use std::collections::{HashMap, HashSet};

use snipdeck_core::TriggerIndex;
use snipdeck_store::name_key;

use crate::{
    error::{Error, Result},
    import::{ImportOptions, MergeStrategy, Triggers},
    plan::{AssetRef, Library, Plan, apply, existing_hashes, hash_formats, note_trigger},
    report::{ImportReport, MAX_TRIGGERS_LISTED, Note, Warning},
};

/// Where an item sits and what it is: board name, list name (both as [`name_key`]), title and
/// content hash.
type Placed = (String, String, String, [u8; 32]);

/// What a library holds, for skipping duplicates: the content hashes of its items (a foreign
/// import skips by content alone) and, for each place, title and content, how many items are
/// there (a restore matches its own items one for one).
#[derive(Debug, Clone, Default)]
pub struct Known {
    hashes: HashSet<[u8; 32]>,
    /// The content hashes of the items in the Trash, so an import can say it is adding a copy
    /// of one.
    trashed: HashSet<[u8; 32]>,
    placed: HashMap<Placed, usize>,
    boards: HashMap<String, HashSet<String>>,
    /// The ids of the library's boards, lists and items: a restore recognises its own by id
    /// before it looks at names, so a renamed or moved item is not added again.
    board_ids: HashSet<snipdeck_core::BoardId>,
    list_ids: HashSet<snipdeck_core::ListId>,
    /// With each item's content hash (`None`: it has no text hash): an id match counts only while
    /// the content is the same, so an item overwritten since the backup comes back as a copy.
    item_ids: HashMap<snipdeck_core::ItemId, Option<[u8; 32]>>,
}

impl Known {
    #[cfg(test)]
    pub(crate) fn from_hashes(hashes: HashSet<[u8; 32]>) -> Self {
        Self {
            hashes,
            ..Self::default()
        }
    }

    /// Reads the set from `lib` (a pass over every item, so not for the UI thread of a big
    /// library: read it from a snapshot on a worker).
    pub fn of<L: Library>(lib: &L) -> Result<Self> {
        let by_item = existing_hashes(lib)?;
        let mut known = Self {
            hashes: by_item.values().copied().collect(),
            ..Self::default()
        };
        known.trashed = trashed_hashes(lib);
        for board in lib.boards()? {
            let board_key = name_key(board.name.as_str());
            known.board_ids.insert(board.id);
            let lists = known.boards.entry(board_key.clone()).or_default();
            for list in lib.lists(board.id)? {
                known.list_ids.insert(list.id);
                let list_key = name_key(list.name.as_str());
                lists.insert(list_key.clone());
                for item in lib.items(list.id)? {
                    known
                        .item_ids
                        .insert(item.id, by_item.get(&item.id).copied());
                    if let Some(hash) = by_item.get(&item.id) {
                        *known
                            .placed
                            .entry((board_key.clone(), list_key.clone(), item.title, *hash))
                            .or_insert(0) += 1;
                    }
                }
            }
        }
        Ok(known)
    }
}

/// The content hashes of the items in the Trash of `lib`, those inside a trashed list or board
/// included (not sensitive ones, whose content is never read). Best effort: the count it feeds is
/// advice, so a Trash that cannot be read, or an item that vanished meanwhile, only means no twin
/// is named; it must not stop a restore.
fn trashed_hashes<L: Library>(lib: &L) -> HashSet<[u8; 32]> {
    let Ok(ids) = lib.trashed_items() else {
        return HashSet::new();
    };
    ids.into_iter()
        .filter_map(|id| lib.trashed_formats(id).ok())
        .map(|formats| hash_formats(&formats))
        .collect()
}

type Fetch<'a> = Box<dyn FnMut(&AssetRef) -> Result<Vec<u8>> + Send + 'a>;

/// A source decoded and validated, waiting to be previewed or applied. `Send`; `Decoded<'static>`
/// (from an owned reader or path) can move to another thread.
pub struct Decoded<'a> {
    plan: Plan,
    report: ImportReport,
    merge: MergeStrategy,
    fetch: Fetch<'a>,
}

impl std::fmt::Debug for Decoded<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Decoded")
            .field("plan", &self.plan)
            .field("report", &self.report)
            .finish_non_exhaustive()
    }
}

impl<'a> Decoded<'a> {
    /// A plan whose payloads are all in memory.
    pub(crate) fn new(plan: Plan, report: ImportReport, options: &ImportOptions<'_>) -> Self {
        Self::with_assets(
            plan,
            report,
            options,
            Box::new(|_| Err(Error::malformed("import", "internal: no assets expected"))),
        )
    }

    /// A plan whose plain assets are read from their archive when written.
    pub(crate) fn with_assets(
        plan: Plan,
        report: ImportReport,
        options: &ImportOptions<'_>,
        fetch: Fetch<'a>,
    ) -> Self {
        let mut decoded = Self {
            plan,
            report,
            merge: options.merge,
            fetch,
        };
        decoded.vet_triggers();
        if options.triggers == Triggers::Leave {
            decoded.leave_triggers();
        }
        decoded
    }

    /// What the source holds and what had to be left out, before any library is looked at.
    pub fn report(&self) -> &ImportReport {
        &self.report
    }

    /// The ids, in the library the source was made from, of the sensitive items it had to leave
    /// out because no key opened them.
    pub fn left_out_ids(&self) -> impl Iterator<Item = snipdeck_core::ItemId> {
        self.plan.left_out.iter().filter_map(|item| item.origin)
    }

    /// How many of the sensitive items this source had to leave out (no key opened them) are
    /// not in `other` either: a rebuild brings back from the damaged library what the backup
    /// keeps sealed. An item is recognised by its id, or by its place and title (a restore gives
    /// items new ids).
    pub fn left_out_beside<'b>(&'b self, other: &'b Self) -> usize {
        let mut ids = HashSet::new();
        let mut places: HashMap<_, usize> = HashMap::new();
        for board in &other.plan.boards {
            for list in &board.lists {
                for item in list.items.iter().filter(|i| i.sensitive) {
                    ids.extend(item.origin);
                    *places
                        .entry((board.name.as_str(), list.name.as_str(), item.title.as_str()))
                        .or_insert(0) += 1;
                }
            }
        }
        let mut take = |item: &'b crate::plan::LeftOutItem| {
            let place = (item.board.as_str(), item.list.as_str(), item.title.as_str());
            places.get_mut(&place).is_some_and(|left| {
                let found = *left > 0;
                *left = left.saturating_sub(1);
                found
            })
        };
        // The certain matches first, so that a twin of the same name is not taken for one.
        let (by_id, others): (Vec<_>, Vec<_>) = self
            .plan
            .left_out
            .iter()
            .partition(|item| item.origin.is_some_and(|id| ids.contains(&id)));
        for item in by_id {
            take(item);
        }
        others.into_iter().filter(|item| !take(item)).count()
    }

    /// Drops triggers too short to type safely (a one-character trigger fires inside ordinary
    /// words), noting each.
    fn vet_triggers(&mut self) {
        for item in self
            .plan
            .boards
            .iter_mut()
            .flat_map(|b| &mut b.lists)
            .flat_map(|l| &mut l.items)
        {
            let Some(trigger) = item.trigger.take() else {
                continue;
            };
            if trigger.as_str().chars().count() < snipdeck_core::SUGGEST_MIN_CHARS {
                self.report.warn(Warning::Note(Note::TriggerTooShort {
                    title: item.title.clone(),
                    trigger: trigger.to_string(),
                }));
                continue;
            }
            item.trigger = Some(trigger);
        }
    }

    /// Imports every item without its trigger: the choice of a caller that showed the list from
    /// [`ImportReport::triggers`] and was told no.
    pub fn leave_triggers(&mut self) {
        for item in self
            .plan
            .boards
            .iter_mut()
            .flat_map(|b| &mut b.lists)
            .flat_map(|l| &mut l.items)
        {
            item.trigger = None;
        }
    }

    /// For each item in write order, whether it is kept (not a duplicate of `known` or of an
    /// earlier item of this import).
    fn keep_flags(&self, known: &Known) -> Vec<bool> {
        match self.merge {
            MergeStrategy::ImportAsNew => self
                .plan
                .boards
                .iter()
                .flat_map(|b| &b.lists)
                .flat_map(|l| &l.items)
                .map(|_| true)
                .collect(),
            MergeStrategy::SkipDuplicates => {
                let mut seen = known.hashes.clone();
                self.plan
                    .boards
                    .iter()
                    .flat_map(|b| &b.lists)
                    .flat_map(|l| &l.items)
                    .map(|i| seen.insert(i.content_hash))
                    .collect()
            }
            MergeStrategy::Restore => {
                let mut left = known.placed.clone();
                let mut flags = Vec::new();
                for board in &self.plan.boards {
                    let board_key = name_key(board.name.as_str());
                    for list in &board.lists {
                        let list_key = name_key(list.name.as_str());
                        for item in &list.items {
                            let key = (
                                board_key.clone(),
                                list_key.clone(),
                                item.title.clone(),
                                item.content_hash,
                            );
                            // Where it still sits, one slot is used up either way.
                            let at_place = left.get_mut(&key).is_some_and(|n| {
                                let found = *n > 0;
                                *n = n.saturating_sub(1);
                                found
                            });
                            let by_id =
                                item.origin.is_some_and(|id| match known.item_ids.get(&id) {
                                    Some(Some(hash)) => *hash == item.content_hash,
                                    Some(None) => true,
                                    None => false,
                                });
                            flags.push(!(at_place || by_id));
                        }
                    }
                }
                flags
            }
        }
    }

    /// How many of the items that `flags` keep have a twin in the Trash of `known`.
    fn twins_in_trash(&self, known: &Known, flags: &[bool]) -> usize {
        if known.trashed.is_empty() {
            return 0;
        }
        self.plan
            .boards
            .iter()
            .flat_map(|b| &b.lists)
            .flat_map(|l| &l.items)
            .zip(flags)
            .filter(|(item, kept)| **kept && known.trashed.contains(&item.content_hash))
            .count()
    }

    fn known_for<L: Library>(&self, lib: &L, known: Option<&Known>) -> Result<Known> {
        match known {
            Some(k) => Ok(k.clone()),
            None if self.merge != MergeStrategy::ImportAsNew => Known::of(lib),
            None => Ok(Known::default()),
        }
    }

    /// What [`apply`](Self::apply) would report on `lib` as it is now, without writing anything.
    /// `known` is the duplicate set to use (`None`: read it from `lib`).
    ///
    /// # Errors
    ///
    /// A storage error from reading `lib`.
    pub fn preview<L: Library>(&self, lib: &L, known: Option<&Known>) -> Result<ImportReport> {
        let known_set = self.known_for(lib, known)?;
        let flags = self.keep_flags(&known_set);
        let mut report = self.report.clone();
        report.in_trash = self.twins_in_trash(&known_set, &flags);
        let mut kept = flags.iter().copied();
        let mut dropped = 0;

        let mut used: HashSet<usize> = HashSet::new();
        let mut wanted = Vec::new();
        for board in &self.plan.boards {
            let mut board_items = 0;
            for list in &board.lists {
                for item in &list.items {
                    if kept.next() == Some(true) {
                        board_items += 1;
                        used.extend(item.tags.iter().copied());
                        wanted.push(item);
                    } else {
                        dropped += 1;
                    }
                }
            }
            match self.merge {
                MergeStrategy::Restore => {
                    // Boards and lists the library has are reused; the rest are made, empty
                    // ones included.
                    let by_id = board
                        .origin
                        .is_some_and(|id| known_set.board_ids.contains(&id));
                    let have = known_set.boards.get(&name_key(board.name.as_str()));
                    report.boards_added += usize::from(have.is_none() && !by_id);
                    report.lists_added += board
                        .lists
                        .iter()
                        .filter(|l| {
                            !(l.origin.is_some_and(|id| known_set.list_ids.contains(&id))
                                || have.is_some_and(|h| h.contains(&name_key(l.name.as_str()))))
                        })
                        .count();
                }
                _ if board_items > 0 || self.merge != MergeStrategy::SkipDuplicates => {
                    report.boards_added += 1;
                    report.lists_added += board.lists.len();
                }
                _ => {}
            }
        }
        report.items_added += wanted.len();
        report.items_skipped += dropped;
        report.duplicates_skipped += dropped;

        let mut have: HashSet<String> = lib
            .tags()?
            .into_iter()
            .map(|t| name_key(t.name.as_str()))
            .collect();
        for (index, name) in self.plan.tags.iter().enumerate() {
            if (self.merge == MergeStrategy::Restore || used.contains(&index))
                && have.insert(name_key(name.as_str()))
            {
                report.tags_added += 1;
            }
        }

        // The codes in use, asked as the write asks them (`plan::note_trigger`). The library's
        // codes are numbered first, then the plan's items.
        let mut codes: TriggerIndex<usize> = lib
            .triggers()?
            .into_iter()
            .enumerate()
            .map(|(n, (code, _))| (code, n))
            .collect();
        let first = codes.len();
        for (nth, item) in wanted.into_iter().enumerate() {
            let Some(trigger) = item.trigger.as_ref().filter(|_| !item.sensitive) else {
                continue;
            };
            let claim = codes.claim(first + nth, trigger).ok();
            // Only the preview lists the codes: it is what the person is asked about.
            if note_trigger(&mut report, &item.title, trigger, claim) {
                report.triggers_total += 1;
                if report.triggers.len() < MAX_TRIGGERS_LISTED {
                    report.triggers.push(trigger.as_str().to_owned());
                }
            }
        }
        Ok(report)
    }

    /// Writes what is left of the plan into `lib` in one transaction; on an error nothing is
    /// added. `known` is the duplicate set to use (`None`: read it from `lib`).
    ///
    /// # Errors
    ///
    /// A storage error, or a payload that changed since it was checked; `lib` is unchanged.
    pub fn apply<L: Library>(mut self, lib: &mut L, known: Option<&Known>) -> Result<ImportReport> {
        self.plan.reuse_existing = self.merge == MergeStrategy::Restore;
        let known_set = self.known_for(lib, known)?;
        let flag_list = self.keep_flags(&known_set);
        self.report.in_trash = self.twins_in_trash(&known_set, &flag_list);
        let mut flags = flag_list.into_iter();
        let mut dropped = 0;
        for list in self.plan.boards.iter_mut().flat_map(|b| &mut b.lists) {
            list.items.retain(|_| {
                let keep = flags.next() == Some(true);
                dropped += usize::from(!keep);
                keep
            });
        }
        if self.merge == MergeStrategy::SkipDuplicates {
            self.plan
                .boards
                .retain(|b| b.lists.iter().any(|l| !l.items.is_empty()));
        }
        let mut report = self.report;
        report.items_skipped += dropped;
        report.duplicates_skipped += dropped;
        apply(lib, &mut self.plan, &mut self.fetch, report)
    }
}
