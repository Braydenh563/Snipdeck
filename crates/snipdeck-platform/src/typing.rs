//! Typed-trigger expansion, the portable half: what a key press means to the matcher, and the
//! rolling buffer of what was typed (v1.1 slice 5b).
//!
//! The Windows keyboard hook (`windows::typing_hook`) translates each key press with the
//! foreground layout and hands a [`Stroke`] to [`classify`]; the result feeds a [`TypeBuffer`],
//! whose suffix is compared with the item triggers.
//!
//! **Privacy.** At rest, typed characters live only in a [`TypeBuffer`] of [`BUFFER_CHARS`]
//! characters, which is wiped on reset and on drop. In transit a character is also in the hook's
//! stack frame and in the event channel until the consumer takes it; the hook zeroizes its
//! `ToUnicodeEx` output, but the channel slot and the consumer's copies are not wiped (a `char`
//! is `Copy`). Nothing here implements `Debug` with the characters, so they cannot reach a log
//! or a trace by accident; keep it that way.

use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;
use zeroize::Zeroize;

/// How many of the latest typed characters are kept; the longest trigger must fit.
pub const BUFFER_CHARS: usize = 32;

/// `VK_BACK`.
pub const VK_BACK: u16 = 0x08;
/// `VK_TAB`.
pub const VK_TAB: u16 = 0x09;
/// `VK_RETURN`.
pub const VK_RETURN: u16 = 0x0D;
/// `VK_SHIFT`, `VK_CONTROL`, `VK_MENU` (the generic modifier keys).
pub const VK_SHIFT: u16 = 0x10;
/// `VK_CONTROL`.
pub const VK_CONTROL: u16 = 0x11;
/// `VK_MENU` (`Alt`).
pub const VK_MENU: u16 = 0x12;
/// `VK_CAPITAL` (`Caps Lock`).
pub const VK_CAPITAL: u16 = 0x14;
/// `VK_ESCAPE`.
pub const VK_ESCAPE: u16 = 0x1B;
/// `VK_PRIOR` (`Page Up`) .. `VK_DOWN`: `Page Up`, `Page Down`, `End`, `Home`, arrows.
pub const VK_PRIOR: u16 = 0x21;
/// `VK_DOWN`, the last of the navigation block.
pub const VK_DOWN: u16 = 0x28;
/// `VK_DELETE`.
pub const VK_DELETE: u16 = 0x2E;
/// `VK_LWIN`.
pub const VK_LWIN: u16 = 0x5B;
/// `VK_RWIN`.
pub const VK_RWIN: u16 = 0x5C;
/// `VK_NUMLOCK`.
pub const VK_NUMLOCK: u16 = 0x90;
/// `VK_SCROLL`.
pub const VK_SCROLL: u16 = 0x91;
/// `VK_LSHIFT` .. `VK_RMENU`: the left and right modifier keys.
pub const VK_LSHIFT: u16 = 0xA0;
/// `VK_RSHIFT`.
pub const VK_RSHIFT: u16 = 0xA1;
/// `VK_RMENU`, the last of the left/right modifier block.
pub const VK_RMENU: u16 = 0xA5;
/// `VK_PROCESSKEY`: an IME is composing; the key does not map to a character.
pub const VK_PROCESSKEY: u16 = 0xE5;

/// What `ToUnicodeEx` (flag `0x4`, foreground layout) made of a key press.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Translation {
    /// Exactly one character.
    Text(char),
    /// A dead key (accent waiting for a letter), with the accent as the spacing character
    /// `ToUnicodeEx` reports for it (`^`, `´`, `` ` ``), when it did.
    Dead(Option<char>),
    /// No character, or more than one.
    Nothing,
}

// A character is a typed secret candidate: never print it.
impl std::fmt::Debug for Translation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(_) => f.write_str("Text(..)"),
            Self::Dead(_) => f.write_str("Dead"),
            Self::Nothing => f.write_str("Nothing"),
        }
    }
}

