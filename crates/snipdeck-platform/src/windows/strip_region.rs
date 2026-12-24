//! Cuts the Panel's window to the collapsed dock strip's rounded tab (`SetWindowRgn`), and gives
//! it its whole rectangle back when the Panel opens. The shape is [`crate::strip_region`] (pure,
//! unit-tested); this file reads the window's size and DPI, builds the region and keeps it in
//! step with the window: a subclass applies it again after every `WM_SIZE` and `WM_DPICHANGED`
//! while the strip is on show, so a region made for one size never clips another.
//!
//! Unverified on Windows until the owner runs it.

use std::ffi::c_void;
use std::sync::Mutex;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, DeleteObject, HRGN, RGN_ERROR, RGN_OR, SetWindowRgn,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, WM_DPICHANGED, WM_NCDESTROY, WM_SIZE,
};

use crate::strip_region::{Band, radius_px, strip_bands};

/// Subclass id, distinct from the other subclasses of this crate.
const SUBCLASS_ID: usize = 0x5344_5352; // "SDSR"

/// What the region on a window was last made for: handle, width, height, edge, DPI. A repeat of
/// the same is skipped, so setting the region can never feed back into itself.
static APPLIED: Mutex<Option<Applied>> = Mutex::new(None);

/// Handle, width, height, edge, DPI.
type Applied = (isize, u32, u32, u8, u32);

fn remember(now: Option<Applied>) -> bool {
    let Ok(mut applied) = APPLIED.lock() else {
        return true;
    };
    if *applied == now {
        return false;
    }
    *applied = now;
    true
}

/// Shapes `hwnd` as the collapsed strip docked to `edge` (1 left, 2 right, 3 top, 4 bottom), or,
/// with `None`, gives the window its whole rectangle back. Call on the window's own thread. The
/// subclass that follows the window's size removes itself on `WM_NCDESTROY`. `false` if the
/// handle is null or Windows refused.
pub fn set_strip_region(hwnd: isize, edge: Option<u8>) -> bool {
    if hwnd == 0 {
        return false;
    }
    let window = HWND(hwnd as *mut c_void);
    // SAFETY: `hwnd` is a window of this thread (caller contract); the procedure matches
    // `SUBCLASSPROC` and lives as long as the process. A second call with the same id only
    // replaces the reference data (the edge).
    let installed = unsafe {
        SetWindowSubclass(
            window,
            Some(subclass_proc),
            SUBCLASS_ID,
            usize::from(edge.unwrap_or(0)),
        )
    }
    .as_bool();
    match edge {
        Some(edge) => apply(window, edge) && installed,
        None => clear(window),
    }
}

/// Gives the window its whole rectangle back.
///
/// Always asks Windows, whatever was remembered: after a refused set the window may still hold
/// an older cut, and the whole Panel must never stay clipped to the strip's shape.
fn clear(hwnd: HWND) -> bool {
    remember(None);
    // SAFETY: a null region removes the window's region; a stale handle fails harmlessly.
    unsafe { SetWindowRgn(hwnd, None, true) != 0 }
}

/// Builds the strip's region for the window's present size and DPI and sets it.
fn apply(hwnd: HWND, edge: u8) -> bool {
    let mut outer = RECT::default();
    // SAFETY: a plain query on the window; `outer` is a valid RECT to fill.
    if unsafe { GetWindowRect(hwnd, &raw mut outer) }.is_err() {
        clear(hwnd);
        return false;
    }
    let width = u32::try_from(outer.right - outer.left).unwrap_or(0);
    let height = u32::try_from(outer.bottom - outer.top).unwrap_or(0);
    // SAFETY: a plain query; 0 for a stale handle, read as 100 %.
    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
    let bands = strip_bands(width, height, edge, radius_px(dpi));
    if bands.is_empty() {
        clear(hwnd);
        return false;
    }
    if !remember(Some((hwnd.0 as isize, width, height, edge, dpi))) {
        return true;
    }
    // A cut that could not be made or set leaves the window whole, never with a cut made for
    // another size.
    let Some(region) = region_of(&bands) else {
        clear(hwnd);
        return false;
    };
    // SAFETY: `region` is a live region this function made. On success Windows owns it and it
    // must not be used or deleted again; on failure it is still ours to delete.
    unsafe {
        if SetWindowRgn(hwnd, Some(region), true) == 0 {
            let _ = DeleteObject(region.into());
            clear(hwnd);
            return false;
        }
    }
    true
}

/// One GDI region that is the union of `bands`; none if GDI refused (nothing is leaked).
fn region_of(bands: &[Band]) -> Option<HRGN> {
    // SAFETY: plain GDI region calls on regions made here; every region but the returned one
    // is deleted before leaving.
    unsafe {
        let whole = CreateRectRgn(0, 0, 0, 0);
        if whole.is_invalid() {
            return None;
        }
        for band in bands {
            let part = CreateRectRgn(band.left, band.top, band.right, band.bottom);
            if part.is_invalid() {
                let _ = DeleteObject(whole.into());
                return None;
            }
            let joined = CombineRgn(Some(whole), Some(whole), Some(part), RGN_OR);
            let _ = DeleteObject(part.into());
            if joined == RGN_ERROR {
                let _ = DeleteObject(whole.into());
                return None;
            }
        }
        Some(whole)
    }
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        if let Ok(mut applied) = APPLIED.lock()
            && applied.is_some_and(|a| a.0 == hwnd.0 as isize)
        {
            *applied = None;
        }
        // SAFETY: removes this very subclass from the window being destroyed.
        let _ = unsafe { RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID) };
    }
    // SAFETY: forwards the message unchanged to the next procedure in the chain.
    let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    // The strip is on show (`data` is its edge) and the window has a new size or DPI: the
    // region follows it.
    if data != 0 && (msg == WM_SIZE || msg == WM_DPICHANGED) {
        apply(hwnd, u8::try_from(data).unwrap_or(0));
    }
    result
}
