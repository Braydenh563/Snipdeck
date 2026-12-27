//! A count of work done, for tests that show an operation is linear without reading a clock.
//!
//! Code that could go quadratic over a large library (the trigger index, the store's whole-table
//! reads) adds its steps here: one per look-up, per row read, per entry visited. A test reads
//! [`counted`] before and after a job at two sizes and compares the difference. The count
//! belongs to the calling thread, so tests running side by side do not disturb each other, and
//! outside tests it costs one addition.

use std::cell::Cell;

thread_local! {
    static STEPS: Cell<u64> = const { Cell::new(0) };
}

/// Adds `steps` to this thread's count.
pub fn count(steps: u64) {
    STEPS.with(|s| s.set(s.get().wrapping_add(steps)));
}

/// The steps counted on this thread so far.
#[must_use]
pub fn counted() -> u64 {
    STEPS.with(Cell::get)
}
