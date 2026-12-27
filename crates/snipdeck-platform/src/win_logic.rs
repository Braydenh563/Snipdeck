//! The decisions behind the Windows backend that need no Windows API.
//!
//! They sit outside the `cfg(windows)` module, and use plain integers instead of `windows` crate
//! types, so they are unit-tested on every OS. The Windows code in `windows::keyboard`,
//! `windows::target` and `windows::window_style` only asks the OS for facts and passes them in.

use std::sync::{Mutex, PoisonError};

use crate::keys::{Key, KeyEvent, Modifier, Modifiers};

// Virtual-key codes (`winuser.h`). Plain numbers: the Windows constants are checked against these
// in the `windows` module.
/// `VK_LSHIFT`.
pub const VK_LSHIFT: u16 = 0xA0;
/// `VK_RSHIFT`.
pub const VK_RSHIFT: u16 = 0xA1;
/// `VK_LCONTROL`.
pub const VK_LCONTROL: u16 = 0xA2;
/// `VK_RCONTROL`.
pub const VK_RCONTROL: u16 = 0xA3;
/// `VK_LMENU` (left `Alt`).
pub const VK_LMENU: u16 = 0xA4;
/// `VK_RMENU` (right `Alt`).
pub const VK_RMENU: u16 = 0xA5;
/// `VK_LWIN`.
pub const VK_LWIN: u16 = 0x5B;
/// `VK_RWIN`.
pub const VK_RWIN: u16 = 0x5C;
/// `VK_V`.
pub const VK_V: u16 = 0x56;
/// `VK_INSERT`.
pub const VK_INSERT: u16 = 0x2D;
/// `VK_BACK`.
pub const VK_BACK: u16 = 0x08;
/// `VK_TAB`.
pub const VK_TAB: u16 = 0x09;
/// `VK_RETURN`.
pub const VK_RETURN: u16 = 0x0D;
/// `VK_C`.
pub const VK_C: u16 = 0x43;
/// `VK_LEFT`.
pub const VK_LEFT: u16 = 0x25;
/// The unassigned virtual key (0xE8) used to mask a lone `Alt` / `Win` release.
pub const VK_MASK: u16 = 0xE8;

/// Marks key events Snipdeck injects itself (`dwExtraInfo`): the typing hook skips these and
/// sees every other app's injected keys (remote desktop, on-screen keyboards, text-input tools).
pub const OWN_INPUT_TAG: usize = 0x5344_4B31;

/// A virtual key and whether `SendInput` needs `KEYEVENTF_EXTENDEDKEY` for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VirtualKey {
    /// The virtual-key code.
    pub vk: u16,
    /// The key is on the extended part of the keyboard (`Insert`, `Win`, right `Ctrl`/`Alt`).
    pub extended: bool,
}

const fn plain(vk: u16) -> VirtualKey {
    VirtualKey {
        vk,
        extended: false,
    }
}

const fn extended(vk: u16) -> VirtualKey {
    VirtualKey { vk, extended: true }
}

/// The left and right physical keys of `modifier`.
pub const fn modifier_variants(modifier: Modifier) -> [VirtualKey; 2] {
    match modifier {
        Modifier::Ctrl => [plain(VK_LCONTROL), extended(VK_RCONTROL)],
        Modifier::Shift => [plain(VK_LSHIFT), plain(VK_RSHIFT)],
        Modifier::Alt => [plain(VK_LMENU), extended(VK_RMENU)],
        Modifier::Win => [extended(VK_LWIN), extended(VK_RWIN)],
    }
}

/// The key injected for a press of `key`. Modifiers are pressed as their left variant.
pub const fn key_to_vk(key: Key) -> VirtualKey {
    match key {
        Key::Modifier(modifier) => modifier_variants(modifier)[0],
        Key::V => plain(VK_V),
        Key::Insert => extended(VK_INSERT),
        // Unverified on Windows (Fable v1 sweep A5): the arrow keys are extended keys.
        Key::Left => extended(VK_LEFT),
        Key::Backspace => plain(VK_BACK),
        Key::Tab => plain(VK_TAB),
        Key::Enter => plain(VK_RETURN),
        Key::C => plain(VK_C),
        Key::Mask => plain(VK_MASK),
    }
}

/// The modifiers held, given a way to ask whether a virtual key is down. Left and right merged.
pub fn merged_modifiers(is_down: impl Fn(u16) -> bool) -> Modifiers {
    let held = |modifier| modifier_variants(modifier).iter().any(|k| is_down(k.vk));
    Modifiers {
        ctrl: held(Modifier::Ctrl),
        shift: held(Modifier::Shift),
        alt: held(Modifier::Alt),
        win: held(Modifier::Win),
    }
}

/// Turns pipeline events into the concrete `(key, is_press)` transitions to inject.
///
/// A modifier press is injected as the left key. A modifier release is injected for whichever of
/// the left and right keys is down, because Windows tracks them separately and a release of the
/// generic key may not clear a right-hand key the user is holding: down before the sequence
/// (`is_down`), or by what the sequence itself did since. When neither is, the left key is released.
pub fn expand(events: &[KeyEvent], is_down: impl Fn(u16) -> bool) -> Vec<(VirtualKey, bool)> {
    let mut out: Vec<(VirtualKey, bool)> = Vec::with_capacity(events.len());
    for event in events {
        match event.key {
            Key::Modifier(modifier) if !event.down => {
                let variants = modifier_variants(modifier);
                let down: Vec<VirtualKey> = variants
                    .into_iter()
                    .filter(|key| {
                        let last = out.iter().rfind(|(sent, _)| sent.vk == key.vk);
                        last.map_or_else(|| is_down(key.vk), |&(_, press)| press)
                    })
                    .collect();
                if down.is_empty() {
                    out.push((variants[0], false));
                } else {
                    out.extend(down.into_iter().map(|key| (key, false)));
                }
            }
            key => out.push((key_to_vk(key), event.down)),
        }
    }
    out
}

/// Whether a keyboard layout handle is for a language written from right to left. Its low word is
/// the language, whose low ten bits name it without the country; Punjabi alone is written from
/// right to left in one country (Pakistan) and not in the other.
#[must_use]
pub const fn is_right_to_left_language(layout: usize) -> bool {
    // Arabic, Hebrew, Urdu, Persian, Yiddish, Sindhi, Syriac, Kashmiri, Pashto, Divehi, Uyghur,
    // Dari, Central Kurdish.
    layout & 0xFFFF == 0x0846
        || matches!(
            layout & 0x3FF,
            0x01 | 0x0D
                | 0x20
                | 0x29
                | 0x3D
                | 0x59
                | 0x5A
                | 0x60
                | 0x63
                | 0x65
                | 0x80
                | 0x8C
                | 0x92
        )
}

/// The keys left pressed after the first `accepted` transitions of `sequence` were injected.
/// Used to release them again when `SendInput` took only part of a sequence.
pub fn left_down(sequence: &[(VirtualKey, bool)], accepted: usize) -> Vec<VirtualKey> {
    let mut down: Vec<VirtualKey> = Vec::new();
    for &(key, press) in sequence.iter().take(accepted) {
        down.retain(|k| k.vk != key.vk);
        if press {
            down.push(key);
        }
    }
    down
}

/// How many transitions of `sequence` come before the releases at its end: what goes out before a
/// chord is held.
pub fn up_to_last_press(sequence: &[(VirtualKey, bool)]) -> usize {
    sequence
        .iter()
        .rposition(|&(_, press)| press)
        .map_or(0, |last| last + 1)
}

