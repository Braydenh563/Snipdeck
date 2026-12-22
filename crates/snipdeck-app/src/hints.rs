//! One-time hints (learnability pass): a one-line, dismissable note the first time a feature's surface appears in
//! the Panel or the Main window. Slint-free and pure. Which hint shows is decided here; its words live in the UI
//! crate's `HintTexts` global, in the order of [`Hint::ALL`], so they are translated there.
//!
//! The rules: a hint shows once (it is written to `Settings::hints_seen` the moment it shows, so a restart or a
//! crash never brings it back), at most one is on screen at a time (across both windows), and none shows before the
//! welcome tour has been finished or skipped.

/// A feature with a one-time hint, in the order a new user meets them (the order of `HintTexts`; where two are due at
/// once, the earlier one shows first and the later one waits for the next time its surface appears).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hint {
    /// The board switcher: what a board is, and how a tag differs.
    Boards,
    /// Items can be marked to paste in order (the paste stack).
    Marking,
    /// Groups inside a list.
    Groups,
    /// Sensitive items: hidden, and encrypted on disk.
    Sensitive,
    /// A template item: its `{field:…}` placeholders.
    Placeholders,
    /// The Colours tab: palettes.
    Palettes,
}

impl Hint {
    /// Every hint, in priority order.
    pub const ALL: [Hint; 6] = [
        Hint::Boards,
        Hint::Marking,
        Hint::Groups,
        Hint::Sensitive,
        Hint::Placeholders,
        Hint::Palettes,
    ];

    /// The id written to the settings file: never changed once released.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Boards => "boards",
            Self::Marking => "marking",
            Self::Groups => "groups",
            Self::Sensitive => "sensitive",
            Self::Placeholders => "placeholders",
            Self::Palettes => "palettes",
        }
    }

    /// The position in [`Hint::ALL`]: the index of this hint's words in `HintTexts`, and what the windows show.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Boards => 0,
            Self::Marking => 1,
            Self::Groups => 2,
            Self::Sensitive => 3,
            Self::Placeholders => 4,
            Self::Palettes => 5,
        }
    }

    /// Whether the hint stays on screen after its surface has left, until the user dismisses it. The Boards hint's
    /// surface is a menu that covers the hint bar, so it would be gone before it could be read.
    #[must_use]
    pub const fn sticky(self) -> bool {
        matches!(self, Self::Boards)
    }

    /// The hint with this window index, if any.
    #[must_use]
    pub fn from_index(index: i32) -> Option<Self> {
        usize::try_from(index)
            .ok()
            .and_then(|i| Self::ALL.get(i).copied())
    }
}

/// The window a hint shows in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintWindow {
    /// The small Panel.
    Panel,
    /// The Main window.
    Main,
}

/// The hint on screen, if any.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Hints {
    active: Option<(HintWindow, Hint)>,
}

impl Hints {
    /// The hint that shows in `window` now.
    #[must_use]
    pub fn showing(&self, window: HintWindow) -> Option<Hint> {
        self.active.filter(|(w, _)| *w == window).map(|(_, h)| h)
    }

    /// `window` shows these `surfaces` now, and `seen` are the ids already shown for good. Returns the hint that has
    /// just come on screen (the caller records it as seen), or `None` when nothing new shows. A hint whose surface
    /// has left its window goes away (unless it is [`Hint::sticky`]); a hint in the other window is left alone and holds back any new one.
    pub fn offer(
        &mut self,
        window: HintWindow,
        surfaces: &[Hint],
        seen: &[String],
    ) -> Option<Hint> {
        if let Some((w, hint)) = self.active {
            if w == window && !hint.sticky() && !surfaces.contains(&hint) {
                self.active = None;
            } else {
                return None;
            }
        }
        let next = Hint::ALL
            .into_iter()
            .find(|h| surfaces.contains(h) && !seen.iter().any(|s| s == h.id()))?;
        self.active = Some((window, next));
        Some(next)
    }

