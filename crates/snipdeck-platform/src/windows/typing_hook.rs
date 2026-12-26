//! `TypingHook`: a low-level keyboard hook (`WH_KEYBOARD_LL`) for typed-trigger expansion.
//!
//! The hook is installed only while the feature is on, on its own thread with its own message
//! loop, so a slow callback can never delay the hotkey thread ([`super::hotkey`]). The callback
//! does the minimum: skip injected input (our own Backspaces and paste must not feed the
//! matcher), translate the key with `ToUnicodeEx` on the foreground layout with flag `0x4` (the
//! keyboard state, dead keys included, is left untouched), classify it
//! ([`crate::typing::classify`]) and post the [`TypedEvent`] to a channel. Windows removes hooks
//! that take too long, so nothing else happens there: no matching, no UI Automation, no lock held
//! for longer than a copy. Only while a paste chord of ours is held down, the callback first lets
//! go of it ([`super::keyboard`]): the user's key must not become `Ctrl` and that key.
//!
//! Windows also removes a hook that was called while the thread could not run (a wake from sleep,
//! heavy paging), and does not say so (Microsoft Learn, `LowLevelKeyboardProc`). So a slow timer
//! on the hook thread compares the session's last input with what the hooks saw
//! ([`crate::typing::HookHealth`]) and puts them back, and [`TypingHook::rearm`] does so after a
//! wake or an unlock. The same steps read Caps Lock again.
//!
//! A change of foreground window posts a [`TypedEvent::Reset`] first. A second hook
//! (`WH_MOUSE_LL`) posts one on any mouse button press and clears the hint's `Tab` flag.
//!
//! Typed characters pass through the channel and are never logged or printed ([`TypedEvent`]'s
//! `Debug` hides them). `stop` (or drop) unhooks and joins the thread.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::thread::JoinHandle;
use std::time::Duration;

use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, GetLastInputInfo, LASTINPUTINFO, ToUnicodeEx,
    VK_CAPITAL, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, HHOOK,
    KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetTimer,
    SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_APP, WM_KEYDOWN,
    WM_KEYUP, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_MOUSEMOVE, WM_QUIT, WM_RBUTTONDOWN, WM_SYSKEYDOWN,
    WM_SYSKEYUP, WM_TIMER, WM_USER, WM_XBUTTONDOWN,
};

use crate::error::Error;
use crate::typing::{self, Classifier, HookHealth, Stroke, Translation, TypedEvent};
use zeroize::Zeroize;

// The portable table uses plain numbers; make sure they are Windows' numbers.
const _: () = {
    assert!(typing::VK_SHIFT == VK_SHIFT.0);
    assert!(typing::VK_CONTROL == VK_CONTROL.0);
    assert!(typing::VK_MENU == VK_MENU.0);
    assert!(typing::VK_CAPITAL == VK_CAPITAL.0);
};

/// `ToUnicodeEx` flag: do not change the keyboard state (dead keys stay pending). Windows 10 1607+.
const KEEP_KEYBOARD_STATE: u32 = 0x4;
/// Events the channel holds before the hook starts dropping (and resetting the matcher).
const CHANNEL_SLOTS: usize = 256;
const STOP_RETRY: Duration = Duration::from_millis(10);
/// How often the hook thread checks that its hooks still get input.
const HEALTH_CHECK_MS: u32 = 10_000;
/// Thread message: put the hooks back and read Caps Lock again.
const WM_REARM: u32 = WM_APP;
/// Thread message: read Caps Lock again.
const WM_READ_CAPS: u32 = WM_APP + 1;
/// Thread message: Caps Lock was read (`wParam` the reading's number, `lParam` 1 for on).
const WM_CAPS_READ: u32 = WM_APP + 2;