/// How often the releases of a held chord are tried.
const RELEASE_TRIES: u32 = 20;

/// Key transitions, in the order they go out.
type Keys = [(VirtualKey, bool)];

/// A chord held down for a slow app
/// ([`Keyboard::send_held`](crate::pipeline::Keyboard::send_held)): the releases that let go of it,
/// for as long as they may still have to be sent. The sender sends them when the hold is over. The
/// typing hook does so before that at the user's next key, which would be `Ctrl` and that key
/// otherwise. Both may at the same moment: a key let go of twice is up all the same.
#[derive(Debug, Default)]
pub struct HeldChord(Mutex<Vec<(VirtualKey, bool)>>);

impl HeldChord {
    /// No chord held.
    pub const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    /// Sends `sequence` through `inject`, which returns how many transitions Windows accepted,
    /// with `hold` between the last press and the releases after it. Releases that Windows refuses
    /// are tried again after `pause`, so that `Ctrl` is not left down. Returns how many transitions
    /// were accepted.
    ///
    /// The lock is never held during `inject`: Windows calls the typing hook from inside it.
    pub fn send(
        &self,
        sequence: &Keys,
        mut inject: impl FnMut(&Keys) -> usize,
        hold: impl FnOnce(),
        mut pause: impl FnMut(),
    ) -> usize {
        let (down, up) = sequence.split_at(up_to_last_press(sequence));
        // Before the presses: the user's key may come right behind them.
        self.set(up);
        let went_down = inject(down);
        if went_down < down.len() {
            self.set(&[]);
            return went_down;
        }
        // Gone already: the hook may have let go of the chord before it was down.
        if !self.releases().is_empty() {
            hold();
            if self.releases().is_empty() {
                return sequence.len();
            }
        }
        let mut let_go = 0;
        for _ in 0..RELEASE_TRIES {
            let_go += inject(&up[let_go..]);
            if let_go == up.len() {
                break;
            }
            pause();
        }
        // Only now: a key of the user's that came just before the releases needs them ahead of it.
        self.set(&[]);
        went_down + let_go
    }

    /// Lets go of the chord held down now, if there is one. Releases that Windows refuses stay
    /// with the sender.
    pub fn let_go(&self, inject: impl FnOnce(&Keys) -> usize) {
        let releases = self.releases();
        if !releases.is_empty() && inject(&releases) == releases.len() {
            self.set(&[]);
        }
    }

    fn releases(&self) -> Vec<(VirtualKey, bool)> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set(&self, releases: &Keys) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = releases.to_vec();
    }
}

/// Whether the press of the last key of `sequence` that is no modifier was among the first
/// `accepted` transitions: a paste chord or an Enter whose releases alone are missing.
pub fn acted(sequence: &[(VirtualKey, bool)], accepted: usize) -> bool {
    let is_modifier = |vk: u16| {
        [
            Modifier::Ctrl,
            Modifier::Shift,
            Modifier::Alt,
            Modifier::Win,
        ]
        .into_iter()
        .flat_map(modifier_variants)
        .any(|key| key.vk == vk)
    };
    sequence
        .iter()
        .rposition(|&(key, press)| press && !is_modifier(key.vk))
        .is_some_and(|last| last < accepted)
}

/// UI Automation `UIA_EditControlTypeId`.
pub const UIA_EDIT: i32 = 50004;
/// UI Automation `UIA_DocumentControlTypeId`.
pub const UIA_DOCUMENT: i32 = 50030;

/// What UI Automation said about the focused element.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one field per UI Automation property"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementFacts {
    /// `UIA_ControlTypePropertyId`.
    pub control_type: i32,
    /// `IsKeyboardFocusable`.
    pub keyboard_focusable: bool,
    /// `IsEnabled`.
    pub enabled: bool,
    /// `ValuePattern.IsReadOnly`, or `None` when the element has no `ValuePattern`.
    pub value_read_only: Option<bool>,
    /// The element supports `TextPattern`.
    pub has_text_pattern: bool,
    /// `IsPassword`: a password box (typed-trigger expansion must not run in it).
    pub password: bool,
}

/// Whether the focused element can take pasted text.
///
/// It must be enabled and keyboard-focusable. A `ValuePattern` is decisive: read-only rejects,
/// writable accepts. Without one, an Edit or Document control, or anything with `TextPattern`
/// (terminals such as Windows Terminal expose only that), is taken to be a text surface.
pub fn accepts_text(facts: ElementFacts) -> bool {
    if !facts.keyboard_focusable || !facts.enabled {
        return false;
    }
    match facts.value_read_only {
        Some(read_only) => !read_only,
        None => matches!(facts.control_type, UIA_EDIT | UIA_DOCUMENT) || facts.has_text_pattern,
    }
}

/// Whether input can be injected into a process: UIPI drops it when the target's integrity level
/// is above ours. An unreadable token (ours or theirs) counts as not injectable, because that is
/// what an elevated process looks like from a non-elevated one.
pub fn can_inject(own_integrity: Option<u32>, target_integrity: Option<u32>) -> bool {
    matches!((own_integrity, target_integrity), (Some(own), Some(target)) if target <= own)
}

/// The file name of an executable path, either separator.
pub fn exe_file_name(path: &str) -> Option<&str> {
    path.rsplit(['\\', '/'])
        .next()
        .filter(|name| !name.is_empty())
}

/// Window classes of the desktop and taskbar shell. A click there makes such a window the
/// foreground window and `GetGUIThreadInfo` reports a focus window in it, but it takes no text:
/// a paste would drop files onto the desktop or stall.
const SHELL_CLASSES: &[&str] = &[
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Progman",
    "WorkerW",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
];

/// Whether a window of this class (case-insensitive) is part of the desktop or taskbar shell and
/// so never a paste Target.
pub fn is_shell_surface_class(class: &str) -> bool {
    SHELL_CLASSES.iter().any(|c| c.eq_ignore_ascii_case(class))
}

/// `WS_DLGFRAME | WS_THICKFRAME`: a window that has either can be moved or sized by its frame.
const FRAMED_STYLES: u32 = 0x0040_0000 | 0x0004_0000;
/// `WS_EX_WINDOWEDGE | WS_EX_TOOLWINDOW`.
const FRAMED_EX_STYLES: u32 = 0x0000_0100 | 0x0000_0080;

/// Whether a window is full-screen on a monitor: it covers the whole of it and has no frame (a
/// game, a video, a slide show, a browser after F11). `window` and `monitor` are
/// `(left, top, right, bottom)` in physical pixels, `style` and `ex_style` the window's.
///
/// A maximised window covers the whole monitor too where the taskbar hides itself, but it
/// keeps its frame styles, so it does not count.
pub fn is_fullscreen_window(
    window: (i32, i32, i32, i32),
    monitor: (i32, i32, i32, i32),
    style: u32,
    ex_style: u32,
) -> bool {
    let covers = window.0 <= monitor.0
        && window.1 <= monitor.1
        && window.2 >= monitor.2
        && window.3 >= monitor.3;
    covers && style & FRAMED_STYLES == 0 && ex_style & FRAMED_EX_STYLES == 0
}