/// One key press as the hook sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stroke {
    /// The virtual-key code.
    pub vk: u16,
    /// `Ctrl` is down.
    pub ctrl: bool,
    /// `Alt` is down. `Ctrl` and `Alt` together are `AltGr` on layouts that have it.
    pub alt: bool,
    /// A Windows key is down.
    pub win: bool,
    /// The translation of this press.
    pub text: Translation,
}

/// What the matcher does with a key press.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TypedEvent {
    /// A character was typed.
    Char(char),
    /// The last character was erased.
    Backspace,
    /// A plain `Tab` that the hook swallowed because a suggestion hint is showing, with the number
    /// of the hint it was swallowed for and the window it was typed in (the hook only produces this while the UI has armed that
    /// hint; otherwise `Tab` is a [`Reset`](Self::Reset)).
    Tab(u64, isize),
    /// The typing context is gone (focus moved, caret jumped, an IME composes): forget everything.
    Reset,
    /// No key: the app put something on the worker's update channel and wakes it to look (it blocks
    /// on this channel while nothing is pending, instead of polling). Never sent by the hook.
    Wake,
}

// A character is a typed secret candidate: never print it.
impl std::fmt::Debug for TypedEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Char(_) => f.write_str("Char(..)"),
            Self::Backspace => f.write_str("Backspace"),
            Self::Tab(..) => f.write_str("Tab"),
            Self::Reset => f.write_str("Reset"),
            Self::Wake => f.write_str("Wake"),
        }
    }
}

/// Whether `stroke` is a `Tab` with no `Ctrl`, `Alt` or Windows key (the caller rules out
/// `Shift`, which a [`Stroke`] does not carry): the only press a suggestion hint takes.
#[must_use]
pub fn is_plain_tab(stroke: Stroke) -> bool {
    stroke.vk == VK_TAB && !stroke.ctrl && !stroke.alt && !stroke.win
}

/// Maps a key press to what the matcher should do, or `None` when the press changes nothing
/// (a bare modifier, Caps Lock).
///
/// Resets: the Windows key, `Ctrl` or `Alt` alone (a shortcut), `Ctrl+Backspace` (a word),
/// arrows, `Home`, `End`, `Page Up/Down`, `Enter`, `Esc`, `Tab`, `Delete`, `VK_PROCESSKEY`
/// (IME), a dead key (the composed letter cannot be known, so the buffer is dropped), and any
/// press that yields no single printable character. `Ctrl` with `Alt` is `AltGr`: its
/// translation is typed text.
pub fn classify(stroke: Stroke) -> Option<TypedEvent> {
    let vk = stroke.vk;
    if matches!(vk, VK_LWIN | VK_RWIN) {
        return Some(TypedEvent::Reset);
    }
    if matches!(
        vk,
        VK_SHIFT | VK_CONTROL | VK_MENU | VK_CAPITAL | VK_NUMLOCK | VK_SCROLL
    ) || (VK_LSHIFT..=VK_RMENU).contains(&vk)
    {
        return None;
    }
    let shortcut = stroke.win || (stroke.ctrl != stroke.alt);
    if vk == VK_PROCESSKEY
        || matches!(vk, VK_TAB | VK_RETURN | VK_ESCAPE | VK_DELETE)
        || (VK_PRIOR..=VK_DOWN).contains(&vk)
        || shortcut
    {
        return Some(TypedEvent::Reset);
    }
    if vk == VK_BACK {
        return Some(TypedEvent::Backspace);
    }
    match stroke.text {
        Translation::Text(c) if !c.is_control() => Some(TypedEvent::Char(c)),
        _ => Some(TypedEvent::Reset),
    }
}

