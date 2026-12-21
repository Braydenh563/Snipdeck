//! The notification-area icon: what it offers and how raw gestures become app events.
//!
//! Everything decidable without Windows lives here and is tested on Linux:
//!
//! - [`Tray`]: the interface the app uses (show, hide, tooltip, the "Pause shortcuts" check).
//! - [`TrayEvent`]: what the app hears back (toggle the Panel, a menu entry, quit).
//! - [`TrayModel`]: the state behind an icon (wanted visible, tooltip, hotkeys paused) and the
//!   decisions: a left click toggles the Panel, a right click opens the menu, a picked entry
//!   becomes an event, Explorer restarting means "add the icon again".
//! - [`classify`]: which `NOTIFYICON_VERSION_4` callback codes are clicks.
//!
//! The Win32 backend (`windows::tray::WinTray`) feeds raw callbacks into a [`TrayModel`] and
//! draws the menu it returns; `testing::FakeTray` drives the same model, so a controller test
//! exercises the real decisions. Menu labels are English until the app sets translated ones with
//! [`Tray::set_labels`] (a native menu cannot use Slint's `@tr`; the words are the UI crate's `TrayTexts`).

use crate::error::Error;

/// The longest tooltip the shell shows, in UTF-16 units, including the terminating NUL.
pub const TOOLTIP_CAPACITY: usize = 128;

/// An entry of the tray menu, in menu order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrayEntry {
    /// Show the Panel.
    OpenPanel,
    /// Open the Picker (the quick find-and-paste popup).
    OpenPicker,
    /// Show the main window.
    OpenSnipdeck,
    /// Open Help on its Tips tab.
    Tips,
    /// Open Settings (the way to the hotkey settings when a hotkey does not work).
    Settings,
    /// Open Help on its Troubleshoot tab.
    Help,
    /// Start a screenshot: the snipping overlay opens and the Panel steps aside.
    TakeScreenshot,
    /// Switch the global hotkeys off or on (a check mark shows when they are off).
    PauseHotkeys,
    /// Stop or resume collecting the Recent inbox (a check mark shows while it is paused). Only
    /// in the menu while clipboard history is on.
    PauseHistory,
    /// Lock the library now. Only in the menu while a master password is set and the library
    /// is unlocked.
    LockNow,
    /// Exit Snipdeck.
    Quit,
}

impl TrayEntry {
    /// Every entry, in menu order.
    pub const ALL: [Self; 11] = [
        Self::OpenPanel,
        Self::OpenPicker,
        Self::OpenSnipdeck,
        Self::Settings,
        Self::Help,
        Self::Tips,
        Self::TakeScreenshot,
        Self::PauseHotkeys,
        Self::PauseHistory,
        Self::LockNow,
        Self::Quit,
    ];

    /// The English menu text (what [`TrayLabels::default`] holds).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::OpenPanel => "Open Panel",
            Self::OpenPicker => "Open Picker",
            Self::OpenSnipdeck => "Open Main window",
            Self::Tips => "Tips",
            Self::Settings => "Settings…",
            Self::Help => "Troubleshoot…",
            Self::TakeScreenshot => "Take screenshot",
            Self::PauseHotkeys => "Pause shortcuts",
            Self::PauseHistory => "Pause Recent",
            Self::LockNow => "Lock now",
            Self::Quit => "Quit",
        }
    }

    /// The menu command id (never 0, which `TrackPopupMenu` uses for "nothing chosen").
    #[must_use]
    pub const fn command_id(self) -> u32 {
        match self {
            Self::OpenPanel => 1,
            Self::OpenSnipdeck => 2,
            Self::PauseHotkeys => 3,
            Self::Quit => 4,
            Self::PauseHistory => 5,
            Self::TakeScreenshot => 6,
            Self::OpenPicker => 7,
            Self::Tips => 8,
            Self::Settings => 9,
            Self::Help => 10,
            Self::LockNow => 11,
        }
    }

    /// The entry with command id `id`.
    #[must_use]
    pub fn from_command_id(id: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.command_id() == id)
    }
}

/// The menu texts, in the user's language. [`Default`] is English; the app sets the translated
/// words with [`Tray::set_labels`] (they come from the UI crate's `TrayTexts`, a native menu
/// cannot use Slint's `@tr` itself).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayLabels {
    /// [`TrayEntry::OpenPanel`].
    pub open_panel: String,
    /// [`TrayEntry::OpenPicker`].
    pub open_picker: String,
    /// [`TrayEntry::OpenSnipdeck`].
    pub open_snipdeck: String,
    /// [`TrayEntry::Tips`].
    pub tips: String,
    /// [`TrayEntry::Settings`].
    pub settings: String,
    /// [`TrayEntry::Help`].
    pub help: String,
    /// [`TrayEntry::TakeScreenshot`].
    pub take_screenshot: String,
    /// [`TrayEntry::PauseHotkeys`].
    pub pause_hotkeys: String,
    /// [`TrayEntry::PauseHistory`].
    pub pause_history: String,
    /// [`TrayEntry::LockNow`].
    pub lock_now: String,
    /// [`TrayEntry::Quit`].
    pub quit: String,
    /// The hover text while the hotkeys are paused (instead of the tooltip).
    pub tooltip_paused: String,
}