/// Window classes of the Alt+Tab switcher and Task View. Explorer shows one of them as the
/// foreground window while the user picks a window, then destroys it: as a Target it would be
/// gone by the time the user pastes, so Alt+Tab to the Panel would leave nothing to paste into.
const SWITCHER_CLASSES: &[&str] = &[
    "MultitaskingViewFrame",
    "XamlExplorerHostIslandWindow",
    "TaskSwitcherWnd",
    "TaskSwitcherOverlayWnd",
    "ForegroundStaging",
];

/// Whether a window of this class (case-insensitive) is the Alt+Tab switcher or Task View, which
/// is neither a Target nor a reason to forget the Target.
pub fn is_task_switcher_class(class: &str) -> bool {
    SWITCHER_CLASSES
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
}

/// What kind of window just became the foreground window, for the Target tracker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForegroundKind {
    /// The Panel, a Snipdeck popup or any window of this process.
    Own,
    /// The Alt+Tab switcher or Task View.
    Switcher,
    /// The desktop or a taskbar surface.
    Shell,
    /// Any other application window.
    Foreign,
}

/// The Target (a window handle value, 0 for none) after `hwnd` became the foreground window: the
/// last foreign window the user was in. Snipdeck's own windows and the Alt+Tab switcher leave it
/// alone, the desktop and taskbar clear it (keys injected there go nowhere useful), and any other
/// window becomes it.
#[must_use]
pub const fn next_target(current: isize, hwnd: isize, kind: ForegroundKind) -> isize {
    match kind {
        ForegroundKind::Own | ForegroundKind::Switcher => current,
        ForegroundKind::Shell => 0,
        ForegroundKind::Foreign => hwnd,
    }
}

/// `WS_EX_NOACTIVATE`.
pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
/// `WS_EX_TOOLWINDOW`.
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
/// `WS_EX_APPWINDOW`.
pub const WS_EX_APPWINDOW: u32 = 0x0004_0000;

/// The extended style the panel must have: never activated by a click. Without a taskbar
/// button (`in_taskbar` false) it is also a tool window with no Alt+Tab entry, and
/// `WS_EX_APPWINDOW` is stripped (winit adds it to top-level windows, and it would override
/// `WS_EX_TOOLWINDOW`). With one it is an app window and not a tool window.
pub const fn panel_ex_style(style: u32, in_taskbar: bool) -> u32 {
    if in_taskbar {
        (style | WS_EX_NOACTIVATE | WS_EX_APPWINDOW) & !WS_EX_TOOLWINDOW
    } else {
        (style | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW
    }
}

/// One `SetWindowPos` z-order step of [`raise_steps`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZStep {
    /// `HWND_TOPMOST`: above every non-topmost window.
    Topmost,
    /// `HWND_NOTOPMOST`: leave the topmost band, staying at the top of the normal windows.
    NotTopmost,
}

/// Whether the move or size loop a thread reports is the one on the Panel: the thread's other
/// windows (Main, Settings) have loops of their own, which are not the Panel's resize.
/// `in_loop` is `GUI_INMOVESIZE`, `loop_window` is `hwndMoveSize`, and `panel` is 0 until the
/// Panel's window exists.
#[must_use]
pub const fn size_loop_on_panel(in_loop: bool, loop_window: isize, panel: isize) -> bool {
    in_loop && panel != 0 && loop_window == panel
}

/// The z-order steps that bring a window to the front without activating it.
///
/// `ShowWindow` on a hidden non-activating window (the Panel) keeps the place the window had in
/// the stack when it was hidden, which is behind whatever the user used since, and a process that
/// is not in the foreground cannot just `SetForegroundWindow` its way to the top. Moving the
/// window to the topmost band and back needs no activation. A window the user pinned on top
/// (`was_topmost`) stays there: only the first step runs.
#[must_use]
pub const fn raise_steps(was_topmost: bool) -> &'static [ZStep] {
    if was_topmost {
        &[ZStep::Topmost]
    } else {
        &[ZStep::Topmost, ZStep::NotTopmost]
    }
}

/// One step of bringing an ordinary (activatable) window to the foreground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivateStep {
    /// `ShowWindow(SW_RESTORE)`: un-minimise.
    Restore,
    /// `SetForegroundWindow`: activate and focus.
    Foreground,
    /// The z-order raise of [`raise_steps`], so the window at least sits above the other windows.
    Raise,
    /// `FlashWindowEx` on the taskbar button: the window is there, tell the user.
    Flash,
}

/// The steps that bring `Main` and the other ordinary windows to the foreground: restore if
/// minimised, then `SetForegroundWindow`. Runs inside the click that asked for it, while the
/// process still holds the input that lets Windows accept the change; no synthetic key press
/// (winit's `focus_window` injects an Alt tap, which can open the menu of the app in front).
#[must_use]
pub const fn activate_steps(minimized: bool) -> &'static [ActivateStep] {
    if minimized {
        &[ActivateStep::Restore, ActivateStep::Foreground]
    } else {
        &[ActivateStep::Foreground]
    }
}

/// What to do when `SetForegroundWindow` was refused: the window goes above the others without
/// the focus, and its taskbar button flashes.
#[must_use]
pub const fn activate_fallback() -> &'static [ActivateStep] {
    &[ActivateStep::Raise, ActivateStep::Flash]
}

/// Which Rust type owns each window class name in this process.
///
/// A window class is registered once per name and keeps the window procedure of its first
/// registration. The hidden windows store a pointer to their handler type in the window and the
/// procedure casts it back, so a second *type* under an already-registered name would be cast
/// wrongly. [`ClassNames::claim`] refuses that.
#[derive(Debug, Default)]
pub struct ClassNames {
    claimed: Vec<(&'static str, std::any::TypeId)>,
}

impl ClassNames {
    /// Records that `owner` uses the class `name`. `true` if the name is new or already owned by
    /// the same type; `false` if another type owns it.
    pub fn claim(&mut self, name: &'static str, owner: std::any::TypeId) -> bool {
        if let Some((_, existing)) = self.claimed.iter().find(|(claimed, _)| *claimed == name) {
            return *existing == owner;
        }
        self.claimed.push((name, owner));
        true
    }
}

/// Whether a `WM_ERASEBKGND` would paint over a frame the app has just presented (O52 follow-up).
///
/// winit answers `WM_PAINT` by sending `RedrawRequested`, in which Slint draws and presents a frame,
/// and only then calls `DefWindowProcW`, whose `BeginPaint` sends `WM_ERASEBKGND` when Windows
/// owes an erase. The class brush (the theme's window colour, near black in the dark theme) then
/// fills the update region over the new frame, which stays until the next frame: a dark blink
/// while the Panel is dragged. The window subclass asks this gate: inside a `WM_PAINT` of a window
/// that has presented a frame during it, the erase is skipped; any other erase (before a first
/// frame, outside a paint, or a paint winit buffered without a frame) still fills with the brush.
#[derive(Debug, Default)]
pub struct EraseGate {
    /// The `WM_PAINT`s under way on this thread, innermost last: the window and whether a frame
    /// was presented for it during the paint.
    painting: Vec<(isize, bool)>,
    /// The windows that have the subclass, so it is installed once each, not on every frame.
    guarded: Vec<isize>,
}

impl EraseGate {
    /// Whether `hwnd` still needs the subclass: `true` once, then `false` until it is
    /// [`forget`](Self::forget)-ten (destroyed, or the install failed).
    pub fn needs_guard(&mut self, hwnd: isize) -> bool {
        if self.guarded.contains(&hwnd) {
            return false;
        }
        self.guarded.push(hwnd);
        true
    }