/// [`classify`] with the memory a dead key and Caps Lock need.
///
/// With `ToUnicodeEx` flag `0x4` the pending accent is not consumed, so the key typed after a
/// dead key translates to its plain letter while the app composes another (`^` then `e` is `ê`).
/// So a dead key resets, and the letter after it is composed here: the accent as a combining mark
/// plus the letter, in NFC (`ê`); a space after the accent types the accent itself. A letter that
/// has no precomposed form with that accent is swallowed (a reset) rather than guessed. Bare
/// modifiers in between change nothing.
///
/// Caps Lock is tracked here: asking the system for the toggle state on the hook thread can be
/// stale. The count follows the first press only (Windows repeats a held key but toggles once),
/// and the hook corrects it ([`caps_read`](Self::caps_read)) from a true reading whenever it may
/// have missed or misread something.
#[derive(Debug, Default, Clone, Copy)]
pub struct Classifier {
    /// A dead key was just pressed.
    dead: bool,
    /// The accent that dead key left, when the layout reported one.
    accent: Option<char>,
    caps: bool,
    /// Caps Lock is held: its repeats toggle nothing.
    caps_held: bool,
    /// The number of the latest reading of Caps Lock, raised by a press too: an older reading
    /// says nothing any more.
    reading: u32,
}

impl Classifier {
    /// A classifier with no dead key pending and Caps Lock off.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(test)]
    fn with_caps(on: bool) -> Self {
        Self {
            caps: on,
            ..Self::default()
        }
    }

    /// The system's Caps Lock state is about to be read; the answer goes to
    /// [`caps_read`](Self::caps_read) with this number.
    pub fn reading_caps(&mut self) -> u32 {
        self.reading = self.reading.wrapping_add(1);
        self.reading
    }

    /// Reading number `reading` found Caps Lock `on`. Nothing when a later reading was started or
    /// Caps Lock was pressed meanwhile.
    pub fn caps_read(&mut self, reading: u32, on: bool) {
        if reading == self.reading {
            self.caps = on;
        }
    }

    /// The key `vk` went up. Returns whether the system's Caps Lock state is worth reading
    /// again: after every Caps Lock press (another program may have kept it from Windows), and
    /// after a Shift while the lock is on (a Windows setting lets Shift turn it off).
    pub fn key_up(&mut self, vk: u16) -> bool {
        match vk {
            VK_CAPITAL => {
                self.caps_held = false;
                true
            }
            VK_SHIFT | VK_LSHIFT | VK_RSHIFT => self.caps,
            _ => false,
        }
    }

    /// Whether Caps Lock is on, counting the presses seen so far.
    #[must_use]
    pub fn caps(&self) -> bool {
        self.caps
    }

    /// Like [`classify`].
    pub fn classify(&mut self, stroke: Stroke) -> Option<TypedEvent> {
        if stroke.vk == VK_CAPITAL && !std::mem::replace(&mut self.caps_held, true) {
            self.caps = !self.caps;
            self.reading_caps();
        }
        let event = classify(stroke)?;
        let (pending, accent) = (std::mem::take(&mut self.dead), self.accent.take());
        if let Translation::Dead(new) = stroke.text
            && event == TypedEvent::Reset
        {
            (self.dead, self.accent) = (true, new);
        }
        if let (true, TypedEvent::Char(c)) = (pending, event) {
            return Some(compose(accent, c).map_or(TypedEvent::Reset, TypedEvent::Char));
        }
        Some(event)
    }
}

/// Whether the low-level hooks still get input. Windows removes a hook that answered too late and
/// says nothing (Microsoft Learn, `LowLevelKeyboardProc`), so the only sign is input the session
/// had (`GetLastInputInfo`) and the hooks did not see. Times are Windows tick counts in
/// milliseconds, which wrap after 49 days.
#[derive(Debug, Clone, Copy)]
pub struct HookHealth {
    seen: u32,
    /// When the hooks were last put back because input was missed.
    put_back: Option<u32>,
}

