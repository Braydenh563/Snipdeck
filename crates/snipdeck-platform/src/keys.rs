//! Paste keys and the key events that produce them.
//!
//! The user may be holding modifiers when they click an item (`Alt+click` pastes plain text,
//! `Ctrl+click` is a plain click). The target must still see exactly the paste chord, so held
//! modifiers are released first. Releasing a lone `Alt` or `Win` would open the target's menu bar
//! or the Start menu, so a [`Key::Mask`] press is injected first (the unassigned virtual key the
//! shell treats as "something else was pressed"). **Unverified on Windows** (S1 step 2c).

use crate::edit_box::TextMark;

/// A modifier key, left and right variants merged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    /// `Ctrl`.
    Ctrl,
    /// `Shift`.
    Shift,
    /// `Alt`.
    Alt,
    /// The Windows key.
    Win,
}

/// The modifiers physically held right now.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per physical modifier key; an enum set would only add indirection"
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    /// `Ctrl` is down.
    pub ctrl: bool,
    /// `Shift` is down.
    pub shift: bool,
    /// `Alt` is down.
    pub alt: bool,
    /// The Windows key is down.
    pub win: bool,
}

impl Modifiers {
    /// Whether `modifier` is held.
    pub fn has(self, modifier: Modifier) -> bool {
        match modifier {
            Modifier::Ctrl => self.ctrl,
            Modifier::Shift => self.shift,
            Modifier::Alt => self.alt,
            Modifier::Win => self.win,
        }
    }
}

/// A key the platform layer can inject.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A modifier.
    Modifier(Modifier),
    /// The `V` key.
    V,
    /// The `Insert` key (an extended key on Windows).
    Insert,
    /// The `Left` arrow (an extended key on Windows), pressed to move the caret back after a
    /// paste (`{cursor}`).
    Left,
    /// `Backspace`: erases a typed trigger before the item is pasted over it.
    Backspace,
    /// `Tab`: given back to the app when the typing hook swallowed one for a suggestion hint
    /// that was gone by then.
    Tab,
    /// `Enter`: a template's `{key:enter}`.
    Enter,
    /// The `C` key: with `Ctrl`, copies the selection for a template's `{selection}`.
    C,
    /// An unassigned virtual key, pressed and released while `Alt` or `Win` is held so that
    /// releasing it does not open a menu bar or the Start menu.
    Mask,
}

/// One injected key transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    /// The key.
    pub key: Key,
    /// `true` for a press, `false` for a release.
    pub down: bool,
}

/// The most Backspaces one injection sends: far more than a trigger, as long as the longest
/// expansion the undo of a typed expansion takes back (PANEL-16).
pub const MAX_BACKSPACES: usize = 512;

/// `count` Backspace presses (each a press and a release), at most [`MAX_BACKSPACES`]. A typed
/// trigger is erased with these before the item's normal paste.
pub fn backspaces(count: usize) -> Vec<KeyEvent> {
    (0..count.min(MAX_BACKSPACES))
        .flat_map(|_| {
            [true, false].map(|down| KeyEvent {
                key: Key::Backspace,
                down,
            })
        })
        .collect()
}

/// The characters a use takes back out of the Target before its paste: a typed trigger, or the
/// expansion an undo takes back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Erase {
    /// How many characters stand right before the caret.
    pub chars: usize,
    /// Select them and delete the selection, instead of one Backspace for each. Only for an app
    /// that loses Backspaces ([`Erase::in_app`]): elsewhere `Shift+Left` can mean something else
    /// (a terminal, a spreadsheet).
    pub select: bool,
    /// What those characters are, for an app whose text box can be asked to replace them itself
    /// ([`Keyboard::replace_before_caret`](crate::pipeline::Keyboard::replace_before_caret)),
    /// which is tried before any key.
    pub mark: Option<TextMark>,
}

impl From<usize> for Erase {
    fn from(chars: usize) -> Self {
        Self {
            chars,
            select: false,
            mark: None,
        }
    }
}