    /// `hwnd` lost its subclass (`WM_NCDESTROY`) or never got it: a handle Windows reuses for a
    /// new window is guarded afresh.
    pub fn forget(&mut self, hwnd: isize) {
        self.guarded.retain(|&h| h != hwnd);
        self.painting.retain(|p| p.0 != hwnd);
    }

    /// A `WM_PAINT` for `hwnd` starts.
    pub fn paint_begin(&mut self, hwnd: isize) {
        self.painting.push((hwnd, false));
    }

    /// A frame for `hwnd` is drawn and presented (`RedrawRequested`).
    pub fn frame_presented(&mut self, hwnd: isize) {
        if let Some(paint) = self.painting.iter_mut().rev().find(|p| p.0 == hwnd) {
            paint.1 = true;
        }
    }

    /// The `WM_PAINT` for `hwnd` that began last has been handled.
    pub fn paint_end(&mut self, hwnd: isize) {
        if let Some(at) = self.painting.iter().rposition(|p| p.0 == hwnd) {
            self.painting.remove(at);
        }
    }

    /// Whether the `WM_ERASEBKGND` `hwnd` is sent now should leave the window as it is.
    #[must_use]
    pub fn keep_frame(&self, hwnd: isize) -> bool {
        self.painting
            .iter()
            .rev()
            .find(|p| p.0 == hwnd)
            .is_some_and(|p| p.1)
    }
}

// ---- A second launch, and the end of the Windows session -----------------------------------------

/// How long a second launch waits for the first instance to say it has taken the hand-over.
pub const ACK_TIMEOUT_MS: u32 = 5_000;
/// How long a second launch waits for the mailbox lock (another second launch may hold it for up to
/// [`ACK_TIMEOUT_MS`]).
pub const LOCK_TIMEOUT_MS: u32 = ACK_TIMEOUT_MS + 1_000;
/// How long the first instance waits before it takes a Save from the mailbox, so the launches
/// Explorer started for one selection (the classic menu runs the verb once per file) are joined
/// into one request, one toast and one Undo.
pub const SAVE_JOIN_MS: u64 = 300;

/// Whether a second launch carrying `request` waits for the first instance's answer. A Save does
/// not: it puts the files in the mailbox, signals and exits, so a selection of many files is not
/// served one launch at a time, and a first instance that is still starting up never makes the
/// launches show the "did not answer" box.
#[must_use]
pub fn waits_for_ack(request: &crate::handover::Request) -> bool {
    !matches!(request, crate::handover::Request::Save(_))
}

/// How many times a second launch starts over when the first instance exits under it (a Quit
/// followed at once by a new start), before it reports a problem.
pub const MAX_HANDOVER_ATTEMPTS: u8 = 3;
/// How long the session-end handler waits for the UI thread to flush (Windows ends a process that
/// is still working a few seconds after `WM_ENDSESSION`).
pub const SESSION_FLUSH_WAIT_MS: u64 = 3_000;

/// What a second launch saw while it waited for the first instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitEvent {
    /// The first instance's UI thread took the request.
    Acked,
    /// The first instance's process ended while we waited (it was quitting).
    FirstExited,
    /// Nothing happened within [`ACK_TIMEOUT_MS`]: hung, suspended, or its loop is stuck.
    TimedOut,
    /// The first instance could not be signalled at all (for example it runs elevated).
    NotReached,
}

/// What a second launch does after one hand-over attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandoverNext {
    /// The request is with the first instance: exit quietly.
    Done,
    /// The first instance went away: try again from the start (we may become the first).
    Retry,
    /// Tell the user: nothing is going to answer.
    Unresponsive,
}

/// The decision after attempt number `attempt` (from 0) ended in `event`.
#[must_use]
pub fn after_handover(attempt: u8, event: WaitEvent) -> HandoverNext {
    match event {
        WaitEvent::Acked => HandoverNext::Done,
        WaitEvent::FirstExited if attempt + 1 < MAX_HANDOVER_ATTEMPTS => HandoverNext::Retry,
        WaitEvent::FirstExited | WaitEvent::TimedOut | WaitEvent::NotReached => {
            HandoverNext::Unresponsive
        }
    }
}

/// `WM_QUERYENDSESSION`: Windows asks whether the session may end.
pub const WM_QUERYENDSESSION: u32 = 0x0011;
/// `WM_ENDSESSION`: the answer is in, `wParam` says whether the session really ends.
pub const WM_ENDSESSION: u32 = 0x0016;

/// What the hidden window does with a session-end message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionEnd {
    /// `WM_QUERYENDSESSION`: agree (return TRUE); the flush waits for `WM_ENDSESSION`, because the
    /// session may still be cancelled by another program.
    Agree,
    /// `WM_ENDSESSION` with `wParam` true: the process may be killed as soon as this returns.
    /// Flush everything now.
    FlushNow,
    /// `WM_ENDSESSION` with `wParam` false: the shutdown was cancelled. Nothing to do.
    Cancelled,
}

/// Which session-end step `msg` is, or `None` for any other message.
#[must_use]
pub fn session_end(msg: u32, wparam: usize) -> Option<SessionEnd> {
    match msg {
        WM_QUERYENDSESSION => Some(SessionEnd::Agree),
        WM_ENDSESSION if wparam != 0 => Some(SessionEnd::FlushNow),
        WM_ENDSESSION => Some(SessionEnd::Cancelled),
        _ => None,
    }
}

/// The name of a Windows exception code that ends a program (`winnt.h` / `ntstatus.h`), for the
/// crash report written when the process dies without a panic. An unlisted code is "unknown
/// exception": the report still carries the number.
#[must_use]
pub const fn exception_name(code: u32) -> &'static str {
    match code {
        0xC000_0005 => "access violation",
        0xC000_001D => "illegal instruction",
        0xC000_0094 => "integer divide by zero",
        0xC000_0096 => "privileged instruction",
        0xC000_008C => "array bounds exceeded",
        0xC000_00FD => "stack overflow",
        0xC000_0374 => "heap corruption",
        0xC000_0409 => "fast fail (stack buffer overrun or abort)",
        _ => "unknown exception",
    }
}

/// How long a probe of the Target answers for the same window. One show of the Panel asks twice
/// (the controller reads the Target, then the activation captures it) and a spammed Panel hotkey
/// asks on every show and every foreground change; each probe may wait on UI Automation. Short
/// enough that a focus moved inside the window by the user is read afresh.
pub const PROBE_MEMO: std::time::Duration = std::time::Duration::from_millis(250);

/// The last Target probe and the window it was for, kept for [`PROBE_MEMO`].
#[derive(Debug)]
pub struct ProbeMemo<T> {
    last: Option<(isize, std::time::Instant, T)>,
}

impl<T> Default for ProbeMemo<T> {
    fn default() -> Self {
        Self { last: None }
    }
}

impl<T: Clone> ProbeMemo<T> {
    /// The probe of `hwnd` made less than [`PROBE_MEMO`] before `now`, if there is one.
    #[must_use]
    pub fn get(&self, hwnd: isize, now: std::time::Instant) -> Option<T> {
        let (window, at, value) = self.last.as_ref()?;
        (*window == hwnd && now.saturating_duration_since(*at) < PROBE_MEMO).then(|| value.clone())
    }

    /// Keeps the probe of `hwnd` made at `now`.
    pub fn put(&mut self, hwnd: isize, now: std::time::Instant, value: T) {
        self.last = Some((hwnd, now, value));
    }
}

