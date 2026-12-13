//! Snipdeck's Explorer right-click entries for the Store (MSIX) build: a COM server in a DLL.
//!
//! Windows 11's top-level context menu lists only commands that implement `IExplorerCommand` and
//! come from a package with identity. The package manifest (`packaging/msix/AppxManifest.xml`)
//! declares this DLL as a COM surrogate server and names two classes as file verbs; Explorer asks
//! them for a title, whether to show, and runs `Invoke` with the selected files. `Invoke` starts
//! `snipdeck.exe --save-files <files>` (or `--save-paths`), which hands the files to the running
//! instance, or becomes it, and saves them (`snipdeck_platform::handover`).
//!
//! The DLL does as little as it can, because Explorer waits for it: it reads two registry values the
//! app keeps (`snipdeck_platform::explorer_menu::STATE_KEY`) and never loads the library.
//!
//! **Unverified on Windows**: nothing here has run (`docs/windows-playtest.md`).
//!
//! The crate is empty on other systems.

#![cfg(windows)]
// COM exports and vtable callbacks are unsafe by nature; this crate has no other `unsafe`.
#![allow(
    unsafe_code,
    reason = "COM exports and vtable callbacks are unsafe by nature"
)]
#![allow(
    clippy::inline_always,
    clippy::ref_as_ptr,
    reason = "the code `#[implement]` generates"
)]

mod command;
mod server;

use snipdeck_platform::explorer_menu::contained;
use windows::Win32::Foundation::E_FAIL;
use windows::core::{HRESULT, Result};

/// What the DLL has handed out, for `DllCanUnloadNow`.
static LIVE: snipdeck_platform::explorer_menu::Live = snipdeck_platform::explorer_menu::Live::new();

/// Counts one live object of this DLL for as long as it is held (a field of the object).
pub(crate) struct Alive;

impl Alive {
    fn new() -> Self {
        LIVE.object_made();
        Self
    }
}

impl Drop for Alive {
    fn drop(&mut self) {
        LIVE.object_gone();
    }
}

/// Runs a COM method's body so that a panic in it comes back as `E_FAIL`. The DLL runs inside
/// `explorer.exe`, and a panic that unwound out of one of these methods would end Explorer. Every
/// method and export of this crate goes through here (or [`guarded_hresult`]).
///
/// This works only while the build keeps `panic = "unwind"` (the workspace default; `Cargo.toml`
/// says why). With `abort` a guard cannot catch anything, so the crash-log work must not set it
/// for this crate.
fn guarded<T>(body: impl FnOnce() -> Result<T>) -> Result<T> {
    contained(|| E_FAIL.into(), body)
}

/// [`guarded`] for an export that returns an `HRESULT`.
fn guarded_hresult(body: impl FnOnce() -> HRESULT) -> HRESULT {
    contained(|| E_FAIL, || Ok(body())).unwrap_or_else(|code| code)
}
