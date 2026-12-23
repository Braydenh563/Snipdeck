//! The two halves of an import. A source (archive, folder, Ditto, ...) is first *decoded* into a
//! [`Decoded`]: a validated, owned plan that needs no library, so it can be built on a worker
//! thread. It is then either [previewed](Decoded::preview) (read-only: nothing is written) or
//! [applied](Decoded::apply) in one short transaction on the thread that owns the library.
//!
//! Duplicates are decided against a set of content hashes, [`Known`]: the caller passes one
//! read from a snapshot (so the slow pass over the library happens off the UI thread) or `None`
//! to read it from the library at hand.

use std::collections::{HashMap, HashSet};

use snipdeck_core::{ItemId, TriggerIndex};
use snipdeck_store::name_key;

use crate::{
    error::{Error, Result},
    import::{ImportOptions, MergeStrategy, Triggers},
    plan::{
        AssetRef, Hashes, Library, Plan, SensitiveItem, apply, existing_hashes, hash_formats,
        note_sensitive_trigger, note_trigger,
    },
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
    /// With where each item is now and what it is (`None`: its content cannot be read while the
    /// library is locked): an id match counts only while the content is the same, so an item
    /// overwritten since the backup comes back as a copy.
    item_ids: HashMap<ItemId, Option<Placed>>,
    /// The ids of items the library has and can no longer read: none of them stands for an item
    /// of a backup.
    unreadable: HashSet<ItemId>,
    /// Items whose rows are whole and a file of which is not, with the content the rows name.
    /// They count as there; a restore of that content writes their files again.
    damaged: HashMap<ItemId, [u8; 32]>,
}

impl Known {
    #[cfg(test)]
    pub(crate) fn from_hashes(hashes: HashSet<[u8; 32]>) -> Self {
        Self {
            hashes,
            ..Self::default()
        }
    }

    /// Reads the set from `lib` for a restore (a pass over every item and file, so not for the
    /// UI thread of a big library: read it from a snapshot on a worker).
    pub fn of<L: Library>(lib: &L) -> Result<Self> {
        Self::read(lib, true)
    }

    /// [`Self::of`], looking at the files of plain items only with `check_files`.
    fn read<L: Library>(lib: &L, check_files: bool) -> Result<Self> {
        let Hashes { by_item, damaged } = existing_hashes(lib, check_files)?;
        let mut known = Self {
            hashes: by_item.values().copied().flatten().collect(),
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
                    // Absent: the item cannot be read, so nothing of a backup is taken for it.
                    let hash = match (by_item.get(&item.id), damaged.get(&item.id)) {
                        (Some(hash), _) => *hash,
                        (None, Some(hash)) => {
                            known.damaged.insert(item.id, *hash);
                            Some(*hash)
                        }
                        (None, None) => {
                            known.unreadable.insert(item.id);
                            continue;
                        }
                    };
                    let place =
                        hash.map(|hash| (board_key.clone(), list_key.clone(), item.title, hash));
                    if let Some(place) = &place {
                        *known.placed.entry(place.clone()).or_insert(0) += 1;
                    }
                    known.item_ids.insert(item.id, place);
                }
            }
        }
        Ok(known)
    }
}

