//! Panel hotkey presses on their way from the hotkey thread to the UI thread.
//!
//! Each press used to be one call on the UI thread, and each call showed or hid the Panel with
//! the work that goes with it (reading the Target, which may wait on UI Automation, drawing,
//! taking or giving back the foreground). A user who holds or spams the chord queues presses
//! faster than that work ends, and the Panel then flickers through the backlog after the user
//! stopped (owner report: "the panel stops responding for a little"). Here the presses are
//! counted instead: only the first of a run posts a delivery, and the delivery takes every press
//! that arrived meanwhile, so the controller settles a whole run in one go
//! ([`Controller::on_hotkey_presses`](crate::controller::Controller::on_hotkey_presses)).

use std::sync::atomic::{AtomicU32, Ordering};

/// Presses of one hotkey waiting for the UI thread. Shared between the hotkey thread
/// ([`push`](Self::push)) and the UI thread ([`take`](Self::take)).
#[derive(Debug, Default)]
pub struct PressQueue(AtomicU32);

impl PressQueue {
    /// Counts a press. True when nothing was waiting: the caller posts one delivery to the UI
    /// thread, which [`take`](Self::take)s this press and any that follow before it runs.
    pub fn push(&self) -> bool {
        self.0
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                Some(n.saturating_add(1))
            })
            .is_ok_and(|before| before == 0)
    }

    /// Takes every press waiting (0 if another delivery already took them).
    pub fn take(&self) -> u32 {
        self.0.swap(0, Ordering::AcqRel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_of_presses_posts_one_delivery_that_takes_them_all() {
        let q = PressQueue::default();
        assert!(q.push(), "the first press posts");
        let posted = (0..19).filter(|_| q.push()).count();
        assert_eq!(posted, 0, "the rest ride on the delivery already posted");
        assert_eq!(q.take(), 20);
        assert_eq!(q.take(), 0);
        assert!(
            q.push(),
            "after the delivery ran, the next press posts again"
        );
        assert_eq!(q.take(), 1);
    }
}
