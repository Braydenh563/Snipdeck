//! How long the UI thread is held by "Import…" of a large `.snipdeck` file (audit A3-2): each
//! call the UI thread makes is timed apart from the two jobs a worker runs. Wall-clock numbers,
//! so the one test is `#[ignore]`d and run by hand, on an archive the A3 probe wrote
//! (`crates/snipdeck-portable/tests/perf_large.rs`, phases `seed,export`):
//!
//! ```sh
//! A3_ARCHIVE=/some/scratch/dir/export-n10000-b0-i0-t0.snipdeck \
//!   CARGO_PROFILE_DEV_OPT_LEVEL=3 CARGO_PROFILE_DEV_DEBUG=0 \
//!   cargo test -p snipdeck-app --test perf_apply -- --ignored --nocapture
//! ```

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::print_stdout,
    reason = "a hand-run measurement: a failure is a failed run, and it prints its numbers"
)]

use std::time::Instant;

use snipdeck_app::{
    controller::{ArchiveEnd, Begun, Controller, ImportSource, Services},
    host::{FakeTargets, FixedClock},
    settings::Settings,
};
use snipdeck_core::Timestamp;
use snipdeck_platform::testing::{FakeClipboard, FakeKeyboard, FakeTiming};
use snipdeck_store::{ItemRepo, Store};

fn timed<T>(who: &str, what: &str, f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let out = f();
    println!(
        "A3-2 | {who:6} | {what} | {:.1} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );
    out
}

#[test]
#[ignore = "wall-clock measurement: run by hand with --ignored (see the file header)"]
fn measure_the_ui_thread_during_a_large_import() {
    let archive = std::env::var("A3_ARCHIVE").expect("A3_ARCHIVE: a .snipdeck file to import");
    let source = ImportSource::Snipdeck(archive.into());
    let now: Timestamp = "2026-12-20T10:30:00Z".parse().expect("timestamp");
    let dir = tempfile::tempdir().expect("dir");
    let mut ctl = Controller::new(
        Store::open(dir.path()).expect("store"),
        Services {
            clipboard: FakeClipboard::default(),
            keyboard: FakeKeyboard::default(),
            timing: FakeTiming::default(),
        },
        Box::new(FakeTargets::new(None)),
        Box::new(FixedClock::new(now)),
        Settings::default(),
    )
    .expect("controller");

    // Into an empty library, then the same file again into the full one (as new items).
    for round in ["into an empty library", "into the full library"] {
        println!("A3-2 | {round}");
        let Begun::Job(read) = timed("ui", "begin the import", || ctl.begin_apply_import(&source))
        else {
            panic!("an on-disk library reads on a worker");
        };
        let read = timed("worker", "read and check the file", || read.run());
        let ArchiveEnd::Again(write) = timed("ui", "take the read, hand out the write", || {
            ctl.finish_archive(read)
        }) else {
            panic!("the write goes to a worker");
        };
        let written = timed("worker", "write (one transaction)", || write.run());
        let end = timed("ui", "take the write: undo step, toast, refresh", || {
            ctl.finish_archive(written)
        });
        assert!(matches!(end, ArchiveEnd::Imported(true)));
    }
    println!(
        "A3-2 | {} items in the library",
        ctl.store().all_items().expect("items").len()
    );
}
