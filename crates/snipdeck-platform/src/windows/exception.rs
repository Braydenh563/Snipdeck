//! A last-chance exception filter, so a native crash (an access violation in a driver or a
//! shell extension, a heap corruption) leaves a report like a panic does. A panic has its hook in
//! the app's `crash` module; the operating system's exceptions bypass it.
//!
//! The filter runs in a damaged process, so it does the least it can and takes nothing from the
//! heap: [`install`] and [`set_logs_dir`] prepare everything while the process is healthy (the
//! version text, an anchor address, the reports folder as a wide path), and the filter only reads
//! those, formats the report into a buffer on the stack ([`crate::native_crash`]), and writes it
//! with `CreateFileW` and `WriteFile`. No backtrace is walked (that allocates; the Windows Error
//! Reporting entry holds the stack), no time zone is read (the file name and the time are UTC), no
//! lock is taken, and a second fault inside the filter returns at once. It then returns
//! `EXCEPTION_CONTINUE_SEARCH` so Windows still shows its own crash dialog and Windows Error
//! Reporting still runs.
//!
//! **Unverified on Windows**: compiles for the Windows target only; the owner must force a crash
//! on Windows to see that the report is written. A stack overflow on the main thread is stopped by
//! Rust's own guard-page handler first and may not reach this filter.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{CloseHandle, SYSTEMTIME};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_APPEND_DATA, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, OPEN_ALWAYS, WriteFile,
};
use windows::Win32::System::Diagnostics::Debug::{EXCEPTION_POINTERS, SetUnhandledExceptionFilter};
use windows::Win32::System::SystemInformation::GetSystemTime;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::core::PCWSTR;

use crate::native_crash::{FixedText, NativeCrash, Utc, write_file_name, write_report};

/// What the filter says about the app, set before any crash.
struct Install {
    version: &'static str,
    anchor: usize,
}

static INSTALL: OnceLock<Install> = OnceLock::new();

/// The reports folder as a wide path ending in a backslash, without the terminating NUL.
static LOGS_DIR: OnceLock<Box<[u16]>> = OnceLock::new();

/// Set by the first fault the filter sees: a fault inside the filter must not run it again.
static ENTERED: AtomicBool = AtomicBool::new(false);

/// `EXCEPTION_CONTINUE_SEARCH`: let Windows go on with its own handling.
const CONTINUE_SEARCH: i32 = 0;

/// The longest path the filter builds, in UTF-16 units with the NUL (a Windows path limit).
const PATH_UNITS: usize = 520;

#[cfg(target_arch = "x86_64")]
const OS: &str = "windows x86_64";
#[cfg(target_arch = "aarch64")]
const OS: &str = "windows aarch64";
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
const OS: &str = "windows";

/// Makes a report be written when an exception nothing else handled ends the process. `version` is
/// the app's version and `anchor` the address of a known function (the report prints it so the
/// faulting address can be found in the PDB). Call [`set_logs_dir`] once the data folder is known.
pub fn install(version: &'static str, anchor: usize) {
    let _ = INSTALL.set(Install { version, anchor });
    // SAFETY: `filter` has the signature Windows expects, lives for the whole process and reads
    // only the record Windows hands it. The previous filter (none by default) is dropped.
    unsafe {
        SetUnhandledExceptionFilter(Some(filter));
    }
}

/// Tells the filter where to write: the folder must exist (the app creates it). Until this is
/// called a native crash leaves no report.
pub fn set_logs_dir(dir: &Path) {
    let mut wide: Vec<u16> = dir.as_os_str().encode_wide().collect();
    if wide.last() != Some(&u16::from(b'\\')) {
        wide.push(u16::from(b'\\'));
    }
    let _ = LOGS_DIR.set(wide.into_boxed_slice());
}

/// The faulting thread's report, written to a new (or the same second's) file in the reports folder.
fn write_native_report(code: u32, address: usize) {
    let (Some(install), Some(dir)) = (INSTALL.get(), LOGS_DIR.get()) else {
        return;
    };
    // SAFETY: `GetSystemTime` and `GetCurrentThreadId` take no pointer and cannot fail.
    let (now, thread): (SYSTEMTIME, u32) = unsafe { (GetSystemTime(), GetCurrentThreadId()) };
    let at = Utc {
        year: now.wYear,
        month: now.wMonth,
        day: now.wDay,
        hour: now.wHour,
        minute: now.wMinute,
        second: now.wSecond,
    };
    let mut name = FixedText::<48>::new();
    let mut text = FixedText::<1024>::new();
    let crash = NativeCrash {
        version: install.version,
        os: OS,
        code,
        address,
        anchor: install.anchor,
        thread,
        at,
    };
    if write_file_name(&mut name, &at).is_err() || write_report(&mut text, &crash).is_err() {
        return;
    }
    let mut path = [0_u16; PATH_UNITS];
    // The name is ASCII, so one UTF-16 unit per byte; one unit stays for the NUL.
    if dir.len() + name.as_bytes().len() >= PATH_UNITS {
        return;
    }
    path[..dir.len()].copy_from_slice(dir);
    for (slot, byte) in path[dir.len()..].iter_mut().zip(name.as_bytes()) {
        *slot = u16::from(*byte);
    }
    // SAFETY: `path` is NUL-terminated (it was zeroed and is longer than the text), and the handle
    // is used only here and closed. The buffers outlive the calls.
    unsafe {
        let Ok(file) = CreateFileW(
            PCWSTR(path.as_ptr()),
            FILE_APPEND_DATA.0,
            FILE_SHARE_READ,
            None,
            OPEN_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            None,
        ) else {
            return;
        };
        let mut written = 0_u32;
        let _ = WriteFile(file, Some(text.as_bytes()), Some(&raw mut written), None);
        let _ = CloseHandle(file);
    }
}

unsafe extern "system" fn filter(info: *const EXCEPTION_POINTERS) -> i32 {
    // SAFETY: Windows passes a valid `EXCEPTION_POINTERS` whose record is valid for this call.
    let record = unsafe { info.as_ref().and_then(|i| i.ExceptionRecord.as_ref()) };
    if let Some(record) = record
        && !ENTERED.swap(true, Ordering::SeqCst)
    {
        write_native_report(
            record.ExceptionCode.0.cast_unsigned(),
            record.ExceptionAddress as usize,
        );
    }
    CONTINUE_SEARCH
}
