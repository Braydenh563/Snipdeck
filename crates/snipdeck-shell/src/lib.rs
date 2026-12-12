//! Snipdeck's Explorer right-click entries for the Store (MSIX) build: a COM server in a DLL.
//!
//! Windows 11's top-level context menu lists only commands that implement `IExplorerCommand` and
//! come from a package with identity. The package manifest (`packaging/msix/AppxManifest.xml`)
//! declares this DLL as a COM surrogate server and names two classes as file verbs; Explorer asks
//! them for a title, whether to show, and runs `Invoke` with the selected files. `Invoke` starts
//! `snipdeck.exe --save-files <files>` (or `--save-paths`), which hands the files to the running
//! instance, or becomes it, and saves them ([`snipdeck_platform::handover`]).
//!
//! The DLL does as little as it can, because Explorer waits for it: it reads two registry values the
//! app keeps ([`snipdeck_platform::explorer_menu::STATE_KEY`]) and never loads the library.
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
