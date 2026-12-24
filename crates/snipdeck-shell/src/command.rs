//! The two Explorer commands: [`Command`] implements `IExplorerCommand` for one [`SaveMode`].

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use snipdeck_platform::explorer_menu;
use snipdeck_platform::handover::SaveMode;
use snipdeck_platform::windows::explorer_menu as registry;
use windows::Win32::Foundation::{E_NOTIMPL, E_POINTER, HMODULE};
use windows::Win32::System::Com::{CoTaskMemFree, IBindCtx};
use windows::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW,
};
use windows::Win32::UI::Shell::{
    ECS_ENABLED, ECS_HIDDEN, IEnumExplorerCommand, IExplorerCommand, IExplorerCommand_Impl,
    IShellItemArray, SHStrDupW, SIGDN_FILESYSPATH,
};
use windows::core::{BOOL, GUID, PCWSTR, PWSTR, Ref, Result, implement};

use crate::guarded;

/// The words used until the app has stored its own.
fn default_title(mode: SaveMode) -> &'static str {
    match mode {
        SaveMode::Files => "Save contents to Snipdeck",
        SaveMode::Paths => "Save path to Snipdeck",
    }
}

/// `snipdeck.exe`, next to this DLL in the package.
fn app_exe() -> Option<PathBuf> {
    let mut module = HMODULE::default();
    // SAFETY: the address is of a function in this DLL, so the call finds this module without
    // changing its reference count; `module` is a valid out-pointer.
    unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR((app_exe as *const ()).cast::<u16>()),
            &raw mut module,
        )
        .ok()?;
    }
    let mut buffer = vec![0_u16; 32_768];
    // SAFETY: `module` is this DLL; the buffer is writable for its length.
    let len = unsafe { GetModuleFileNameW(Some(module), &mut buffer) };
    let len = usize::try_from(len)
        .ok()
        .filter(|&n| n > 0 && n < buffer.len())?;
    let dll = PathBuf::from(OsString::from_wide(&buffer[..len]));
    let exe = dll.parent()?.join("snipdeck.exe");
    exe.is_file().then_some(exe)
}

/// The file paths of the first [`explorer_menu::MAX_FILES_HANDED`] of `items` (anything that is not
/// a file-system item is skipped). Explorer waits while this runs, and a folder of ten thousand
/// files selected whole is normal: no more names are read than the app can be handed.
fn paths_of(items: &IShellItemArray) -> Vec<String> {
    // SAFETY: plain COM calls on a live `IShellItemArray`; a returned name is freed once.
    unsafe {
        let count = items.GetCount().unwrap_or(0);
        (0..count)
            .filter_map(|at| {
                let name = items
                    .GetItemAt(at)
                    .ok()?
                    .GetDisplayName(SIGDN_FILESYSPATH)
                    .ok()?;
                let text = name.to_string().ok();
                CoTaskMemFree(Some(name.0.cast()));
                text
            })
            .take(explorer_menu::MAX_FILES_HANDED)
            .collect()
    }
}

/// One entry of the menu.
#[implement(IExplorerCommand)]
pub struct Command {
    /// What it saves.
    pub mode: SaveMode,
    /// Its class id, which is also its canonical name.
    pub id: GUID,
    /// Counts this command as alive for `DllCanUnloadNow`.
    pub(crate) _alive: crate::Alive,
}

impl IExplorerCommand_Impl for Command_Impl {
    fn GetTitle(&self, _items: Ref<'_, IShellItemArray>) -> Result<PWSTR> {
        guarded(|| {
            let stored = registry::state().labels;
            let title = match (&stored, self.mode) {
                (Some(labels), SaveMode::Files) => labels.save_files.as_str(),
                (Some(labels), SaveMode::Paths) => labels.save_path.as_str(),
                (None, mode) => default_title(mode),
            };
            let wide: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
            // SAFETY: `wide` is NUL-terminated; the result is allocated for the caller to free.
            unsafe { SHStrDupW(PCWSTR(wide.as_ptr())) }
        })
    }

    fn GetIcon(&self, _items: Ref<'_, IShellItemArray>) -> Result<PWSTR> {
        guarded(|| {
            // "<exe>,0": the application icon.
            let exe = app_exe().ok_or_else(|| windows::core::Error::from(E_NOTIMPL))?;
            let text = format!("{},0", exe.display());
            let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
            // SAFETY: as in `GetTitle`.
            unsafe { SHStrDupW(PCWSTR(wide.as_ptr())) }
        })
    }

    fn GetToolTip(&self, _items: Ref<'_, IShellItemArray>) -> Result<PWSTR> {
        guarded(|| Err(E_NOTIMPL.into()))
    }

    fn GetCanonicalName(&self) -> Result<GUID> {
        guarded(|| Ok(self.id))
    }

    fn GetState(&self, _items: Ref<'_, IShellItemArray>, _ok_to_be_slow: BOOL) -> Result<u32> {
        guarded(|| {
            // Quick: two registry reads and a file check.
            let shown = registry::state().enabled && app_exe().is_some();
            let state = if shown { ECS_ENABLED } else { ECS_HIDDEN };
            Ok(state.0.cast_unsigned())
        })
    }

    fn Invoke(&self, items: Ref<'_, IShellItemArray>, _context: Ref<'_, IBindCtx>) -> Result<()> {
        guarded(|| {
            let items = items
                .ok()
                .map_err(|_| windows::core::Error::from(E_POINTER))?;
            let paths = paths_of(items);
            let args = explorer_menu::invocation(self.mode, &paths)
                .ok_or_else(|| windows::core::Error::from(E_NOTIMPL))?;
            let exe = app_exe().ok_or_else(|| windows::core::Error::from(E_NOTIMPL))?;
            // Started and left: the app answers on its own (it may need a moment to start).
            std::process::Command::new(exe)
                .args(args)
                .spawn()
                .map(drop)
                .map_err(|e| {
                    windows::core::Error::from_hresult(windows::core::HRESULT::from_win32(
                        e.raw_os_error()
                            .and_then(|c| u32::try_from(c).ok())
                            .unwrap_or(0),
                    ))
                })
        })
    }

    fn GetFlags(&self) -> Result<u32> {
        guarded(|| Ok(0))
    }

    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> {
        guarded(|| Err(E_NOTIMPL.into()))
    }
}