impl Default for TrayLabels {
    fn default() -> Self {
        let english = |entry: TrayEntry| entry.label().to_owned();
        Self {
            open_panel: english(TrayEntry::OpenPanel),
            open_picker: english(TrayEntry::OpenPicker),
            open_snipdeck: english(TrayEntry::OpenSnipdeck),
            tips: english(TrayEntry::Tips),
            settings: english(TrayEntry::Settings),
            help: english(TrayEntry::Help),
            take_screenshot: english(TrayEntry::TakeScreenshot),
            pause_hotkeys: english(TrayEntry::PauseHotkeys),
            pause_history: english(TrayEntry::PauseHistory),
            lock_now: english(TrayEntry::LockNow),
            quit: english(TrayEntry::Quit),
            tooltip_paused: "Snipdeck (shortcuts paused)".to_owned(),
        }
    }
}

/// The global shortcuts the tray tells about, as text ("Ctrl+Shift+Y"); `None` while one is off.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrayChords {
    /// Shows or hides the Panel.
    pub panel: Option<String>,
    /// Opens the Picker.
    pub picker: Option<String>,
    /// Takes a screenshot.
    pub capture: Option<String>,
}

impl TrayLabels {
    /// The menu texts with each shortcut after its entry, behind a tab (a Windows menu draws
    /// what follows a tab as the entry's shortcut, at the right edge). Texts that already carry
    /// one get the new one in its place.
    #[must_use]
    pub fn with_chords(mut self, chords: &TrayChords) -> Self {
        fn add(label: &mut String, chord: Option<&String>) {
            if let Some(at) = label.find('\t') {
                label.truncate(at);
            }
            if let Some(chord) = chord.filter(|c| !c.is_empty()) {
                label.push('\t');
                label.push_str(chord);
            }
        }
        add(&mut self.open_panel, chords.panel.as_ref());
        add(&mut self.open_picker, chords.picker.as_ref());
        add(&mut self.take_screenshot, chords.capture.as_ref());
        self
    }

    /// The hover text of the icon: `name`, then one line for the Panel's and one for the Picker's
    /// shortcut ("Open Panel: Ctrl+Shift+Y"), in the menu's own words. A line that would not fit
    /// whole in what the shell shows ([`TOOLTIP_CAPACITY`] - 1 UTF-16 units) is left out, so no
    /// shortcut is ever shown cut short.
    #[must_use]
    pub fn tooltip(&self, name: &str, chords: &TrayChords) -> String {
        let plain = |label: &str| label.split('\t').next().unwrap_or_default().to_owned();
        let mut text = name.to_owned();
        let mut units = name.encode_utf16().count();
        for (label, chord) in [
            (plain(&self.open_panel), &chords.panel),
            (plain(&self.open_picker), &chords.picker),
        ] {
            let Some(chord) = chord.as_ref().filter(|c| !c.is_empty()) else {
                continue;
            };
            let line = format!("\n{label}: {chord}");
            let more = line.encode_utf16().count();
            if units + more < TOOLTIP_CAPACITY {
                text.push_str(&line);
                units += more;
            }
        }
        text
    }
}

impl TrayLabels {
    /// The text of `entry`.
    #[must_use]
    pub fn of(&self, entry: TrayEntry) -> &str {
        match entry {
            TrayEntry::OpenPanel => &self.open_panel,
            TrayEntry::OpenPicker => &self.open_picker,
            TrayEntry::OpenSnipdeck => &self.open_snipdeck,
            TrayEntry::Tips => &self.tips,
            TrayEntry::Settings => &self.settings,
            TrayEntry::Help => &self.help,
            TrayEntry::TakeScreenshot => &self.take_screenshot,
            TrayEntry::PauseHotkeys => &self.pause_hotkeys,
            TrayEntry::PauseHistory => &self.pause_history,
            TrayEntry::LockNow => &self.lock_now,
            TrayEntry::Quit => &self.quit,
        }
    }
}

/// What the tray tells the app (events arrive on the backend's thread).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    /// Left click on the icon: show the Panel if hidden, hide it if shown.
    TogglePanel,
    /// "Open Panel".
    OpenPanel,
    /// "Open Picker".
    OpenPicker,
    /// "Open Main window", or a double click on the icon.
    OpenSnipdeck,
    /// "Tips": Help on its Tips tab.
    Tips,
    /// "Settings…".
    Settings,
    /// "Help…": Help on its Troubleshoot tab.
    Help,
    /// "Take screenshot".
    TakeScreenshot,
    /// "Pause shortcuts" was toggled; `true` = the hotkeys should now be off.
    HotkeysPaused(bool),
    /// "Pause Recent" was toggled; `true` = collecting should now be paused.
    HistoryPaused(bool),
    /// "Lock now".
    Lock,
    /// "Quit".
    Quit,
    /// The icon is now in the notification area (`true`) or no longer is (`false`): added, taken
    /// away by Explorer restarting, or added again after it. The app closes the Panel to the
    /// tray only while this is `true`. Sent once per change, not per attempt.
    IconPresent(bool),
    /// Windows is ending the session (sign-out, shutdown, restart, an installer's Restart Manager):
    /// `WM_ENDSESSION` with the end confirmed. Unlike every other event this one is delivered
    /// **synchronously, on the tray thread, and the process may be killed as soon as the handler
    /// returns**: the handler must finish saving first (it hands the flush to the UI thread and
    /// waits, see `snipdeck_app::session_end`). Never sent for a click.
    SessionEnding,
}

