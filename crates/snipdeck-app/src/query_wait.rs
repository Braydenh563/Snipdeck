//! The short wait a slow search query gets for the next key (audit 4 M21, audit 5 M27).
//!
//! A one- or two-character word of an unspaced script (CJK, Thai) is searched in every item's text,
//! which is a scan on the UI thread. Main and the Panel hold such a query for [`QUERY_DEBOUNCE`] so a
//! second key replaces it. While it waits the window keeps what the user typed (a redraw must not put
//! the old query back), and anything the user does with the list first runs the waiting query, so an
//! Enter or a click never acts on the results of the previous one.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::time::Duration;

/// How long a slow query waits for the next key.
pub(crate) const QUERY_DEBOUNCE: Duration = Duration::from_millis(120);

/// Whether `query` has a word of one or two characters that is searched in the item text (an
/// unspaced script such as CJK): the store answers it with a scan of every item.
pub(crate) fn is_slow_query(query: &str) -> bool {
    snipdeck_core::search::Query::parse(query)
        .terms
        .iter()
        .any(|t| t.searches_body() && t.text.chars().count() < 3)
}

/// A query that waits for the next key, and the timer that lets it go.
#[derive(Default)]
pub(crate) struct QueryWait {
    timer: slint::Timer,
    pending: RefCell<Option<String>>,
}

impl QueryWait {
    /// Holds `query`; `run` gets it when [`QUERY_DEBOUNCE`] passes without a newer one or a flush.
    pub(crate) fn hold(self: &Rc<Self>, query: String, run: impl Fn(&str) + 'static) {
        *self.pending.borrow_mut() = Some(query);
        let this: Weak<Self> = Rc::downgrade(self);
        self.timer
            .start(slint::TimerMode::SingleShot, QUERY_DEBOUNCE, move || {
                if let Some(wait) = this.upgrade()
                    && let Some(query) = wait.take()
                {
                    run(&query);
                }
            });
    }

    /// The waiting query, if any; nothing waits afterwards.
    pub(crate) fn take(&self) -> Option<String> {
        self.timer.stop();
        self.pending.borrow_mut().take()
    }

    /// Drops the waiting query (a faster one replaces it).
    pub(crate) fn cancel(&self) {
        drop(self.take());
    }

    /// Whether a query waits: the window must keep the text the user typed.
    pub(crate) fn waiting(&self) -> bool {
        self.pending.borrow().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_cjk_and_thai_words_are_slow_and_nothing_else_is() {
        assert!(is_slow_query("の"));
        assert!(is_slow_query("日本"));
        assert!(is_slow_query("invoice 日"));
        assert!(!is_slow_query("a"));
        assert!(!is_slow_query("ab"));
        assert!(!is_slow_query("invoice"));
        assert!(!is_slow_query("日本語"));
        assert!(!is_slow_query(""));
    }

    #[test]
    fn a_held_query_waits_until_it_is_taken_and_a_newer_one_replaces_it() {
        let wait = Rc::new(QueryWait::default());
        assert!(!wait.waiting());
        wait.hold("日".to_owned(), |_| {});
        assert!(wait.waiting());
        wait.hold("日本".to_owned(), |_| {});
        assert_eq!(wait.take().as_deref(), Some("日本"));
        assert!(!wait.waiting());
        assert_eq!(wait.take(), None);
        wait.hold("日".to_owned(), |_| {});
        wait.cancel();
        assert!(!wait.waiting());
    }
}