/// What the hook thread keeps between callbacks (the callback has no user-data pointer).
struct Hooked {
    events: SyncSender<TypedEvent>,
    /// Events handed to the channel so far (raised before the send, so a key pressed a moment ago
    /// already counts).
    sent: Arc<AtomicU64>,
    /// Events counted in `sent` that could not be sent (the consumer is behind). The key still
    /// happened, so the count stays raised; the consumer takes these in at the next reset.
    lost: Arc<AtomicU64>,
    /// The number of the suggestion hint that is up, 0 for none: a plain `Tab` is taken while it
    /// is set. Only the UI thread sets it, after the hint is really on screen; whoever takes the
    /// hint down clears it (compare-exchange on the number), and the hook clears it in the same
    /// step that takes the `Tab` or sees a mouse click.
    tab: Arc<AtomicU64>,
    foreground: isize,
    classifier: Classifier,
    health: HookHealth,
    thread_id: u32,
    /// An event was dropped because the consumer is behind: send a Reset before the next one.
    dropped: bool,
}

thread_local! {
    static HOOKED: RefCell<Option<Hooked>> = const { RefCell::new(None) };
}

/// A running hook. Dropping it stops it.
#[derive(Debug)]
pub struct TypingHook {
    wake: SyncSender<TypedEvent>,
    sent: Arc<AtomicU64>,
    lost: Arc<AtomicU64>,
    tab: Arc<AtomicU64>,
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl TypingHook {
    /// Installs the hook on a new thread. The receiver gets every [`TypedEvent`] in order.
    ///
    /// # Errors
    ///
    /// [`Error::Os`] if the hook could not be installed, [`Error::Unavailable`] if the thread
    /// could not start.
    pub fn start() -> Result<(Self, Receiver<TypedEvent>), Error> {
        let (events, receiver) = mpsc::sync_channel(CHANNEL_SLOTS);
        let wake = events.clone();
        let (ready_tx, ready) = mpsc::channel();
        let sent = Arc::new(AtomicU64::new(0));
        let hook_sent = Arc::clone(&sent);
        let lost = Arc::new(AtomicU64::new(0));
        let hook_lost = Arc::clone(&lost);
        let tab = Arc::new(AtomicU64::new(0));
        let hook_tab = Arc::clone(&tab);
        let thread = std::thread::Builder::new()
            .name("snipdeck-typing-hook".into())
            .spawn(move || run(events, (hook_sent, hook_lost), hook_tab, &ready_tx))
            .map_err(|_| Error::Unavailable("could not start the typing hook thread"))?;
        match ready.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(thread_id)) => Ok((
                Self {
                    wake,
                    sent,
                    lost,
                    tab,
                    thread_id,
                    thread: Some(thread),
                },
                receiver,
            )),
            Ok(Err(error)) => {
                let _ = thread.join();
                Err(error)
            }
            Err(_) => Err(Error::Unavailable("the typing hook thread did not start")),
        }
    }

    /// How many events the hook has handed to the channel. A consumer that has read exactly this
    /// many knows no key has been pressed since: it uses that to drop an expansion when the user
    /// kept typing.
    #[must_use]
    pub fn sent(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.sent)
    }

    /// Events counted in [`sent`](Self::sent) that never reached the channel.
    #[must_use]
    pub fn lost(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.lost)
    }

    /// A sender for [`TypedEvent::Wake`]: wakes the consumer so it reads what the app queued for it.
    /// The consumer ends when the hook is stopped AND every clone is dropped.
    #[must_use]
    pub fn waker(&self) -> SyncSender<TypedEvent> {
        self.wake.clone()
    }

    /// The flag that tells the hook a suggestion hint is up: the hint's number, 0 for none. While
    /// it is set, a plain `Tab` is swallowed (the flag goes back to 0 in the same step) and
    /// reported as [`TypedEvent::Tab`] (with the hint's number); every other key passes through as before. A mouse
    /// click also clears it and resets the typed context.
    #[must_use]
    pub fn tab_flag(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.tab)
    }

    /// Puts the hooks back and reads Caps Lock again (after a wake or an unlock: Windows may have
    /// removed the hooks, and keys pressed on the lock screen never reach them). What was typed
    /// before is forgotten. Returns at once; the hook thread does the work.
    pub fn rearm(&self) {
        // SAFETY: plain thread-message post; no pointers. It fails only when the thread is gone.
        let _ = unsafe { PostThreadMessageW(self.thread_id, WM_REARM, WPARAM(0), LPARAM(0)) };
    }

    /// Unhooks and joins the thread.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        // The queue exists before `start` returns, so the post only fails if the thread is gone.
        // Never detach with the hook installed: retry until it is posted or the thread ended.
        loop {
            // SAFETY: plain thread-message post; no pointers.
            let posted =
                unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) }
                    .is_ok();
            if posted || thread.is_finished() {
                break;
            }
            std::thread::sleep(STOP_RETRY);
        }
        let _ = thread.join();
    }
}

