//! Audit 2026-12-20 A3-3: scoring an item that does not match a word must not allocate. The
//! typing-slip match once built a `String` for every swapped pair of letters, for every field
//! of every item, on every key: a search of 10,000 items went from 4 ms to 40 ms.
//!
//! The guard counts allocations (never the wall clock). It is the only test of this binary,
//! so no other test thread allocates while it counts; the count is per thread all the same.

#![allow(
    unsafe_code,
    reason = "a counting global allocator: `GlobalAlloc` is an unsafe trait"
)]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "test code: a failure is a failed test"
)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use snipdeck_core::search::{BodyMatches, Query, SearchIndex};
use snipdeck_core::{Item, ItemKind, ListId};

thread_local! {
    /// Allocations made by this thread; const-initialised and without a destructor, so the
    /// allocator may touch it at any time.
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: every call is passed to `System` unchanged; the counter is a thread-local `Cell`
// with no destructor and no allocation of its own.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|n| n.set(n.get() + 1));
        // SAFETY: the caller's contract is `System::alloc`'s.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from `System.alloc` with this `layout`.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.with(|n| n.set(n.get() + 1));
        // SAFETY: the caller's contract is `System::realloc`'s.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

/// How many allocations one query makes over `count` items none of which it matches. Under
/// 2,000 items the index scores on the calling thread, so this thread's count is all of it.
fn allocations_of_a_miss(count: usize) -> usize {
    let now = "2026-10-17T14:05:09Z".parse().unwrap();
    let items: Vec<Item> = (0..count)
        .map(|n| {
            // Shares letters with the query in the wrong order: the subsequence and the
            // swapped-pair checks both run to the end before they give up.
            let title = format!("Snippet number {n} about topic late pet");
            Item::new(ListId::generate(), title, ItemKind::Text, now)
        })
        .collect();
    let index = SearchIndex::new(&items);
    let query = Query::parse("reply template");
    let body = BodyMatches::default();
    let before = ALLOCATIONS.with(Cell::get);
    let hits = index.query(&query, &body, 50);
    let after = ALLOCATIONS.with(Cell::get);
    assert_eq!(hits.len(), 0, "nothing matches");
    after - before
}

#[test]
fn an_item_that_does_not_match_costs_no_allocation() {
    let few = allocations_of_a_miss(100);
    let many = allocations_of_a_miss(1_100);
    assert_eq!(
        many, few,
        "1,000 more items that do not match must not add an allocation"
    );
}
