//! Property test for the paste queue behind "Paste next" and the paste stack: Next, Back and
//! Restart (and a paste that did not happen, and items going away) checked against a model that
//! says exactly which item each press gives, so no press skips an item or repeats one except
//! where the user asked (Back, an unreported paste).
//!
//! 128 cases of up to 60 presses: pure data, microseconds each.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

use proptest::prelude::*;
use snipdeck_app::paste_next::{Next, PasteQueue, Source};
use snipdeck_core::ItemId;

#[derive(Debug, Clone, Copy)]
enum Op {
    /// A press that pastes (peek, then `used`).
    Next,
    /// A press whose paste did not happen (peek only).
    Unreported,
    Back,
    Restart,
    /// An item (by index into what is left of the order) is deleted.
    Forget(usize),
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        6 => Just(Op::Next),
        1 => Just(Op::Unreported),
        2 => Just(Op::Back),
        1 => Just(Op::Restart),
        1 => (0usize..8).prop_map(Op::Forget),
    ]
}

fn ids(n: usize) -> Vec<ItemId> {
    (0..n).map(|_| ItemId::generate()).collect()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, ..ProptestConfig::default() })]

    /// Every press gives the item the model says, whatever came before.
    #[test]
    fn next_back_and_restart_never_skip_or_repeat(
        len in 0usize..8,
        ops in proptest::collection::vec(op(), 0..60),
    ) {
        let source = Source::Stack;
        let mut order = ids(len);
        let initial = order.clone();
        let mut queue = PasteQueue::default();
        // The model: `order` and the position `pos` of the next item to paste. `started` is
        // false until the first press of a run: the order is copied then.
        let mut pos = 0usize;
        let mut started = false;
        for op in ops {
            match op {
                Op::Next | Op::Unreported => {
                    let got = queue.peek(source, || initial.clone());
                    if !started {
                        order = initial.clone();
                        started = true;
                    }
                    if order.is_empty() {
                        prop_assert_eq!(got, Next::Empty);
                        started = false;
                        pos = 0;
                    } else if pos < order.len() {
                        prop_assert_eq!(got, Next::Item(order[pos]));
                        if let (Op::Next, Next::Item(item)) = (op, got) {
                            queue.used(item);
                            pos += 1;
                        }
                    } else {
                        prop_assert_eq!(got, Next::Finished);
                        started = false;
                        pos = 0;
                    }
                }
                Op::Back => {
                    let moved = queue.back();
                    prop_assert_eq!(moved, pos > 0);
                    pos = pos.saturating_sub(1);
                }
                Op::Restart => {
                    queue.reset();
                    started = false;
                    pos = 0;
                }
                Op::Forget(i) => {
                    if started && !order.is_empty() {
                        let gone = order[i % order.len()];
                        let at = order.iter().position(|x| *x == gone).unwrap();
                        order.remove(at);
                        if at < pos {
                            pos -= 1;
                        }
                        queue.forget(&[gone]);
                    }
                }
            }
            prop_assert_eq!(queue.position(), pos);
        }
    }

    /// With no Back, Restart or deletions, a run hands out the items once each, in order, then
    /// says Finished once, then starts again at the first.
    #[test]
    fn a_plain_run_visits_each_item_once_in_order(len in 1usize..12, laps in 1usize..4) {
        let source = Source::Stack;
        let order = ids(len);
        let mut queue = PasteQueue::default();
        for _ in 0..laps {
            for item in &order {
                let got = queue.peek(source, || order.clone());
                prop_assert_eq!(got, Next::Item(*item));
                queue.used(*item);
            }
            prop_assert_eq!(queue.peek(source, || order.clone()), Next::Finished);
        }
    }
}