/// One line of the popup menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuLine {
    /// A command.
    Item {
        /// Which command.
        entry: TrayEntry,
        /// Its text.
        label: String,
        /// Whether it shows a check mark.
        checked: bool,
    },
    /// A divider.
    Separator,
}

/// A raw gesture on the icon, after the callback code is decoded (see [`classify`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    /// Left click, or Space on the focused icon.
    Select,
    /// Enter on the focused icon (`NIN_KEYSELECT`): acts at once (there is no double click to
    /// wait for) and can arrive twice for one press (see `KeySelectDebounce`).
    KeySelect,
    /// Double click with the left button.
    DoubleSelect,
    /// Right click, or the menu key / Shift+F10 on the focused icon.
    ContextMenu,
}

/// What a gesture asks the backend to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reaction {
    /// Tell the app.
    Event(TrayEvent),
    /// Pop this menu up at the pointer; call [`TrayModel::pick`] with the entry chosen, if any.
    PopupMenu(Vec<MenuLine>),
}

// `NOTIFYICON_VERSION_4` callback codes (the low word of `lParam`). Written out so the decoding
// is testable here; the Windows backend asserts they equal the `windows` crate's constants.
/// `NIN_SELECT`.
pub const NIN_SELECT: u32 = 0x0400;
/// `NIN_KEYSELECT`.
pub const NIN_KEYSELECT: u32 = 0x0401;
/// `WM_LBUTTONDBLCLK`.
pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
/// `WM_CONTEXTMENU`.
pub const WM_CONTEXTMENU: u32 = 0x007B;

/// Decodes the low word of a version-4 tray callback's `lParam`.
///
/// Only the select and context-menu notifications count. The raw mouse messages (`WM_LBUTTONUP`
/// and friends) are ignored on purpose: version 4 sends them *and* `NIN_SELECT` for one click,
/// and acting on both would toggle the Panel twice. `WM_LBUTTONDBLCLK` has no select twin, so it
/// is the double click.
#[must_use]
pub const fn classify(code: u32) -> Option<Gesture> {
    match code {
        NIN_SELECT => Some(Gesture::Select),
        NIN_KEYSELECT => Some(Gesture::KeySelect),
        WM_LBUTTONDBLCLK => Some(Gesture::DoubleSelect),
        WM_CONTEXTMENU => Some(Gesture::ContextMenu),
        _ => None,
    }
}

/// Holds a left click back until the system double-click time has passed without a second
/// click, so a double click gives only [`TrayEvent::OpenSnipdeck`] and not a Panel toggle first.
/// Time is whatever millisecond count the caller reads (an injected clock in the tests).
///
/// **Windows message order unverified:** this assumes `NIN_SELECT` for the first click arrives
/// before `WM_LBUTTONDBLCLK` for the second (the shell sends the select on button-up and the
/// double click on the second button-down); on a Windows machine, check that a double click
/// opens only the Main window and a single click toggles after about the double-click time.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ClickDeferral {
    pending_since: Option<u64>,
    /// Selects before this time are the tail of a double click and are ignored.
    ignore_until: u64,
}

impl ClickDeferral {
    /// A left click at `now_ms`: it is held, unless it comes right after a double click (a
    /// select that follows `WM_LBUTTONDBLCLK` is that double click's release). Returns whether
    /// it is held.
    pub fn select(&mut self, now_ms: u64) -> bool {
        if now_ms < self.ignore_until {
            return false;
        }
        self.pending_since = Some(now_ms);
        true
    }

    /// A double click at `now_ms`: the held click, if any, is dropped, and selects for the next
    /// `wait_ms` are ignored. Returns whether a click was held.
    pub fn double_select(&mut self, now_ms: u64, wait_ms: u64) -> bool {
        self.ignore_until = now_ms.saturating_add(wait_ms);
        self.pending_since.take().is_some()
    }

    /// True once, when a held click is `wait_ms` old or more; the click is then released.
    pub fn release(&mut self, now_ms: u64, wait_ms: u64) -> bool {
        match self.pending_since {
            Some(since) if now_ms.saturating_sub(since) >= wait_ms => {
                self.pending_since = None;
                true
            }
            _ => false,
        }
    }
}

/// Splits the `lParam` of a version-4 tray callback into (notification code, icon id): the low
/// and high words.
#[must_use]
pub fn decode_callback(lparam: isize) -> (u32, u32) {
    let bits = lparam.cast_unsigned();
    let word = |shift: u32| u32::try_from((bits >> shift) & 0xFFFF).unwrap_or(0);
    (word(0), word(16))
}

/// The screen position the shell passes in the `wParam` of a version-4 tray callback (where the
/// icon was clicked): the low and high words as signed 16-bit values, so a monitor left of or
/// above the primary one gives negative coordinates.
#[must_use]
pub fn decode_anchor(wparam: usize) -> (i32, i32) {
    let word = |shift: u32| {
        i32::from(
            u16::try_from((wparam >> shift) & 0xFFFF)
                .unwrap_or(0)
                .cast_signed(),
        )
    };
    (word(0), word(16))
}

/// The notification-area icon, as the app sees it.
///
/// Events arrive through the callback given when the backend is created (on the backend's own
/// thread for the Windows one), not through this trait.
pub trait Tray {
    /// Adds the icon. Showing an icon that is already shown succeeds.
    ///
    /// The icon is remembered as *wanted*: if the shell cannot take it yet (Explorer is not up
    /// at logon) the call fails, but the icon is added when the shell announces itself.
    ///
    /// # Errors
    ///
    /// The backend could not add the icon or is not running.
    fn show(&mut self) -> Result<(), Error>;

