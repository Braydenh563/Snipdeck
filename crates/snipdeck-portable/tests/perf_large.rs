//! Large-library measurements for the 2026-12-20 performance audit
//! (`docs/reviews/audit-2026-12-20-perf-platform.md`). Wall-clock numbers, so the one test is
//! `#[ignore]`d and run by hand with an optimised test profile:
//!
//! ```sh
//! A3_DIR=/some/scratch/dir A3_N=10000 A3_PHASES=seed,open,read,search,export,import \
//!   CARGO_PROFILE_DEV_OPT_LEVEL=3 CARGO_PROFILE_DEV_DEBUG=0 \
//!   cargo test -p snipdeck-portable --test perf_large -- --ignored --nocapture
//! ```
//!
//! Knobs (environment): `A3_N` items (default 10,000), `A3_BIG` 1 MiB text items (default 100),
//! `A3_IMG` 256 KiB pictures (default 100), `A3_TRIG` every n-th item carries a trigger (0 = none,
//! default 0), `A3_PHASES` which phases run. The library is kept in `A3_DIR` between runs, so a
//! phase can be measured in a fresh process (peak memory is per process).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    clippy::too_many_lines,
    reason = "a hand-run measurement: a failure is a failed run, and it prints its numbers"
)]

mod common;

use std::path::{Path, PathBuf};
use std::time::Instant;

use common::{at, name, noise};
use snipdeck_core::search::Query;
use snipdeck_core::{
    Board, Content, Format, Formats, Inline, Item, ItemKind, List, Placement, Tag, Trigger,
};
use snipdeck_portable::{
    BoardLayout, ExportOptions, ImportOptions, MergeStrategy, Triggers, export_to_path,
    import_archive_path,
};
use snipdeck_store::{BlobStore, BoardRepo, ItemRepo, ListRepo, Store, TagRepo, TriggerRepo};

const BOARDS: usize = 5;
const LISTS_PER_BOARD: usize = 40;
const TAGS: usize = 2_000;
const MIB: usize = 1024 * 1024;

struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % n as u64).unwrap()
    }
}

const WORDS: [&str; 24] = [
    "customer", "invoice", "reply", "template", "regards", "meeting", "tomorrow", "update",
    "please", "attached", "report", "thanks", "schedule", "project", "review", "deadline",
    "address", "account", "payment", "confirm", "details", "support", "request", "order",
];

fn prose(rng: &mut Seeded, bytes: usize) -> String {
    let mut out = String::with_capacity(bytes + 16);
    while out.len() < bytes {
        out.push_str(WORDS[rng.below(WORDS.len())]);
        out.push(if rng.below(12) == 0 { '\n' } else { ' ' });
    }
    out.truncate(bytes);
    out
}

fn env(key: &str, default: usize) -> usize {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

/// `(current, peak)` resident memory of this process in MiB.
fn rss() -> (f64, f64) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let field = |key: &str| {
        status
            .lines()
            .find(|l| l.starts_with(key))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|kb| kb.parse::<f64>().ok())
            .map_or(0.0, |kb| kb / 1024.0)
    };
    (field("VmRSS:"), field("VmHWM:"))
}

fn line(what: &str, millis: f64) {
    let (now, peak) = rss();
    println!("A3 | {what} | {millis:.1} ms | rss {now:.0} MiB | peak {peak:.0} MiB");
}

fn dir_size(path: &Path) -> u64 {
    let Ok(read) = std::fs::read_dir(path) else {
        return std::fs::metadata(path).map_or(0, |m| m.len());
    };
    read.flatten().map(|e| dir_size(&e.path())).sum()
}