/// The ids of the items `lib` has marked sensitive, live or in the Trash.
fn marked_sensitive<L: Library>(lib: &L) -> Result<HashSet<ItemId>> {
    Ok(lib.sensitive_items()?.into_iter().collect())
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

    /// Makes the items that come from any of `ids` sensitive (so: no trigger, no plain copy). For
    /// a rebuild, which writes its backup into an empty library that cannot say what was marked.
    pub fn keep_secret(&mut self, ids: &[ItemId]) {
        let ids: HashSet<&ItemId> = ids.iter().collect();
        let lists = self.plan.boards.iter_mut().flat_map(|b| &mut b.lists);
        for item in lists.flat_map(|l| &mut l.items) {
            item.sensitive |= item.origin.is_some_and(|id| ids.contains(&id));
        }
    }

    /// The sensitive items this source had to leave out because no key opened them.
    pub fn left_out(&self) -> &[SensitiveItem] {
        &self.plan.left_out
    }

    /// The sensitive items this source opened.
    pub fn sensitive(&self) -> Vec<SensitiveItem> {
        let mut found = Vec::new();
        for board in &self.plan.boards {
            for list in &board.lists {
                found.extend(
                    list.items
                        .iter()
                        .filter(|i| i.sensitive)
                        .map(|item| SensitiveItem {
                            origin: item.origin,
                            board: board.name.to_string(),
                            list: list.name.to_string(),
                            title: item.title.clone(),
                            updated_at: item.updated_at,
                        }),
                );
            }
        }
        found
    }

    /// Drops the one-character triggers that would fire inside ordinary words (the editor
    /// refuses them too), noting each. A symbol, or a code that waits for a separator, stays.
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
            if trigger.fires_in_words() && trigger.as_str().chars().count() == 1 {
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

    /// For each item in write order, whether it is kept (not a duplicate of `known`). Items of
    /// this import that share their content are all kept: each has its own title, trigger and
    /// place.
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
            MergeStrategy::SkipDuplicates => self
                .plan
                .boards
                .iter()
                .flat_map(|b| &b.lists)
                .flat_map(|l| &l.items)
                .map(|i| !known.hashes.contains(&i.content_hash))
                .collect(),
            MergeStrategy::Restore => self.restore_flags(known),
        }
    }

    /// [`Self::keep_flags`] for a restore: an item the library has by its id, or one in the same
    /// place with the same title and content, is not added. Each item of the library stands for
    /// one item of the backup only.
    fn restore_flags(&self, known: &Known) -> Vec<bool> {
        let items = || {
            self.plan.boards.iter().flat_map(|board| {
                board
                    .lists
                    .iter()
                    .flat_map(move |list| list.items.iter().map(move |item| (board, list, item)))
            })
        };
        let mut left = known.placed.clone();
        let mut take = |place: &Placed| {
            left.get_mut(place).is_some_and(|n| {
                let found = *n > 0;
                *n = n.saturating_sub(1);
                found
            })
        };
        // First every item known by its id. It is used up where it is now, so that an equal
        // item that is gone is not taken for it (audit round 7, D7-3).
        let by_id: Vec<bool> = items()
            .map(
                |(_, _, item)| match item.origin.and_then(|id| known.item_ids.get(&id)) {
                    Some(Some(place)) if place.3 == item.content_hash => {
                        take(place);
                        true
                    }
                    Some(None) => true,
                    _ => false,
                },
            )
            .collect();
        // Then the rest by where they are.
        let added: Vec<bool> = items()
            .zip(by_id)
            .map(|((board, list, item), by_id)| {
                !by_id
                    && !take(&(
                        name_key(board.name.as_str()),
                        name_key(list.name.as_str()),
                        item.title.clone(),
                        item.content_hash,
                    ))
            })
            .collect();
        // Last, what would be added for an item the library cannot read: a copy of it may have
        // been brought back before and renamed or moved since. An item of that content that
        // stands for no other is taken for it.
        let mut spare: HashMap<[u8; 32], usize> = HashMap::new();
        for (place, n) in &left {
            *spare.entry(place.3).or_default() += n;
        }
        items()
            .zip(added)
            .map(|((_, _, item), added)| {
                let lost = item.origin.is_some_and(|id| known.unreadable.contains(&id));
                if !(added && lost) {
                    return added;
                }
                match spare.get_mut(&item.content_hash) {
                    Some(n) if *n > 0 => {
                        *n -= 1;
                        false
                    }
                    _ => true,
                }
            })
            .collect()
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

    /// How many of the items that a restore's `flags` keep the library has and cannot read.
    fn brought_back(&self, known: &Known, flags: &[bool]) -> usize {
        if self.merge != MergeStrategy::Restore {
            return 0;
        }
        self.plan
            .boards
            .iter()
            .flat_map(|b| &b.lists)
            .flat_map(|l| &l.items)
            .zip(flags)
            .filter(|(item, kept)| {
                **kept
                    && item.origin.is_some_and(|id| {
                        known.unreadable.contains(&id) || known.damaged.contains_key(&id)
                    })
            })
            .count()
    }

    /// How many of the library's items with a file gone or damaged this restore makes whole.
    fn mended(&self, known: &Known) -> usize {
        if self.merge != MergeStrategy::Restore || known.damaged.is_empty() {
            return 0;
        }
        let held: HashSet<[u8; 32]> = self
            .plan
            .boards
            .iter()
            .flat_map(|b| &b.lists)
            .flat_map(|l| &l.items)
            .map(|item| item.content_hash)
            .collect();
        known.damaged.values().filter(|h| held.contains(*h)).count()
    }

    /// The duplicate set of `lib` that this import is decided against (a pass over every item;
    /// only a restore reads their files).
    ///
    /// # Errors
    ///
    /// A storage error from reading `lib`.
    pub fn known_of<L: Library>(&self, lib: &L) -> Result<Known> {
        Known::read(lib, self.merge == MergeStrategy::Restore)
    }

    fn known_for<L: Library>(&self, lib: &L, known: Option<&Known>) -> Result<Known> {
        match known {
            Some(k) => Ok(k.clone()),
            None if self.merge != MergeStrategy::ImportAsNew => self.known_of(lib),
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
        report.brought_back = self.brought_back(&known_set, &flags);
        report.mended = self.mended(&known_set);
        let secret = marked_sensitive(lib)?;
        let mut kept = flags.iter().copied();
        let mut dropped = 0;

        let mut used: HashSet<usize> = HashSet::new();
        let mut wanted = Vec::new();
        for board in &self.plan.boards {
            let mut board_items = 0;
            // Lists whose every item is a duplicate: not made.
            let mut emptied = 0;
            for list in &board.lists {
                let before = board_items;
                for item in &list.items {
                    if kept.next() == Some(true) {
                        board_items += 1;
                        used.extend(item.tags.iter().copied());
                        wanted.push(item);
                    } else {
                        dropped += 1;
                    }
                }
                emptied += usize::from(
                    self.merge == MergeStrategy::SkipDuplicates
                        && !list.items.is_empty()
                        && board_items == before,
                );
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
                    report.lists_added += board.lists.len() - emptied;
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
            let Some(trigger) = item.trigger.as_ref() else {
                continue;
            };
            if item.sensitive || item.origin.is_some_and(|id| secret.contains(&id)) {
                note_sensitive_trigger(&mut report, &item.title, trigger);
                continue;
            }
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
        self.report.brought_back = self.brought_back(&known_set, &flag_list);
        self.report.mended = self.mended(&known_set);
        let secret = marked_sensitive(lib)?;
        let damaged: HashSet<[u8; 32]> = known_set.damaged.values().copied().collect();
        let mut flags = flag_list.into_iter();
        let mut dropped = 0;
        let skipping = self.merge == MergeStrategy::SkipDuplicates;
        let mut mend = Vec::new();
        for board in &mut self.plan.boards {
            board.lists.retain_mut(|list| {
                let had_items = !list.items.is_empty();
                list.items.retain_mut(|item| {
                    let keep = flags.next() == Some(true);
                    dropped += usize::from(!keep);
                    // What the library marked since the source was written stays secret.
                    item.sensitive |= item.origin.is_some_and(|id| secret.contains(&id));
                    if !keep && damaged.contains(&item.content_hash) {
                        mend.append(&mut item.formats);
                    }
                    keep
                });
                !(skipping && had_items && list.items.is_empty())
            });
        }
        self.plan.mend = mend;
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