impl Erase {
    /// `chars` characters, those of `mark`, in `app` (an executable's file name).
    ///
    /// Windows 11's Notepad loses one of several Backspaces that arrive together, about one code
    /// in five on a slow machine, so the first character of the code stayed; pauses of 16 ms
    /// between them still lost some, and let the user's next letter in to be erased. A selection
    /// was never lost (measured 2026-12-26: 160 of 160 codes, 17 of 80 lost with Backspaces).
    #[must_use]
    pub fn in_app(chars: usize, mark: Option<TextMark>, app: Option<&str>) -> Self {
        let notepad = app.is_some_and(|app| app.eq_ignore_ascii_case("notepad.exe"));
        Self {
            chars,
            select: notepad,
            mark: mark.filter(|_| notepad),
        }
    }

    /// The keys that erase, for one send. `right_to_left` says that the text may run that way:
    /// `Left` then walks forward through it, and a selection would take the wrong characters.
    #[must_use]
    pub fn events(self, right_to_left: bool) -> Vec<KeyEvent> {
        // One Backspace is never lost, and nothing needs no selection.
        if !self.select || right_to_left || self.chars < 2 {
            return backspaces(self.chars);
        }
        let shift = Key::Modifier(Modifier::Shift);
        let mut events = vec![event(shift, true)];
        for _ in 0..self.chars.min(MAX_BACKSPACES) {
            events.extend([event(Key::Left, true), event(Key::Left, false)]);
        }
        events.push(event(shift, false));
        events.extend(backspaces(1));
        events
    }
}

/// Whether `text` has letters or marks of a script written from right to left.
#[must_use]
pub fn has_right_to_left(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(c,
            '\u{590}'..='\u{8FF}'
            | '\u{200F}' | '\u{202B}' | '\u{202E}' | '\u{2067}'
            | '\u{FB1D}'..='\u{FDFF}'
            | '\u{FE70}'..='\u{FEFE}'
            | '\u{10800}'..='\u{10FFF}'
            | '\u{1E800}'..='\u{1EFFF}')
    })
}

/// `events` as the Target must see them, whatever the user still holds: every held modifier is
/// let go of first (`Ctrl+Backspace` erases words, `Ctrl+Enter` sends a message, `Alt+Tab` changes
/// window), after a [`Key::Mask`] press when `Alt` or `Win` is among them. Keys that are not part
/// of a chord go out only through this. The modifiers stay released: pressing one again could
/// leave it stuck when the user has let go meanwhile.
#[must_use]
pub fn unmodified(held: Modifiers, events: impl IntoIterator<Item = KeyEvent>) -> Vec<KeyEvent> {
    let mut all = releases(held, &[]);
    all.extend(events);
    all
}

/// One press of [`Key::Mask`].
#[must_use]
pub fn mask_tap() -> [KeyEvent; 2] {
    [event(Key::Mask, true), event(Key::Mask, false)]
}

/// Lets go of the held modifiers that `keep` does not name.
fn releases(held: Modifiers, keep: &[Modifier]) -> Vec<KeyEvent> {
    let stray: Vec<Modifier> = [
        Modifier::Alt,
        Modifier::Win,
        Modifier::Shift,
        Modifier::Ctrl,
    ]
    .into_iter()
    .filter(|&m| held.has(m) && !keep.contains(&m))
    .collect();
    let mut events = Vec::new();
    if stray
        .iter()
        .any(|m| matches!(m, Modifier::Alt | Modifier::Win))
    {
        events.extend(mask_tap());
    }
    events.extend(stray.into_iter().map(|m| event(Key::Modifier(m), false)));
    events
}

/// The key chord a Target uses to paste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteKey {
    /// `Ctrl+V`: nearly every app.
    CtrlV,
    /// `Ctrl+Shift+V`: terminals that reserve `Ctrl+V`.
    CtrlShiftV,
    /// `Shift+Insert`: terminals that do not accept `Ctrl+V` at all.
    ShiftInsert,
}

impl PasteKey {
    /// The modifiers of the chord.
    pub fn modifiers(self) -> &'static [Modifier] {
        match self {
            Self::CtrlV => &[Modifier::Ctrl],
            Self::CtrlShiftV => &[Modifier::Ctrl, Modifier::Shift],
            Self::ShiftInsert => &[Modifier::Shift],
        }
    }

    /// The non-modifier key of the chord.
    pub fn main_key(self) -> Key {
        match self {
            Self::CtrlV | Self::CtrlShiftV => Key::V,
            Self::ShiftInsert => Key::Insert,
        }
    }
}