fn seed(folder: &Path, count: usize, big: usize, images: usize, trig_every: usize) {
    let mut store = Store::open(folder).unwrap();
    let mut lists = Vec::new();
    for b in 0..BOARDS {
        let board = Board::new(name(&format!("Board {b}")), at(1));
        store.insert_board(&board, Placement::Last).unwrap();
        for n in 0..LISTS_PER_BOARD {
            let list = List::new(board.id, name(&format!("List {b}-{n}")), at(2));
            store.insert_list(&list, Placement::Last).unwrap();
            lists.push(list.id);
        }
    }
    let tags: Vec<_> = (0..TAGS)
        .map(|n| {
            let tag = Tag::new(name(&format!("tag{n}")));
            store.insert_tag(&tag).unwrap();
            tag.id
        })
        .collect();
    let mut rng = Seeded(0x5EED_0A03);
    let big_every = count.checked_div(big).unwrap_or(0).max(1);
    let img_every = count.checked_div(images).unwrap_or(0).max(1);
    let start = Instant::now();
    // Blobs first (outside the transaction), then every row in one transaction.
    let mut rows = Vec::with_capacity(count);
    for n in 0..count {
        let list = lists[rng.below(lists.len())];
        let title = format!("Snippet number {n} about topic {}", n % 97);
        let mut item = Item::new(list, title, ItemKind::Text, at(3));
        for _ in 0..=rng.below(3) {
            item.tags.insert(tags[rng.below(tags.len())]);
        }
        let formats = if images > 0 && n % img_every == 7 {
            item.kind = ItemKind::Image;
            let png = store.put(noise(256 * 1024, n as u64 + 1)).unwrap();
            Formats::new(vec![Format::Png(png)]).unwrap()
        } else if big > 0 && n % big_every == 3 {
            let body = format!("big body {n} {}", prose(&mut rng, MIB - 32));
            item.preview = Item::preview_of(&body, false);
            let content = store.put(body.into_bytes()).unwrap();
            Formats::new(vec![Format::Text(content)]).unwrap()
        } else {
            let len = 80 + rng.below(1_900);
            let body = format!("reply template {n} {}", prose(&mut rng, len));
            item.preview = Item::preview_of(&body, false);
            let content = Content::Inline(Inline::new(body.into_bytes()).unwrap());
            Formats::new(vec![Format::Text(content)]).unwrap()
        };
        rows.push((item, formats, n));
    }
    line("seed: build rows and blobs", ms(start));
    let start = Instant::now();
    store
        .transaction::<_, snipdeck_store::Error>(|tx| {
            for (item, formats, n) in &rows {
                tx.insert_item(item, formats, Placement::Last)?;
                if trig_every > 0 && n % trig_every == 0 {
                    let trigger = Trigger::new(&format!(";s{n:05}x")).unwrap();
                    tx.set_trigger(item.id, Some(&trigger))?;
                }
            }
            Ok(())
        })
        .unwrap();
    line(
        &format!("seed: insert {count} items (one transaction)"),
        ms(start),
    );
}