    /// Removes the icon. Hiding a hidden icon succeeds.
    ///
    /// # Errors
    ///
    /// The backend could not remove the icon or is not running.
    fn hide(&mut self) -> Result<(), Error>;

    /// Sets the hover text (cut to what the shell can show).
    ///
    /// # Errors
    ///
    /// The backend could not update the icon or is not running.
    fn set_tooltip(&mut self, text: &str) -> Result<(), Error>;

    /// Sets the check mark of "Pause shortcuts" (the app changed the state itself).
    ///
    /// # Errors
    ///
    /// The backend is not running.
    fn set_hotkeys_paused(&mut self, paused: bool) -> Result<(), Error>;

    /// Tells the tray whether clipboard history is on (`available`: "Pause Recent" is in the
    /// menu) and whether it is paused (the entry is checked).
    ///
    /// # Errors
    ///
    /// The backend is not running.
    fn set_history(&mut self, available: bool, paused: bool) -> Result<(), Error>;

    /// Tells the tray whether "Lock now" is offered (`available`: a master password is set and
    /// the library is unlocked).
    ///
    /// # Errors
    ///
    /// The backend is not running.
    fn set_lock_available(&mut self, available: bool) -> Result<(), Error>;

    /// Sets the menu texts; the next menu shown uses them.
    ///
    /// # Errors
    ///
    /// The backend is not running.
    fn set_labels(&mut self, labels: TrayLabels) -> Result<(), Error>;

    /// Whether a double click opens the Main window (the default). Turned off, a single click
    /// acts at once instead of waiting out the double-click time.
    ///
    /// # Errors
    ///
    /// The backend is not running.
    fn set_double_click_opens(&mut self, opens: bool) -> Result<(), Error>;
}

/// The state behind a tray icon and the decisions about it. Pure; see the module docs.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent menu and icon switches, not a state machine"
)]
pub struct TrayModel {
    wanted: bool,
    tooltip: String,
    hotkeys_paused: bool,
    history: History,
    lock_available: bool,
    labels: TrayLabels,
    double_click_opens: bool,
}

/// "Pause Recent" in the menu: not offered (clipboard history is off), offered, or offered and
/// checked (collecting is paused).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum History {
    Off,
    Collecting,
    Paused,
}

impl TrayModel {
    /// A hidden icon with this tooltip.
    #[must_use]
    pub fn new(tooltip: &str) -> Self {
        Self {
            wanted: false,
            tooltip: tooltip.to_owned(),
            hotkeys_paused: false,
            history: History::Off,
            lock_available: false,
            labels: TrayLabels::default(),
            double_click_opens: true,
        }
    }

    /// Whether a double click opens the Main window (the default). When it does not, a single
    /// click acts at once instead of waiting out the double-click time, and a double click does
    /// nothing of its own.
    pub fn set_double_click_opens(&mut self, opens: bool) {
        self.double_click_opens = opens;
    }

    /// Whether a left click must wait out the double-click time before it acts.
    #[must_use]
    pub const fn defers_select(&self) -> bool {
        self.double_click_opens
    }

    /// The icon should be in the notification area.
    pub fn show(&mut self) {
        self.wanted = true;
    }

    /// The icon should not be in the notification area.
    pub fn hide(&mut self) {
        self.wanted = false;
    }

    /// Whether the icon should be in the notification area (the retry timer stops when not).
    #[must_use]
    pub fn is_wanted(&self) -> bool {
        self.wanted
    }

    /// Replaces the hover text.
    pub fn set_tooltip(&mut self, text: &str) {
        text.clone_into(&mut self.tooltip);
    }

    /// The hover text as given, or the paused text while the hotkeys are paused.
    #[must_use]
    pub fn tooltip(&self) -> &str {
        if self.hotkeys_paused {
            &self.labels.tooltip_paused
        } else {
            &self.tooltip
        }
    }

    /// The hover text as UTF-16 for the shell: at most [`TOOLTIP_CAPACITY`] - 1 units (no
    /// surrogate pair is split), without the NUL.
    #[must_use]
    pub fn tooltip_utf16(&self) -> Vec<u16> {
        let mut units = Vec::new();
        for c in self.tooltip().chars() {
            if units.len() + c.len_utf16() >= TOOLTIP_CAPACITY {
                break;
            }
            let mut buf = [0u16; 2];
            units.extend_from_slice(c.encode_utf16(&mut buf));
        }
        units
    }

    /// Whether "Pause shortcuts" is checked.
    #[must_use]
    pub fn hotkeys_paused(&self) -> bool {
        self.hotkeys_paused
    }

    /// The app changed the paused state itself.
    pub fn set_hotkeys_paused(&mut self, paused: bool) {
        self.hotkeys_paused = paused;
    }

    /// Whether "Pause Recent" is checked.
    #[must_use]
    pub fn history_paused(&self) -> bool {
        self.history == History::Paused
    }

    /// Whether the menu offers "Pause Recent" (clipboard history is on).
    #[must_use]
    pub fn history_available(&self) -> bool {
        self.history != History::Off
    }