impl Drop for TypingHook {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn run(
    events: SyncSender<TypedEvent>,
    (sent, lost): (Arc<AtomicU64>, Arc<AtomicU64>),
    tab: Arc<AtomicU64>,
    ready: &Sender<Result<u32, Error>>,
) {
    let mut msg = MSG::default();
    // SAFETY: `msg` is a valid out-pointer; peeking a message nobody posts creates the queue so
    // `PostThreadMessageW` from `stop` cannot fail with "no queue".
    let _ = unsafe { PeekMessageW(&raw mut msg, None, WM_USER, WM_USER, PM_NOREMOVE) };
    // SAFETY: no preconditions.
    let thread_id = unsafe { GetCurrentThreadId() };
    HOOKED.with(|state| {
        *state.borrow_mut() = Some(Hooked {
            events,
            sent,
            lost,
            tab,
            foreground: 0,
            classifier: Classifier::new(),
            // SAFETY: no preconditions.
            health: HookHealth::new(unsafe { GetTickCount() }),
            thread_id,
            dropped: false,
        });
    });
    let (mut hook, mut mouse) = match install() {
        Ok(hooks) => hooks,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    if ready.send(Ok(thread_id)).is_err() {
        unhook(hook, mouse);
        return;
    }
    read_caps();
    // SAFETY: no window and no callback: the timer posts `WM_TIMER` to this thread's queue and
    // ends with the thread. Without it the hooks are still put back by `rearm`.
    let _ = unsafe { SetTimer(None, 0, HEALTH_CHECK_MS, None) };
    loop {
        // SAFETY: valid out-pointer; the low-level hook is called from inside this call.
        let got = unsafe { GetMessageW(&raw mut msg, None, 0, 0) };
        if got.0 <= 0 {
            break;
        }
        match msg.message {
            WM_READ_CAPS => read_caps(),
            WM_CAPS_READ => caps_read(msg.wParam, msg.lParam),
            WM_REARM => put_back(&mut hook, &mut mouse),
            WM_TIMER if input_missed() => put_back(&mut hook, &mut mouse),
            _ => {}
        }
    }
    unhook(hook, mouse);
    HOOKED.with(|state| *state.borrow_mut() = None);
}

/// Whether the session had input that the hooks did not see.
fn input_missed() -> bool {
    let mut last = LASTINPUTINFO {
        cbSize: u32::try_from(size_of::<LASTINPUTINFO>()).unwrap_or(0),
        dwTime: 0,
    };
    // SAFETY: `last` is a live struct with its size set.
    if !unsafe { GetLastInputInfo(&raw mut last) }.as_bool() {
        return false;
    }
    // SAFETY: no preconditions.
    let now = unsafe { GetTickCount() };
    HOOKED.with(|state| {
        state
            .borrow_mut()
            .as_mut()
            .is_some_and(|h| h.health.missed(now, last.dwTime))
    })
}

/// Installs fresh hooks and then removes the old ones (Windows may have removed them already,
/// then the call just fails). When the new ones cannot be installed the old ones stay.
fn put_back(hook: &mut HHOOK, mouse: &mut Option<HHOOK>) {
    let Ok((new_hook, new_mouse)) = install() else {
        return;
    };
    unhook(
        std::mem::replace(hook, new_hook),
        std::mem::replace(mouse, new_mouse),
    );
    // Keys may have gone by unseen: what was typed before them no longer counts.
    HOOKED.with(|state| {
        if let Some(hooked) = state.borrow_mut().as_mut() {
            hooked.tab.store(0, Ordering::SeqCst);
            hooked.post(TypedEvent::Reset);
        }
    });
    read_caps();
}

/// Has the system's Caps Lock state read; the answer comes as `WM_CAPS_READ`. `GetKeyState`
/// answers from what the calling thread has read of its own message queue, and the hook thread
/// gets no key messages: a thread that never asked before starts from the state of now. It is not
/// waited for: a thread can be slow to start (another one is loading a library), and until this
/// one is back in its message loop every key of the session waits.
fn read_caps() {
    let asked = HOOKED.with(|state| {
        let mut hooked = state.borrow_mut();
        let hooked = hooked.as_mut()?;
        Some((hooked.thread_id, hooked.classifier.reading_caps()))
    });
    let Some((thread_id, reading)) = asked else {
        return;
    };
    let _ = std::thread::Builder::new()
        .name("snipdeck-caps".into())
        .spawn(move || {
            // SAFETY: no preconditions; bit 0 is the toggle state.
            let on = unsafe { GetKeyState(i32::from(VK_CAPITAL.0)) } & 1 != 0;
            let (reading, on) = (WPARAM(reading as usize), LPARAM(isize::from(on)));
            // SAFETY: plain thread-message post; no pointers. It fails if the thread is gone.
            let _ = unsafe { PostThreadMessageW(thread_id, WM_CAPS_READ, reading, on) };
        });
}

/// Corrects the counted Caps Lock state from the answer to [`read_caps`].
fn caps_read(reading: WPARAM, on: LPARAM) {
    HOOKED.with(|state| {
        if let (Some(hooked), Ok(reading)) = (state.borrow_mut().as_mut(), u32::try_from(reading.0))
        {
            hooked.classifier.caps_read(reading, on.0 != 0);
        }
    });
}

impl Hooked {
    /// Counts `event` and hands it to the channel; `false` when the consumer is behind.
    fn post(&mut self, event: TypedEvent) -> bool {
        self.sent.fetch_add(1, Ordering::SeqCst);
        self.dropped = self.events.try_send(event).is_err();
        if self.dropped {
            self.lost.fetch_add(1, Ordering::SeqCst);
        }
        !self.dropped
    }

    /// A hook was called.
    fn saw_input(&mut self) {
        // SAFETY: no preconditions.
        if self.health.saw(unsafe { GetTickCount() }) {
            self.ask_caps();
        }
    }

    /// Has the thread's own loop read Caps Lock again: too slow for a hook callback.
    fn ask_caps(&self) {
        // SAFETY: plain thread-message post to this thread; no pointers.
        let _ = unsafe { PostThreadMessageW(self.thread_id, WM_READ_CAPS, WPARAM(0), LPARAM(0)) };
    }
}

/// The foreground window's handle as a number (0 for none): lets a consumer tell that the
/// window it saw earlier is still the one in front.
#[must_use]
pub fn foreground_window() -> isize {
    // SAFETY: no preconditions.
    unsafe { GetForegroundWindow() }.0 as isize
}

fn unhook(keyboard: HHOOK, mouse: Option<HHOOK>) {
    // SAFETY: both handles were returned by `SetWindowsHookExW` on this thread.
    let _ = unsafe { UnhookWindowsHookEx(keyboard) };
    if let Some(mouse) = mouse {
        // SAFETY: as above.
        let _ = unsafe { UnhookWindowsHookEx(mouse) };
    }
}

/// Installs the keyboard hook and, best effort, a mouse hook: a click may move the focus into
/// another field of the same window, which no keyboard event shows. Without it the hint still
/// goes after a few idle seconds and the password check runs again at the `Tab`.
fn install() -> Result<(HHOOK, Option<HHOOK>), Error> {
    // SAFETY: no preconditions.
    let module = unsafe { GetModuleHandleW(None) }
        .map_err(|error| Error::from_windows("GetModuleHandleW", &error))?;
    // SAFETY: `keyboard_proc` has the `HOOKPROC` signature and lives for the whole program; a
    // low-level hook needs a module handle but no DLL.
    let keyboard = unsafe {
        SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(keyboard_proc),
            Some(HINSTANCE(module.0)),
            0,
        )
    }
    .map_err(|error| Error::from_windows("SetWindowsHookExW", &error))?;
    // SAFETY: as above, with `mouse_proc`.
    let mouse =
        unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), Some(HINSTANCE(module.0)), 0) }
            .ok();
    Ok((keyboard, mouse))
}

