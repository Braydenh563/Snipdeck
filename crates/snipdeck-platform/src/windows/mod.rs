//! The Windows backend. Each submodule owns one concern; see its header for the contract.
//!
//! | Module | Provides |
//! |---|---|
//! | [`clipboard`] | `WinClipboard`: [`crate::pipeline::Clipboard`] (every format rendered at the write) |
//! | [`clipboard_history`] | Text entries of the Win+V clipboard history (`WinRT`) |
//! | [`keyboard`] | `WinKeyboard`: [`crate::pipeline::Keyboard`] via `SendInput` |
//! | [`target`] | Foreground tracking, UIPI check, caret / UI Automation focus probe |
//! | [`typing_hook`] | `TypingHook`: `WH_KEYBOARD_LL` on its own thread, for typed-trigger expansion |
//! | [`window_style`] | Non-activating panel style and its `WM_STYLECHANGING` subclass |
//! | [`exception`] | A last-chance filter that writes a native crash's report without using the heap |
//! | [`erase`] | The theme colour a window shows before its first frame |
//! | [`paint_diag`] | `SNIPDECK_DIAG=render`: paint, erase, move and DWM facts for a log |
//! | [`eyedrop`] | `WinEyedropper`: [`crate::eyedrop::Eyedropper`] with a freeze-frame overlay per monitor |
//! | [`screen`] | Mouse position and the work area and scale of the monitor under a point |
//! | [`hotkey`] | Global hotkeys on a dedicated thread |
//! | [`autostart`] | Start with Windows (`HKCU\...\Run`) |
//! | [`explorer_menu`] | The Explorer right-click entries (`HKCU\Software\Classes\*\shell`) |
//! | [`package`] | Packaged (MSIX / Store) mode: package identity, startup-task launch and autostart |
//! | [`single_instance`] | One running instance; a second launch signals the first |
//! | [`console`] | Attach to the parent's console so `--help` and `--check-db` can print |
//! | [`dll_search`] | `SetDefaultDllDirectories`: application folder and System32 only |
//! | [`message_box`] | A native message box for a start-up failure with no window |
//! | [`shell_open`] | `ShellExecuteW` "open" with its result checked |
//! | [`dpi`] | Per-monitor DPI awareness for windows created before the UI toolkit's |
//! | [`dwm`] | Title bar theme and corner preference (DWM attributes), Windows build number |
//! | [`explorer_menu`] | The Explorer right-click entries (`HKCU\Software\Classes\*\shell`) |
//! | [`dpapi`] | `CryptProtectData` wrappers for the sensitive-items key |
//! | [`tray`] | `WinTray`: [`crate::tray::Tray`] via `Shell_NotifyIconW` (v4), menu, `TaskbarCreated` |
//! | [`taskbar_guard`] | Keeps `TaskbarCreated` from winit, which would hang on it |
//! | [`regional`] | The regional short date and time patterns (`GetLocaleInfoEx`) |
//! | [`system_look`] | Light / dark and high contrast, and a watcher for changes |
//! | `hidden_window` | The hidden top-level window and thread that tray and system look share |
//!
//! None of this has run on Windows yet. Behaviour is checked by the wizard steps in
//! `tools/windows-test/tests/` (M2 section).

mod app_description;
pub mod autostart;
pub mod clipboard;
pub mod clipboard_history;
pub mod console;
pub mod data_record;
pub mod dll_search;
pub mod dpapi;
pub mod dpi;
pub mod dwm;
pub mod edge_reset;
mod edit_box;
pub mod erase;
pub mod exception;
pub mod explorer_menu;
pub mod eyedrop;
pub mod file_dialog;
pub mod hello;
mod hidden_window;
pub mod hotkey;
pub mod keyboard;
pub mod message_box;
pub mod package;
pub mod paint_diag;
pub mod regional;
pub mod screen;
pub mod shell_open;
pub mod single_instance;
pub mod strip_region;
pub mod system_look;
pub mod target;
pub mod taskbar_guard;
pub mod tray;
pub mod typing_hook;
pub mod update_region;
pub mod window_style;