    /// The app changed whether clipboard history exists (`available`) and whether it is paused.
    /// The entry is shown only while it is available.
    pub fn set_history(&mut self, available: bool, paused: bool) {
        self.history = match (available, paused) {
            (false, _) => History::Off,
            (true, false) => History::Collecting,
            (true, true) => History::Paused,
        };
    }

    /// Whether the menu offers "Lock now".
    #[must_use]
    pub fn lock_available(&self) -> bool {
        self.lock_available
    }

    /// The app changed whether "Lock now" is offered (a master password is set and the library
    /// is unlocked).
    pub fn set_lock_available(&mut self, available: bool) {
        self.lock_available = available;
    }

    /// Replaces the menu texts.
    pub fn set_labels(&mut self, labels: TrayLabels) {
        self.labels = labels;
    }

    /// The popup menu as it is now.
    #[must_use]
    pub fn menu(&self) -> Vec<MenuLine> {
        let mut lines = Vec::new();
        for entry in TrayEntry::ALL {
            if entry == TrayEntry::PauseHistory && self.history == History::Off {
                continue;
            }
            if entry == TrayEntry::LockNow && !self.lock_available {
                continue;
            }
            if entry == TrayEntry::Quit {
                lines.push(MenuLine::Separator);
            }
            lines.push(MenuLine::Item {
                entry,
                label: self.labels.of(entry).to_owned(),
                checked: match entry {
                    TrayEntry::PauseHotkeys => self.hotkeys_paused,
                    TrayEntry::PauseHistory => self.history == History::Paused,
                    _ => false,
                },
            });
        }
        lines
    }

    /// A gesture on the icon. Gestures while the icon is not wanted are stale messages and give
    /// `None`.
    pub fn gesture(&mut self, gesture: Gesture) -> Option<Reaction> {
        if !self.wanted {
            return None;
        }
        Some(match gesture {
            Gesture::Select | Gesture::KeySelect => Reaction::Event(TrayEvent::TogglePanel),
            Gesture::DoubleSelect if !self.double_click_opens => return None,
            Gesture::DoubleSelect => Reaction::Event(TrayEvent::OpenSnipdeck),
            Gesture::ContextMenu => Reaction::PopupMenu(self.menu()),
        })
    }

    /// The user chose `entry` in the menu.
    pub fn pick(&mut self, entry: TrayEntry) -> TrayEvent {
        match entry {
            TrayEntry::OpenPanel => TrayEvent::OpenPanel,
            TrayEntry::OpenPicker => TrayEvent::OpenPicker,
            TrayEntry::OpenSnipdeck => TrayEvent::OpenSnipdeck,
            TrayEntry::Tips => TrayEvent::Tips,
            TrayEntry::Settings => TrayEvent::Settings,
            TrayEntry::Help => TrayEvent::Help,
            TrayEntry::TakeScreenshot => TrayEvent::TakeScreenshot,
            TrayEntry::PauseHotkeys => {
                self.hotkeys_paused = !self.hotkeys_paused;
                TrayEvent::HotkeysPaused(self.hotkeys_paused)
            }
            TrayEntry::PauseHistory => {
                // The check mark follows the controller (`set_history`), not the click: the
                // controller may decline, and then the menu must not claim otherwise.
                TrayEvent::HistoryPaused(self.history != History::Paused)
            }
            TrayEntry::LockNow => TrayEvent::Lock,
            TrayEntry::Quit => TrayEvent::Quit,
        }
    }