/// The last probe of the Target made while the Target was the foreground window.
///
/// Only the foreground window has a keyboard focus to read: once the Panel (for its search box),
/// the Picker or the Main window is in front, a probe of the Target finds no focused control and
/// would say it cannot take text. So the answer read while the Target was in front is kept and
/// given again for as long as one of our windows is in front of that same Target.
#[derive(Debug)]
pub struct TargetMemory<T> {
    last: Option<(isize, T)>,
}

impl<T> Default for TargetMemory<T> {
    fn default() -> Self {
        Self { last: None }
    }
}

impl<T: Clone> TargetMemory<T> {
    /// The remembered probe of `target`, when it must stand in for a new one: `target` is not
    /// the `foreground` window and was probed while it was. `None` means "probe it now": it is
    /// in front (its focus can be read), or it was never seen in front (a new probe is the best
    /// there is).
    #[must_use]
    pub fn recall(&self, target: isize, foreground: isize) -> Option<T> {
        let (window, value) = self.last.as_ref()?;
        (target != foreground && *window == target).then(|| value.clone())
    }

    /// Keeps `value`, a probe of `target` just made, if `target` is the `foreground` window. A
    /// probe made from behind one of our windows is not kept: it could not read the focus.
    pub fn keep(&mut self, target: isize, foreground: isize, value: &T) {
        if target == foreground {
            self.last = Some((target, value.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_probe_answers_for_the_same_window_for_a_moment() {
        use std::time::{Duration, Instant};
        // A fixed origin: only the offsets from it matter.
        let t0 = Instant::now();
        let mut memo = ProbeMemo::default();
        assert_eq!(memo.get(7, t0), None, "nothing probed yet");
        memo.put(7, t0, "outlook");
        assert_eq!(memo.get(7, t0), Some("outlook"));
        assert_eq!(
            memo.get(7, t0 + Duration::from_millis(249)),
            Some("outlook")
        );
        assert_eq!(memo.get(7, t0 + PROBE_MEMO), None, "stale: probe again");
        assert_eq!(memo.get(9, t0), None, "another window");
        memo.put(9, t0, "word");
        assert_eq!(memo.get(7, t0), None, "the newer probe replaced it");
        assert_eq!(memo.get(9, t0), Some("word"));
    }

    #[test]
    fn a_size_loop_counts_only_on_the_panel_window() {
        assert!(size_loop_on_panel(true, 7, 7));
        assert!(!size_loop_on_panel(true, 9, 7), "another window's loop");
        assert!(!size_loop_on_panel(false, 7, 7), "no loop");
        assert!(!size_loop_on_panel(true, 0, 0), "no Panel window yet");
    }

    #[test]
    fn a_class_name_belongs_to_one_handler_type() {
        use std::any::TypeId;
        struct A;
        struct B;
        let mut names = ClassNames::default();
        assert!(names.claim("One", TypeId::of::<A>()));
        assert!(names.claim("One", TypeId::of::<A>()), "same type again");
        assert!(!names.claim("One", TypeId::of::<B>()), "another type");
        assert!(names.claim("Two", TypeId::of::<B>()), "another name");
    }

    fn ev(key: Key, down: bool) -> KeyEvent {
        KeyEvent { key, down }
    }

    fn m(modifier: Modifier, down: bool) -> KeyEvent {
        ev(Key::Modifier(modifier), down)
    }

    fn nothing_down(_: u16) -> bool {
        false
    }

    #[test]
    fn keys_map_to_the_documented_virtual_keys() {
        assert_eq!(key_to_vk(Key::V), plain(0x56));
        assert_eq!(key_to_vk(Key::Insert), extended(0x2D));
        assert_eq!(key_to_vk(Key::Left), extended(0x25));
        assert_eq!(key_to_vk(Key::Mask), plain(0xE8));
        assert_eq!(key_to_vk(Key::Backspace), plain(0x08));
        assert_eq!(key_to_vk(Key::Tab), plain(0x09));
        assert_eq!(key_to_vk(Key::Enter), plain(0x0D));
        assert_eq!(key_to_vk(Key::C), plain(0x43));
        assert_eq!(key_to_vk(Key::Modifier(Modifier::Ctrl)), plain(0xA2));
        assert_eq!(key_to_vk(Key::Modifier(Modifier::Shift)), plain(0xA0));
        assert_eq!(key_to_vk(Key::Modifier(Modifier::Alt)), plain(0xA4));
        assert_eq!(key_to_vk(Key::Modifier(Modifier::Win)), extended(0x5B));
    }

    #[test]
    fn extended_flag_is_set_only_for_extended_keys() {
        for modifier in [
            Modifier::Ctrl,
            Modifier::Shift,
            Modifier::Alt,
            Modifier::Win,
        ] {
            let [left, right] = modifier_variants(modifier);
            assert_ne!(left.vk, right.vk);
            // Win keys are extended; right Ctrl/Alt are; Shift and left Ctrl/Alt are not.
            assert_eq!(left.extended, modifier == Modifier::Win);
            assert_eq!(right.extended, modifier != Modifier::Shift);
        }
    }

    #[test]
    fn held_modifiers_merge_left_and_right() {
        let held = merged_modifiers(|vk| matches!(vk, VK_RCONTROL | VK_LSHIFT | VK_RWIN));
        assert_eq!(
            held,
            Modifiers {
                ctrl: true,
                shift: true,
                alt: false,
                win: true
            }
        );
        assert_eq!(merged_modifiers(nothing_down), Modifiers::default());
        assert!(merged_modifiers(|vk| vk == VK_RMENU).alt);
    }

    #[test]
    fn expand_presses_the_left_key_and_releases_the_left_key_when_none_is_down() {
        let events = [
            m(Modifier::Ctrl, true),
            ev(Key::V, true),
            ev(Key::V, false),
            m(Modifier::Ctrl, false),
        ];
        assert_eq!(
            expand(&events, nothing_down),
            [
                (plain(VK_LCONTROL), true),
                (plain(VK_V), true),
                (plain(VK_V), false),
                (plain(VK_LCONTROL), false),
            ]
        );
    }

    #[test]
    fn expand_releases_the_right_hand_key_the_user_holds() {
        let events = [m(Modifier::Alt, false)];
        assert_eq!(
            expand(&events, |vk| vk == VK_RMENU),
            [(extended(VK_RMENU), false)]
        );
    }

    #[test]
    fn expand_releases_both_variants_when_both_are_down() {
        let events = [m(Modifier::Shift, false)];
        assert_eq!(
            expand(&events, |vk| matches!(vk, VK_LSHIFT | VK_RSHIFT)),
            [(plain(VK_LSHIFT), false), (plain(VK_RSHIFT), false)]
        );
    }

    #[test]
    fn expand_keeps_the_mask_press_before_the_alt_release() {
        let events = [
            ev(Key::Mask, true),
            ev(Key::Mask, false),
            m(Modifier::Alt, false),
        ];
        let out = expand(&events, |vk| vk == VK_LMENU);
        assert_eq!(
            out,
            [
                (plain(VK_MASK), true),
                (plain(VK_MASK), false),
                (plain(VK_LMENU), false)
            ]
        );
    }

    #[test]
    fn right_to_left_keyboards_are_told_by_their_language() {
        // Hebrew, Arabic (Saudi Arabia, Egypt), Persian, Punjabi (Pakistan); the high word is the device.
        for layout in [
            0x040D_040D,
            0x0401_0401,
            0x0C01,
            0xF02A_0429,
            0x0846_0846_usize,
        ] {
            assert!(is_right_to_left_language(layout), "{layout:#x}");
        }
        // English (US, Australia), German, Japanese, Punjabi (India), none.
        for layout in [
            0x0409_0409,
            0x0409_0C09,
            0x0407_0407,
            0x0411_0411,
            0x0446_0446,
            0_usize,
        ] {
            assert!(!is_right_to_left_language(layout), "{layout:#x}");
        }
    }

    #[test]
    fn a_modifier_the_sequence_pressed_is_the_one_it_lets_go_of() {
        // The right Shift of the code's last character is still held when Notepad's code is
        // selected: it is let go of first, and the left one pressed for the selection must not
        // stay down for the user's next letters.
        let held = crate::keys::Modifiers {
            shift: true,
            ..crate::keys::Modifiers::default()
        };
        let erase = crate::keys::Erase::in_app(2, None, Some("notepad.exe"));
        let keys = expand(&crate::keys::unmodified(held, erase.events(false)), |vk| {
            vk == VK_RSHIFT
        });
        assert_eq!(keys[0], (plain(VK_RSHIFT), false));
        assert_eq!(keys[1], (plain(VK_LSHIFT), true));
        assert_eq!(keys[6], (plain(VK_LSHIFT), false));
        assert_eq!(left_down(&keys, keys.len()), []);
    }

    #[test]
    fn left_down_reports_keys_still_pressed_after_a_partial_send() {
        let seq = [
            (plain(VK_LCONTROL), true),
            (plain(VK_V), true),
            (plain(VK_V), false),
            (plain(VK_LCONTROL), false),
        ];
        assert_eq!(left_down(&seq, 0), []);
        assert_eq!(left_down(&seq, 1), [plain(VK_LCONTROL)]);
        assert_eq!(left_down(&seq, 2), [plain(VK_LCONTROL), plain(VK_V)]);
        assert_eq!(left_down(&seq, 3), [plain(VK_LCONTROL)]);
        assert_eq!(left_down(&seq, 4), []);
        assert_eq!(left_down(&seq, 99), []);
    }

    /// Ctrl+V as it goes out, and its releases.
    const PASTE: [(VirtualKey, bool); 4] = [
        (plain(VK_LCONTROL), true),
        (plain(VK_V), true),
        (plain(VK_V), false),
        (plain(VK_LCONTROL), false),
    ];

    /// Sends [`PASTE`] with the user's key at `when`: 0 before the presses, 1 during the hold, 2
    /// while the releases go out, 3 after them. Returns what went out, `None` for the user's key.
    fn typed_on(when: usize) -> Vec<Option<(VirtualKey, bool)>> {
        let chord = HeldChord::new();
        let out = std::cell::RefCell::new(Vec::new());
        let sends = std::cell::Cell::new(0);
        let put = |keys: &[(VirtualKey, bool)]| {
            out.borrow_mut().extend(keys.iter().copied().map(Some));
            keys.len()
        };
        let user = || {
            chord.let_go(put);
            out.borrow_mut().push(None);
        };
        let accepted = chord.send(
            &PASTE,
            |keys| {
                let nth = sends.replace(sends.get() + 1);
                if (nth, when) == (0, 0) || (nth, when) == (1, 2) {
                    user();
                }
                put(keys)
            },
            || {
                if when == 1 {
                    user();
                }
            },
            || unreachable!("nothing refused"),
        );
        assert_eq!(accepted, PASTE.len());
        if when == 3 {
            user();
        }
        out.into_inner()
    }

    #[test]
    fn a_key_of_the_users_is_never_part_of_a_held_chord() {
        for when in 0..4 {
            let out = typed_on(when);
            let at = out.iter().position(Option::is_none).unwrap();
            let before: Vec<_> = out[..at].iter().copied().flatten().collect();
            assert_eq!(left_down(&before, before.len()), [], "{when}: {out:?}");
            let all: Vec<_> = out.iter().copied().flatten().collect();
            assert_eq!(left_down(&all, all.len()), [], "{when}: nothing stays down");
        }
        // Let go of by the hook: not sent a second time.
        assert_eq!(typed_on(1).len(), PASTE.len() + 1);
    }

    #[test]
    fn a_held_chord_is_let_go_of_even_when_windows_refuses_at_first() {
        let chord = HeldChord::new();
        let mut answers = vec![2, 1, 0, 1].into_iter();
        let mut sent = Vec::new();
        let mut pauses = 0;
        let accepted = chord.send(
            &PASTE,
            |keys| {
                let n = answers.next().unwrap();
                sent.extend_from_slice(&keys[..n]);
                n
            },
            // The hook's try fails: the releases stay with the sender.
            || chord.let_go(|_| 0),
            || pauses += 1,
        );
        assert_eq!((accepted, pauses), (4, 2));
        assert_eq!(sent, PASTE);
        chord.let_go(|_| unreachable!("nothing held any more"));

        // Presses refused: the caller lets go of what went down.
        let accepted = chord.send(&PASTE, |_| 1, || unreachable!(), || unreachable!());
        assert_eq!(accepted, 1);
        chord.let_go(|_| unreachable!("nothing held"));
    }

    #[test]
    fn a_held_chord_keeps_back_only_the_releases_at_its_end() {
        let paste = [
            (plain(VK_LMENU), false),
            (plain(VK_LCONTROL), true),
            (plain(VK_V), true),
            (plain(VK_V), false),
            (plain(VK_LCONTROL), false),
        ];
        assert_eq!(up_to_last_press(&paste), 3);
        // The user holds Ctrl already: only the V is sent.
        assert_eq!(up_to_last_press(&paste[2..4]), 1);
        assert_eq!(up_to_last_press(&paste[3..]), 0);
        assert_eq!(up_to_last_press(&[]), 0);
    }

    #[test]
    fn a_chord_acted_once_its_last_plain_key_went_down() {
        let paste = [
            (plain(VK_LMENU), false),
            (plain(VK_LCONTROL), true),
            (plain(VK_V), true),
            (plain(VK_V), false),
            (plain(VK_LCONTROL), false),
        ];
        assert_eq!(
            [0, 2, 3, 5].map(|n| acted(&paste, n)),
            [false, false, true, true]
        );
        // A Backspace before it is not what the use was for.
        let mut erase = vec![(plain(VK_BACK), true), (plain(VK_BACK), false)];
        erase.extend(paste);
        assert_eq!([2, 4, 5].map(|n| acted(&erase, n)), [false, false, true]);
        assert!(!acted(&[(plain(VK_LCONTROL), true)], 1), "modifiers alone");
    }

    fn facts() -> ElementFacts {
        ElementFacts {
            control_type: 50020, // Text
            keyboard_focusable: true,
            enabled: true,
            value_read_only: None,
            has_text_pattern: false,
            password: false,
        }
    }

    #[test]
    fn edit_and_document_controls_accept_text() {
        for control_type in [UIA_EDIT, UIA_DOCUMENT] {
            assert!(accepts_text(ElementFacts {
                control_type,
                ..facts()
            }));
        }
    }

    #[test]
    fn a_terminal_with_only_text_pattern_accepts_text() {
        assert!(accepts_text(ElementFacts {
            has_text_pattern: true,
            ..facts()
        }));
    }

    #[test]
    fn a_plain_focusable_control_does_not() {
        // A button: focusable, no value or text pattern.
        assert!(!accepts_text(ElementFacts {
            control_type: 50000,
            ..facts()
        }));
    }

    #[test]
    fn value_pattern_decides_by_read_only() {
        assert!(accepts_text(ElementFacts {
            value_read_only: Some(false),
            ..facts()
        }));
        // Read-only wins even for an Edit control with text pattern.
        assert!(!accepts_text(ElementFacts {
            control_type: UIA_EDIT,
            has_text_pattern: true,
            value_read_only: Some(true),
            ..facts()
        }));
    }

    #[test]
    fn unfocusable_or_disabled_elements_never_accept() {
        let editable = ElementFacts {
            control_type: UIA_EDIT,
            ..facts()
        };
        assert!(accepts_text(editable));
        assert!(!accepts_text(ElementFacts {
            keyboard_focusable: false,
            ..editable
        }));
        assert!(!accepts_text(ElementFacts {
            enabled: false,
            ..editable
        }));
    }

    #[test]
    fn integrity_gate_blocks_higher_and_unreadable() {
        assert!(can_inject(Some(0x2000), Some(0x2000)));
        assert!(can_inject(Some(0x3000), Some(0x2000)));
        assert!(!can_inject(Some(0x2000), Some(0x3000)));
        assert!(!can_inject(Some(0x2000), None));
        assert!(!can_inject(None, Some(0x1000)));
    }

    #[test]
    fn exe_file_name_takes_the_last_component() {
        assert_eq!(
            exe_file_name(r"C:\Windows\System32\notepad.exe"),
            Some("notepad.exe")
        );
        assert_eq!(exe_file_name("/usr/bin/x.exe"), Some("x.exe"));
        assert_eq!(exe_file_name("plain.exe"), Some("plain.exe"));
        assert_eq!(exe_file_name(r"C:\dir\"), None);
        assert_eq!(exe_file_name(""), None);
    }

    #[test]
    fn shell_classes_are_not_targets() {
        for class in [
            "Shell_TrayWnd",
            "shell_secondarytraywnd",
            "Progman",
            "WorkerW",
            "NotifyIconOverflowWindow",
            "TopLevelWindowForOverflowXamlIsland",
        ] {
            assert!(is_shell_surface_class(class), "{class}");
        }
        for class in [
            "Notepad",
            "CASCADIA_HOSTING_WINDOW_CLASS",
            "Chrome_WidgetWin_1",
            "",
        ] {
            assert!(!is_shell_surface_class(class), "{class}");
        }
    }

    #[test]
    fn a_window_is_full_screen_when_it_covers_its_monitor_and_has_no_frame() {
        const POPUP: u32 = 0x8000_0000 | 0x1000_0000;
        const OVERLAPPED_FRAME: u32 = 0x00C0_0000 | 0x0004_0000 | 0x1000_0000;
        let monitor = (1920, 0, 4480, 1440);
        // A game or a video: a borderless window over the whole monitor.
        assert!(is_fullscreen_window(monitor, monitor, POPUP, 0));
        // One that spans more than the monitor still covers it.
        assert!(is_fullscreen_window((0, 0, 4480, 1440), monitor, POPUP, 0));
        // Maximised where the taskbar hides: as large (and a frame larger), but framed.
        assert!(!is_fullscreen_window(
            (1912, -8, 4488, 1448),
            monitor,
            OVERLAPPED_FRAME,
            0x0000_0100
        ));
        // Borderless but smaller, or on the monitor beside this one.
        assert!(!is_fullscreen_window(
            (1920, 0, 4480, 1400),
            monitor,
            POPUP,
            0
        ));
        assert!(!is_fullscreen_window((0, 0, 1920, 1080), monitor, POPUP, 0));
        // A tool window (an overlay, a widget bar) is not an app in front.
        assert!(!is_fullscreen_window(monitor, monitor, POPUP, 0x0000_0080));
    }

    #[test]
    fn the_alt_tab_switcher_is_not_a_target() {
        for class in [
            "MultitaskingViewFrame",
            "multitaskingviewframe",
            "XamlExplorerHostIslandWindow",
            "TaskSwitcherWnd",
            "TaskSwitcherOverlayWnd",
            "ForegroundStaging",
        ] {
            assert!(is_task_switcher_class(class), "{class}");
        }
        for class in ["Notepad", "Shell_TrayWnd", "Chrome_WidgetWin_1", ""] {
            assert!(!is_task_switcher_class(class), "{class}");
        }
    }

    #[test]
    fn a_target_behind_one_of_our_windows_answers_with_what_it_had_in_front() {
        const NOTEPAD: isize = 0x10;
        const PANEL: isize = 0x30;
        const MAIN: isize = 0x31;
        let mut memory = TargetMemory::default();
        // Notepad in front with the caret in its text: probed, and kept.
        assert_eq!(memory.recall(NOTEPAD, NOTEPAD), None, "in front: probe it");
        memory.keep(NOTEPAD, NOTEPAD, &"caret");
        // The Panel takes the keyboard for its search box: Notepad has no focus to read now.
        assert_eq!(memory.recall(NOTEPAD, PANEL), Some("caret"));
        // A probe made anyway (it finds nothing) must not replace the answer.
        memory.keep(NOTEPAD, PANEL, &"nothing");
        assert_eq!(memory.recall(NOTEPAD, MAIN), Some("caret"));
        // Back in front (after a paste): read afresh, every time.
        assert_eq!(memory.recall(NOTEPAD, NOTEPAD), None);
        memory.keep(NOTEPAD, NOTEPAD, &"nothing");
        assert_eq!(memory.recall(NOTEPAD, PANEL), Some("nothing"));
    }

    #[test]
    fn the_remembered_answer_is_for_one_window_only() {
        const NOTEPAD: isize = 0x10;
        const CODE: isize = 0x11;
        const PANEL: isize = 0x30;
        let mut memory = TargetMemory::default();
        assert_eq!(memory.recall(NOTEPAD, PANEL), None, "never seen in front");
        memory.keep(NOTEPAD, NOTEPAD, &"caret");
        assert_eq!(memory.recall(CODE, PANEL), None, "another window: probe it");
        memory.keep(CODE, CODE, &"control");
        assert_eq!(memory.recall(NOTEPAD, PANEL), None, "the Target moved on");
        assert_eq!(memory.recall(CODE, PANEL), Some("control"));
    }

    #[test]
    fn alt_tabbing_to_the_panel_keeps_the_app_the_user_came_from_as_the_target() {
        use ForegroundKind::{Foreign, Own, Shell, Switcher};
        const OUTLOOK: isize = 0x10;
        const SWITCHER: isize = 0x20;
        const PANEL: isize = 0x30;
        const BROWSER: isize = 0x40;
        // Outlook in front; Alt+Tab opens the switcher (a foreground window of Explorer's),
        // then the Panel is picked: Outlook stays the Target the whole way.
        let mut target = next_target(0, OUTLOOK, Foreign);
        assert_eq!(target, OUTLOOK);
        target = next_target(target, SWITCHER, Switcher);
        assert_eq!(target, OUTLOOK, "the switcher is no Target");
        target = next_target(target, PANEL, Own);
        assert_eq!(target, OUTLOOK, "the Panel is no Target");
        // Alt+Tab on to another app: that one is the Target now.
        target = next_target(target, SWITCHER, Switcher);
        target = next_target(target, BROWSER, Foreign);
        assert_eq!(target, BROWSER);
        // A click on the desktop or taskbar means there is none.
        assert_eq!(next_target(target, 0x50, Shell), 0);
    }

    #[test]
    fn raising_the_panel_goes_through_the_topmost_band_unless_it_is_pinned_there() {
        assert_eq!(raise_steps(false), [ZStep::Topmost, ZStep::NotTopmost]);
        assert_eq!(
            raise_steps(true),
            [ZStep::Topmost],
            "a pinned Panel stays on top"
        );
    }

    #[test]
    fn activating_a_window_restores_it_first_and_falls_back_to_raise_and_flash() {
        assert_eq!(
            activate_steps(true),
            [ActivateStep::Restore, ActivateStep::Foreground]
        );
        assert_eq!(activate_steps(false), [ActivateStep::Foreground]);
        assert_eq!(
            activate_fallback(),
            [ActivateStep::Raise, ActivateStep::Flash]
        );
    }

    #[test]
    fn panel_style_is_noactivate_toolwindow_and_not_appwindow() {
        let style = panel_ex_style(WS_EX_APPWINDOW | 0x1, false);
        assert_ne!(style & WS_EX_NOACTIVATE, 0);
        assert_ne!(style & WS_EX_TOOLWINDOW, 0);
        assert_eq!(style & WS_EX_APPWINDOW, 0);
        assert_eq!(style & 0x1, 0x1, "other bits are kept");
        assert_eq!(panel_ex_style(style, false), style, "idempotent");
    }

    #[test]
    fn panel_style_with_taskbar_has_appwindow_and_no_toolwindow() {
        let style = panel_ex_style(WS_EX_TOOLWINDOW | 0x1, true);
        assert_ne!(
            style & WS_EX_NOACTIVATE,
            0,
            "a click still never activates it"
        );
        assert_ne!(style & WS_EX_APPWINDOW, 0);
        assert_eq!(style & WS_EX_TOOLWINDOW, 0);
        assert_eq!(style & 0x1, 0x1, "other bits are kept");
        assert_eq!(panel_ex_style(style, true), style, "idempotent");
        // Turning it off again gives the tool window back.
        assert_eq!(
            panel_ex_style(style, false) & (WS_EX_TOOLWINDOW | WS_EX_APPWINDOW),
            WS_EX_TOOLWINDOW
        );
    }

    #[test]
    fn an_erase_after_the_frame_of_the_same_paint_keeps_the_frame() {
        let mut gate = EraseGate::default();
        gate.paint_begin(7);
        assert!(!gate.keep_frame(7), "no frame yet: the brush fills");
        gate.frame_presented(7);
        assert!(
            gate.keep_frame(7),
            "the frame is up: the brush would paint over it"
        );
        gate.paint_end(7);
        assert!(
            !gate.keep_frame(7),
            "outside a paint the erase runs as usual"
        );
    }

    #[test]
    fn a_paint_without_a_frame_still_erases() {
        // winit buffered the paint (busy callback): no frame, so the brush is better than stale pixels.
        let mut gate = EraseGate::default();
        gate.paint_begin(7);
        gate.paint_end(7);
        gate.paint_begin(7);
        assert!(!gate.keep_frame(7));
    }

    #[test]
    fn a_frame_for_one_window_does_not_skip_another_windows_erase() {
        let mut gate = EraseGate::default();
        gate.frame_presented(9);
        gate.paint_begin(7);
        gate.frame_presented(9);
        assert!(!gate.keep_frame(7));
        assert!(!gate.keep_frame(9), "9 is not painting");
        gate.paint_begin(9);
        gate.frame_presented(9);
        assert!(gate.keep_frame(9));
        assert!(!gate.keep_frame(7));
        gate.paint_end(9);
        gate.paint_end(7);
        assert_eq!(gate.painting, []);
    }

    #[test]
    fn a_window_is_guarded_once_until_it_is_forgotten() {
        let mut gate = EraseGate::default();
        assert!(gate.needs_guard(7));
        assert!(!gate.needs_guard(7), "every later frame: no second install");
        assert!(gate.needs_guard(9), "another window");
        gate.paint_begin(7);
        gate.forget(7);
        assert!(!gate.keep_frame(7), "a destroyed window's paint is dropped");
        assert!(gate.needs_guard(7), "a reused handle is a new window");
        assert!(!gate.needs_guard(9));
    }

    #[test]
    fn the_exceptions_that_end_a_program_have_names() {
        assert_eq!(exception_name(0xC000_0005), "access violation");
        assert_eq!(exception_name(0xC000_00FD), "stack overflow");
        assert_eq!(
            exception_name(0xC000_0409),
            "fast fail (stack buffer overrun or abort)"
        );
        assert_eq!(exception_name(0x1234), "unknown exception");
    }
}

#[cfg(test)]
mod second_launch_tests {
    use super::*;

    #[test]
    fn a_save_hands_over_and_leaves_but_every_other_request_waits_for_the_answer() {
        use crate::handover::{Request, SaveBatch, SaveMode};
        let save = Request::Save(
            SaveBatch::from_arguments(SaveMode::Files, &[r"C:\a.txt"]).expect("a batch"),
        );
        assert!(!waits_for_ack(&save));
        assert!(waits_for_ack(&Request::Show));
        assert!(waits_for_ack(&Request::OpenFile(r"C:\a.snipdeck".into())));
    }

    #[test]
    fn an_ack_ends_the_hand_over() {
        assert_eq!(after_handover(0, WaitEvent::Acked), HandoverNext::Done);
        assert_eq!(after_handover(2, WaitEvent::Acked), HandoverNext::Done);
    }

    #[test]
    fn a_first_instance_that_exits_is_retried_a_few_times_then_reported() {
        for attempt in 0..MAX_HANDOVER_ATTEMPTS - 1 {
            assert_eq!(
                after_handover(attempt, WaitEvent::FirstExited),
                HandoverNext::Retry
            );
        }
        assert_eq!(
            after_handover(MAX_HANDOVER_ATTEMPTS - 1, WaitEvent::FirstExited),
            HandoverNext::Unresponsive
        );
    }

    #[test]
    fn a_silent_or_unreachable_first_instance_is_reported_at_once() {
        for event in [WaitEvent::TimedOut, WaitEvent::NotReached] {
            assert_eq!(after_handover(0, event), HandoverNext::Unresponsive);
        }
    }

    #[test]
    fn the_lock_wait_outlasts_one_other_hand_over() {
        const { assert!(LOCK_TIMEOUT_MS > ACK_TIMEOUT_MS) };
    }

    #[test]
    fn only_a_real_session_end_flushes() {
        assert_eq!(session_end(WM_QUERYENDSESSION, 0), Some(SessionEnd::Agree));
        assert_eq!(
            session_end(WM_QUERYENDSESSION, 1),
            Some(SessionEnd::Agree),
            "the query's wParam is a flag word, never a verdict"
        );
        assert_eq!(session_end(WM_ENDSESSION, 1), Some(SessionEnd::FlushNow));
        assert_eq!(session_end(WM_ENDSESSION, 0), Some(SessionEnd::Cancelled));
        assert_eq!(
            session_end(0x0010, 1),
            None,
            "WM_CLOSE is not a session end"
        );
        assert_eq!(session_end(0x0002, 1), None);
    }

    #[test]
    fn the_message_numbers_are_windows_own() {
        assert_eq!(WM_QUERYENDSESSION, 0x11);
        assert_eq!(WM_ENDSESSION, 0x16);
    }
}