fn import_into_fresh(archive: &Path, scratch: &Path, label: &str, options: &ImportOptions<'_>) {
    let folder = scratch.join(format!("import-{label}"));
    let _ = std::fs::remove_dir_all(&folder);
    let mut fresh = Store::open(&folder).unwrap();
    let start = Instant::now();
    let report = import_archive_path(&mut fresh, archive, at(10_000), options).unwrap();
    line(
        &format!("import {label}: {} items added", report.items_added),
        ms(start),
    );
    drop(fresh);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
#[ignore = "wall-clock measurement: run by hand with --ignored (see the file header)"]
fn measure_a_large_library() {
    let count = env("A3_N", 10_000);
    let big = env("A3_BIG", 100);
    let images = env("A3_IMG", 100);
    let trig_every = env("A3_TRIG", 0);
    let phases = std::env::var("A3_PHASES")
        .unwrap_or_else(|_| "seed,open,read,search,export,import".to_owned());
    let wants = |p: &str| phases.split(',').any(|x| x == p);
    let scratch: PathBuf =
        std::env::var("A3_DIR").map_or_else(|_| tempfile::tempdir().unwrap().keep(), PathBuf::from);
    let tag = format!("n{count}-b{big}-i{images}-t{trig_every}");
    let folder = scratch.join(format!("lib-{tag}"));
    let archive = scratch.join(format!("export-{tag}.snipdeck"));
    println!("A3 | library {tag} in {}", folder.display());

    if wants("seed") {
        let _ = std::fs::remove_dir_all(&folder);
        seed(&folder, count, big, images, trig_every);
        println!(
            "A3 | data folder size | {:.1} MiB",
            dir_size(&folder) as f64 / MIB as f64
        );
    }

    if wants("open") {
        for run in 0..3 {
            let start = Instant::now();
            let store = Store::open(&folder).unwrap();
            line(&format!("open (run {run})"), ms(start));
            drop(store);
        }
    }

    if ["read", "search", "export", "restore", "renew"]
        .iter()
        .any(|p| wants(p))
    {
        let store = Store::open(&folder).unwrap();
        if wants("read") {
            for run in 0..3 {
                let start = Instant::now();
                let items = store.all_items().unwrap();
                line(
                    &format!("all_items: {} (run {run})", items.len()),
                    ms(start),
                );
            }
            let start = Instant::now();
            let triggers = store.triggers().unwrap();
            line(&format!("triggers: {}", triggers.len()), ms(start));
            let start = Instant::now();
            let plain = store.plain_formats().unwrap();
            line(&format!("plain_formats: {}", plain.len()), ms(start));
        }
        if wants("search") {
            // The store half of a keystroke: the FTS5 body look-up. Each prefix of a phrase,
            // as it would be typed.
            for phrase in [
                "reply template 4242",
                "deadline payment",
                "zzzz",
                "big body 3",
            ] {
                let mut worst: f64 = 0.0;
                let mut worst_at = String::new();
                let mut total = 0.0;
                for end in 1..=phrase.len() {
                    let typed = &phrase[..end];
                    let query = Query::parse(typed);
                    let start = Instant::now();
                    let _hits = store.search(&query).unwrap();
                    let took = ms(start);
                    total += took;
                    if took > worst {
                        worst = took;
                        typed.clone_into(&mut worst_at);
                    }
                }
                println!(
                    "A3 | search body, typing {phrase:?} | worst key {worst:.1} ms at {worst_at:?} | all keys {total:.1} ms"
                );
            }
        }
        if wants("export") {
            let options = ExportOptions {
                every_tag: true,
                ..ExportOptions::default()
            };
            let start = Instant::now();
            let report = export_to_path(&store, at(9_000), &options, &archive).unwrap();
            line(&format!("export: {} items", report.items), ms(start));
            println!(
                "A3 | export size | {:.1} MiB",
                std::fs::metadata(&archive).unwrap().len() as f64 / MIB as f64
            );
        }
        if wants("renew") {
            // The daily backup: the first of the day, a look that finds no change, a renewal.
            let backups = scratch.join(format!("backups-{tag}"));
            let _ = std::fs::remove_dir_all(&backups);
            let mut store = store;
            let run = |store: &Store, label: &str, hour: i8| {
                let now = jiff::civil::date(2026, 11, 10)
                    .at(hour, 0, 0, 0)
                    .to_zoned(jiff::tz::TimeZone::UTC)
                    .unwrap();
                let start = Instant::now();
                snipdeck_portable::backup::run_if_due(store, &backups, &now, 7, None).unwrap();
                line(label, ms(start));
            };
            run(&store, "backup: first of the day", 8);
            run(&store, "backup: nothing changed", 9);
            let list = store.all_items().unwrap()[0].list_id;
            common::text_item(&mut store, list, "New", "new");
            run(&store, "backup: renewed", 10);
            return;
        }
        drop(store);
        if wants("restore") {
            // Restore over the same library: every item is already there.
            let mut store = Store::open(&folder).unwrap();
            let options = ImportOptions {
                merge: MergeStrategy::Restore,
                layout: BoardLayout::KeepBoards,
                dry_run: true,
                ..ImportOptions::default()
            };
            let start = Instant::now();
            let report = import_archive_path(&mut store, &archive, at(10_000), &options).unwrap();
            line(
                &format!(
                    "restore preview over itself: {} added, {} skipped",
                    report.items_added, report.items_skipped
                ),
                ms(start),
            );
        }
    }

    if wants("import") {
        let keep = ImportOptions {
            layout: BoardLayout::KeepBoards,
            ..ImportOptions::default()
        };
        import_into_fresh(&archive, &scratch, "as-new", &keep);
    }
    if wants("import-preview") {
        let preview = ImportOptions {
            layout: BoardLayout::KeepBoards,
            dry_run: true,
            ..ImportOptions::default()
        };
        import_into_fresh(&archive, &scratch, "preview", &preview);
    }
    if wants("import-no-triggers") {
        let leave = ImportOptions {
            layout: BoardLayout::KeepBoards,
            triggers: Triggers::Leave,
            ..ImportOptions::default()
        };
        import_into_fresh(&archive, &scratch, "triggers-left", &leave);
    }
    if wants("import-skip") {
        let skip = ImportOptions {
            layout: BoardLayout::KeepBoards,
            merge: MergeStrategy::SkipDuplicates,
            ..ImportOptions::default()
        };
        import_into_fresh(&archive, &scratch, "skip-duplicates", &skip);
    }
}