/// A mouse button went down: the focus may now be somewhere else in the same window. The hint
/// is taken down (the flag first, synchronously) and the typed context is forgotten.
unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // A panic must not unwind across the FFI boundary.
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let down = matches!(
            u32::try_from(wparam.0),
            Ok(WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN)
        );
        if code >= 0 {
            // A click or a turn of the wheel: with our Ctrl it would be something else.
            if u32::try_from(wparam.0) != Ok(WM_MOUSEMOVE) {
                super::keyboard::let_go_of_held_chord();
            }
            HOOKED.with(|state| {
                if let Some(hooked) = state.borrow_mut().as_mut() {
                    hooked.saw_input();
                    if down {
                        hooked.tab.store(0, Ordering::SeqCst);
                        hooked.post(TypedEvent::Reset);
                    }
                }
            });
        }
    }));
    // SAFETY: passes the unchanged arguments on; the hook handle argument is ignored by Windows.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // A panic must not unwind across the FFI boundary; the event is simply lost.
    let swallowed = catch_unwind(AssertUnwindSafe(|| {
        if code < 0 {
            return false;
        }
        // SAFETY: for a `WH_KEYBOARD_LL` call with `code >= 0`, `lparam` points to a
        // `KBDLLHOOKSTRUCT` that is valid for the duration of the call.
        let info = unsafe { *(lparam.0 as *const KBDLLHOOKSTRUCT) };
        match u32::try_from(wparam.0) {
            Ok(WM_KEYDOWN | WM_SYSKEYDOWN) => return handle(&info),
            Ok(WM_KEYUP | WM_SYSKEYUP) => key_up(&info),
            _ => {}
        }
        false
    }))
    .unwrap_or(false);
    if swallowed {
        // The hint's Tab: the app does not get it (a non-zero result ends the hook chain).
        return LRESULT(1);
    }
    // SAFETY: passes the unchanged arguments on; the hook handle argument is ignored by Windows.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Whether `info` is one of our own injected keys: other apps' injected keys count as typing.