/// Programs whose paste key is not `Ctrl+V`, by lower-case executable name: the rules a new
/// settings file starts with (Settings > Programs). Everything else uses `Ctrl+V` (conhost with
/// PowerShell and cmd accepts it). Windows Terminal has `Ctrl+Shift+V` built in, but `Ctrl+V` only
/// while the user's own `settings.json` binds it: without that it types `^V` (seen on Windows 11
/// ARM, 2026-12-27). **Unverified**: the other terminal rows come from each app's documented
/// defaults, not from a Windows run (S1 step 9).
pub const BUILTIN_PASTE_KEYS: &[(&str, PasteKey)] = &[
    ("mintty.exe", PasteKey::ShiftInsert),
    ("putty.exe", PasteKey::ShiftInsert),
    ("kitty.exe", PasteKey::ShiftInsert),
    ("alacritty.exe", PasteKey::CtrlShiftV),
    ("wezterm-gui.exe", PasteKey::CtrlShiftV),
    ("windowsterminal.exe", PasteKey::CtrlShiftV),
];

/// The paste key the user chose for one program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasteRule {
    /// The executable file name (case-insensitive).
    pub exe: String,
    /// What to press there.
    pub key: PasteKey,
}

/// The consoles that paste with `Ctrl+V`, by lower-case executable name.
const CONSOLES: &[&str] = &[
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "conhost.exe",
    "openconsole.exe",
    "windowsterminal.exe",
    "wt.exe",
];

/// Whether the app with this executable file name (case-insensitive) is a console that pastes
/// with `Ctrl+V`, where `Ctrl+C` also interrupts the running program.
#[must_use]
pub fn is_console(exe: &str) -> bool {
    CONSOLES.iter().any(|c| exe.eq_ignore_ascii_case(c))
}

/// Whether what is pasted goes to a terminal: a console, or a program whose paste key is one of
/// the terminal chords (`Ctrl+Shift+V`, `Shift+Insert`).
#[must_use]
pub fn is_terminal(exe: &str, paste: PasteKey) -> bool {
    matches!(paste, PasteKey::CtrlShiftV | PasteKey::ShiftInsert) || is_console(exe)
}

/// [`BUILTIN_PASTE_KEYS`] as rules.
pub fn builtin_paste_rules() -> Vec<PasteRule> {
    BUILTIN_PASTE_KEYS
        .iter()
        .map(|&(exe, key)| PasteRule {
            exe: exe.to_owned(),
            key,
        })
        .collect()
}

/// The paste key for the app with this executable file name (case-insensitive): its rule, or
/// `Ctrl+V` when it has none. The built-in table is not consulted here: a settings file starts
/// with it as rules, so that removing a row means `Ctrl+V` again.
pub fn paste_key_for(exe: &str, rules: &[PasteRule]) -> PasteKey {
    rules
        .iter()
        .find(|r| r.exe.eq_ignore_ascii_case(exe))
        .map_or(PasteKey::CtrlV, |r| r.key)
}

fn event(key: Key, down: bool) -> KeyEvent {
    KeyEvent { key, down }
}

/// The key events that make the Target see exactly `paste`, given the modifiers `held`.
///
/// Held modifiers that are not part of the chord are released, after a [`Key::Mask`] press when
/// `Alt` or `Win` is among them. Modifiers the user already holds and the chord needs are left
/// down. Modifiers pressed here are released again at the end.
pub fn paste_sequence(held: Modifiers, paste: PasteKey) -> Vec<KeyEvent> {
    chord_sequence(held, paste.modifiers(), paste.main_key())
}

/// The key events for `Ctrl+C`, treating the held modifiers as [`paste_sequence`] does: what
/// reading the Target's selection sends.
pub fn copy_sequence(held: Modifiers) -> Vec<KeyEvent> {
    chord_sequence(held, &[Modifier::Ctrl], Key::C)
}

