//! Keeps Explorer's `TaskbarCreated` message away from winit's window procedure.
//!
//! Explorer broadcasts `TaskbarCreated` when it starts, and again whenever the scale of the main
//! screen changes. winit 0.30 answers it by asking Explorer to add or remove the window's taskbar
//! button **while it holds the lock on the window's state**. That call waits in a message loop,
//! so the messages of the scale change itself (`WM_WINDOWPOSCHANGING`, `WM_DPICHANGED`) can reach
//! the same window meanwhile; they need the same lock, on the same thread, and the app stands
//! still for good (measured on Windows Server 2022, 2026-12-26: the Panel up with an editor open,
//! 125 % to 150 %).
//!
//! Snipdeck needs nothing from that answer. A window's extended style already says whether it
//! has a taskbar button ([`super::window_style`]), and Explorer reads it when it builds a new
//! taskbar. So a subclass takes the message and winit never sees it. The tray icon hears its own
//! copy in [`super::hidden_window`].

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::OnceLock;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetClassNameW, HCBT_CREATEWND, RegisterWindowMessageW, SetWindowsHookExW,
    WH_CBT, WM_NCDESTROY,
};
use windows::core::w;

use crate::error::Error;

/// The window class the app gives every window it creates through winit (winit's own default,
/// stated by the app so that this name cannot change under it).
pub const WINDOW_CLASS: &str = "Window Class";

/// Subclass id, distinct from the other subclasses of this crate.
const SUBCLASS_ID: usize = 0x5344_5447; // "SDTG"

thread_local! {
    static GUARDED: Cell<usize> = const { Cell::new(0) };
}

/// The number Windows gave the `TaskbarCreated` message; 0 if it could not be registered.
fn taskbar_created() -> u32 {
    static MESSAGE: OnceLock<u32> = OnceLock::new();
    // SAFETY: registers a message name; the string is a constant.
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

/// From now on, every window of class [`WINDOW_CLASS`] that the calling thread creates is guarded
/// from the moment it exists. Call once on the UI thread, before the first window: when a window
/// gets its handle depends on how it is made (at start-up only once the event loop runs), so no
/// later moment is right for all of them. The hook stays for the life of the thread.
///
/// # Errors
/// When Windows refuses the hook.
pub fn guard_new_windows() -> Result<(), Error> {
    // SAFETY: a hook on this thread alone (no module handle), whose procedure matches `HOOKPROC`
    // and lives as long as the process.
    unsafe { SetWindowsHookExW(WH_CBT, Some(cbt_proc), None, GetCurrentThreadId()) }
        .map(|_| ())
        .map_err(|error| Error::from_windows("SetWindowsHookExW", &error))
}

unsafe extern "system" fn cbt_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code.cast_unsigned() == HCBT_CREATEWND {
        let hwnd = HWND(wparam.0 as *mut c_void);
        if is_ours(hwnd) {
            // SAFETY: a window of this thread, which has its class's procedure already but got no
            // message yet; ours matches `SUBCLASSPROC` and lives as long as the process.
            let guarded = unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, 0) };
            GUARDED.set(GUARDED.get() + usize::from(guarded.as_bool()));
        }
    }
    // SAFETY: passes the call on unchanged, with the arguments of this call.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// How many windows of the calling thread were guarded so far, for the start-up trace.
#[must_use]
pub fn guarded_so_far() -> usize {
    GUARDED.get()
}

fn is_ours(hwnd: HWND) -> bool {
    let mut name = [0u16; 32];
    // SAFETY: writes at most the buffer's length into the buffer.
    let len = unsafe { GetClassNameW(hwnd, &mut name) };
    usize::try_from(len)
        .ok()
        .and_then(|len| name.get(..len))
        .is_some_and(|name| name.iter().copied().eq(WINDOW_CLASS.encode_utf16()))
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if msg != 0 && msg == taskbar_created() {
        return LRESULT(0);
    }
    if msg == WM_NCDESTROY {
        // SAFETY: removes this very subclass from the window being destroyed.
        let _ = unsafe { RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID) };
    }
    // SAFETY: forwards the message unchanged to the next procedure in the chain.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SendMessageW,
        WINDOW_EX_STYLE, WM_APP, WNDCLASSW, WS_OVERLAPPEDWINDOW,
    };

    use windows::core::PCWSTR;

    use super::*;

    thread_local! {
        /// The messages that reached the window procedure behind the guard.
        static SEEN: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    }

    unsafe extern "system" fn record(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        SEEN.with(|seen| seen.borrow_mut().push(msg));
        // SAFETY: the default procedure, with the arguments of this call.
        unsafe { DefWindowProcW(hwnd, msg, w, l) }
    }

    /// Sends the window the taskbar message and another one; which of the two arrived.
    fn arrived(hwnd: HWND) -> (bool, bool) {
        SEEN.with(|seen| seen.borrow_mut().clear());
        // SAFETY: a window of this thread, and messages without pointers.
        unsafe {
            SendMessageW(hwnd, taskbar_created(), None, None);
            SendMessageW(hwnd, WM_APP, None, None);
        }
        SEEN.with(|seen| {
            let seen = seen.borrow();
            (seen.contains(&taskbar_created()), seen.contains(&WM_APP))
        })
    }

    /// A hidden window of `class` on this thread, whose messages are recorded.
    fn window(class: PCWSTR) -> HWND {
        let of_class = WNDCLASSW {
            lpfnWndProc: Some(record),
            lpszClassName: class,
            ..Default::default()
        };
        // SAFETY: registers a class (again, for a second window: refused, and harmless) and makes
        // a hidden window of it, with constant strings and no other pointers.
        unsafe {
            RegisterClassW(&raw const of_class);
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                w!(""),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                10,
                10,
                None,
                None,
                None,
                None,
            )
        }
        .expect("a hidden window")
    }

    #[test]
    fn only_the_taskbar_message_is_kept_from_the_windows_of_the_app() {
        assert_ne!(taskbar_created(), 0);
        let before = window(w!("Window Class"));
        assert_eq!(arrived(before), (true, true), "made before the guard");

        guard_new_windows().expect("the hook");
        let (first, second) = (window(w!("Window Class")), window(w!("Window Class")));
        let tray = window(w!("Snipdeck guard test"));
        assert_eq!(guarded_so_far(), 2);
        assert_eq!(arrived(first), (false, true));
        assert_eq!(arrived(second), (false, true));
        assert_eq!(arrived(tray), (true, true), "a window of another class");

        // The guard goes with its window, and the next one gets its own.
        for hwnd in [before, first, second, tray] {
            // SAFETY: this thread's own window.
            unsafe { DestroyWindow(hwnd) }.expect("destroyed");
        }
        let third = window(w!("Window Class"));
        assert_eq!(arrived(third), (false, true));
        // SAFETY: this thread's own window.
        unsafe { DestroyWindow(third) }.expect("destroyed");
    }
}