    /// `window` is closed: its hint goes, a sticky one too, so the other window is not held back.
    pub fn leave(&mut self, window: HintWindow) {
        if self.showing(window).is_some() {
            self.active = None;
        }
    }

    /// The user dismissed the hint on screen.
    pub fn dismiss(&mut self) {
        self.active = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(hints: &[Hint]) -> Vec<String> {
        hints.iter().map(|h| h.id().to_owned()).collect()
    }

    #[test]
    fn ids_and_indexes_are_unique_and_in_order() {
        for (i, h) in Hint::ALL.into_iter().enumerate() {
            assert_eq!(h.index(), i);
            assert_eq!(Hint::from_index(i32::try_from(i).unwrap()), Some(h));
        }
        let mut ids: Vec<_> = Hint::ALL.iter().map(|h| h.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), Hint::ALL.len());
        assert_eq!(Hint::from_index(-1), None);
        assert_eq!(Hint::from_index(6), None);
    }

    #[test]
    fn a_hint_shows_when_its_surface_appears() {
        let mut hints = Hints::default();
        assert_eq!(hints.offer(HintWindow::Panel, &[], &[]), None);
        assert_eq!(
            hints.offer(HintWindow::Panel, &[Hint::Palettes], &[]),
            Some(Hint::Palettes)
        );
        assert_eq!(hints.showing(HintWindow::Panel), Some(Hint::Palettes));
        assert_eq!(hints.showing(HintWindow::Main), None);
    }

    #[test]
    fn a_hint_already_seen_never_shows_again() {
        let mut hints = Hints::default();
        let done = seen(&[Hint::Groups]);
        assert_eq!(hints.offer(HintWindow::Main, &[Hint::Groups], &done), None);
        assert_eq!(hints.showing(HintWindow::Main), None);
    }

    #[test]
    fn only_one_hint_shows_at_a_time_and_the_other_waits() {
        let mut hints = Hints::default();
        let both = [Hint::Sensitive, Hint::Groups];
        // Groups comes before Sensitive in the order a user meets them.
        assert_eq!(
            hints.offer(HintWindow::Main, &both, &[]),
            Some(Hint::Groups)
        );
        // While it is up, nothing else is offered, in this window or the other.
        assert_eq!(
            hints.offer(HintWindow::Main, &both, &seen(&[Hint::Groups])),
            None
        );
        assert_eq!(
            hints.offer(HintWindow::Panel, &both, &seen(&[Hint::Groups])),
            None
        );
        assert_eq!(hints.showing(HintWindow::Main), Some(Hint::Groups));
        // Dismissed: the next one comes with the next offer.
        hints.dismiss();
        assert_eq!(hints.showing(HintWindow::Main), None);
        assert_eq!(
            hints.offer(HintWindow::Main, &both, &seen(&[Hint::Groups])),
            Some(Hint::Sensitive)
        );
    }

    #[test]
    fn a_hint_goes_when_its_surface_leaves() {
        let mut hints = Hints::default();
        assert_eq!(
            hints.offer(HintWindow::Panel, &[Hint::Palettes], &[]),
            Some(Hint::Palettes)
        );
        let done = seen(&[Hint::Palettes]);
        assert_eq!(hints.offer(HintWindow::Panel, &[], &done), None);
        assert_eq!(hints.showing(HintWindow::Panel), None);
    }

    #[test]
    fn a_sticky_hint_stays_after_its_surface_leaves_until_dismissed() {
        let mut hints = Hints::default();
        assert_eq!(
            hints.offer(HintWindow::Panel, &[Hint::Boards], &[]),
            Some(Hint::Boards)
        );
        let done = seen(&[Hint::Boards]);
        assert_eq!(hints.offer(HintWindow::Panel, &[], &done), None);
        assert_eq!(hints.showing(HintWindow::Panel), Some(Hint::Boards));
        hints.dismiss();
        assert_eq!(hints.showing(HintWindow::Panel), None);
    }
}