fn chord_sequence(held: Modifiers, chord: &[Modifier], main: Key) -> Vec<KeyEvent> {
    let mut events = Vec::new();

    let pressed: Vec<Modifier> = chord.iter().copied().filter(|&m| !held.has(m)).collect();
    for &modifier in &pressed {
        events.push(event(Key::Modifier(modifier), true));
    }

    events.extend(releases(held, chord));

    events.push(event(main, true));
    events.push(event(main, false));

    for &modifier in pressed.iter().rev() {
        events.push(event(Key::Modifier(modifier), false));
    }
    events
}

#[cfg(test)]
mod tests {
    #[test]
    fn backspaces_are_press_release_pairs_and_capped() {
        use super::{Key, MAX_BACKSPACES, backspaces};
        let four = backspaces(2);
        assert_eq!(four.len(), 4);
        assert!(four.iter().all(|e| e.key == Key::Backspace));
        assert_eq!(
            four.iter().map(|e| e.down).collect::<Vec<_>>(),
            [true, false, true, false]
        );
        assert_eq!(backspaces(0).len(), 0);
        assert_eq!(backspaces(10_000).len(), MAX_BACKSPACES * 2);
    }

    use super::*;

    #[test]
    fn notepad_gets_a_selection_to_delete_and_every_other_app_backspaces() {
        let selected = Erase::in_app(3, None, Some("Notepad.exe")).events(false);
        let shift = Key::Modifier(Modifier::Shift);
        assert_eq!(
            selected,
            [
                event(shift, true),
                event(Key::Left, true),
                event(Key::Left, false),
                event(Key::Left, true),
                event(Key::Left, false),
                event(Key::Left, true),
                event(Key::Left, false),
                event(shift, false),
                event(Key::Backspace, true),
                event(Key::Backspace, false),
            ]
        );
        for app in [Some("cmd.exe"), Some("notepad++.exe"), None] {
            assert_eq!(
                Erase::in_app(3, None, app).events(false),
                backspaces(3),
                "{app:?}"
            );
        }
    }

    #[test]
    fn a_selection_is_not_made_where_left_may_walk_forward_or_for_one_character() {
        let notepad = |chars| Erase::in_app(chars, None, Some("notepad.exe"));
        assert_eq!(notepad(3).events(true), backspaces(3));
        assert_eq!(notepad(1).events(false), backspaces(1));
        assert_eq!(notepad(0).events(false), []);
        // As many characters as Backspaces at most, and one Backspace for the selection.
        assert_eq!(
            notepad(10_000).events(false).len(),
            2 + MAX_BACKSPACES * 2 + 2
        );
    }

    #[test]
    fn right_to_left_text_is_told_from_the_rest() {
        for text in ["שלום", "abc عربي", "\u{200F}abc", "\u{1E900}"] {
            assert!(has_right_to_left(text), "{text:?}");
        }
        for text in ["", ";rc", "Grüße 你好 привет 😀", "a\nb\t–"] {
            assert!(!has_right_to_left(text), "{text:?}");
        }
    }

    #[test]
    fn copy_is_ctrl_c_and_lets_go_of_a_held_alt() {
        assert_eq!(
            copy_sequence(Modifiers::default()),
            [
                event(Key::Modifier(Modifier::Ctrl), true),
                event(Key::C, true),
                event(Key::C, false),
                event(Key::Modifier(Modifier::Ctrl), false),
            ]
        );
        let held = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        let events = copy_sequence(held);
        assert!(events.contains(&event(Key::Modifier(Modifier::Alt), false)));
    }

    const DOWN: bool = true;
    const UP: bool = false;

    fn m(modifier: Modifier, down: bool) -> KeyEvent {
        event(Key::Modifier(modifier), down)
    }

    /// Plays `events` on a keyboard with `held` down; the modifiers down at each press of a key
    /// that is not a modifier or the mask.
    fn seen(held: Modifiers, events: &[KeyEvent]) -> Vec<(Key, Modifiers)> {
        let mut now = held;
        let mut seen = Vec::new();
        for e in events {
            match e.key {
                Key::Modifier(Modifier::Ctrl) => now.ctrl = e.down,
                Key::Modifier(Modifier::Shift) => now.shift = e.down,
                Key::Modifier(Modifier::Alt) => now.alt = e.down,
                Key::Modifier(Modifier::Win) => now.win = e.down,
                Key::Mask => {}
                key if e.down => seen.push((key, now)),
                _ => {}
            }
        }
        seen
    }