    /// Explorer (re)started and announced `TaskbarCreated`: the icon must be added again if it
    /// is wanted. Every icon was dropped with the old taskbar.
    #[must_use]
    pub fn on_taskbar_created(&self) -> bool {
        self.wanted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> TrayModel {
        let mut model = TrayModel::new("Snipdeck");
        model.show();
        model
    }

    #[test]
    fn only_select_and_context_menu_codes_are_gestures() {
        assert_eq!(classify(NIN_SELECT), Some(Gesture::Select));
        assert_eq!(classify(NIN_KEYSELECT), Some(Gesture::KeySelect));
        assert_eq!(classify(WM_CONTEXTMENU), Some(Gesture::ContextMenu));
        assert_eq!(classify(WM_LBUTTONDBLCLK), Some(Gesture::DoubleSelect));
        // WM_LBUTTONUP, WM_RBUTTONUP, WM_MOUSEMOVE, NIN_POPUPOPEN: not acted on.
        for code in [0x0202, 0x0205, 0x0200, 0x0406, 0] {
            assert_eq!(classify(code), None, "{code:#x}");
        }
    }

    #[test]
    fn the_callback_words_are_split_and_the_anchor_is_signed() {
        assert_eq!(decode_callback(0x0001_0400), (NIN_SELECT, 1));
        assert_eq!(decode_callback(0x007B), (WM_CONTEXTMENU, 0));
        assert_eq!(decode_anchor(0x0123_0456), (0x0456, 0x0123));
        // A monitor to the left of and above the primary: -1, -2.
        assert_eq!(decode_anchor(0xFFFE_FFFF), (-1, -2));
    }

    #[test]
    fn left_click_toggles_the_panel() {
        let mut m = model();
        assert_eq!(
            m.gesture(Gesture::Select),
            Some(Reaction::Event(TrayEvent::TogglePanel))
        );
    }

    #[test]
    fn enter_on_the_icon_toggles_the_panel_like_a_click() {
        let mut m = model();
        assert_eq!(
            m.gesture(Gesture::KeySelect),
            Some(Reaction::Event(TrayEvent::TogglePanel))
        );
    }

    #[test]
    fn without_a_double_click_action_a_click_acts_at_once() {
        let mut m = model();
        assert!(m.defers_select(), "the default waits for a second click");
        m.set_double_click_opens(false);
        assert!(!m.defers_select());
        assert_eq!(m.gesture(Gesture::DoubleSelect), None);
        assert_eq!(
            m.gesture(Gesture::Select),
            Some(Reaction::Event(TrayEvent::TogglePanel))
        );
        m.set_double_click_opens(true);
        assert_eq!(
            m.gesture(Gesture::DoubleSelect),
            Some(Reaction::Event(TrayEvent::OpenSnipdeck))
        );
    }

    #[test]
    fn a_single_click_acts_after_the_double_click_time_and_not_before() {
        let mut d = ClickDeferral::default();
        d.select(1_000);
        assert!(!d.release(1_499, 500), "still waiting for a second click");
        assert!(
            d.release(1_500, 500),
            "the time passed with no second click"
        );
        assert!(!d.release(2_000, 500), "released once");
    }

    #[test]
    fn a_double_click_drops_the_held_click() {
        let mut d = ClickDeferral::default();
        d.select(1_000);
        assert!(d.double_select(1_200, 500));
        assert!(!d.release(5_000, 500), "the toggle never happens");
        assert!(
            !d.double_select(6_000, 500),
            "nothing held, nothing dropped"
        );
    }

    #[test]
    fn a_select_after_the_double_click_is_ignored_for_the_double_click_time() {
        let mut d = ClickDeferral::default();
        d.select(1_000);
        assert!(d.double_select(1_200, 500));
        assert!(!d.select(1_250), "the release of the double click");
        assert!(!d.release(5_000, 500), "so nothing toggles");
        assert!(d.select(1_700), "a later click counts again");
        assert!(d.release(2_200, 500));
    }

    #[test]
    fn double_click_opens_the_main_window() {
        let mut m = model();
        assert_eq!(
            m.gesture(Gesture::DoubleSelect),
            Some(Reaction::Event(TrayEvent::OpenSnipdeck))
        );
        let mut hidden = TrayModel::new("Snipdeck");
        assert_eq!(hidden.gesture(Gesture::DoubleSelect), None);
    }

    #[test]
    fn right_click_offers_the_menu_with_quit_after_a_separator() {
        let mut m = model();
        let Some(Reaction::PopupMenu(lines)) = m.gesture(Gesture::ContextMenu) else {
            panic!("a menu")
        };
        let labels: Vec<_> = lines
            .iter()
            .map(|l| match l {
                MenuLine::Item { label, .. } => label.as_str(),
                MenuLine::Separator => "-",
            })
            .collect();
        assert_eq!(
            labels,
            [
                "Open Panel",
                "Open Picker",
                "Open Main window",
                "Settings…",
                "Troubleshoot…",
                "Tips",
                "Take screenshot",
                "Pause shortcuts",
                "-",
                "Quit"
            ]
        );
        assert!(
            lines
                .iter()
                .all(|l| !matches!(l, MenuLine::Item { checked: true, .. }))
        );
    }

    fn chords() -> TrayChords {
        TrayChords {
            panel: Some("Ctrl+Shift+Y".into()),
            picker: Some("Ctrl+Shift+Space".into()),
            capture: Some("Ctrl+Alt+C".into()),
        }
    }

    /// Owner, 2026-12-20: "didn't even know ctrl shift space existed". The menu names the
    /// shortcut beside the entry it belongs to.
    #[test]
    fn the_menu_shows_each_shortcut_beside_its_entry() {
        let mut m = model();
        m.set_labels(TrayLabels::default().with_chords(&chords()));
        let labels: Vec<String> = menu_labels(&mut m).into_iter().map(|(l, _)| l).collect();
        assert!(labels.contains(&"Open Panel\tCtrl+Shift+Y".to_owned()));
        assert!(labels.contains(&"Open Picker\tCtrl+Shift+Space".to_owned()));
        assert!(labels.contains(&"Take screenshot\tCtrl+Alt+C".to_owned()));
        assert!(
            labels.contains(&"Quit".to_owned()),
            "the others are as they were"
        );
    }

    #[test]
    fn a_shortcut_that_is_off_is_not_shown_and_a_changed_one_replaces_the_old() {
        let first = TrayLabels::default().with_chords(&chords());
        let next = first.clone().with_chords(&TrayChords {
            panel: Some("Ctrl+Alt+P".into()),
            picker: None,
            capture: Some(String::new()),
        });
        assert_eq!(next.open_panel, "Open Panel\tCtrl+Alt+P");
        assert_eq!(next.open_picker, "Open Picker");
        assert_eq!(next.take_screenshot, "Take screenshot");
        // Applying the same shortcuts again changes nothing: one tab, one shortcut.
        let again = first.clone().with_chords(&chords());
        assert_eq!(again.open_panel, first.open_panel);
        assert_eq!(again.open_panel.matches('\t').count(), 1);
    }

    #[test]
    fn the_hover_text_names_the_panel_and_picker_shortcuts() {
        let labels = TrayLabels::default().with_chords(&chords());
        let text = labels.tooltip("Snipdeck", &chords());
        assert_eq!(
            text,
            "Snipdeck\nOpen Panel: Ctrl+Shift+Y\nOpen Picker: Ctrl+Shift+Space"
        );
        let mut m = TrayModel::new("Snipdeck");
        m.set_tooltip(&text);
        assert_eq!(
            String::from_utf16(&m.tooltip_utf16()).unwrap(),
            text,
            "it fits whole"
        );
        assert_eq!(
            TrayLabels::default().tooltip("Snipdeck", &TrayChords::default()),
            "Snipdeck",
            "no shortcuts on: the name alone"
        );
    }

    /// Long words (a translation) never leave half a shortcut in the hover text.
    #[test]
    fn a_hover_line_that_does_not_fit_is_left_out_whole() {
        let labels = TrayLabels {
            open_panel: "P".repeat(110),
            open_picker: "Q".repeat(20),
            ..TrayLabels::default()
        };
        let text = labels.tooltip("Snipdeck", &chords());
        assert!(text.encode_utf16().count() < TOOLTIP_CAPACITY);
        assert_eq!(
            text,
            format!("Snipdeck\n{}: Ctrl+Shift+Space", "Q".repeat(20))
        );
        let two_long = TrayLabels {
            open_panel: "P".repeat(110),
            open_picker: "Q".repeat(110),
            ..TrayLabels::default()
        };
        assert_eq!(
            two_long.tooltip("Snipdeck", &chords()),
            "Snipdeck",
            "neither fits: the name alone"
        );
    }

    fn menu_labels(m: &mut TrayModel) -> Vec<(String, bool)> {
        let Some(Reaction::PopupMenu(lines)) = m.gesture(Gesture::ContextMenu) else {
            panic!("a menu")
        };
        lines
            .iter()
            .filter_map(|l| match l {
                MenuLine::Item { label, checked, .. } => Some((label.clone(), *checked)),
                MenuLine::Separator => None,
            })
            .collect()
    }

    #[test]
    fn pause_history_is_in_the_menu_only_while_clipboard_history_is_on() {
        let mut m = model();
        assert!(!m.history_available());
        assert!(menu_labels(&mut m).iter().all(|(l, _)| l != "Pause Recent"));
        m.set_history(true, false);
        let labels = menu_labels(&mut m);
        let at = labels.iter().position(|(l, _)| l == "Pause Recent");
        // Right after "Pause shortcuts", before "Quit".
        assert_eq!(at, Some(8));
        assert_eq!(labels.last().map(|(l, _)| l.as_str()), Some("Quit"));
        assert!(labels.iter().all(|(_, checked)| !checked));
        m.set_history(false, false);
        assert!(menu_labels(&mut m).iter().all(|(l, _)| l != "Pause Recent"));
    }

    #[test]
    fn picking_pause_history_asks_and_the_check_mark_follows_what_the_app_reports() {
        let mut m = model();
        m.set_history(true, false);
        assert_eq!(
            m.pick(TrayEntry::PauseHistory),
            TrayEvent::HistoryPaused(true)
        );
        assert!(
            !m.history_paused(),
            "the click alone does not flip the mark"
        );
        m.set_history(true, true);
        assert!(m.history_paused());
        let labels = menu_labels(&mut m);
        assert!(labels.contains(&("Pause Recent".to_owned(), true)));
        // The hotkeys check mark is a separate one.
        assert!(labels.contains(&("Pause shortcuts".to_owned(), false)));
        assert_eq!(
            m.pick(TrayEntry::PauseHistory),
            TrayEvent::HistoryPaused(false)
        );
    }

    #[test]
    fn lock_now_is_in_the_menu_only_while_it_is_available_and_sits_above_quit() {
        let mut m = model();
        assert!(!m.lock_available());
        assert!(!menu_labels(&mut m).iter().any(|(l, _)| l == "Lock now"));
        m.set_lock_available(true);
        let labels = menu_labels(&mut m);
        let n = labels.len();
        assert_eq!(labels[n - 2].0, "Lock now");
        assert_eq!(labels[n - 1].0, "Quit");
        m.set_lock_available(false);
        assert!(!menu_labels(&mut m).iter().any(|(l, _)| l == "Lock now"));
    }

    #[test]
    fn picking_lock_now_asks_the_app_to_lock() {
        let mut m = model();
        assert_eq!(m.pick(TrayEntry::LockNow), TrayEvent::Lock);
    }

    #[test]
    fn lock_now_has_its_own_command_id_and_the_old_ones_keep_theirs() {
        let id = TrayEntry::LockNow.command_id();
        assert_eq!(TrayEntry::from_command_id(id), Some(TrayEntry::LockNow));
        assert_eq!(TrayEntry::Quit.command_id(), 4);
        assert_eq!(TrayEntry::PauseHistory.command_id(), 5);
        assert_eq!(TrayEntry::Help.command_id(), 10);
    }

    #[test]
    fn the_new_entry_has_its_own_command_id() {
        assert_eq!(
            TrayEntry::from_command_id(TrayEntry::PauseHistory.command_id()),
            Some(TrayEntry::PauseHistory)
        );
        let mut ids: Vec<_> = TrayEntry::ALL.iter().map(|e| e.command_id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), TrayEntry::ALL.len());
        assert!(!ids.contains(&0));
    }

