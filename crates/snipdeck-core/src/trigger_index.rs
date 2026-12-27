//! [`TriggerIndex`]: which codes are in use, answered without a walk over all of them.
//!
//! Two questions come with every code that is saved or imported: does another item hold the
//! same code ([`Trigger::same_code`]), and which codes shadow it or are shadowed by it
//! ([`Trigger::shadows`])? Asked of a plain list, each costs a pass over every code, so writing
//! n codes costs n² comparisons (audit 2026-12-20, A3-1 and A1-4). The index keeps the codes
//! sorted by a case-folded key instead: a question costs a few look-ups and the answers it
//! returns.
//!
//! The store's saves and the import's preview and write all ask this one index, so they cannot
//! disagree about what "taken" means (A2-7).

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;
use std::ops::Bound;

use crate::probe;
use crate::trigger::{CaseMode, Trigger, TriggerEnd};

/// The case-folded form of each character of `text`, each closed by a NUL (which no trigger
/// contains, so a whole-string prefix of the joined key is always a prefix by characters).
/// Two characters fold alike exactly when [`CaseMode::Ignore`] reads them as the same.
fn folds(text: &str) -> Vec<String> {
    text.chars()
        .map(|c| {
            let mut unit: String = c.to_lowercase().collect();
            unit.push('\0');
            unit
        })
        .collect()
}

fn fold(text: &str) -> String {
    folds(text).concat()
}

fn exact(trigger: &Trigger) -> bool {
    trigger.options().case == CaseMode::Exact
}

fn immediate(trigger: &Trigger) -> bool {
    trigger.options().end == TriggerEnd::Immediate
}

/// The codes in use and their owners (`K`: an item id, or a place in a plan). One code per
/// owner.
#[derive(Debug, Clone)]
pub struct TriggerIndex<K> {
    by_owner: HashMap<K, Trigger>,
    /// Codes that read case exactly, by their text.
    exact: BTreeMap<String, K>,
    /// Codes that ignore or adapt to case, by folded key. One owner per key unless the list
    /// it was built from already held two of the same code.
    loose: BTreeMap<String, Vec<K>>,
    /// Every code, by folded key, then whether it fires without a delimiter, then its text.
    all: BTreeMap<(String, bool, String), K>,
}

impl<K> Default for TriggerIndex<K> {
    fn default() -> Self {
        Self {
            by_owner: HashMap::new(),
            exact: BTreeMap::new(),
            loose: BTreeMap::new(),
            all: BTreeMap::new(),
        }
    }
}

impl<K: Copy + Eq + Hash> FromIterator<(Trigger, K)> for TriggerIndex<K> {
    fn from_iter<I: IntoIterator<Item = (Trigger, K)>>(codes: I) -> Self {
        let mut index = Self::default();
        for (trigger, owner) in codes {
            index.insert(owner, trigger);
        }
        index
    }
}

