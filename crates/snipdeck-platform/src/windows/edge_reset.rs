//! Double-click on a window's sizing border resets that size to the window's default
//! (`WM_NCLBUTTONDBLCLK` with `HTLEFT` ... `HTBOTTOMRIGHT`). The decision is
//! [`crate::edge_reset`] (pure, unit-tested); this file only reads the window and applies
//! the frame it returns. Top and bottom are left to Windows (stretch to the screen's height).
//!
//! Unverified on Windows until the owner runs it.

use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowRect, IsZoomed, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
    WM_NCDESTROY, WM_NCLBUTTONDBLCLK,
};

use crate::edge_reset::{reset_frame, sides_of_hit};

/// Subclass id, distinct from the other subclasses of this crate.
const SUBCLASS_ID: usize = 0x5344_4552; // "SDER"

/// Makes a double-click on the sizing border of `hwnd` reset its width to `default_width`
/// logical pixels (client area). Call on the window's own thread once the window exists. The
/// subclass removes itself on `WM_NCDESTROY`. `false` if the handle is null or the subclass
/// could not be installed.
pub fn install_edge_reset(hwnd: isize, default_width: u32) -> bool {
    if hwnd == 0 {
        return false;
    }
    // SAFETY: `hwnd` is a window of this thread (caller contract); the procedure matches
    // `SUBCLASSPROC` and lives as long as the process.
    unsafe {
        SetWindowSubclass(
            HWND(hwnd as *mut c_void),
            Some(subclass_proc),
            SUBCLASS_ID,
            usize::try_from(default_width).unwrap_or(0),
        )
        .as_bool()
    }
}

/// Resets the frame for the border `hit`; `true` when it did, so the message is handled.
fn reset(hwnd: HWND, hit: u32, default_logical: u32) -> bool {
    let Some(sides) = sides_of_hit(hit) else {
        return false;
    };
    // SAFETY: plain queries and a move of the window this procedure belongs to.
    unsafe {
        if IsZoomed(hwnd).as_bool() {
            return false;
        }
        let (mut outer, mut client) = (RECT::default(), RECT::default());
        if GetWindowRect(hwnd, &raw mut outer).is_err()
            || GetClientRect(hwnd, &raw mut client).is_err()
        {
            return false;
        }
        let dpi = GetDpiForWindow(hwnd).max(96);
        let non_client = u32::try_from((outer.right - outer.left) - client.right).unwrap_or(0);
        let want = (default_logical * dpi / 96).saturating_add(non_client);
        let frame = (
            outer.left,
            outer.top,
            u32::try_from(outer.right - outer.left).unwrap_or(0),
            u32::try_from(outer.bottom - outer.top).unwrap_or(0),
        );
        let Some((x, y, w, h)) = reset_frame(frame, sides, want, None) else {
            // Already default (or a top/bottom border): swallow the double-click for the side
            // edges, let Windows stretch the height for the others.
            return sides.horizontal();
        };
        let _ = SetWindowPos(
            hwnd,
            None,
            x,
            y,
            i32::try_from(w).unwrap_or(i32::MAX),
            i32::try_from(h).unwrap_or(i32::MAX),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    true
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    match msg {
        WM_NCLBUTTONDBLCLK => {
            if reset(
                hwnd,
                u32::try_from(wparam.0).unwrap_or(0),
                u32::try_from(data).unwrap_or(0),
            ) {
                return LRESULT(0);
            }
        }
        WM_NCDESTROY => {
            // SAFETY: removes this very subclass from the window being destroyed.
            let _ = unsafe { RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID) };
        }
        _ => {}
    }
    // SAFETY: forwards the message unchanged to the next procedure in the chain.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}