impl HookHealth {
    /// How far the session's last input may be ahead of the last one the hooks saw: more than
    /// the second Windows gives a hook at most.
    const SLACK_MS: i32 = 1500;
    /// The hooks never see some input (a window that runs as administrator, touch), so they are
    /// put back at most this often for missed input.
    const REST_MS: u32 = 60_000;
    /// This long without input, the user may have been on a desktop the hooks do not see: the
    /// lock screen, or the question whether a program may make changes.
    const AWAY_MS: u32 = 2000;

    /// Hooks installed at `now`.
    #[must_use]
    pub fn new(now: u32) -> Self {
        Self {
            seen: now,
            put_back: None,
        }
    }

    /// A hook was called at `now`. Whether that ends a silence in which keys may have been
    /// pressed unseen: Caps Lock is then read again, for what was counted may be stale. The answer
    /// comes after this input, so a letter typed first thing still has the old state; the mouse
    /// moving is enough to avoid it.
    #[must_use]
    pub fn saw(&mut self, now: u32) -> bool {
        let silence = now.wrapping_sub(self.seen);
        self.seen = now;
        silence >= Self::AWAY_MS
    }

    /// Whether the hooks must be put back: the session's last input, at `last_input`, never
    /// reached them. A "yes" counts as done at `now`.
    pub fn missed(&mut self, now: u32, last_input: u32) -> bool {
        let ahead = last_input.wrapping_sub(self.seen).cast_signed();
        let rested = self
            .put_back
            .is_none_or(|at| now.wrapping_sub(at) >= Self::REST_MS);
        let missed = ahead > Self::SLACK_MS && rested;
        if missed {
            self.put_back = Some(now);
            self.seen = now;
        }
        missed
    }
}

/// The letter a dead key `accent` and then `typed` make, if it is one character.
fn compose(accent: Option<char>, typed: char) -> Option<char> {
    let accent = accent?;
    if typed == ' ' {
        return Some(accent);
    }
    let mark = match accent {
        '`' => '\u{300}',
        '´' | '\'' => '\u{301}',
        '^' | 'ˆ' => '\u{302}',
        '~' | '˜' => '\u{303}',
        '¯' => '\u{304}',
        '˘' => '\u{306}',
        '˙' => '\u{307}',
        '¨' => '\u{308}',
        '°' | '˚' => '\u{30A}',
        '˝' => '\u{30B}',
        'ˇ' => '\u{30C}',
        '¸' => '\u{327}',
        '˛' => '\u{328}',
        _ => return None,
    };
    let mut composed = [typed, mark].into_iter().nfc();
    match (composed.next(), composed.next()) {
        (Some(c), None) => Some(c),
        _ => None,
    }
}

/// How many Backspaces erase `trigger`: one per grapheme cluster (a letter with a combining
/// mark, or a ZWJ emoji, is one key press to erase).
#[must_use]
pub fn backspace_count(trigger: &str) -> usize {
    trigger.graphemes(true).count()
}

/// The latest [`BUFFER_CHARS`] typed characters. `Debug` shows no contents.
pub struct TypeBuffer {
    chars: [char; BUFFER_CHARS],
    len: usize,
}

impl std::fmt::Debug for TypeBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TypeBuffer").finish_non_exhaustive()
    }
}

impl Default for TypeBuffer {
    fn default() -> Self {
        Self {
            chars: ['\0'; BUFFER_CHARS],
            len: 0,
        }
    }
}

impl Drop for TypeBuffer {
    fn drop(&mut self) {
        self.reset();
    }
}

impl TypeBuffer {
    /// An empty buffer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies one event.
    pub fn apply(&mut self, event: TypedEvent) {
        match event {
            TypedEvent::Char(c) => self.push(c),
            TypedEvent::Backspace => self.len = self.len.saturating_sub(1),
            TypedEvent::Reset | TypedEvent::Tab(..) => self.reset(),
            TypedEvent::Wake => {}
        }
        if self.len < BUFFER_CHARS {
            self.chars[self.len..].zeroize();
        }
    }