impl<K: Copy + Eq + Hash> TriggerIndex<K> {
    /// An index with no codes.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many codes it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_owner.len()
    }

    /// Whether it holds no code.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_owner.is_empty()
    }

    /// The code `owner` holds.
    #[must_use]
    pub fn code_of(&self, owner: K) -> Option<&Trigger> {
        self.by_owner.get(&owner)
    }

    /// Gives `owner` the code, in place of any it had. Nothing is checked: see
    /// [`claim`](Self::claim).
    pub fn insert(&mut self, owner: K, trigger: Trigger) {
        self.remove(owner);
        probe::count(1);
        let key = fold(trigger.as_str());
        let text = trigger.as_str().to_owned();
        if exact(&trigger) {
            self.exact.insert(text.clone(), owner);
        } else {
            self.loose.entry(key.clone()).or_default().push(owner);
        }
        self.all.insert((key, immediate(&trigger), text), owner);
        self.by_owner.insert(owner, trigger);
    }

    /// Takes the owner's code away and returns it. Where two owners hold the
    /// same text (a list no store can hold), the later one is the one found, and
    /// taking the earlier one away leaves it found.
    pub fn remove(&mut self, owner: K) -> Option<Trigger> {
        let trigger = self.by_owner.remove(&owner)?;
        probe::count(1);
        let key = fold(trigger.as_str());
        if exact(&trigger) {
            if self.exact.get(trigger.as_str()) == Some(&owner) {
                self.exact.remove(trigger.as_str());
            }
        } else if let Some(owners) = self.loose.get_mut(&key) {
            owners.retain(|o| *o != owner);
            if owners.is_empty() {
                self.loose.remove(&key);
            }
        }
        let place = (key, immediate(&trigger), trigger.as_str().to_owned());
        if self.all.get(&place) == Some(&owner) {
            self.all.remove(&place);
        }
        Some(trigger)
    }

    fn held(&self, owner: K, except: Option<K>) -> Option<(&Trigger, K)> {
        probe::count(1);
        if Some(owner) == except {
            return None;
        }
        self.by_owner.get(&owner).map(|t| (t, owner))
    }

    /// Every code under the folded key `key`, of either kind of ending or only those that
    /// fire without a delimiter.
    fn under<'a>(&'a self, key: &'a str, only_immediate: bool) -> impl Iterator<Item = K> + 'a {
        let from = (key.to_owned(), only_immediate, String::new());
        self.all
            .range((Bound::Included(from), Bound::Unbounded))
            .take_while(move |((k, _, _), _)| k == key)
            .map(|(_, owner)| *owner)
    }

    /// The code another owner holds that is the same code as `trigger` under the case rules of
    /// the two ([`Trigger::same_code`]), and that owner. `except` is left out of the search:
    /// the owner the code is meant for.
    #[must_use]
    pub fn holder(&self, trigger: &Trigger, except: Option<K>) -> Option<(&Trigger, K)> {
        let key = fold(trigger.as_str());
        let loose = self.loose.get(&key).into_iter().flatten().copied();
        if exact(trigger) {
            let same_text = self.exact.get(trigger.as_str()).copied();
            same_text
                .into_iter()
                .chain(loose)
                .find_map(|owner| self.held(owner, except))
        } else {
            self.under(&key, false)
                .find_map(|owner| self.held(owner, except))
        }
    }

    /// The codes of other owners that `trigger` shadows or that shadow it
    /// ([`Trigger::shadows`]), sorted by their text.
    #[must_use]
    pub fn overlaps(&self, trigger: &Trigger, except: Option<K>) -> Vec<Trigger> {
        let units = folds(trigger.as_str());
        // The owners worth a closer look; each is then checked by the rule itself.
        let mut near: Vec<K> = Vec::new();

        // Codes that are a start of this one (or the same letters): one look-up for each
        // length.
        let mut key = String::new();
        let mut text_end = 0;
        for (unit, c) in units.iter().zip(trigger.as_str().chars()) {
            key.push_str(unit);
            text_end += c.len_utf8();
            if exact(trigger) {
                let start = &trigger.as_str()[..text_end];
                if let Some(owner) = self.exact.get(start) {
                    near.push(*owner);
                }
                for owner in self.loose.get(&key).into_iter().flatten() {
                    near.push(*owner);
                }
            } else {
                for owner in self.under(&key, true) {
                    near.push(owner);
                }
            }
        }

        // Codes this one is a start of: they follow it in the sorted keys.
        if immediate(trigger) {
            if exact(trigger) {
                let text = trigger.as_str();
                for (_, owner) in self
                    .exact
                    .range::<str, _>((Bound::Included(text), Bound::Unbounded))
                    .take_while(|(k, _)| k.starts_with(text))
                {
                    near.push(*owner);
                }
                for (_, owners) in self
                    .loose
                    .range::<str, _>((Bound::Included(key.as_str()), Bound::Unbounded))
                    .take_while(|(k, _)| k.starts_with(&key))
                {
                    near.extend(owners);
                }
            } else {
                let from = (key.clone(), false, String::new());
                for (_, owner) in self
                    .all
                    .range((Bound::Included(from), Bound::Unbounded))
                    .take_while(|((k, _, _), _)| k.starts_with(&key))
                {
                    near.push(*owner);
                }
            }
        }

        let mut found: Vec<&Trigger> = near
            .into_iter()
            .filter_map(|owner| self.held(owner, except))
            .map(|(other, _)| other)
            .filter(|other| trigger.shadows(other) || other.shadows(trigger))
            .collect();
        found.sort();
        found.dedup();
        found.into_iter().cloned().collect()
    }

    /// Gives `owner` the code if no other owner holds the same one, in place of any code it
    /// had, and returns the codes it now overlaps with ([`overlaps`](Self::overlaps)).
    ///
    /// # Errors
    ///
    /// The code another owner holds, when it is the same code; `owner` then keeps what it had.
    pub fn claim(&mut self, owner: K, trigger: &Trigger) -> Result<Vec<Trigger>, Trigger> {
        if let Some((other, _)) = self.holder(trigger, Some(owner)) {
            return Err(other.clone());
        }
        let overlaps = self.overlaps(trigger, Some(owner));
        self.insert(owner, trigger.clone());
        Ok(overlaps)
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "tests: a failure is a failed test"
    )]

    use super::*;
    use crate::trigger::TriggerOptions;

    /// A fixed-seed generator (xorshift64*): the same codes on every run.
    struct Seeded(u64);

    impl Seeded {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }

        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
    }

    fn options(rng: &mut Seeded) -> TriggerOptions {
        TriggerOptions {
            end: [TriggerEnd::Immediate, TriggerEnd::Delimiter][rng.below(2)],
            case: CaseMode::ALL[rng.below(3)],
        }
    }

    /// A short code over a small alphabet with both cases, so that same codes, case twins and
    /// prefixes are all common.
    fn crowded(rng: &mut Seeded) -> Trigger {
        const LETTERS: [char; 7] = ['a', 'A', 'b', 'B', ';', 'é', 'É'];
        let len = 1 + rng.below(4);
        let text: String = (0..len).map(|_| LETTERS[rng.below(7)]).collect();
        Trigger::new(&text).unwrap().with_options(options(rng))
    }

    /// A code nobody else is likely to share or start with, as in a real snippet file.
    fn sparse(rng: &mut Seeded, nth: usize) -> Trigger {
        let tail: String = (0..6)
            .map(|_| char::from(b'a' + rng.below(26) as u8))
            .collect();
        Trigger::new(&format!(";{nth:x}{tail}"))
            .unwrap()
            .with_options(options(rng))
    }

    #[test]
    fn the_index_answers_as_a_walk_over_every_code_does() {
        let mut rng = Seeded(0x5EED_2026_1220);
        let mut index: TriggerIndex<usize> = TriggerIndex::new();
        let mut list: Vec<(Trigger, usize)> = Vec::new();
        for owner in 0..3_000 {
            // Now and then an owner asks again, for a new code.
            let owner = if rng.below(10) == 0 {
                rng.below(owner + 1)
            } else {
                owner
            };
            let trigger = crowded(&mut rng);

            let others = || list.iter().filter(|(_, o)| *o != owner);
            let taken = others().find(|(t, _)| t.same_code(&trigger)).is_some();
            let mut overlaps: Vec<Trigger> = others()
                .filter(|(t, _)| trigger.shadows(t) || t.shadows(&trigger))
                .map(|(t, _)| t.clone())
                .collect();
            overlaps.sort();
            overlaps.dedup();

            let holder = index.holder(&trigger, Some(owner));
            assert_eq!(holder.is_some(), taken, "{trigger:?}");
            if let Some((held, by)) = holder {
                assert!(held.same_code(&trigger));
                assert!(list.contains(&(held.clone(), by)));
            }
            match index.claim(owner, &trigger) {
                Err(_) => assert!(taken, "{trigger:?} refused though it is free"),
                Ok(found) => {
                    assert!(!taken, "{trigger:?} accepted though it is taken");
                    assert_eq!(found, overlaps, "{trigger:?}");
                    list.retain(|(_, o)| *o != owner);
                    list.push((trigger, owner));
                }
            }
            assert_eq!(index.len(), list.len());
        }
        assert!(list.len() > 200, "the walk kept {} codes", list.len());
    }

    #[test]
    fn taking_one_of_two_same_text_codes_away_leaves_the_other_found() {
        let exact = TriggerOptions {
            case: CaseMode::Exact,
            ..TriggerOptions::default()
        };
        let code = Trigger::new(";a").unwrap().with_options(exact);
        let mut index: TriggerIndex<u8> =
            [(code.clone(), 1), (code.clone(), 2)].into_iter().collect();
        assert_eq!(index.remove(1), Some(code.clone()));
        assert!(index.holder(&code, None).is_some_and(|(_, by)| by == 2));
        let longer = Trigger::new(";ab").unwrap().with_options(exact);
        assert_eq!(index.overlaps(&longer, None), vec![code]);
    }

    #[test]
    fn a_list_that_already_holds_one_code_twice_is_indexed_whole() {
        let ignore = TriggerOptions {
            case: CaseMode::Ignore,
            ..TriggerOptions::default()
        };
        let a = Trigger::new(";sig").unwrap().with_options(ignore);
        let b = Trigger::new(";SIG").unwrap().with_options(ignore);
        let mut index: TriggerIndex<u8> = [(a.clone(), 1), (b.clone(), 2)].into_iter().collect();
        assert_eq!(index.len(), 2);
        assert!(index.holder(&a, Some(1)).is_some_and(|(_, by)| by == 2));
        assert_eq!(index.remove(2), Some(b));
        assert!(index.holder(&a, Some(1)).is_none());
        assert_eq!(index.code_of(1), Some(&a));
    }

    fn steps_to_claim(count: usize) -> u64 {
        let mut rng = Seeded(0x00A3_0001);
        let codes: Vec<Trigger> = (0..count).map(|nth| sparse(&mut rng, nth)).collect();
        let mut index: TriggerIndex<usize> = TriggerIndex::new();
        let before = probe::counted();
        for (owner, code) in codes.iter().enumerate() {
            index.claim(owner, code).unwrap();
        }
        probe::counted() - before
    }

    /// A3-1, A1-4: claiming n codes takes a number of steps in proportion to n. A walk over
    /// every code for each new one would take four times the steps for twice the codes.
    #[test]
    fn claiming_twice_the_codes_takes_about_twice_the_steps() {
        let (small, large) = (steps_to_claim(2_000), steps_to_claim(4_000));
        assert!(small >= 2_000, "the probe counted {small} steps");
        assert!(
            large as f64 <= small as f64 * 2.2,
            "{small} steps for 2,000 codes, {large} for 4,000"
        );
    }
}
