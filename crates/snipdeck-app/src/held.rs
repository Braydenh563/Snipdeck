//! Events that arrive before there is anything to act on them. The update and start-up failure
//! windows run the event loop before the Panel exists, and a "quit" or a tray click that arrives
//! then must still be acted on.

use std::cell::RefCell;

type Event<T> = Box<dyn FnOnce(&T)>;

/// A target that is bound once it exists, and the events kept for it until then. UI thread only.
pub struct UntilBound<T> {
    target: RefCell<Option<T>>,
    kept: RefCell<Vec<Event<T>>>,
}

impl<T> Default for UntilBound<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> UntilBound<T> {
    /// Nothing bound, nothing kept.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            target: RefCell::new(None),
            kept: RefCell::new(Vec::new()),
        }
    }

    /// Binds the target. What was kept waits for [`run_kept`](Self::run_kept).
    pub fn bind(&self, target: T) {
        *self.target.borrow_mut() = Some(target);
    }

    /// Whether there is a target yet.
    pub fn is_bound(&self) -> bool {
        self.target.borrow().is_some()
    }

    /// Runs `event` with the target. Returns false, dropping the event, when there is none.
    pub fn now(&self, event: impl FnOnce(&T)) -> bool {
        self.target.borrow().as_ref().map(event).is_some()
    }

    /// Runs `event` with the target, or keeps it until there is one.
    pub fn now_or_keep(&self, event: impl FnOnce(&T) + 'static) {
        if self.is_bound() {
            self.now(event);
        } else {
            self.kept.borrow_mut().push(Box::new(event));
        }
    }

    /// Runs what was kept, once each, in the order it arrived.
    pub fn run_kept(&self) {
        let kept = std::mem::take(&mut *self.kept.borrow_mut());
        for event in kept {
            self.now(event);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;

    type Seen = RefCell<Vec<u8>>;

    #[test]
    fn what_arrives_before_the_target_runs_once_in_order_when_asked() {
        let until = UntilBound::new();
        let seen = Rc::new(Seen::default());
        until.now_or_keep(|s: &Rc<Seen>| s.borrow_mut().push(1));
        until.now_or_keep(|s| s.borrow_mut().push(2));
        until.bind(Rc::clone(&seen));
        assert!(seen.borrow().is_empty(), "binding alone runs nothing");
        until.run_kept();
        until.run_kept();
        assert_eq!(*seen.borrow(), [1, 2]);
    }

    #[test]
    fn once_bound_an_event_runs_at_once() {
        let until = UntilBound::new();
        let seen = Rc::new(Seen::default());
        until.bind(Rc::clone(&seen));
        until.now_or_keep(|s| s.borrow_mut().push(3));
        assert_eq!(*seen.borrow(), [3]);
    }

    #[test]
    fn without_a_target_an_event_that_is_not_kept_is_dropped() {
        let until = UntilBound::<Seen>::new();
        assert!(!until.now(|_| panic!("no target")));
        until.bind(Seen::default());
        until.run_kept();
        assert!(until.now(|s| assert!(s.borrow().is_empty())));
    }
}
