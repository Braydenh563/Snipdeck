//! The Explorer right-click entries of an unpackaged Snipdeck, written under
//! `HKCU\Software\Classes\*\shell`. What is written is decided in [`crate::explorer_menu`].
//!
//! Per-user, so it needs no elevation. These classic verbs show on Windows 11 under "Show more
//! options"; the top-level menu is the Store build's `IExplorerCommand` (`crates/snipdeck-shell`).
//!
//! **Unverified on Windows.** Covered by `docs/windows-playtest.md`.

use std::io;
use std::path::Path;

use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
    REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW,
};
use windows::core::{HSTRING, PCWSTR};

use crate::explorer_menu::{self, Labels, MenuError};

/// An open registry key, closed on drop.
struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: `self.0` came from a successful `RegCreateKeyExW` / `RegOpenKeyExW` and is
        // closed exactly once, here.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn os_error(code: WIN32_ERROR) -> io::Error {
    io::Error::from_raw_os_error(i32::try_from(code.0).unwrap_or(i32::MAX))
}

fn check(code: WIN32_ERROR) -> io::Result<()> {
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(os_error(code))
    }
}

fn invalid(error: MenuError) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, error)
}

fn exe_text(exe: &Path) -> io::Result<&str> {
    exe.to_str().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "the executable path is not Unicode",
        )
    })
}

/// Writes the entries (`on`) or removes them. Removing entries that are not there succeeds.
///
/// # Errors
///
/// [`io::ErrorKind::InvalidInput`] for a path or text that cannot be stored; otherwise the
/// registry's OS error. A failure part-way leaves what was written; the next call replaces it.
pub fn set(on: bool, exe: &Path, labels: &Labels) -> io::Result<()> {
    if on {
        for value in explorer_menu::values(exe_text(exe)?, labels).map_err(invalid)? {
            write(&value.subkey, value.name, &value.data)?;
        }
        Ok(())
    } else {
        explorer_menu::keys()
            .iter()
            .try_for_each(|key| delete_tree(key))
    }
}

/// What the Store build's handler DLL needs from the app (see [`explorer_menu::STATE_KEY`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// The Settings switch.
    pub enabled: bool,
    /// The words last stored, if any.
    pub labels: Option<Labels>,
}

/// Stores the switch and the words for the handler DLL of the Store build.
///
/// # Errors
///
/// The registry's OS error.
pub fn set_state(on: bool, labels: &Labels) -> io::Result<()> {
    write(
        explorer_menu::STATE_KEY,
        Some(explorer_menu::STATE_ENABLED),
        if on { "1" } else { "0" },
    )?;
    write(
        explorer_menu::STATE_KEY,
        Some(explorer_menu::STATE_SAVE_FILES),
        &labels.save_files,
    )?;
    write(
        explorer_menu::STATE_KEY,
        Some(explorer_menu::STATE_SAVE_PATH),
        &labels.save_path,
    )
}

/// What [`set_state`] stored. Never fails: nothing stored reads as shown, with no words.
#[must_use]
pub fn state() -> State {
    let get = |name| read(explorer_menu::STATE_KEY, Some(name));
    State {
        enabled: get(explorer_menu::STATE_ENABLED).is_none_or(|v| v != "0"),
        labels: get(explorer_menu::STATE_SAVE_FILES)
            .zip(get(explorer_menu::STATE_SAVE_PATH))
            .map(|(save_files, save_path)| Labels {
                save_files,
                save_path,
            }),
    }
}

/// Whether the entries in the registry are exactly the ones this executable and these texts would
/// write. A value that cannot be read counts as stale.
#[must_use]
pub fn is_current(exe: &Path, labels: &Labels) -> bool {
    exe.to_str()
        .is_some_and(|exe| explorer_menu::is_current(exe, labels, &read))
}

fn write(subkey: &str, name: Option<&str>, data: &str) -> io::Result<()> {
    let path = HSTRING::from(subkey);
    let name = name.map(HSTRING::from);
    // REG_SZ: UTF-16 little endian including the terminating NUL.
    let bytes: Vec<u8> = data
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut hkey = HKEY::default();
    // SAFETY: `path` is a NUL-terminated HSTRING that outlives the call; the class, security
    // attributes and disposition are omitted; `hkey` is a valid out-pointer and on success is
    // owned by `Key`.
    let code = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(path.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &raw mut hkey,
            None,
        )
    };
    check(code)?;
    let key = Key(hkey);
    let value_name = name
        .as_ref()
        .map_or_else(PCWSTR::null, |n| PCWSTR(n.as_ptr()));
    // SAFETY: `key.0` is open with `KEY_SET_VALUE`; `value_name` is null (the default value) or a
    // NUL-terminated HSTRING alive across the call; `bytes` is a NUL-terminated UTF-16 string.
    let code = unsafe { RegSetValueExW(key.0, value_name, None, REG_SZ, Some(&bytes)) };
    check(code)
}

fn delete_tree(subkey: &str) -> io::Result<()> {
    let path = HSTRING::from(subkey);
    // SAFETY: `path` is a NUL-terminated HSTRING alive across the call; a null value name means
    // the whole key and everything under it.
    let code = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(path.as_ptr())) };
    if code == ERROR_FILE_NOT_FOUND || code == ERROR_PATH_NOT_FOUND {
        return Ok(());
    }
    check(code)
}

/// The `REG_SZ` text of a value under `HKCU`, if there is one.
fn read(subkey: &str, name: Option<&str>) -> Option<String> {
    let path = HSTRING::from(subkey);
    let name = name.map(HSTRING::from);
    let mut hkey = HKEY::default();
    // SAFETY: `path` is a NUL-terminated HSTRING alive across the call; `hkey` is a valid
    // out-pointer; on success ownership moves into `Key`.
    let code = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(path.as_ptr()),
            None,
            KEY_QUERY_VALUE,
            &raw mut hkey,
        )
    };
    if code != ERROR_SUCCESS {
        return None;
    }
    let key = Key(hkey);
    let value_name = name
        .as_ref()
        .map_or_else(PCWSTR::null, |n| PCWSTR(n.as_ptr()));
    let mut size = 0_u32;
    let mut kind = REG_VALUE_TYPE::default();
    // SAFETY: `key.0` is open with `KEY_QUERY_VALUE`; `value_name` is null or NUL-terminated;
    // only the type and size are requested, through valid pointers.
    let code = unsafe {
        RegQueryValueExW(
            key.0,
            value_name,
            None,
            Some(&raw mut kind),
            None,
            Some(&raw mut size),
        )
    };
    if code != ERROR_SUCCESS || kind != REG_SZ {
        return None;
    }
    let mut data = vec![0_u8; usize::try_from(size).ok()?];
    let mut got = size;
    // SAFETY: as above; `data` is `size` bytes and `got` says so; both outlive the call.
    let code = unsafe {
        RegQueryValueExW(
            key.0,
            value_name,
            None,
            Some(&raw mut kind),
            Some(data.as_mut_ptr()),
            Some(&raw mut got),
        )
    };
    if code != ERROR_SUCCESS {
        return None;
    }
    data.truncate(usize::try_from(got).ok()?);
    let units: Vec<u16> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| u16::from_le_bytes(pair))
        .take_while(|&unit| unit != 0)
        .collect();
    Some(String::from_utf16_lossy(&units))
}