    #[test]
    fn the_tooltip_says_the_hotkeys_are_paused_while_they_are() {
        let mut m = model();
        let usual = m.tooltip().to_owned();
        m.set_hotkeys_paused(true);
        assert_eq!(m.tooltip(), "Snipdeck (shortcuts paused)");
        assert_eq!(
            String::from_utf16(&m.tooltip_utf16()).ok().as_deref(),
            Some("Snipdeck (shortcuts paused)")
        );
        m.set_hotkeys_paused(false);
        assert_eq!(m.tooltip(), usual);
    }

    #[test]
    fn translated_labels_replace_the_english_ones_in_the_menu() {
        let mut m = model();
        m.set_labels(TrayLabels {
            open_panel: "Panel öffnen".into(),
            open_picker: "Picker öffnen".into(),
            open_snipdeck: "Snipdeck öffnen".into(),
            tips: "Tipps".into(),
            settings: "Einstellungen…".into(),
            help: "Hilfe…".into(),
            take_screenshot: "Bildschirmfoto aufnehmen".into(),
            pause_hotkeys: "Tastenkürzel pausieren".into(),
            pause_history: "Verlauf pausieren".into(),
            lock_now: "Jetzt sperren".into(),
            quit: "Beenden".into(),
            tooltip_paused: "Snipdeck (Tastenkürzel pausiert)".into(),
        });
        let Some(Reaction::PopupMenu(lines)) = m.gesture(Gesture::ContextMenu) else {
            panic!("a menu")
        };
        let labels: Vec<_> = lines
            .iter()
            .filter_map(|l| match l {
                MenuLine::Item { label, .. } => Some(label.as_str()),
                MenuLine::Separator => None,
            })
            .collect();
        assert_eq!(
            labels,
            [
                "Panel öffnen",
                "Picker öffnen",
                "Snipdeck öffnen",
                "Einstellungen…",
                "Hilfe…",
                "Tipps",
                "Bildschirmfoto aufnehmen",
                "Tastenkürzel pausieren",
                "Beenden"
            ]
        );
    }