    fn push(&mut self, c: char) {
        if self.len == BUFFER_CHARS {
            self.chars.copy_within(1.., 0);
            self.len -= 1;
        }
        self.chars[self.len] = c;
        self.len += 1;
    }

    /// Forgets everything typed, wiping the storage.
    pub fn reset(&mut self) {
        self.chars.zeroize();
        self.len = 0;
    }

    /// How many characters are held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether nothing is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The matcher hook point: the index (into `triggers`) of the longest non-empty trigger that
    /// the typed text ends with. Empty and over-long triggers never match. The caller decides
    /// whether to expand; on an expansion it erases [`backspace_count`] characters with
    /// [`crate::keys::backspaces`] and calls [`reset`](Self::reset).
    pub fn suffix_match<S: AsRef<str>>(&self, triggers: &[S]) -> Option<usize> {
        let typed = &self.chars[..self.len];
        let mut best: Option<(usize, usize)> = None;
        for (index, trigger) in triggers.iter().enumerate() {
            let mut count = 0;
            let mut matches = true;
            // Compare from the end of both.
            for (a, b) in trigger.as_ref().chars().rev().zip(typed.iter().rev()) {
                if a != *b {
                    matches = false;
                    break;
                }
            }
            if matches {
                count = trigger.as_ref().chars().count();
            }
            if matches && count > 0 && count <= self.len && best.is_none_or(|(_, n)| count > n) {
                best = Some((index, count));
            }
        }
        best.map(|(index, _)| index)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_a_plain_tab_is_the_hints() {
        let tab = |ctrl, alt, win| Stroke {
            vk: VK_TAB,
            ctrl,
            alt,
            win,
            text: Translation::Nothing,
        };
        assert!(is_plain_tab(tab(false, false, false)));
        assert!(!is_plain_tab(tab(true, false, false)));
        assert!(!is_plain_tab(tab(false, true, false)));
        assert!(!is_plain_tab(tab(false, false, true)));
        assert!(!is_plain_tab(Stroke {
            vk: 0x41,
            ctrl: false,
            alt: false,
            win: false,
            text: Translation::Text('a')
        }));
        // Without the hint's flag a Tab is only a reset.
        assert_eq!(classify(tab(false, false, false)), Some(TypedEvent::Reset));
    }

    use super::*;

    fn stroke(vk: u16, text: Translation) -> Stroke {
        Stroke {
            vk,
            ctrl: false,
            alt: false,
            win: false,
            text,
        }
    }

    fn ch(vk: u16, c: char) -> Stroke {
        stroke(vk, Translation::Text(c))
    }

    #[test]
    fn the_key_event_table() {
        // Plain letters, Shift (the translation already carries the case), Caps Lock.
        assert_eq!(classify(ch(0x41, 'a')), Some(TypedEvent::Char('a')));
        assert_eq!(classify(ch(0x41, 'A')), Some(TypedEvent::Char('A')));
        assert_eq!(classify(ch(0xBA, ';')), Some(TypedEvent::Char(';')));
        assert_eq!(classify(ch(0x20, ' ')), Some(TypedEvent::Char(' ')));
        // The modifier keys themselves change nothing.
        for vk in [
            VK_SHIFT, VK_CONTROL, VK_MENU, VK_CAPITAL, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5,
        ] {
            assert_eq!(classify(stroke(vk, Translation::Nothing)), None, "{vk:#x}");
        }
        // AltGr is Ctrl+Alt: typed text.
        let altgr = Stroke {
            ctrl: true,
            alt: true,
            ..ch(0x51, '@')
        };
        assert_eq!(classify(altgr), Some(TypedEvent::Char('@')));
        // Ctrl alone, Alt alone, Win: shortcuts.
        for (ctrl, alt, win) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            let shortcut = Stroke {
                ctrl,
                alt,
                win,
                ..ch(0x56, 'v')
            };
            assert_eq!(classify(shortcut), Some(TypedEvent::Reset));
        }
        assert_eq!(
            classify(stroke(VK_LWIN, Translation::Nothing)),
            Some(TypedEvent::Reset)
        );
        // Backspace erases; Ctrl+Backspace erases a word we cannot follow.
        assert_eq!(
            classify(stroke(VK_BACK, Translation::Nothing)),
            Some(TypedEvent::Backspace)
        );
        let word = Stroke {
            ctrl: true,
            ..stroke(VK_BACK, Translation::Nothing)
        };
        assert_eq!(classify(word), Some(TypedEvent::Reset));
        // Dead key, IME, navigation, keys with no character.
        assert_eq!(
            classify(stroke(0xDC, Translation::Dead(None))),
            Some(TypedEvent::Reset)
        );
        assert_eq!(
            classify(stroke(VK_PROCESSKEY, Translation::Text('x'))),
            Some(TypedEvent::Reset)
        );
        for vk in [
            0x25, 0x26, 0x27, 0x28, 0x24, 0x23, 0x21, 0x22, VK_RETURN, VK_ESCAPE, VK_TAB, VK_DELETE,
        ] {
            assert_eq!(
                classify(stroke(vk, Translation::Nothing)),
                Some(TypedEvent::Reset),
                "{vk:#x}"
            );
        }
        assert_eq!(
            classify(stroke(0x74, Translation::Nothing)),
            Some(TypedEvent::Reset)
        );
        assert_eq!(classify(ch(0x41, '\u{1}')), Some(TypedEvent::Reset));
    }

