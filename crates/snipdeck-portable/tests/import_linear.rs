//! An import costs in proportion to what it brings (audit 2026-12-20: A3-1, A1-4, A2-11, A3-5),
//! and its preview says what the write then does (A2-7).
//!
//! The cost is a count, not a time: `snipdeck_core::probe` counts each stored row the store
//! reads whole-table (triggers, boards, lists) and each step of the trigger index, on this
//! thread. Twice the input must cost about twice the count; a re-read for every item costs four
//! times. The input comes from a fixed seed.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

mod common;

use std::io::Cursor;

use common::*;
use snipdeck_core::{CaseMode, Group, Trigger, TriggerEnd, TriggerOptions, probe};
use snipdeck_portable::{
    BoardLayout, Decoded, ExportOptions, ImportOptions, ImportReport, MergeStrategy, Note, Warning,
    decode_archive,
};
use snipdeck_store::{BoardRepo, GroupRepo, ItemRepo, ListRepo, Store, TriggerRepo};

/// A fixed-seed generator (xorshift64*).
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

fn archive(store: &Store) -> Vec<u8> {
    export_bytes(store, &ExportOptions::default())
}

/// One board of `lists` lists and `items` items spread over them, each item with a code of its
/// own, as an archive.
fn library(items: usize, lists: usize) -> Vec<u8> {
    let mut rng = Seeded(0x00F2_2026_1220);
    let mut s = store();
    let b = board(&mut s, "Snippets");
    let homes: Vec<_> = (0..lists)
        .map(|n| list(&mut s, b.id, &format!("List {n}")).id)
        .collect();
    for n in 0..items {
        let item = text_item(&mut s, homes[n % lists], &format!("Item {n}"), "text");
        let tail: String = (0..5)
            .map(|_| char::from(b'a' + rng.below(26) as u8))
            .collect();
        let code = Trigger::new(&format!(";{n:x}{tail}"))
            .unwrap()
            .with_options(options(&mut rng));
        s.set_trigger(item.id, Some(&code)).unwrap();
    }
    archive(&s)
}

fn decoded(bytes: &[u8], merge: MergeStrategy) -> Decoded<'static> {
    let options = ImportOptions {
        layout: BoardLayout::KeepBoards,
        merge,
        ..ImportOptions::default()
    };
    decode_archive(Cursor::new(bytes.to_vec()), "file", at(7), &options).unwrap()
}

/// The count for importing an archive of `items` coded items into an empty library.
fn cost_of_writing(items: usize) -> u64 {
    let bytes = library(items, 4);
    let mut into = store();
    let plan = decoded(&bytes, MergeStrategy::ImportAsNew);
    let before = probe::counted();
    let report = plan.apply(&mut into, None).unwrap();
    let cost = probe::counted() - before;
    assert_eq!(report.items_added, items);
    assert_eq!(into.triggers().unwrap().len(), items);
    cost
}

fn about_twice(what: &str, small: u64, large: u64) {
    assert!(small > 0, "{what}: nothing was counted");
    assert!(
        large as f64 <= small as f64 * 2.3,
        "{what}: {small} steps for n, {large} for 2n"
    );
}

#[test]
fn writing_twice_the_triggers_costs_about_twice() {
    about_twice("write", cost_of_writing(300), cost_of_writing(600));
}

/// The count for previewing the same.
fn cost_of_preview(items: usize) -> u64 {
    let bytes = library(items, 4);
    let into = store();
    let plan = decoded(&bytes, MergeStrategy::ImportAsNew);
    let before = probe::counted();
    let report = plan.preview(&into, None).unwrap();
    let cost = probe::counted() - before;
    assert_eq!(report.triggers_total, items);
    cost
}

#[test]
fn previewing_twice_the_triggers_costs_about_twice() {
    about_twice("preview", cost_of_preview(300), cost_of_preview(600));
}

/// The count for restoring a backup of `lists` lists over the library it was made from: every
/// board and list is found again, none is made.
fn cost_of_restoring(lists: usize) -> u64 {
    let mut rng = Seeded(7);
    let mut s = store();
    for b in 0..4 {
        let home = board(&mut s, &format!("Board {b}"));
        for l in 0..lists / 4 {
            let at = list(&mut s, home.id, &format!("List {l}")).id;
            text_item(
                &mut s,
                at,
                &format!("Item {}", rng.below(1_000_000)),
                "text",
            );
        }
    }
    let bytes = archive(&s);
    let plan = decoded(&bytes, MergeStrategy::Restore);
    let before = probe::counted();
    let report = plan.apply(&mut s, None).unwrap();
    let cost = probe::counted() - before;
    assert_eq!((report.boards_added, report.lists_added), (0, 0));
    cost
}

#[test]
fn restoring_twice_the_lists_costs_about_twice() {
    about_twice("restore", cost_of_restoring(40), cost_of_restoring(80));
}

/// What a preview and a write must agree on: everything but the ids of the boards made (only
/// a write has them) and the list of codes (only a preview lists them, to ask first).
fn common_part(mut report: ImportReport) -> ImportReport {
    report.boards.clear();
    report.triggers.clear();
    report.triggers_total = 0;
    report
}