fn is_own(info: &KBDLLHOOKSTRUCT) -> bool {
    info.flags.0 & LLKHF_INJECTED.0 != 0 && info.dwExtraInfo == crate::win_logic::OWN_INPUT_TAG
}

/// Takes one key release.
fn key_up(info: &KBDLLHOOKSTRUCT) {
    HOOKED.with(|state| {
        if let Some(hooked) = state.borrow_mut().as_mut() {
            hooked.saw_input();
            let vk = u16::try_from(info.vkCode).unwrap_or(0);
            if !is_own(info) && hooked.classifier.key_up(vk) {
                hooked.ask_caps();
            }
        }
    });
}

/// Takes one key press; returns whether the key must not reach the app (the hint's `Tab`).
fn handle(info: &KBDLLHOOKSTRUCT) -> bool {
    let caps = HOOKED.with(|state| {
        state.borrow_mut().as_mut().is_some_and(|h| {
            h.saw_input();
            h.classifier.caps()
        })
    });
    if is_own(info) {
        return false;
    }
    // Before the modifiers are read: our Ctrl is not the user's.
    super::keyboard::let_go_of_held_chord();
    // SAFETY: no preconditions.
    let foreground = unsafe { GetForegroundWindow() };
    let stroke = stroke_of(info, foreground, caps);
    let plain_tab = typing::is_plain_tab(stroke) && !async_down(VK_SHIFT.0);
    HOOKED.with(|state| {
        let mut guard = state.borrow_mut();
        let Some(hooked) = guard.as_mut() else {
            return false;
        };
        // One step decides: the flag is read and cleared together, so a hint that comes down
        // meanwhile cannot leave a swallow behind.
        let live = if plain_tab && !hooked.dropped && hooked.foreground == foreground.0 as isize {
            hooked.tab.swap(0, Ordering::SeqCst)
        } else {
            0
        };
        if live != 0 {
            // When the worker is behind the Tab goes on to the app, which makes anything pending
            // stale, so the count stays raised and the worker takes it in at the reset.
            if hooked.post(TypedEvent::Tab(live, foreground.0 as isize)) {
                return true;
            }
        }
        let mut pending = [None, None, None];
        if hooked.dropped {
            pending[0] = Some(TypedEvent::Reset);
        }
        if hooked.foreground != foreground.0 as isize {
            if hooked.foreground != 0 {
                pending[1] = Some(TypedEvent::Reset);
            }
            // The user may come from a window whose keys the hook does not get.
            hooked.ask_caps();
            hooked.foreground = foreground.0 as isize;
        }
        pending[2] = hooked.classifier.classify(stroke);
        for event in pending.into_iter().flatten() {
            if !hooked.post(event) {
                break;
            }
        }
        false
    })
}

