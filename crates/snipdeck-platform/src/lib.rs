//! The OS layer: what Snipdeck needs from the desktop to paste an item into another app.
//!
//! The crate is split so that the decisions are portable and testable on Linux CI, while only the
//! calls into Windows are not:
//!
//! - [`keys`]: which keys to inject to paste, given the modifiers the user is holding.
//! - [`payload`]: clipboard content with its bytes resolved (the platform has no store).
//! - [`route`]: whether a Target can be pasted into at all, and with which paste key.
//! - [`pipeline`]: the paste sequence (snapshot, write, inject, wait for the target, restore)
//!   written against the [`pipeline::Clipboard`], [`pipeline::Keyboard`] and
//!   [`pipeline::Timing`] traits, so it runs under test with fakes and a fixed clock.
//!
//! Also portable: [`tray`] (the notification-area icon: trait, event enum and the decisions) and
//! [`system_look`] (light / dark and high contrast), each with a fake in `testing`.
//!
//! The Windows implementation of those traits lives in a `windows` module (`cfg(windows)`), the
//! only place `unsafe` is allowed (ADR-0003, `docs/architecture.md`).

pub mod app_names;
pub mod associations;
pub mod cf_html;
pub mod chord;
pub mod clipboard_history;
pub mod clipboard_watch;
pub mod command_line;
pub mod data_record;
pub mod dwm_look;
pub mod edge_reset;
pub mod edit_box;
pub mod error;
pub mod explorer_menu;
pub mod eyedrop;
pub mod file_dialog;
pub mod handover;
pub mod hello;
pub mod hotkey_table;
pub mod instance_names;
pub mod keys;
pub mod native_crash;
pub mod paint_record;
pub mod payload;
pub mod pipeline;
pub mod regional;
pub mod route;
pub mod startup_task;
pub mod strip_region;
pub mod system_look;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod tray;
pub mod tray_timing;
pub mod typing;
pub mod win_formats;
pub mod win_logic;

#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "Win32 calls; every unsafe block carries a SAFETY comment (ADR-0003)"
)]
pub mod windows;
