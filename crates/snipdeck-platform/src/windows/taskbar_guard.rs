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

use std::ffi::c_void;
use std::sync::OnceLock;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, GetClassNameW, RegisterWindowMessageW, WM_NCDESTROY,
};
use windows::core::{BOOL, w};

/// The window class the app gives every window it creates through winit (winit's own default,
/// stated by the app so that this name cannot change under it).
pub const WINDOW_CLASS: &str = "Window Class";

/// Subclass id, distinct from the other subclasses of this crate.
const SUBCLASS_ID: usize = 0x5344_5447; // "SDTG"

/// The number Windows gave the `TaskbarCreated` message; 0 if it could not be registered.
fn taskbar_created() -> u32 {
    static MESSAGE: OnceLock<u32> = OnceLock::new();
    // SAFETY: registers a message name; the string is a constant.
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

/// Guards every window of class [`WINDOW_CLASS`] that belongs to the calling thread, and returns
/// how many there are. Call on the UI thread after a window was created; a window that is
/// already guarded stays as it is. The subclass removes itself on `WM_NCDESTROY`.
pub fn guard_windows_of_this_thread() -> usize {
    let mut guarded = 0usize;
    // SAFETY: `each` matches `WNDENUMPROC`, runs only during this call and gets a pointer to
    // `guarded`, which outlives it. The result only repeats what `each` returned.
    unsafe {
        let _ = EnumThreadWindows(
            GetCurrentThreadId(),
            Some(each),
            LPARAM((&raw mut guarded).cast::<c_void>() as isize),
        );
    }
    guarded
}

unsafe extern "system" fn each(hwnd: HWND, guarded: LPARAM) -> BOOL {
    let mut name = [0u16; 32];
    // SAFETY: writes at most the buffer's length into the buffer.
    let len = unsafe { GetClassNameW(hwnd, &mut name) };
    let ours = usize::try_from(len)
        .ok()
        .and_then(|len| name.get(..len))
        .is_some_and(|name| name.iter().copied().eq(WINDOW_CLASS.encode_utf16()));
    // SAFETY: `hwnd` is a window of this thread; the procedure matches `SUBCLASSPROC` and lives
    // as long as the process.
    if ours && unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, 0) }.as_bool() {
        // SAFETY: the pointer `guard_windows_of_this_thread` passed, alive during the call.
        unsafe { *(guarded.0 as *mut usize) += 1 };
    }
    BOOL(1)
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

    #[test]
    fn only_the_taskbar_message_is_kept_from_a_guarded_window() {
        // SAFETY: registers a class and makes a hidden window of it on this thread, with
        // constant strings and no other pointers.
        let hwnd = unsafe {
            let class = WNDCLASSW {
                lpfnWndProc: Some(record),
                lpszClassName: w!("Window Class"),
                ..Default::default()
            };
            assert_ne!(RegisterClassW(&raw const class), 0);
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Window Class"),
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
            .expect("a hidden window")
        };
        assert_ne!(taskbar_created(), 0);
        assert_eq!(arrived(hwnd), (true, true), "before the guard");
        assert_eq!(guard_windows_of_this_thread(), 1);
        assert_eq!(
            guard_windows_of_this_thread(),
            1,
            "a second call changes nothing"
        );
        assert_eq!(arrived(hwnd), (false, true), "behind the guard");
        // SAFETY: this thread's own window.
        unsafe { DestroyWindow(hwnd) }.expect("destroyed");
        assert_eq!(guard_windows_of_this_thread(), 0);
    }
}