    fn every_held() -> impl Iterator<Item = Modifiers> {
        (0..16u8).map(|n| Modifiers {
            ctrl: n & 1 != 0,
            shift: n & 2 != 0,
            alt: n & 4 != 0,
            win: n & 8 != 0,
        })
    }

    #[test]
    fn whatever_is_held_the_target_sees_plain_backspaces_and_then_the_exact_chord() {
        for held in every_held() {
            for paste in [PasteKey::CtrlV, PasteKey::CtrlShiftV, PasteKey::ShiftInsert] {
                for erase in [0, 2] {
                    // As the pipeline sends them: the Backspaces let go of what is held.
                    let mut events = Vec::new();
                    let mut left = held;
                    if erase > 0 {
                        events = unmodified(held, backspaces(erase));
                        left = Modifiers::default();
                    }
                    events.extend(paste_sequence(left, paste));
                    let mut expected = vec![(Key::Backspace, Modifiers::default()); erase];
                    let chord = Modifiers {
                        ctrl: paste.modifiers().contains(&Modifier::Ctrl),
                        shift: paste.modifiers().contains(&Modifier::Shift),
                        ..Modifiers::default()
                    };
                    expected.push((paste.main_key(), chord));
                    assert_eq!(seen(held, &events), expected, "{held:?} {erase}");
                }
            }
        }
    }

    #[test]
    fn unmodified_keys_go_out_bare_and_alt_is_masked_first() {
        let tab = [event(Key::Tab, DOWN), event(Key::Tab, UP)];
        for held in every_held() {
            let events = unmodified(held, tab);
            assert_eq!(
                seen(held, &events),
                [(Key::Tab, Modifiers::default())],
                "{held:?}"
            );
            assert_eq!(
                events.first() == Some(&event(Key::Mask, DOWN)),
                held.alt || held.win
            );
        }
        assert_eq!(unmodified(Modifiers::default(), tab), tab);
    }

    #[test]
    fn plain_ctrl_v_with_nothing_held() {
        assert_eq!(
            paste_sequence(Modifiers::default(), PasteKey::CtrlV),
            [
                m(Modifier::Ctrl, DOWN),
                event(Key::V, DOWN),
                event(Key::V, UP),
                m(Modifier::Ctrl, UP),
            ]
        );
    }

    #[test]
    fn held_ctrl_is_reused_and_not_released() {
        let held = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        assert_eq!(
            paste_sequence(held, PasteKey::CtrlV),
            [event(Key::V, DOWN), event(Key::V, UP)]
        );
    }

    #[test]
    fn held_alt_is_masked_before_release() {
        let held = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        assert_eq!(
            paste_sequence(held, PasteKey::CtrlV),
            [
                m(Modifier::Ctrl, DOWN),
                event(Key::Mask, DOWN),
                event(Key::Mask, UP),
                m(Modifier::Alt, UP),
                event(Key::V, DOWN),
                event(Key::V, UP),
                m(Modifier::Ctrl, UP),
            ]
        );
    }

    #[test]
    fn held_win_is_masked_before_release() {
        let held = Modifiers {
            win: true,
            ..Modifiers::default()
        };
        let events = paste_sequence(held, PasteKey::CtrlV);
        let mask = events
            .iter()
            .position(|e| e.key == Key::Mask && e.down)
            .unwrap();
        let win_up = events
            .iter()
            .position(|e| *e == m(Modifier::Win, UP))
            .unwrap();
        assert!(mask < win_up, "mask must precede the Win release");
    }

    #[test]
    fn held_shift_alone_needs_no_mask() {
        let held = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        let events = paste_sequence(held, PasteKey::CtrlV);
        assert!(events.iter().all(|e| e.key != Key::Mask));
        assert!(events.contains(&m(Modifier::Shift, UP)));
    }