    fn typed(buffer: &mut TypeBuffer, text: &str) {
        for c in text.chars() {
            buffer.apply(TypedEvent::Char(c));
        }
    }

    #[test]
    fn the_buffer_keeps_the_last_32_characters() {
        let mut buffer = TypeBuffer::new();
        typed(&mut buffer, &"x".repeat(40));
        typed(&mut buffer, ";sig");
        assert_eq!(buffer.len(), BUFFER_CHARS);
        assert_eq!(buffer.suffix_match(&[";sig"]), Some(0));
    }

    #[test]
    fn backspace_and_reset_edit_the_buffer() {
        let mut buffer = TypeBuffer::new();
        typed(&mut buffer, ";sigx");
        assert_eq!(buffer.suffix_match(&[";sig"]), None);
        buffer.apply(TypedEvent::Backspace);
        assert_eq!(buffer.suffix_match(&[";sig"]), Some(0));
        buffer.apply(TypedEvent::Reset);
        assert!(buffer.is_empty());
        buffer.apply(TypedEvent::Backspace);
        assert!(buffer.is_empty());
        assert_eq!(buffer.suffix_match(&[";sig"]), None);
    }

    #[test]
    fn the_longest_suffix_wins_and_empty_triggers_never_match() {
        let mut buffer = TypeBuffer::new();
        typed(&mut buffer, "a;sig");
        let triggers = ["", "sig", ";sig", ";signature"];
        assert_eq!(buffer.suffix_match(&triggers), Some(2));
        assert_eq!(buffer.suffix_match::<&str>(&[]), None);
        // A trigger longer than what was typed cannot match.
        buffer.apply(TypedEvent::Reset);
        typed(&mut buffer, "ig");
        assert_eq!(buffer.suffix_match(&[";sig"]), None);
    }

