//! Performance guards (PERF audit): counters, not wall time. A single-item write patches the
//! library snapshot and never rebuilds the search index.

use super::*;

#[test]
fn pinning_and_unpinning_patch_the_snapshot_and_never_rebuild_the_index() {
    let mut w = world();
    let _ = w.ctl.view();
    let rebuilds = w.ctl.index_cache.rebuilds();
    w.ctl.pin_row(0);
    let _ = w.ctl.view();
    w.ctl.pin_row(0);
    let _ = w.ctl.view();
    assert_eq!(
        w.ctl.index_cache.rebuilds(),
        rebuilds,
        "no rebuild for a pin"
    );
}

#[test]
fn a_paste_counts_one_use_without_a_rebuild() {
    let mut w = world();
    let _ = w.ctl.view();
    let rebuilds = w.ctl.index_cache.rebuilds();
    let _ = w.ctl.activate_row(0, snipdeck_core::UseMode::Paste);
    let _ = w.ctl.view();
    assert_eq!(w.ctl.index_cache.rebuilds(), rebuilds);
}

#[test]
fn opening_main_reads_the_library_through_the_shared_cache() {
    let mut w = world();
    let _ = w.ctl.view();
    let rebuilds = w.ctl.index_cache.rebuilds();
    let before = w.ctl.index_cache.snapshot(w.ctl.store()).expect("snapshot");
    w.ctl.main_open(crate::main_window::Section::All);
    let screen = w.ctl.main_screen();
    assert!(screen.counts.all > 0, "Main loaded the library");
    assert_eq!(
        w.ctl.index_cache.rebuilds(),
        rebuilds,
        "Main built no index of its own"
    );
    let after = w.ctl.index_cache.snapshot(w.ctl.store()).expect("snapshot");
    assert!(
        std::rc::Rc::ptr_eq(&before, &after),
        "one snapshot for both windows"
    );
    // A pin patches the snapshot once for both windows and rebuilds nothing.
    w.ctl.pin_row(0);
    let _ = w.ctl.main_screen();
    let _ = w.ctl.view();
    assert_eq!(w.ctl.index_cache.rebuilds(), rebuilds);
}

#[test]
fn a_view_with_nothing_changed_builds_no_rows() {
    let w = world();
    let _ = w.ctl.view();
    let built = w.ctl.model.rows_built();
    for _ in 0..5 {
        let _ = w.ctl.view();
    }
    assert_eq!(w.ctl.model.rows_built(), built, "redraws reuse the rows");
}

/// Audit 4 M19/M20/M25: what one Main sync costs on a big library. Wall time is the only way to see rows and keys
/// built more than once per sync, so the bound is far above the expected cost (it only catches a regression of an
/// order of magnitude); the measured figure is in the failure message.
#[test]
fn a_main_sync_of_a_big_library_stays_fast() {
    let mut w = world();
    let list = w.links_list;
    for n in 0..5_000 {
        add(
            &mut w.ctl.store,
            list,
            ItemKind::Text,
            &format!("item {n}"),
            &format!("body of item {n} with some words to search"),
        );
    }
    w.ctl.main_open(crate::main_window::Section::All);
    let _ = w.ctl.main_screen();
    let started = std::time::Instant::now();
    for _ in 0..10 {
        let _ = w.ctl.main_screen();
    }
    let per_sync = started.elapsed() / 10;
    assert!(
        per_sync < std::time::Duration::from_millis(250),
        "one Main sync of 5,000 items takes {per_sync:?}"
    );
}