    #[test]
    fn the_default_labels_are_the_english_entry_names() {
        let labels = TrayLabels::default();
        for entry in TrayEntry::ALL {
            assert_eq!(labels.of(entry), entry.label());
        }
    }

    #[test]
    fn pause_hotkeys_toggles_and_shows_a_check() {
        let mut m = model();
        assert_eq!(
            m.pick(TrayEntry::PauseHotkeys),
            TrayEvent::HotkeysPaused(true)
        );
        let checked = m.menu().into_iter().any(|l| {
            matches!(
                l,
                MenuLine::Item {
                    entry: TrayEntry::PauseHotkeys,
                    checked: true,
                    ..
                }
            )
        });
        assert!(checked);
        assert_eq!(
            m.pick(TrayEntry::PauseHotkeys),
            TrayEvent::HotkeysPaused(false)
        );
        m.set_hotkeys_paused(true);
        assert!(m.hotkeys_paused());
    }

    #[test]
    fn the_other_entries_map_to_their_events() {
        let mut m = model();
        assert_eq!(m.pick(TrayEntry::OpenPanel), TrayEvent::OpenPanel);
        assert_eq!(m.pick(TrayEntry::OpenPicker), TrayEvent::OpenPicker);
        assert_eq!(m.pick(TrayEntry::OpenSnipdeck), TrayEvent::OpenSnipdeck);
        assert_eq!(m.pick(TrayEntry::Tips), TrayEvent::Tips);
        assert_eq!(m.pick(TrayEntry::TakeScreenshot), TrayEvent::TakeScreenshot);
        assert_eq!(m.pick(TrayEntry::Quit), TrayEvent::Quit);
    }

    #[test]
    fn command_ids_round_trip_and_are_never_zero() {
        for entry in TrayEntry::ALL {
            assert_ne!(entry.command_id(), 0);
            assert_eq!(TrayEntry::from_command_id(entry.command_id()), Some(entry));
        }
        assert_eq!(TrayEntry::from_command_id(0), None);
        assert_eq!(TrayEntry::from_command_id(99), None);
    }

    #[test]
    fn a_hidden_icon_ignores_stale_gestures() {
        let mut m = TrayModel::new("Snipdeck");
        assert_eq!(m.gesture(Gesture::Select), None);
        m.show();
        m.hide();
        assert_eq!(m.gesture(Gesture::ContextMenu), None);
    }

    #[test]
    fn explorer_restarting_re_adds_a_wanted_icon_only() {
        let mut m = TrayModel::new("Snipdeck");
        assert!(!m.on_taskbar_created());
        m.show();
        assert!(m.on_taskbar_created());
        m.hide();
        assert!(!m.on_taskbar_created());
    }

    #[test]
    fn the_tooltip_is_cut_to_what_the_shell_shows_without_splitting_a_pair() {
        let mut m = model();
        assert_eq!(
            String::from_utf16(&m.tooltip_utf16()).ok().as_deref(),
            Some("Snipdeck")
        );
        m.set_tooltip(&"x".repeat(300));
        assert_eq!(m.tooltip_utf16().len(), TOOLTIP_CAPACITY - 1);
        // 126 units of ASCII, then a pair (2 units) would reach 128: it must be dropped whole.
        m.set_tooltip(&format!("{}\u{1F4CB}", "y".repeat(126)));
        let units = m.tooltip_utf16();
        assert_eq!(units.len(), 126);
        assert!(String::from_utf16(&units).is_ok());
        assert_eq!(m.tooltip().chars().count(), 127, "the text itself is kept");
    }
}