    #[test]
    fn a_dead_key_and_the_next_letter_type_the_composed_letter() {
        let dead = |accent| stroke(0xDC, Translation::Dead(Some(accent)));
        let mut c = Classifier::new();
        assert_eq!(c.classify(dead('^')), Some(TypedEvent::Reset));
        // A bare modifier in between does not use up the accent.
        assert_eq!(c.classify(stroke(VK_SHIFT, Translation::Nothing)), None);
        assert_eq!(c.classify(ch(0x45, 'e')), Some(TypedEvent::Char('ê')));
        assert_eq!(
            c.classify(ch(0x45, 'e')),
            Some(TypedEvent::Char('e')),
            "used up"
        );
        // Other accents and a capital.
        c.classify(dead('´'));
        assert_eq!(c.classify(ch(0x41, 'A')), Some(TypedEvent::Char('Á')));
        c.classify(dead('¨'));
        assert_eq!(c.classify(ch(0x55, 'u')), Some(TypedEvent::Char('ü')));
        c.classify(dead('~'));
        assert_eq!(c.classify(ch(0x4E, 'n')), Some(TypedEvent::Char('ñ')));
        // A space gives the accent itself.
        c.classify(dead('´'));
        assert_eq!(c.classify(ch(0x20, ' ')), Some(TypedEvent::Char('´')));
        // A letter with no precomposed form with the accent is not guessed.
        c.classify(dead('^'));
        assert_eq!(c.classify(ch(0x4B, 'k')), Some(TypedEvent::Reset));
        // An accent the table does not know, or one that was not reported, swallows the letter.
        c.classify(dead('?'));
        assert_eq!(c.classify(ch(0x45, 'e')), Some(TypedEvent::Reset));
        c.classify(stroke(0xDC, Translation::Dead(None)));
        assert_eq!(c.classify(ch(0x45, 'e')), Some(TypedEvent::Reset));
        // Dead then Backspace: the accent is gone without a character.
        c.classify(dead('^'));
        assert_eq!(
            c.classify(stroke(VK_BACK, Translation::Nothing)),
            Some(TypedEvent::Backspace)
        );
        assert_eq!(c.classify(ch(0x45, 'e')), Some(TypedEvent::Char('e')));
    }

    #[test]
    fn caps_lock_is_counted_from_the_presses_the_hook_sees() {
        let mut c = Classifier::with_caps(true);
        assert!(c.caps());
        assert_eq!(c.classify(stroke(VK_CAPITAL, Translation::Nothing)), None);
        assert!(!c.caps());
        c.key_up(VK_CAPITAL);
        c.classify(stroke(VK_CAPITAL, Translation::Nothing));
        assert!(c.caps());
        assert!(!Classifier::new().caps());
    }

    #[test]
    fn a_held_caps_lock_toggles_once() {
        let mut c = Classifier::new();
        for _ in 0..4 {
            assert_eq!(c.classify(stroke(VK_CAPITAL, Translation::Nothing)), None);
            assert!(
                c.caps(),
                "Windows toggles at the first press, not at the repeats"
            );
        }
        assert!(c.key_up(VK_CAPITAL), "the true state is read again");
        assert!(c.caps());
        c.classify(stroke(VK_CAPITAL, Translation::Nothing));
        assert!(!c.caps());
    }

    #[test]
    fn a_shift_that_may_have_turned_caps_lock_off_asks_for_the_true_state() {
        let mut c = Classifier::with_caps(true);
        for shift in [VK_SHIFT, VK_LSHIFT, VK_RSHIFT] {
            assert!(c.key_up(shift));
        }
        assert!(!c.key_up(0x41));
        let reading = c.reading_caps();
        c.caps_read(reading, false);
        assert!(!c.caps());
        assert!(!c.key_up(VK_LSHIFT), "nothing to turn off");
    }

    #[test]
    fn a_reading_of_caps_lock_from_before_a_press_or_a_later_reading_is_dropped() {
        let mut c = Classifier::new();
        let old = c.reading_caps();
        c.classify(stroke(VK_CAPITAL, Translation::Nothing));
        c.caps_read(old, false);
        assert!(c.caps(), "read before the press");
        let (first, second) = (c.reading_caps(), c.reading_caps());
        c.caps_read(second, false);
        c.caps_read(first, true);
        assert!(!c.caps(), "the later one counts");
    }