fn async_down(vk: u16) -> bool {
    // SAFETY: `GetAsyncKeyState` takes a plain integer and has no preconditions.
    (unsafe { GetAsyncKeyState(i32::from(vk)) }) < 0
}

fn stroke_of(
    info: &KBDLLHOOKSTRUCT,
    foreground: windows::Win32::Foundation::HWND,
    caps: bool,
) -> Stroke {
    let vk = u16::try_from(info.vkCode).unwrap_or(0);
    let shift = async_down(VK_SHIFT.0);
    let ctrl = async_down(VK_CONTROL.0);
    let alt = async_down(VK_MENU.0);
    let win = async_down(typing::VK_LWIN) || async_down(typing::VK_RWIN);
    // The thread's keyboard state is not maintained for a low-level hook: build it.
    let mut state = [0u8; 256];
    if shift {
        state[usize::from(VK_SHIFT.0)] = 0x80;
    }
    if ctrl {
        state[usize::from(VK_CONTROL.0)] = 0x80;
    }
    if alt {
        state[usize::from(VK_MENU.0)] = 0x80;
    }
    // Counted by the classifier from the presses the hook sees: the hook thread has no message
    // queue of its own, so the system's toggle state read here can be stale.
    if caps {
        state[usize::from(VK_CAPITAL.0)] = 0x01;
    }
    // Only a key that may type text is translated; the rest are classified by `vk` alone.
    let text = if vk == 0 || (ctrl != alt) || win {
        Translation::Nothing
    } else {
        translate(info, &state, foreground)
    };
    Stroke {
        vk,
        ctrl,
        alt,
        win,
        text,
    }
}

fn translate(
    info: &KBDLLHOOKSTRUCT,
    state: &[u8; 256],
    foreground: windows::Win32::Foundation::HWND,
) -> Translation {
    // SAFETY: a null or dead window gives thread 0, which selects the hook thread's own layout
    // (a fallback: it may differ from the user's).
    let thread = unsafe { GetWindowThreadProcessId(foreground, None) };
    // SAFETY: no preconditions.
    let layout = unsafe { GetKeyboardLayout(thread) };
    // Typed text: wiped after use.
    let mut out = [0u16; 8];
    // SAFETY: `state` is the 256-byte array the call requires and `out` is a live buffer.
    let written = unsafe {
        ToUnicodeEx(
            info.vkCode,
            info.scanCode,
            state,
            &mut out,
            KEEP_KEYBOARD_STATE,
            Some(layout),
        )
    };
    let translation = match written {
        n if n < 0 => Translation::Dead(
            char::decode_utf16(out[..1].iter().copied())
                .next()
                .and_then(Result::ok),
        ),
        0 => Translation::Nothing,
        n => {
            let units = &out[..usize::try_from(n).unwrap_or(0).min(out.len())];
            let mut chars = char::decode_utf16(units.iter().copied());
            match (chars.next(), chars.next()) {
                (Some(Ok(c)), None) => Translation::Text(c),
                _ => Translation::Nothing,
            }
        }
    };
    out.zeroize();
    translation
}