    #[test]
    fn ctrl_shift_v_keeps_held_shift() {
        let held = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        assert_eq!(
            paste_sequence(held, PasteKey::CtrlShiftV),
            [
                m(Modifier::Ctrl, DOWN),
                event(Key::V, DOWN),
                event(Key::V, UP),
                m(Modifier::Ctrl, UP),
            ]
        );
    }

    #[test]
    fn shift_insert_releases_a_held_ctrl() {
        let held = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        assert_eq!(
            paste_sequence(held, PasteKey::ShiftInsert),
            [
                m(Modifier::Shift, DOWN),
                m(Modifier::Ctrl, UP),
                event(Key::Insert, DOWN),
                event(Key::Insert, UP),
                m(Modifier::Shift, UP),
            ]
        );
    }

    #[test]
    fn every_modifier_pressed_is_released_and_nothing_extra_is_left_down() {
        for bits in 0..16u8 {
            let held = Modifiers {
                ctrl: bits & 1 != 0,
                shift: bits & 2 != 0,
                alt: bits & 4 != 0,
                win: bits & 8 != 0,
            };
            for paste in [PasteKey::CtrlV, PasteKey::CtrlShiftV, PasteKey::ShiftInsert] {
                let mut down = held;
                for e in paste_sequence(held, paste) {
                    if let Key::Modifier(modifier) = e.key {
                        let slot = match modifier {
                            Modifier::Ctrl => &mut down.ctrl,
                            Modifier::Shift => &mut down.shift,
                            Modifier::Alt => &mut down.alt,
                            Modifier::Win => &mut down.win,
                        };
                        *slot = e.down;
                    }
                }
                // At the end only modifiers the user kept holding that the chord uses may be down.
                for modifier in [
                    Modifier::Ctrl,
                    Modifier::Shift,
                    Modifier::Alt,
                    Modifier::Win,
                ] {
                    let expected = held.has(modifier) && paste.modifiers().contains(&modifier);
                    assert_eq!(
                        down.has(modifier),
                        expected,
                        "{held:?} {paste:?} {modifier:?}"
                    );
                }
            }
        }
    }

    fn rule(exe: &str, key: PasteKey) -> PasteRule {
        PasteRule {
            exe: exe.into(),
            key,
        }
    }

    #[test]
    fn a_rule_picks_the_paste_key_case_insensitively_and_the_rest_get_ctrl_v() {
        let rules = [
            rule("wt.exe", PasteKey::CtrlShiftV),
            rule("mintty.exe", PasteKey::ShiftInsert),
        ];
        assert_eq!(paste_key_for("WT.exe", &rules), PasteKey::CtrlShiftV);
        assert_eq!(paste_key_for("MinTTY.exe", &rules), PasteKey::ShiftInsert);
        assert_eq!(paste_key_for("notepad.exe", &rules), PasteKey::CtrlV);
        assert_eq!(paste_key_for("", &rules), PasteKey::CtrlV);
        // No built-in fallback: with the row gone the program pastes with Ctrl+V.
        assert_eq!(paste_key_for("mintty.exe", &[]), PasteKey::CtrlV);
    }

    #[test]
    fn the_built_in_rules_are_what_a_new_settings_file_starts_with() {
        let rules = builtin_paste_rules();
        assert_eq!(rules.len(), BUILTIN_PASTE_KEYS.len());
        assert_eq!(paste_key_for("MinTTY.exe", &rules), PasteKey::ShiftInsert);
        assert_eq!(paste_key_for("alacritty.exe", &rules), PasteKey::CtrlShiftV);
        assert_eq!(paste_key_for("notepad.exe", &rules), PasteKey::CtrlV);
        // Windows Terminal: Ctrl+V only while the user's own settings.json says so.
        assert_eq!(
            paste_key_for("WindowsTerminal.exe", &rules),
            PasteKey::CtrlShiftV
        );
        // The classic console has no Ctrl+Shift+V unless it is switched on.
        assert_eq!(paste_key_for("conhost.exe", &rules), PasteKey::CtrlV);
        assert_eq!(paste_key_for("cmd.exe", &rules), PasteKey::CtrlV);
    }
}