fn code(text: &str, case: CaseMode) -> Trigger {
    Trigger::new(text).unwrap().with_options(TriggerOptions {
        case,
        ..TriggerOptions::default()
    })
}

/// A2-7: the library has `;Sig` (any case); the file brings `;sig`. The write treats that as
/// taken, so the preview must say so too, and must not list the code as one it installs.
#[test]
fn the_preview_reads_case_as_the_write_does() {
    let mut src = store();
    let b = board(&mut src, "File");
    let l = list(&mut src, b.id, "L");
    let item = text_item(&mut src, l.id, "Signature", "Kind regards");
    src.set_trigger(item.id, Some(&code(";sig", CaseMode::Exact)))
        .unwrap();
    let bytes = archive(&src);

    let mut lib = store();
    let b = board(&mut lib, "Mine");
    let l = list(&mut lib, b.id, "L");
    let mine = text_item(&mut lib, l.id, "My signature", "Yours");
    lib.set_trigger(mine.id, Some(&code(";Sig", CaseMode::Ignore)))
        .unwrap();

    let preview = decoded(&bytes, MergeStrategy::ImportAsNew)
        .preview(&lib, None)
        .unwrap();
    let taken = Warning::Note(Note::TriggerTaken {
        title: "Signature".to_owned(),
        trigger: ";sig".to_owned(),
    });
    assert_eq!(preview.warnings, vec![taken]);
    assert_eq!(preview.triggers, Vec::<String>::new());
    assert_eq!(preview.triggers_total, 0);

    let written = decoded(&bytes, MergeStrategy::ImportAsNew)
        .apply(&mut lib, None)
        .unwrap();
    assert_eq!(common_part(written), common_part(preview));
    assert_eq!(lib.triggers().unwrap().len(), 1);
}

/// A2-7 at large: codes crowded into a small alphabet (same codes, case twins, prefixes, both
/// endings), some already in the library. The preview's report is the write's report: the
/// same counts, the same codes listed, the same warnings in the same order.
#[test]
fn the_preview_reports_what_the_write_reports() {
    const LETTERS: [char; 6] = ['a', 'A', 'b', 'B', ';', 'é'];
    let mut rng = Seeded(0x00A2_0007);
    let crowded = |rng: &mut Seeded| {
        let len = 2 + rng.below(3);
        let text: String = (0..len).map(|_| LETTERS[rng.below(6)]).collect();
        Trigger::new(&text).unwrap().with_options(options(rng))
    };
    let fill = |s: &mut Store, label: &str, count: usize, rng: &mut Seeded| {
        let b = board(s, label);
        let l = list(s, b.id, "L");
        let mut set = 0;
        for n in 0..count {
            let item = text_item(s, l.id, &format!("{label} {n}"), &format!("{label} {n}"));
            set += usize::from(s.set_trigger(item.id, Some(&crowded(rng))).is_ok());
        }
        set
    };
    let mut src = store();
    assert!(fill(&mut src, "File", 400, &mut rng) > 100);
    let bytes = archive(&src);
    let mut lib = store();
    assert!(fill(&mut lib, "Mine", 150, &mut rng) > 50);
    let had = lib.triggers().unwrap().len();

    let preview = decoded(&bytes, MergeStrategy::ImportAsNew)
        .preview(&lib, None)
        .unwrap();
    let written = decoded(&bytes, MergeStrategy::ImportAsNew)
        .apply(&mut lib, None)
        .unwrap();
    let taken = |r: &ImportReport| {
        r.warnings
            .iter()
            .filter(|w| matches!(w, Warning::Note(Note::TriggerTaken { .. })))
            .count()
    };
    assert!(taken(&preview) > 10, "only {} codes clash", taken(&preview));
    assert!(preview.triggers_total > 10);
    let listed = preview.triggers_total;
    assert_eq!(common_part(written), common_part(preview));
    assert_eq!(lib.triggers().unwrap().len(), had + listed);
    assert_eq!(lib.all_items().unwrap().len(), 550);
}

/// The count for importing a list of `groups` groups of one item each.
fn cost_of_grouping(groups: usize) -> u64 {
    let mut s = store();
    let b = board(&mut s, "Snippets");
    let home = list(&mut s, b.id, "Home").id;
    for n in 0..groups {
        let item = text_item(&mut s, home, &format!("Item {n}"), "text");
        let group = Group::new(home, name(&format!("Group {n}")));
        s.create_group(&group, &[item.id]).unwrap();
    }
    let bytes = archive(&s);
    let mut into = store();
    let plan = decoded(&bytes, MergeStrategy::ImportAsNew);
    let before = probe::counted();
    plan.apply(&mut into, None).unwrap();
    let cost = probe::counted() - before;
    let list = into.lists(into.boards().unwrap()[0].id).unwrap()[0].id;
    assert_eq!(into.groups_of(list).unwrap().len(), groups);
    cost
}

/// Audit round 6, B L2 / C A5: each group made read the whole list again.
#[test]
fn writing_twice_the_groups_costs_about_twice() {
    about_twice("groups", cost_of_grouping(200), cost_of_grouping(400));
}
