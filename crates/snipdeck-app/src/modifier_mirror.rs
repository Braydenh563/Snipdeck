//! Tells the Panel which modifier keys are held while it does not have the keyboard.
//!
//! The Panel is a window that a click does not activate: the app the user was in keeps the
//! keyboard, so a paste lands there. The toolkit learns of Shift, Ctrl and Alt only from key
//! events sent to a focused window, so on a Panel without the keyboard every click read as a
//! plain one: Shift+click (copy only) pasted, Ctrl+click and Alt+click did the plain thing too.
//! The windowing layer still reports the held modifiers with each pointer event, focused or
//! not; [`ModifierMirror`] turns those reports into the key presses and releases the toolkit
//! missed. It is the bookkeeping only (no window, no toolkit), so it is tested as it is.

/// The modifier keys a click can be combined with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    /// Either Shift key.
    pub shift: bool,
    /// Either Ctrl key.
    pub control: bool,
    /// Either Alt key.
    pub alt: bool,
}

/// One modifier key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modifier {
    /// Shift.
    Shift,
    /// Ctrl.
    Control,
    /// Alt.
    Alt,
}

/// A key event to give the toolkit: `key` went down (`pressed`) or came up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    /// The key.
    pub key: Modifier,
    /// Down (`true`) or up.
    pub pressed: bool,
}

/// What the toolkit was told on the window's behalf, and whether the window has the keyboard.
#[derive(Debug, Default)]
pub struct ModifierMirror {
    focused: bool,
    told: Held,
}

impl ModifierMirror {
    /// The windowing layer reported the modifiers now held. Returns what to tell the toolkit.
    ///
    /// Without the keyboard, every change is told. With it, the real key events arrive by
    /// themselves, so only a key this mirror pressed and the user let go before the window
    /// was focused is released (its real release went to another window).
    pub fn held(&mut self, now: Held) -> Vec<Change> {
        let mut out = Vec::new();
        let keys = [
            (Modifier::Shift, now.shift, &mut self.told.shift),
            (Modifier::Control, now.control, &mut self.told.control),
            (Modifier::Alt, now.alt, &mut self.told.alt),
        ];
        for (key, down, told) in keys {
            if down == *told || (down && self.focused) {
                continue;
            }
            *told = down;
            out.push(Change { key, pressed: down });
        }
        out
    }

    /// The window got or lost the keyboard. The toolkit forgets every modifier when a window
    /// loses it, so there is nothing of ours left to release.
    pub fn focused(&mut self, focused: bool) {
        self.focused = focused;
        if !focused {
            self.told = Held::default();
        }
    }

    /// The pointer left the window: no more reports come, so nothing may stay pressed on this
    /// mirror's word. Returns the releases to tell the toolkit.
    pub fn pointer_left(&mut self) -> Vec<Change> {
        self.held(Held::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIFT: Held = Held {
        shift: true,
        control: false,
        alt: false,
    };
    const NONE: Held = Held {
        shift: false,
        control: false,
        alt: false,
    };

    fn down(key: Modifier) -> Change {
        Change { key, pressed: true }
    }

    fn up(key: Modifier) -> Change {
        Change {
            key,
            pressed: false,
        }
    }

    #[test]
    fn shift_held_over_a_panel_without_the_keyboard_is_told_once_and_released() {
        let mut mirror = ModifierMirror::default();
        assert_eq!(mirror.held(SHIFT), [down(Modifier::Shift)]);
        assert_eq!(mirror.held(SHIFT), [], "the same report again says nothing");
        assert_eq!(mirror.held(NONE), [up(Modifier::Shift)]);
        assert_eq!(mirror.held(NONE), []);
    }

    #[test]
    fn each_key_is_told_by_itself() {
        let mut mirror = ModifierMirror::default();
        let all = Held {
            shift: true,
            control: true,
            alt: true,
        };
        assert_eq!(
            mirror.held(all),
            [
                down(Modifier::Shift),
                down(Modifier::Control),
                down(Modifier::Alt)
            ]
        );
        let ctrl_only = Held {
            control: true,
            ..NONE
        };
        assert_eq!(
            mirror.held(ctrl_only),
            [up(Modifier::Shift), up(Modifier::Alt)]
        );
    }

    #[test]
    fn a_focused_panel_hears_its_own_keys_so_nothing_is_pressed_twice() {
        let mut mirror = ModifierMirror::default();
        mirror.focused(true);
        assert_eq!(mirror.held(SHIFT), []);
        assert_eq!(mirror.held(NONE), []);
    }

    /// Shift+click a row, then the Panel takes the keyboard (a click into the search box) after
    /// Shift came up: that release went to the other app, so the mirror gives it.
    #[test]
    fn a_key_the_mirror_pressed_is_released_after_the_panel_is_focused() {
        let mut mirror = ModifierMirror::default();
        assert_eq!(mirror.held(SHIFT), [down(Modifier::Shift)]);
        mirror.focused(true);
        assert_eq!(mirror.held(NONE), [up(Modifier::Shift)]);
    }

    /// The stale Shift of the playtest: nothing this mirror pressed may outlive the focus or
    /// the pointer being over the Panel.
    #[test]
    fn losing_the_keyboard_or_the_pointer_leaves_nothing_pressed() {
        let mut mirror = ModifierMirror::default();
        mirror.focused(true);
        mirror.focused(false);
        assert_eq!(mirror.held(SHIFT), [down(Modifier::Shift)]);
        assert_eq!(mirror.pointer_left(), [up(Modifier::Shift)]);
        assert_eq!(mirror.pointer_left(), []);
        // Pressed, then the Panel is focused and unfocused: the toolkit cleared it itself.
        assert_eq!(mirror.held(SHIFT), [down(Modifier::Shift)]);
        mirror.focused(true);
        mirror.focused(false);
        assert_eq!(mirror.held(NONE), [], "nothing left to release");
        assert_eq!(mirror.held(SHIFT), [down(Modifier::Shift)]);
    }
}