    #[test]
    fn hooks_that_missed_input_are_put_back_and_not_over_and_over() {
        // Near the wrap of the tick count, which must not matter.
        let start = u32::MAX - 5_000;
        let at = |ms: u32| start.wrapping_add(ms);
        let mut health = HookHealth::new(start);
        let _ = health.saw(at(4_000));
        assert!(!health.missed(at(10_000), at(4_010)), "seen by the hooks");
        assert!(!health.missed(at(900_000), at(4_010)), "nobody typed since");
        assert!(health.missed(at(910_000), at(909_000)), "typed, not seen");
        assert!(!health.missed(at(915_000), at(914_000)), "just put back");
        let _ = health.saw(at(916_000));
        assert!(!health.missed(at(990_000), at(916_000)), "they work again");
        assert!(health.missed(at(1_000_000), at(999_000)), "lost once more");
    }

    /// The window in front is the same one before and after the lock screen, so only the silence
    /// tells that Caps Lock may have been pressed there.
    #[test]
    fn the_first_input_after_a_silence_asks_for_caps_lock_again() {
        let start = u32::MAX - 1_000;
        let at = |ms: u32| start.wrapping_add(ms);
        let mut health = HookHealth::new(start);
        assert!(!health.saw(at(100)), "typing on");
        assert!(!health.saw(at(1_900)), "a short pause");
        assert!(health.saw(at(9_000)), "back from the lock screen");
        assert!(!health.saw(at(9_050)), "asked once");
    }

    #[test]
    fn an_input_time_before_the_last_one_seen_is_not_missed_input() {
        // Learn, GetLastInputInfo: the tick count "is not guaranteed to be incremental".
        let mut health = HookHealth::new(50_000);
        assert!(!health.missed(60_000, 10));
        assert!(
            !health.missed(60_000, 51_000),
            "within the time a hook may take"
        );
    }

    #[test]
    fn caps_lock_with_shift_types_what_the_layout_says() {
        // The translation already carries Caps and Shift together; Caps Lock itself is silent.
        assert_eq!(classify(stroke(VK_CAPITAL, Translation::Nothing)), None);
        assert_eq!(classify(ch(0x41, 'a')), Some(TypedEvent::Char('a')));
    }

    #[test]
    fn matching_is_case_sensitive_unicode_and_never_past_the_buffer() {
        let mut buffer = TypeBuffer::new();
        typed(&mut buffer, "x;Sig");
        assert_eq!(buffer.suffix_match(&[";sig"]), None);
        assert_eq!(buffer.suffix_match(&[";Sig"]), Some(0));
        buffer.apply(TypedEvent::Reset);
        typed(&mut buffer, "a;ünï😀");
        assert_eq!(buffer.suffix_match(&[";ünï😀"]), Some(0));
        buffer.apply(TypedEvent::Reset);
        typed(&mut buffer, &"y".repeat(100));
        let long = "y".repeat(BUFFER_CHARS + 1);
        assert_eq!(buffer.suffix_match(&[long]), None);
    }

    #[test]
    fn backspaces_count_graphemes() {
        assert_eq!(backspace_count(";sig"), 4);
        assert_eq!(backspace_count(";e\u{301}"), 2); // e + combining acute
        assert_eq!(
            backspace_count(";\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"),
            2
        ); // ZWJ family
        assert_eq!(backspace_count(""), 0);
    }

    #[test]
    fn debug_shows_no_typed_text() {
        let mut buffer = TypeBuffer::new();
        typed(&mut buffer, "hunter2");
        assert!(!format!("{buffer:?}").contains("hunter"));
        assert!(!format!("{:?}", TypedEvent::Char('Z')).contains('Z'));
        assert!(!format!("{:?}", ch(0x48, 'Z')).contains('Z'));
    }
}
