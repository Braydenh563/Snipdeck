//! `WinClipboard`: [`crate::pipeline::Clipboard`] on the Win32 clipboard.
//!
//! # Thread model
//!
//! The clipboard owner window needs a thread that pumps messages and is never blocked by the
//! caller, so `WinClipboard` starts one thread with a hidden message-only window. That window is
//! the clipboard owner, and **every** clipboard call runs on its thread: the public methods post
//! a job and wait for its reply (capped at [`REPLY_TIMEOUT`]). A job the caller gave up on before it started is never run. One thread means the window's state needs no lock and the
//! order of our own calls and the notifications they cause (our `EmptyClipboard` sends us
//! `WM_DESTROYCLIPBOARD` synchronously) is plain program order.
//!
//! The owner state lives in a thread-local `RefCell`, borrowed only for Rust work and never across
//! a Win32 call that can call back into the window procedure (`EmptyClipboard`,
//! `GetClipboardData`, `PeekMessage`, ...). While waiting for a busy clipboard, the thread keeps
//! answering sent messages, so a Target that holds the clipboard open while asking for several
//! formats is never stalled by our own retry loop. A snapshot is skipped (the paste goes ahead
//! without a restore) when the current owner is a hung window, whose renders would wedge the
//! thread.
//!
//! # No delayed rendering
//!
//! A transient write (a paste) puts every representation on the clipboard at once, with the three
//! privacy markers. Delayed rendering would tell us when the Target has read the item, but each
//! answer to `WM_RENDERFORMAT` changes the clipboard sequence number in the middle of the
//! Target's read, and Chromium drops a paste when it has changed (see [`crate::pipeline`]). The
//! restore therefore waits a fixed [`crate::pipeline::RESTORE_DELAY`]. A `CF_DIB` made from a PNG
//! is decoded at the write, within [`crate::win_formats::DIB_DECODE_LIMIT`].
//!
//! # Privacy
//!
//! Snipdeck's own copies of content are zeroed before they are freed: the bytes prepared for
//! a write (once Windows has its copy), snapshots, decoded images,
//! text read back, and `HGLOBAL`s that Windows refused. Not covered: the caller's
//! [`crate::payload::Payload`] (the pipeline clones it; its owner drops it), memory handed to
//! Windows, and pasted files on disk (a random folder per paste under `%TEMP%\\Snipdeck`; the previous one is kept for the
//! clipboard that may point into it, older ones go at the next paste, all at the next start; deleted, not overwritten). Nothing here
//! logs content. A private payload carries the markers on every write, kept copies included.
//!
//! # When a restore is allowed (sequence numbers)
//!
//! `GetClipboardSequenceNumber` is documented to increase whenever the contents change.
//! [`crate::win_formats::OwnerLedger`] records the numbers caused by our own changes (the write;
//! every format is rendered then, so reading the item changes nothing). A restore opens the
//! clipboard, handles pending `WM_CLIPBOARDUPDATE`s, and puts the snapshot back only if it is
//! still the latest write, nobody emptied the clipboard (no `WM_DESTROYCLIPBOARD`), the window
//! is still the owner, and the sequence number is the last one recorded as ours. Replacing
//! content requires `EmptyClipboard`, which changes the owner, so ownership catches every
//! replacement; the sequence number catches a format added without emptying. Any doubt refuses
//! the restore: the item stays on the clipboard and newer user content is never overwritten.
//!
//! The restore writes with the privacy markers so clipboard managers and history do not record
//! the old content a second time. If a transient write empties the clipboard and Windows then
//! refuses every format, the snapshot taken just before (when the caller still holds it and the
//! clipboard has not changed since) is put back instead of leaving the clipboard empty.
//!
//! None of this has run on Windows yet (see `tools/windows-test/`).

use std::cell::RefCell;
use std::ffi::c_void;
use std::fs;
use std::io::Write as _;
use std::os::windows::ffi::OsStrExt as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering, compiler_fence};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, EnumClipboardFormats,
    GetClipboardData, GetClipboardFormatNameW, GetClipboardOwner, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
    RemoveClipboardFormatListener, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, IsHungAppWindow,
    KillTimer, MSG, PM_NOREMOVE, PM_QS_SENDMESSAGE, PM_REMOVE, PeekMessageW, PostMessageW,
    PostQuitMessage, RegisterClassExW, SetTimer, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP,
    WM_CLIPBOARDUPDATE, WM_CLOSE, WM_DESTROY, WM_DESTROYCLIPBOARD, WM_TIMER, WNDCLASSEXW,
};
use windows::core::{HRESULT, PCWSTR, w};

use crate::cf_html;
use crate::clipboard_watch::{self, ChangeSink, ClipboardChange, Holds, SeenChange, WatchGate};
use crate::error::Error as ServiceError;
use crate::payload::{Data, FilePayload, Payload};
use crate::pipeline::{Clipboard, Error, PutBack};
use crate::win_formats::{self, DROPEFFECT_COPY, MARKER_DWORD_ZERO, OwnerLedger};

/// How long a caller waits for the clipboard thread to answer. Generous because a snapshot makes
/// other apps render their delayed formats (a large Excel range takes a while).
pub const REPLY_TIMEOUT: Duration = Duration::from_secs(5);
/// How long to retry `OpenClipboard` while another app holds the clipboard, per operation.
const WRITE_OPEN_BUDGET: Duration = Duration::from_millis(50);
const READ_OPEN_BUDGET: Duration = Duration::from_millis(50);
const SNAPSHOT_OPEN_BUDGET: Duration = Duration::from_millis(100);
/// Longer: right after a render the Target may still hold the clipboard to read other formats.
const RESTORE_OPEN_BUDGET: Duration = Duration::from_millis(250);
const OPEN_RETRY_STEP: Duration = Duration::from_millis(5);
/// The most a snapshot keeps; formats that would exceed it are left out (the snapshot then
/// reports itself incomplete and the paste is reported as not restored).
pub const SNAPSHOT_LIMIT: usize = 64 * 1024 * 1024;
/// The most text [`WinClipboard::read_text`] reads (bytes of UTF-16).
const READ_TEXT_LIMIT: usize = 32 * 1024 * 1024;
/// The most a picture or a file list read from the clipboard may take (bytes).
const READ_IMAGE_LIMIT: usize = win_formats::DIB_DECODE_LIMIT;
const READ_FILES_LIMIT: usize = 4 * 1024 * 1024;
/// The biggest HTML or RTF flavour read for Recent (the policy keeps both only up to 1 MiB).
const RICH_FLAVOUR_LIMIT: usize = 2 * 1024 * 1024;
/// How long `Drop` waits for the thread to render outstanding formats and exit.
const SHUTDOWN_WAIT: Duration = Duration::from_secs(2);
/// How long a change is left alone before the Recent listener reads it. A program often puts
/// promises on the clipboard and opens it again at once to replace them with the content
/// (`OleSetClipboard`, then `OleFlushClipboard`: every .NET program). Reading in between holds the
/// clipboard until that program answers, which it does not while it waits for the clipboard: its
/// copy failed (`Set-Clipboard`, measured 2026-12-27: held for up to 2 s).
const CHANGE_SETTLE_MS: u32 = 100;
/// The owner window's timer for [`CHANGE_SETTLE_MS`].
const CHANGE_TIMER: usize = 1;
/// Posted to the owner window when jobs are queued.
const WM_RUN_JOBS: u32 = WM_APP + 1;
const CLASS_NAME: PCWSTR = w!("SnipdeckClipboardOwner");

/// Job states: queued, picked up by the thread, or abandoned by a caller that timed out.
const JOB_PENDING: u8 = 0;
const JOB_STARTED: u8 = 1;
const JOB_CANCELLED: u8 = 2;

type Job = Box<dyn FnOnce() + Send>;

/// The Windows clipboard, owned by a dedicated thread (see the module documentation).
pub struct WinClipboard {
    /// The owner window, as an address: `HWND` is not `Send`. Only used to post messages.
    window: usize,
    formats: Formats,
    /// Where this copy of Snipdeck writes the files it pastes (see [`paste_base`]).
    paste_root: PathBuf,
    jobs: Sender<Job>,
    /// The latest snapshot, while its holder keeps it: the fallback for a refused write.
    latest_snapshot: Weak<SnapshotData>,
    /// The clipboard sequence number read on the clipboard thread right after the latest write.
    written_sequence: Option<u32>,
    thread: Option<JoinHandle<()>>,
    /// The background deletion of decrypted paste files, if one was started: the quit joins it.
    forgetting: Option<JoinHandle<()>>,
    exited: Receiver<()>,
    /// Whether Windows accepted the clipboard-change listener (without it Recent sees nothing).
    listening: Arc<AtomicBool>,
}

impl std::fmt::Debug for WinClipboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WinClipboard")
            .field("window", &format_args!("{:#x}", self.window))
            .finish_non_exhaustive()
    }
}

/// The clipboard contents before a paste: every memory-backed format, bytes copied.
///
/// Zeroed when the last copy is dropped: it is the user's previous clipboard and may be a
/// password.
pub struct Snapshot {
    data: Arc<SnapshotData>,
}

struct SnapshotData {
    formats: Vec<(u32, Vec<u8>)>,
    /// `GetClipboardSequenceNumber` when the snapshot was taken.
    sequence: u32,
    /// A format the clipboard offered is not in `formats` (too big, unreadable, or a metafile).
    incomplete: bool,
    /// The snapshot asks to be left out of clipboard history and monitoring (a password manager's
    /// copy), by markers that are not the ones Snipdeck stamped on its own restore.
    excluded: bool,
}

impl Snapshot {
    /// Whether a format the clipboard offered had to be left out.
    pub fn is_incomplete(&self) -> bool {
        self.data.incomplete
    }
}

impl Drop for SnapshotData {
    fn drop(&mut self) {
        for (_, bytes) in &mut self.formats {
            wipe(bytes);
        }
    }
}

// Shapes only, never bytes.
impl std::fmt::Debug for Snapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let formats = &self.data.formats;
        let bytes: usize = formats.iter().map(|(_, b)| b.len()).sum();
        write!(f, "Snapshot({} formats, {bytes} bytes)", formats.len())
    }
}

/// Identifies one write; see [`Clipboard::Written`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Written {
    generation: u64,
}

impl WinClipboard {
    /// Starts the clipboard thread and its owner window. `instance` is the id of this copy of
    /// Snipdeck (`instance_names::instance_id`): it keeps its pasted files apart from those of a
    /// copy running on another data folder.
    ///
    /// # Errors
    ///
    /// [`ServiceError`] if the thread or the window cannot be created.
    pub fn new(instance: &str) -> Result<Self, ServiceError> {
        let formats = Formats::register();
        // Folders left by an earlier run: the clipboard they were offered on is long stale.
        remove_paste_files(instance);
        let paste_root = win_formats::instance_paste_root(&paste_base(), instance);
        let (jobs, job_queue) = mpsc::channel::<Job>();
        let (ready_tx, ready) = mpsc::channel();
        let (exited_tx, exited) = mpsc::channel();
        let listening = Arc::new(AtomicBool::new(false));
        let thread_listening = Arc::clone(&listening);
        let thread = std::thread::Builder::new()
            .name("snipdeck-clipboard".into())
            .spawn(move || {
                owner_thread(&thread_listening, &job_queue, &ready_tx);
                let _ = exited_tx.send(());
            })
            .map_err(|_| ServiceError::Unavailable("could not start the clipboard thread"))?;
        match ready.recv_timeout(REPLY_TIMEOUT) {
            Ok(Ok(window)) => Ok(Self {
                window,
                formats,
                paste_root,
                jobs,
                latest_snapshot: Weak::new(),
                written_sequence: None,
                thread: Some(thread),
                forgetting: None,
                exited,
                listening,
            }),
            Ok(Err(error)) => {
                let _ = thread.join();
                Err(error)
            }
            Err(_) => Err(ServiceError::Unavailable(
                "the clipboard thread did not start",
            )),
        }
    }

    /// Whether the clipboard-change listener is installed. `false` means the Recent inbox can
    /// record nothing, and the host should say so once.
    #[must_use]
    pub fn is_listening(&self) -> bool {
        self.listening.load(Ordering::Acquire)
    }

    /// The clipboard's text (`CF_UNICODETEXT`), for the `{clipboard}` template variable.
    ///
    /// `None` if there is no text or the clipboard stays busy. Writes nothing, so no markers.
    pub fn read_text(&mut self) -> Option<String> {
        self.call(read_text_job).ok().flatten()
    }

    /// The clipboard's text with its HTML (`CF_HTML`, fragment only) and RTF flavours, read
    /// together in one open. The flavours are only read next to text. An empty result if the
    /// clipboard holds no text or stays busy. Writes nothing.
    pub fn read_rich(&mut self) -> clipboard_watch::RichClip {
        let formats = self.formats;
        self.call(move || read_rich_job(&formats))
            .unwrap_or_default()
    }

    /// The picture on the clipboard as PNG bytes: the registered `PNG` format first, else
    /// whichever of `CF_DIB` and `CF_DIBV5` its program put there, converted by
    /// [`win_formats::dib_to_png`] once the clipboard is closed. `None` if there is no
    /// picture, it is over the size limit, or the clipboard stays busy. Writes nothing.
    pub fn read_png(&mut self) -> Option<Vec<u8>> {
        let png_format = self.formats.png;
        self.call(move || read_png_job(png_format)).ok().flatten()
    }

    /// The files on the clipboard (`CF_HDROP`, as copied in Explorer): no paths if there are
    /// none or the clipboard stays busy, [`win_formats::ClipFiles::TooMany`] for a list over
    /// the limit. Writes nothing.
    pub fn read_files(&mut self) -> win_formats::ClipFiles {
        self.call(read_files_job)
            .unwrap_or(win_formats::ClipFiles::Files(Vec::new()))
    }

    /// Whether the clipboard holds a picture (`CF_DIB`, `CF_DIBV5` or `CF_BITMAP`). Reads
    /// nothing, so it needs no open clipboard.
    pub fn has_image(&mut self) -> bool {
        use windows::Win32::System::DataExchange::IsClipboardFormatAvailable;
        use windows::Win32::System::Ole::{CF_BITMAP, CF_DIB, CF_DIBV5};
        [CF_DIB.0, CF_DIBV5.0, CF_BITMAP.0]
            .into_iter()
            .any(|format| {
                // SAFETY: no preconditions.
                unsafe { IsClipboardFormatAvailable(u32::from(format)) }.is_ok()
            })
    }

    /// What kind of content the clipboard holds. Reads nothing, so it needs no open clipboard.
    pub fn holds(&mut self) -> Holds {
        use windows::Win32::System::DataExchange::CountClipboardFormats;
        if present(u32::from(CF_UNICODETEXT.0)) {
            return Holds::Text;
        }
        // SAFETY: no preconditions.
        let formats = unsafe { CountClipboardFormats() };
        if formats == 0 {
            Holds::Nothing
        } else {
            Holds::Other
        }
    }

    /// Reports every clipboard change to `sink` (on the clipboard thread) while `gate` is open.
    /// While the gate is closed nothing is read. Replaces an earlier listener.
    pub fn watch(&self, gate: WatchGate, sink: ChangeSink) {
        let _ = self.call(move || {
            with_owner(|owner| owner.watch = Some(Watch { gate, sink }));
        });
    }

    /// Empties the clipboard if it holds exactly `text` as `CF_UNICODETEXT`. Whether it did.
    pub fn clear_if_text(&mut self, text: &str) -> bool {
        let expected = text.to_owned();
        self.call(move || clear_if_text_job(&expected))
            .unwrap_or(false)
    }

    /// The clipboard sequence number (`GetClipboardSequenceNumber`), which changes whenever the
    /// contents do; `None` if the clipboard thread is not running.
    pub fn sequence_number(&mut self) -> Option<u32> {
        // SAFETY: no preconditions.
        self.call(|| unsafe { GetClipboardSequenceNumber() }).ok()
    }

    /// Deletes the decrypted files that sensitive file pastes left in `%TEMP%\Snipdeck` (best
    /// effort: a file another app still has open stays until the next start). Folders of
    /// ordinary file items stay: the clipboard may still point to them. Called when the
    /// clipboard clear is due, on lock and on quit.
    ///
    /// Only the folders up to number `up_to` ([`pasted_files_made`](Self::pasted_files_made)) go:
    /// a later one may be on the clipboard still.
    pub fn forget_pasted_files(&mut self, up_to: u64) {
        // Deleting folders can take a while (a big file, a busy disk): not on the UI thread.
        match std::thread::Builder::new()
            .name("forget-paste-files".into())
            .spawn(move || forget_sensitive_paste_files(up_to))
        {
            // Kept so the quit can wait for it: the process would end under the deletion.
            Ok(handle) => {
                if let Some(earlier) = self.forgetting.replace(handle) {
                    let _ = earlier.join();
                }
            }
            Err(_) => forget_sensitive_paste_files(up_to),
        }
    }

    /// The number of the latest folder made for a sensitive file paste (0 before the first).
    #[must_use]
    pub fn pasted_files_made(&self) -> u64 {
        SENSITIVE_PASTE_DIRS.lock().map_or(0, |dirs| dirs.made())
    }

    /// Deletes every one of those folders, returning once the files are gone (the quit calls it,
    /// as the process would end under a background deletion).
    pub fn forget_pasted_files_waiting(&mut self) {
        if let Some(handle) = self.forgetting.take() {
            let _ = handle.join();
        }
        forget_sensitive_paste_files(u64::MAX);
    }

    /// The sequence number the content written at `sequence` has now (see
    /// [`win_formats::SameContent`]).
    pub fn sequence_now_of(&mut self, sequence: u32) -> u32 {
        self.call(move || with_owner(|owner| owner.same.now(sequence)))
            .ok()
            .flatten()
            .unwrap_or(sequence)
    }

    /// Empties the clipboard, whatever formats it holds, if its sequence number is still
    /// `sequence`. Whether it did.
    pub fn clear_if_sequence(&mut self, sequence: u32) -> bool {
        self.call(move || clear_if_sequence_job(sequence))
            .unwrap_or(false)
    }

    fn call<R: Send + 'static>(
        &self,
        job: impl FnOnce() -> R + Send + 'static,
    ) -> Result<R, Error> {
        let (reply, answer) = mpsc::sync_channel(1);
        let state = Arc::new(AtomicU8::new(JOB_PENDING));
        let job_state = Arc::clone(&state);
        self.jobs
            .send(Box::new(move || {
                let start = job_state.compare_exchange(
                    JOB_PENDING,
                    JOB_STARTED,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                );
                if start.is_ok() {
                    let _ = reply.send(job());
                }
            }))
            .map_err(|_| stopped())?;
        // SAFETY: PostMessageW only reads its arguments; posting to a window that no longer
        // exists fails cleanly instead of touching memory.
        unsafe { PostMessageW(Some(self.hwnd()), WM_RUN_JOBS, WPARAM(0), LPARAM(0)) }
            .map_err(|_| stopped())?;
        match answer.recv_timeout(REPLY_TIMEOUT) {
            Ok(result) => Ok(result),
            Err(RecvTimeoutError::Timeout) => {
                let cancel = state.compare_exchange(
                    JOB_PENDING,
                    JOB_CANCELLED,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                );
                Err(Error::Clipboard(if cancel.is_ok() {
                    "the clipboard thread is busy; nothing was done".into()
                } else {
                    // Already running (stuck in another app's render): it may still finish.
                    "the clipboard thread did not answer in time".into()
                }))
            }
            Err(RecvTimeoutError::Disconnected) => Err(stopped()),
        }
    }

    fn hwnd(&self) -> HWND {
        HWND(std::ptr::with_exposed_provenance_mut::<c_void>(self.window))
    }

    fn write(&mut self, payload: &Payload, mode: WriteMode) -> Result<u64, Error> {
        let held = self.latest_snapshot.upgrade();
        let entries = prepare(payload, &self.formats, &self.paste_root, held.as_deref())?;
        let formats = self.formats;
        // Only a paste has a snapshot taken just before its write.
        let fallback = held.filter(|_| mode.paste);
        let (generation, sequence) = self.call(move || {
            write_job(entries, mode, formats, fallback).map(|generation| {
                // SAFETY: no preconditions. Read here, on the clipboard thread and straight
                // after the write, so a later change by someone else is never mistaken for ours.
                (generation, unsafe { GetClipboardSequenceNumber() })
            })
        })??;
        self.written_sequence = Some(sequence);
        Ok(generation)
    }

    /// The clipboard sequence number right after the latest write of this clipboard, or `None`
    /// before any write.
    pub fn written_sequence(&self) -> Option<u32> {
        self.written_sequence
    }
}

/// How a write places its formats.
#[derive(Debug, Clone, Copy)]
struct WriteMode {
    /// A paste's transient write (not a kept copy): the snapshot taken just before is its
    /// fallback. Every write renders all its formats now (no delayed rendering: module docs).
    paste: bool,
    /// Carries the history, monitor and cloud markers.
    markers: bool,
}

impl Clipboard for WinClipboard {
    type Snapshot = Snapshot;
    type Written = Written;

    fn snapshot(&mut self) -> Result<Snapshot, Error> {
        let snapshot = self.call(snapshot_job)??;
        self.latest_snapshot = Arc::downgrade(&snapshot.data);
        Ok(snapshot)
    }

    fn write_transient(&mut self, payload: &Payload) -> Result<Written, Error> {
        let mode = WriteMode {
            paste: true,
            markers: true,
        };
        self.write(payload, mode)
            .map(|generation| Written { generation })
    }

    fn write_persistent(&mut self, payload: &Payload) -> Result<(), Error> {
        // A sensitive item stays out of history even when the user keeps it (SPEC §5.7).
        let mode = WriteMode {
            paste: false,
            markers: payload.is_private(),
        };
        self.write(payload, mode).map(|_| ())
    }

    /// Whether `written` is the current write and this window still owns the clipboard.
    fn write_confirmed(&mut self, written: &Written) -> bool {
        let generation = written.generation;
        self.call(move || {
            let Some(hwnd) = owner_hwnd() else {
                return false;
            };
            // SAFETY: no preconditions.
            let owner = unsafe { GetClipboardOwner() }.ok();
            owner == Some(hwnd)
                && with_owner(|owner| owner.ledger.generation() == generation) == Some(true)
        })
        .unwrap_or(false)
    }

    fn is_complete(&self, snapshot: &Snapshot) -> bool {
        !snapshot.is_incomplete()
    }

    fn restore(&mut self, snapshot: Snapshot, written: Written) -> Result<bool, Error> {
        let formats = self.formats;
        self.call(move || restore_job(&snapshot, written, formats))?
    }

    fn restore_forced(&mut self, snapshot: &Snapshot, sequence: u32) -> Result<PutBack, Error> {
        let formats = self.formats;
        let snapshot = Snapshot {
            data: Arc::clone(&snapshot.data),
        };
        self.call(move || restore_forced_job(&snapshot, sequence, formats))?
    }
}

impl Drop for WinClipboard {
    fn drop(&mut self) {
        // WM_CLOSE -> DestroyWindow, which sends WM_DESTROY, which ends the message loop. The
        // formats were rendered at the write, so they stay available after we exit.
        // SAFETY: as in `call`.
        let _ = unsafe { PostMessageW(Some(self.hwnd()), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        // The paste folders stay: a persistent CF_HDROP on the clipboard may point into one. The
        // next start removes them (see `WinClipboard::new`).
        // A thread stuck in another app's render is left behind rather than hanging the caller.
        match self.exited.recv_timeout(SHUTDOWN_WAIT) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => {
                if let Some(thread) = self.thread.take() {
                    let _ = thread.join();
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

fn stopped() -> Error {
    Error::Clipboard("the clipboard thread has stopped".into())
}

fn busy() -> Error {
    Error::Clipboard("another app is holding the clipboard".into())
}

fn os_error(op: &str, error: &windows::core::Error) -> Error {
    // The HRESULT bits, not the message: messages are localised and say nothing more.
    Error::Clipboard(format!(
        "{op} failed ({:#010x})",
        error.code().0.cast_unsigned()
    ))
}

/// Registered clipboard format ids (0 where registration failed: that format is skipped).
#[derive(Debug, Clone, Copy)]
struct Formats {
    html: u32,
    rtf: u32,
    png: u32,
    /// `FileGroupDescriptorW`: virtual files (Outlook attachments), which Recent skips.
    file_group: u32,
    drop_effect: u32,
    exclude_monitor: u32,
    viewer_ignore: u32,
    history: u32,
    cloud: u32,
    /// [`clipboard_watch::SOURCE_URL_FORMAT`]: only ever read, never written.
    source_url: u32,
}

impl Formats {
    fn register() -> Self {
        fn register(name: PCWSTR) -> u32 {
            // SAFETY: `name` is a NUL-terminated static string from `w!`.
            unsafe { RegisterClipboardFormatW(name) }
        }
        Self {
            html: register(w!("HTML Format")),
            rtf: register(w!("Rich Text Format")),
            png: register(w!("PNG")),
            file_group: register(w!("FileGroupDescriptorW")),
            drop_effect: register(w!("Preferred DropEffect")),
            exclude_monitor: register(w!("ExcludeClipboardContentFromMonitorProcessing")),
            viewer_ignore: register(w!("Clipboard Viewer Ignore")),
            history: register(w!("CanIncludeInClipboardHistory")),
            cloud: register(w!("CanUploadToCloudClipboard")),
            source_url: register(w!("Chromium internal source URL")),
        }
    }

    /// The four "keep me out" markers, `Clipboard Viewer Ignore` included (older viewers and
    /// managers read only that one).
    fn markers(self) -> [u32; 4] {
        [
            self.exclude_monitor,
            self.viewer_ignore,
            self.history,
            self.cloud,
        ]
    }
}

/// Bytes of one format, prepared before the write.
enum Source {
    Bytes(Vec<u8>),
    /// `CF_DIB` to make from these PNG bytes (see [`Source::ready`]).
    DibOf(Vec<u8>),
}

impl Source {
    /// Makes the bytes to place, on the clipboard thread and before the clipboard is opened: a
    /// big picture takes a while, and no other program can copy or paste meanwhile. `false` if
    /// they cannot be made (a bad PNG).
    fn ready(&mut self) -> bool {
        if let Self::DibOf(png) = self {
            let Some(dib) = win_formats::png_to_dib(png) else {
                return false;
            };
            // Dropping the PNG zeroes it.
            *self = Self::Bytes(dib);
        }
        true
    }

    /// The bytes to place, once [`ready`](Self::ready).
    fn bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Bytes(bytes) => Some(bytes),
            Self::DibOf(_) => None,
        }
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        match self {
            Self::Bytes(bytes) | Self::DibOf(bytes) => wipe(bytes),
        }
    }
}

struct Entry {
    format: u32,
    source: Source,
}

fn add(entries: &mut Vec<Entry>, format: u32, source: Source) {
    // The first representation of a format wins; 0 is a format that failed to register.
    if format != 0 && !entries.iter().any(|entry| entry.format == format) {
        entries.push(Entry { format, source });
    }
}

/// The clipboard formats for `payload`, primary first. Writes pasted files to disk.
fn prepare(
    payload: &Payload,
    formats: &Formats,
    paste_root: &Path,
    held: Option<&SnapshotData>,
) -> Result<Vec<Entry>, Error> {
    let mut entries = Vec::new();
    for data in payload.data() {
        match data {
            Data::Text(text) => add(
                &mut entries,
                u32::from(CF_UNICODETEXT.0),
                Source::Bytes(win_formats::unicode_text(text)),
            ),
            Data::Html(fragment) => {
                if let Some(bytes) = cf_html::build(fragment) {
                    add(&mut entries, formats.html, Source::Bytes(bytes));
                }
            }
            Data::Rtf(rtf) => add(&mut entries, formats.rtf, Source::Bytes(rtf.clone())),
            Data::Png(png) => {
                add(&mut entries, formats.png, Source::Bytes(png.clone()));
                add(
                    &mut entries,
                    u32::from(CF_DIB.0),
                    Source::DibOf(png.clone()),
                );
            }
            Data::Files(files) if !files.is_empty() => {
                let paths = write_paste_files(paste_root, files, payload.is_private(), held)?;
                let hdrop = win_formats::drop_files(&paths)
                    .ok_or_else(|| Error::Clipboard("a pasted file path is invalid".into()))?;
                add(&mut entries, u32::from(CF_HDROP.0), Source::Bytes(hdrop));
                add(
                    &mut entries,
                    formats.drop_effect,
                    Source::Bytes(DROPEFFECT_COPY.to_vec()),
                );
            }
            Data::Files(_) => {}
        }
    }
    if entries.is_empty() {
        return Err(Error::Clipboard("nothing to put on the clipboard".into()));
    }
    Ok(entries)
}

/// Where pasted files are written: `%USERPROFILE%\Snipdeck paste files` in a packaged (Store)
/// build, `%TEMP%\Snipdeck` otherwise.
///
/// A packaged build writes new files under `AppData` (which holds `%TEMP%`) into a private
/// per-package copy that other programs cannot see (Microsoft Learn, "Flexible virtualization"),
/// so a path on the clipboard into it would not exist for Explorer or a mail client. Outside
/// `AppData` the write is real. An unpackaged build has no such copy and keeps `%TEMP%`, as does
/// a packaged one with no profile folder. UNVERIFIED on a Store build until it runs there
/// (docs/packaging.md).
///
/// Each running copy has its own folder in it ([`win_formats::instance_paste_root`]).
fn paste_base() -> PathBuf {
    paste_base_for(
        super::package::is_packaged(),
        std::env::var_os("USERPROFILE"),
    )
}

fn paste_base_for(packaged: bool, profile: Option<std::ffi::OsString>) -> PathBuf {
    profile.filter(|p| packaged && !p.is_empty()).map_or_else(
        || std::env::temp_dir().join("Snipdeck"),
        |profile| PathBuf::from(profile).join("Snipdeck paste files"),
    )
}

/// Writes `files` into a fresh, randomly named `<root>\paste-<random>\` and returns
/// their UTF-16 paths. The previous folder is kept (the program it was pasted into may still read
/// it), and so are the ones `held` names, the clipboard about to be put back. Every other one is
/// removed first (best effort: a file still open stays until a later paste or the next start, see
/// [`remove_paste_files`]).
fn write_paste_files(
    root: &Path,
    files: &[FilePayload],
    sensitive: bool,
    held: Option<&SnapshotData>,
) -> Result<Vec<Vec<u16>>, Error> {
    let io = |error: std::io::Error| {
        Error::Clipboard(format!(
            "could not write the pasted files ({})",
            error.kind()
        ))
    };
    if !files
        .iter()
        .all(|file| win_formats::is_plain_file_name(&file.name))
    {
        return Err(Error::Clipboard("a pasted file name is invalid".into()));
    }
    fs::create_dir_all(root).map_err(io)?;
    let dropped = held.and_then(|held| {
        let format = u32::from(CF_HDROP.0);
        let (_, bytes) = held.formats.iter().find(|(f, _)| *f == format)?;
        Some(bytes.as_slice())
    });
    win_formats::remove_paste_dirs(root, &win_formats::paste_dirs_in_use(root, dropped));
    let dir = win_formats::claim_paste_dir(root, win_formats::os_random).map_err(io)?;
    if sensitive && let Ok(mut dirs) = SENSITIVE_PASTE_DIRS.lock() {
        dirs.add(root, &dir);
    }
    let mut paths = Vec::with_capacity(files.len());
    // Two files of the same name (from different folders) must both paste.
    let names =
        win_formats::distinct_names(&files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>());
    for (file, name) in files.iter().zip(&names) {
        let path = dir.join(name);
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(io)?;
        out.write_all(&file.bytes).map_err(io)?;
        paths.push(path.as_os_str().encode_wide().collect());
    }
    Ok(paths)
}

/// The paste folders that hold a sensitive item's decrypted files; only these are deleted when
/// the clipboard clear is due, so a plain file item the clipboard still points to keeps its files.
static SENSITIVE_PASTE_DIRS: std::sync::Mutex<win_formats::ListedPasteDirs> =
    std::sync::Mutex::new(win_formats::ListedPasteDirs::new());

/// Deletes the folders of sensitive pastes up to number `up_to` (see [`SENSITIVE_PASTE_DIRS`]).
fn forget_sensitive_paste_files(up_to: u64) {
    // Not under the lock: a use asks for it on the UI thread.
    let due = SENSITIVE_PASTE_DIRS
        .lock()
        .map_or_else(|_| Vec::new(), |mut dirs| dirs.take(up_to));
    let in_use = win_formats::remove_listed_paste_dirs(due);
    if let Ok(mut dirs) = SENSITIVE_PASTE_DIRS.lock() {
        dirs.put_back(in_use);
    }
}

/// Removes every pasted-file folder at the next start (not on exit: a persistent `CF_HDROP` may
/// still point into one), so decrypted bytes do not outlive the next run. Best effort; a file
/// another app still has open stays, and so do the folders of a copy that is running.
fn remove_paste_files(instance: &str) {
    let base = paste_base();
    let running = super::single_instance::is_running;
    win_formats::remove_left_paste_files(&base, instance, running);
    // Folders an earlier version left in %TEMP%.
    let temp = std::env::temp_dir().join("Snipdeck");
    if temp != base {
        win_formats::remove_left_paste_files(&temp, instance, running);
    }
}

/// Overwrites `bytes` with zeros in a way the optimiser may not remove.
fn wipe(bytes: &mut [u8]) {
    for byte in bytes.iter_mut() {
        // SAFETY: `byte` is a valid, aligned, exclusive reference to an initialised `u8`.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
    compiler_fence(Ordering::SeqCst);
}

// ---------------------------------------------------------------------------------------------
// Owner thread
// ---------------------------------------------------------------------------------------------

/// The owner window's state; only touched on the clipboard thread.
struct Owner {
    hwnd: HWND,
    ledger: OwnerLedger,
    /// The numbers the content on the clipboard had before our put-backs of it.
    same: win_formats::SameContent,
    /// The Recent inbox's listener, once installed with [`WinClipboard::watch`].
    watch: Option<Watch>,
    /// Another program's change that waits for [`CHANGE_TIMER`] to be reported.
    waiting: Option<SeenChange>,
}

/// A listener for clipboard changes and the switch that turns it on.
struct Watch {
    gate: WatchGate,
    sink: ChangeSink,
}

thread_local! {
    static OWNER: RefCell<Option<Owner>> = const { RefCell::new(None) };
}

/// Runs `f` on the owner state; `None` off the clipboard thread or while it is borrowed (which
/// the borrow rules in the module documentation rule out).
fn with_owner<R>(f: impl FnOnce(&mut Owner) -> R) -> Option<R> {
    OWNER.with(|cell| {
        let mut borrowed = cell.try_borrow_mut().ok()?;
        borrowed.as_mut().map(f)
    })
}

fn owner_thread(
    listening: &AtomicBool,
    jobs: &Receiver<Job>,
    ready: &Sender<Result<usize, ServiceError>>,
) {
    let hwnd = match create_owner_window() {
        Ok(hwnd) => hwnd,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    OWNER.with(|cell| {
        *cell.borrow_mut() = Some(Owner {
            hwnd,
            ledger: OwnerLedger::default(),
            same: win_formats::SameContent::default(),
            watch: None,
            waiting: None,
        });
    });
    // Without the listener a render's possible bump on close goes unrecorded and the restore
    // after it is refused (the safe side), so a failure here is not fatal.
    // SAFETY: `hwnd` is the live window this thread just created.
    let registered = unsafe { AddClipboardFormatListener(hwnd) }.is_ok();
    listening.store(registered, Ordering::Release);
    let _ = ready.send(Ok(hwnd.0.expose_provenance()));

    let mut msg = MSG::default();
    loop {
        // SAFETY: `msg` is a valid MSG to write into; a None filter reads this thread's queue.
        let got = unsafe { GetMessageW(&raw mut msg, None, 0, 0) };
        if got.0 == 0 || got.0 == -1 {
            break; // WM_QUIT, or an error that would repeat forever.
        }
        if msg.message == WM_RUN_JOBS && msg.hwnd == hwnd {
            while let Ok(job) = jobs.try_recv() {
                // A panicking job drops its reply sender: the caller gets an error.
                let _ = catch_unwind(AssertUnwindSafe(job));
            }
            continue;
        }
        // SAFETY: `msg` was filled by GetMessageW.
        unsafe { DispatchMessageW(&raw const msg) };
    }
    // Dropping the state zeroes any payload copy still held.
    OWNER.with(|cell| drop(cell.borrow_mut().take()));
}

fn create_owner_window() -> Result<HWND, ServiceError> {
    // SAFETY: None asks for the handle of the running executable; nothing is freed later.
    let module = unsafe { GetModuleHandleW(None) }
        .map_err(|e| ServiceError::from_windows("GetModuleHandleW", &e))?;
    let class = WNDCLASSEXW {
        cbSize: u32::try_from(size_of::<WNDCLASSEXW>())
            .map_err(|_| ServiceError::Unavailable("WNDCLASSEXW size"))?,
        lpfnWndProc: Some(owner_wndproc),
        hInstance: module.into(),
        lpszClassName: CLASS_NAME,
        ..WNDCLASSEXW::default()
    };
    // SAFETY: `class` is fully initialised and its class name is a static string.
    if unsafe { RegisterClassExW(&raw const class) } == 0 {
        let error = windows::core::Error::from_thread();
        // A second WinClipboard in the same process reuses the class.
        if error.code() != HRESULT::from_win32(ERROR_CLASS_ALREADY_EXISTS.0) {
            return Err(ServiceError::from_windows("RegisterClassExW", &error));
        }
    }
    // SAFETY: the class is registered with `owner_wndproc`; HWND_MESSAGE makes a message-only
    // window that is never shown, has no parent to outlive and is destroyed on this thread.
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS_NAME,
            w!("Snipdeck clipboard"),
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(module.into()),
            None,
        )
    }
    .map_err(|e| ServiceError::from_windows("CreateWindowExW", &e))
}

/// The owner window procedure. It must not unwind into Windows: every handler runs under
/// `catch_unwind`, and a panic falls back to `DefWindowProcW`.
unsafe extern "system" fn owner_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let handled = catch_unwind(AssertUnwindSafe(|| match msg {
        WM_DESTROYCLIPBOARD => {
            with_owner(|owner| owner.ledger.destroyed());
            true
        }
        WM_CLIPBOARDUPDATE => {
            change_seen(hwnd);
            true
        }
        WM_TIMER if wparam.0 == CHANGE_TIMER => {
            report_waiting_change(hwnd);
            true
        }
        WM_DESTROY => {
            // SAFETY: `hwnd` is this live window; removing a listener that was never added fails
            // harmlessly. PostQuitMessage only posts to this thread's queue.
            unsafe {
                let _ = RemoveClipboardFormatListener(hwnd);
                PostQuitMessage(0);
            }
            true
        }
        _ => false,
    }));
    if matches!(handled, Ok(true)) {
        LRESULT(0)
    } else {
        // SAFETY: forwarding the unmodified message to the default procedure.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

/// Lets another program finish its copy before the listener reads it; a further change starts the
/// wait again. Our own write is not read, so it is reported at once. Who copied is noted now: that
/// program may be gone after the wait. So is the gate: what is copied while it is closed stays out,
/// also when it opens before the wait is over.
fn change_seen(hwnd: HWND) {
    // A change that still waits is replaced by this one.
    with_owner(|owner| owner.waiting = None);
    // SAFETY: `hwnd` is this thread's live window; a timer that is not set is fine.
    let _ = unsafe { KillTimer(Some(hwnd), CHANGE_TIMER) };
    if clipboard_owner() == Some(hwnd) {
        report_change(hwnd, None);
        return;
    }
    let open = with_owner(|owner| owner.watch.as_ref().is_some_and(|w| w.gate.is_open()));
    if open != Some(true) {
        return;
    }
    let seen = SeenChange {
        // Before the owner, so that a change in between is seen as another one.
        // SAFETY: no preconditions.
        sequence: unsafe { GetClipboardSequenceNumber() },
        source_app: clipboard_owner().and_then(super::target::window_exe_name),
    };
    // SAFETY: `hwnd` is this thread's live window; no callback, so WM_TIMER is posted to it.
    if unsafe { SetTimer(Some(hwnd), CHANGE_TIMER, CHANGE_SETTLE_MS, None) } == 0 {
        report_change(hwnd, Some(seen));
    } else {
        with_owner(|owner| owner.waiting = Some(seen));
    }
}

/// Reports the change that [`change_seen`] left alone, if there is one.
fn report_waiting_change(hwnd: HWND) {
    if let Some(seen) = with_owner(|owner| owner.waiting.take()).flatten() {
        // SAFETY: `hwnd` is this thread's live window; a timer that is gone already is fine.
        let _ = unsafe { KillTimer(Some(hwnd), CHANGE_TIMER) };
        report_change(hwnd, Some(seen));
    }
}

/// Hands the change to the Recent inbox's listener, if one is installed and switched on. `seen` is
/// what was noted when the change was announced.
fn report_change(hwnd: HWND, seen: Option<SeenChange>) {
    // Taken out for the call, so the listener runs with no borrow of the owner state held.
    let Some(watch) = with_owner(|owner| owner.watch.take()).flatten() else {
        return;
    };
    if watch.gate.is_open() {
        (watch.sink)(observe_change(hwnd, seen));
    }
    with_owner(|owner| {
        if owner.watch.is_none() {
            owner.watch = Some(watch);
        }
    });
}

/// Reads who changed the clipboard and what it holds, unless the source asked to be left out
/// (`ExcludeClipboardContentFromMonitorProcessing`, `Clipboard Viewer Ignore`,
/// `CanIncludeInClipboardHistory` = 0, `CanUploadToCloudClipboard` = 0, or a copy made on a
/// browser's password page, all read with the clipboard open): then
/// the text is never read. Our own writes are reported as `own` and not read either.
fn observe_change(hwnd: HWND, seen: Option<SeenChange>) -> ClipboardChange {
    let formats = Formats::register();
    let own = || ClipboardChange {
        own: true,
        ..ClipboardChange::default()
    };
    // Asked first without opening: our own write is about to be pasted, and its Target must not
    // find the clipboard taken.
    if clipboard_owner() == Some(hwnd) {
        return own();
    }
    let Some(open) = OpenGuard::open(hwnd, READ_OPEN_BUDGET) else {
        return ClipboardChange::default();
    };
    // Asked again now that it cannot change: another program may have copied since, and what is
    // read below is that program's.
    let owner = clipboard_owner();
    if owner == Some(hwnd) {
        return own();
    }
    // SAFETY: no preconditions; the clipboard is open by this thread, so it cannot change.
    let sequence = unsafe { GetClipboardSequenceNumber() };
    let mut change = ClipboardChange {
        source_app: owner
            .and_then(super::target::window_exe_name)
            .or_else(|| seen.and_then(|seen| seen.source_of(sequence))),
        ..ClipboardChange::default()
    };
    if owner.is_some_and(|owner| is_hung(hwnd, owner)) {
        return change;
    }
    // The markers are read with the clipboard open, and before any text is copied: a password
    // manager can set them after a cheap check made before the open (which may retry for a
    // while) and the content must not be taken in that gap. Nothing is read before this point.
    if clipboard_watch::excluded_by_markers(read_markers(&formats)) {
        change.excluded_format = true;
        return change;
    }
    // SAFETY: no preconditions.
    if unsafe { IsClipboardFormatAvailable(u32::from(CF_UNICODETEXT.0)) }.is_ok() {
        // SAFETY: the clipboard is open by this thread; the handle stays owned by the system.
        if let Ok(handle) = unsafe { GetClipboardData(u32::from(CF_UNICODETEXT.0)) }
            && let Some(mut bytes) = read_global(HGLOBAL(handle.0), READ_TEXT_LIMIT)
        {
            change.text = Some(win_formats::from_unicode_text(&bytes));
            wipe(&mut bytes);
        }
    }
    // Only after the marker gate above, with the clipboard still open: the formatted flavours
    // ride along with text; with no text, copied files come first (Explorer), then a picture.
    // Virtual files (no real path to keep) are skipped, a picture next to them is not.
    if change.text.is_some() {
        let mut html = read_format(formats.html, RICH_FLAVOUR_LIMIT);
        let mut rtf = read_format(formats.rtf, RICH_FLAVOUR_LIMIT);
        (change.html, change.rtf) = clipboard_watch::rich_flavours(html.as_deref(), rtf.as_deref());
        if let Some(rtf) = rtf.as_mut() {
            wipe(rtf);
        }
        if let Some(html) = html.as_mut() {
            wipe(html);
        }
    } else {
        if !present(formats.file_group)
            && let win_formats::ClipFiles::Files(paths) = read_files_open()
        {
            change.files = paths;
        }
        if change.files.is_empty() {
            let image = read_image_open(formats.png);
            drop(open);
            change.image = image.and_then(win_formats::ClipImage::into_png);
        }
    }
    change
}

/// Whether a registered format is on the clipboard. A format id of 0 is not asked about.
fn present(format: u32) -> bool {
    // SAFETY: no preconditions.
    format != 0 && unsafe { IsClipboardFormatAvailable(format) }.is_ok()
}

/// The bytes of one format of the open clipboard; `None` if absent or over `limit`.
fn read_format(format: u32, limit: usize) -> Option<Vec<u8>> {
    if !present(format) {
        return None;
    }
    // SAFETY: the clipboard is open by this thread; the handle stays owned by the system.
    let handle = unsafe { GetClipboardData(format) }.ok()?;
    read_global(HGLOBAL(handle.0), limit)
}

/// Reads every "keep me out of history" marker. The clipboard must be open by this thread.
fn read_markers(formats: &Formats) -> clipboard_watch::Markers {
    // Asked for only when it is there (`read_format`): asking for an absent format can make the
    // system synthesise one, and none of these is a standard format.
    let value = |format: u32| read_format(format, 16).and_then(|b| clipboard_watch::dword(&b));
    clipboard_watch::Markers {
        exclude_from_monitoring: present(formats.exclude_monitor),
        viewer_ignore: present(formats.viewer_ignore),
        can_include_in_history: value(formats.history),
        can_upload_to_cloud: value(formats.cloud),
        from_password_page: read_format(formats.source_url, clipboard_watch::SOURCE_URL_LIMIT)
            .is_some_and(|b| clipboard_watch::source_is_password_page(&b)),
    }
}

fn owner_hwnd() -> Option<HWND> {
    with_owner(|owner| owner.hwnd)
}

fn write_job(
    mut entries: Vec<Entry>,
    mode: WriteMode,
    formats: Formats,
    fallback: Option<Arc<SnapshotData>>,
) -> Result<u64, Error> {
    let hwnd = owner_hwnd().ok_or_else(stopped)?;
    entries.retain_mut(|entry| entry.source.ready());
    // What the user copied just now goes to Recent before this write replaces it.
    report_waiting_change(hwnd);
    let open = OpenGuard::open(hwnd, WRITE_OPEN_BUDGET).ok_or_else(busy)?;
    // The snapshot is a valid fallback only if nothing changed since it was taken.
    // SAFETY: no preconditions.
    let sequence_now = unsafe { GetClipboardSequenceNumber() };
    let fallback = fallback.filter(|snapshot| snapshot.sequence == sequence_now);
    // Makes us the owner. If we already were, this sends us WM_DESTROYCLIPBOARD right now, which
    // zeroes the previous write's bytes.
    // SAFETY: the clipboard is open by this thread with our window as the owner.
    unsafe { EmptyClipboard() }.map_err(|e| os_error("EmptyClipboard", &e))?;
    let generation = with_owner(|owner| owner.ledger.begin_write()).ok_or_else(stopped)?;

    let mut placed = 0usize;
    for entry in &entries {
        if entry
            .source
            .bytes()
            .is_some_and(|bytes| set_now(entry.format, bytes))
        {
            placed += 1;
        }
    }
    if placed == 0 {
        // Do not leave the clipboard empty: put the user's previous content back if we have it.
        if let Some(snapshot) = &fallback {
            let _ = put_back(snapshot, formats);
        }
        drop(open);
        if let Some(snapshot) = &fallback {
            note_put_back(hwnd, snapshot.sequence);
        }
        return Err(Error::Clipboard(
            "Windows refused every clipboard format".into(),
        ));
    }
    if mode.markers {
        set_markers(formats);
    }
    drop(entries); // Source::drop zeroes the bytes: Windows has its own copy.
    drop(open);
    // Read after CloseClipboard, so a bump on close counts as ours. If another app changed the
    // clipboard in between, it emptied it first and we have lost ownership, which the restore
    // check sees.
    // SAFETY: no preconditions.
    let sequence = unsafe { GetClipboardSequenceNumber() };
    with_owner(|owner| owner.ledger.wrote(sequence));
    Ok(generation)
}

/// The clipboard's owner. While the clipboard is open it cannot change.
fn clipboard_owner() -> Option<HWND> {
    // SAFETY: no preconditions; fails when nobody owns the clipboard.
    unsafe { GetClipboardOwner() }.ok()
}

/// Whether `owner` is another program that is not responding: it would block every
/// `GetClipboardData` for a format it promised, and with it this thread and the next paste.
fn is_hung(hwnd: HWND, owner: HWND) -> bool {
    // SAFETY: IsHungAppWindow only inspects the window; any handle value is accepted.
    owner != hwnd && unsafe { IsHungAppWindow(owner) }.as_bool()
}

/// Opens the clipboard to read from it; `None` if it stays busy or its owner does not respond.
fn open_to_read(hwnd: HWND) -> Option<OpenGuard> {
    let open = OpenGuard::open(hwnd, READ_OPEN_BUDGET)?;
    (!clipboard_owner().is_some_and(|owner| is_hung(hwnd, owner))).then_some(open)
}

/// The name of a registered format; `None` for a standard one.
fn format_name(format: u32) -> Option<String> {
    // Longer than any name that is compared with it: a longer one arrives cut, and matches none.
    let mut name = [0u16; 64];
    // SAFETY: the buffer is valid for its length, which the binding passes; 0 for a standard
    // format or any failure.
    let len = unsafe { GetClipboardFormatNameW(format, &mut name) };
    let len = usize::try_from(len).ok().filter(|len| *len > 0)?;
    Some(String::from_utf16_lossy(name.get(..len)?))
}

fn snapshot_job() -> Result<Snapshot, Error> {
    let hwnd = owner_hwnd().ok_or_else(stopped)?;
    let open = OpenGuard::open(hwnd, SNAPSHOT_OPEN_BUDGET).ok_or_else(busy)?;
    let raw_owner = clipboard_owner();
    if raw_owner.is_some_and(|owner| is_hung(hwnd, owner)) {
        return Err(Error::Clipboard(
            "the app that owns the clipboard is not responding".into(),
        ));
    }
    // SAFETY: no preconditions; the clipboard is open by this thread.
    let found_at = unsafe { GetClipboardSequenceNumber() };
    let mut formats = Vec::new();
    let mut budget = win_formats::SnapshotBudget::new(SNAPSHOT_LIMIT);
    let mut format = 0;
    loop {
        // SAFETY: the clipboard is open by this thread.
        format = unsafe { EnumClipboardFormats(format) };
        if format == 0 {
            break;
        }
        if win_formats::is_unkeepable_format(format)
            || format_name(format).is_some_and(|name| win_formats::is_ole_plumbing(&name))
        {
            budget.missed_softly();
            continue;
        }
        if !win_formats::is_memory_format(format) {
            continue;
        }
        // Makes the owner render a delayed format (it may be our own window: same thread, so
        // the window procedure runs inside this call; no state is borrowed here).
        // SAFETY: the clipboard is open by this thread; the handle stays owned by the system.
        let Ok(handle) = (unsafe { GetClipboardData(format) }) else {
            budget.missed_softly();
            continue;
        };
        // SAFETY: as above; only the size of the live global block is read.
        if unsafe { GlobalSize(HGLOBAL(handle.0)) } == 0 {
            continue;
        }
        if let Some(bytes) = read_global(HGLOBAL(handle.0), budget.room()) {
            budget.took(bytes.len());
            formats.push((format, bytes));
        } else {
            budget.missed();
        }
    }
    // After the renders above, which bump it; nobody else can change it while we hold it open.
    // SAFETY: no preconditions.
    let sequence = unsafe { GetClipboardSequenceNumber() };
    if sequence != found_at {
        // Rendered, not changed: a clear that waits for the content finds it by either number.
        with_owner(|owner| owner.same.put_back(found_at, sequence));
    }
    // Read from the clipboard itself, not from `formats`: a marker with no bytes, or one the
    // budget had no room left for, is not among them.
    let markers = read_markers(&Formats::register());
    drop(open);
    // The markers on our own untouched restore of an ordinary copy are ours, not the source's.
    let excluded = with_owner(|owner| {
        owner.ledger.excludes(
            clipboard_watch::excluded_by_markers(markers),
            raw_owner == Some(hwnd),
            sequence,
        )
    })
    .unwrap_or_else(|| clipboard_watch::excluded_by_markers(markers));
    Ok(Snapshot {
        data: Arc::new(SnapshotData {
            formats,
            sequence,
            incomplete: budget.incomplete(),
            excluded,
        }),
    })
}

fn restore_job(snapshot: &Snapshot, written: Written, formats: Formats) -> Result<bool, Error> {
    let hwnd = owner_hwnd().ok_or_else(stopped)?;
    let open = OpenGuard::open(hwnd, RESTORE_OPEN_BUDGET).ok_or_else(busy)?;
    // While we hold the clipboard nobody can change it.
    drain_clipboard_updates(hwnd);
    // SAFETY: no preconditions; the clipboard is open by this thread.
    let still_owner = unsafe { GetClipboardOwner() }.ok() == Some(hwnd);
    // SAFETY: no preconditions.
    let sequence = unsafe { GetClipboardSequenceNumber() };
    let check = with_owner(|owner| {
        owner
            .ledger
            .check(written.generation, still_owner, sequence)
    })
    .ok_or_else(stopped)?;
    if !check.unchanged() {
        return Ok(false);
    }
    // SAFETY: the clipboard is open by this thread with our window as the owner. This sends us
    // WM_DESTROYCLIPBOARD, which zeroes the item's bytes.
    unsafe { EmptyClipboard() }.map_err(|e| os_error("EmptyClipboard", &e))?;
    // The restore is a write of its own: the old Written no longer matches anything.
    with_owner(|owner| {
        owner.ledger.begin_write();
        owner.ledger.restored(snapshot.data.excluded);
    });
    let whole = put_back(&snapshot.data, formats);
    drop(open);
    note_put_back(hwnd, snapshot.data.sequence);
    if !whole {
        // Reported, so the paste says the earlier clipboard is not back (and a sensitive item
        // that stayed is cleared like a copy). Unverified on Windows.
        return Err(Error::Clipboard(
            "a format of the earlier clipboard could not be put back".into(),
        ));
    }
    Ok(true)
}

/// Puts `snapshot` back although the clipboard changed since (the Target copied the selection at
/// our request), but only over the content numbered `sequence`. Unverified on Windows.
fn restore_forced_job(
    snapshot: &Snapshot,
    sequence: u32,
    formats: Formats,
) -> Result<PutBack, Error> {
    let hwnd = owner_hwnd().ok_or_else(stopped)?;
    let open = OpenGuard::open(hwnd, RESTORE_OPEN_BUDGET).ok_or_else(busy)?;
    drain_clipboard_updates(hwnd);
    // Checked with the clipboard open, so nothing can change it between the check and the write.
    // SAFETY: no preconditions.
    if unsafe { GetClipboardSequenceNumber() } != sequence {
        return Ok(PutBack::Changed);
    }
    // SAFETY: the clipboard is open by this thread with our window as the owner.
    unsafe { EmptyClipboard() }.map_err(|e| os_error("EmptyClipboard", &e))?;
    with_owner(|owner| {
        owner.ledger.begin_write();
        owner.ledger.restored(snapshot.data.excluded);
    });
    let whole = put_back(&snapshot.data, formats);
    drop(open);
    let ours = note_put_back(hwnd, snapshot.data.sequence);
    Ok(match ours {
        _ if whole => PutBack::Whole,
        Some(now) => PutBack::Partly(now),
        // Somebody copied right after: the number is theirs.
        None => PutBack::Changed,
    })
}

/// Records the clipboard's sequence number, read after the write was closed, as ours, and as the
/// new number of the content the snapshot found at `from` (also when only part of it went back:
/// that part is still the same content). Not the second when the clipboard has another owner by
/// now, whose number this may be: then the answer is `None`.
fn note_put_back(hwnd: HWND, from: u32) -> Option<u32> {
    // SAFETY: no preconditions. The owner is read after the number: still ours means nobody
    // emptied the clipboard before the number was read.
    let (sequence, ours) = unsafe {
        (
            GetClipboardSequenceNumber(),
            GetClipboardOwner().ok() == Some(hwnd),
        )
    };
    with_owner(|owner| {
        owner.ledger.wrote(sequence);
        if ours {
            owner.same.put_back(from, sequence);
        }
    });
    ours.then_some(sequence)
}

/// Places `snapshot`'s formats now, with the markers (unless it is empty). The clipboard must be
/// open by this thread and emptied. `false` if any format failed to write.
fn put_back(snapshot: &SnapshotData, formats: Formats) -> bool {
    let markers = formats.markers();
    let mut whole = true;
    for (format, bytes) in &snapshot.formats {
        if !markers.contains(format) {
            whole &= set_now(*format, bytes);
        }
    }
    if !snapshot.formats.is_empty() {
        set_markers(formats);
    }
    whole
}

fn set_markers(formats: Formats) {
    for marker in formats.markers() {
        if marker != 0 {
            set_now(marker, &MARKER_DWORD_ZERO);
        }
    }
}

fn read_text_job() -> Option<String> {
    let hwnd = owner_hwnd()?;
    let _open = open_to_read(hwnd)?;
    // SAFETY: the clipboard is open by this thread; the handle stays owned by the system.
    let handle = unsafe { GetClipboardData(u32::from(CF_UNICODETEXT.0)) }.ok()?;
    let mut bytes = read_global(HGLOBAL(handle.0), READ_TEXT_LIMIT)?;
    let text = win_formats::from_unicode_text(&bytes);
    wipe(&mut bytes);
    Some(text)
}

fn read_rich_job(formats: &Formats) -> clipboard_watch::RichClip {
    let Some(hwnd) = owner_hwnd() else {
        return clipboard_watch::RichClip::default();
    };
    let Some(_open) = open_to_read(hwnd) else {
        return clipboard_watch::RichClip::default();
    };
    let mut clip = clipboard_watch::RichClip::default();
    // The markers are read first: a password manager's copy is never read (UNVERIFIED on Windows).
    // Not the ones Snipdeck stamped on its own restore of an ordinary copy: that is the user's
    // text, back on the clipboard, and capturing it is what was asked.
    let markers = clipboard_watch::excluded_by_markers(read_markers(formats));
    // SAFETY: no preconditions; the clipboard is open by this thread.
    let still_owner = unsafe { GetClipboardOwner() }.ok() == Some(hwnd);
    // SAFETY: no preconditions.
    let sequence = unsafe { GetClipboardSequenceNumber() };
    let excluded = with_owner(|owner| owner.ledger.excludes(markers, still_owner, sequence))
        .unwrap_or(markers);
    if excluded {
        clip.excluded = true;
        return clip;
    }
    // SAFETY: the clipboard is open by this thread; the handle stays owned by the system.
    if let Ok(handle) = unsafe { GetClipboardData(u32::from(CF_UNICODETEXT.0)) }
        && let Some(mut bytes) = read_global(HGLOBAL(handle.0), READ_TEXT_LIMIT)
    {
        clip.text = Some(win_formats::from_unicode_text(&bytes));
        wipe(&mut bytes);
    }
    if clip.text.is_some() {
        let mut html = read_format(formats.html, RICH_FLAVOUR_LIMIT);
        let mut rtf = read_format(formats.rtf, RICH_FLAVOUR_LIMIT);
        (clip.html, clip.rtf) = clipboard_watch::rich_flavours(html.as_deref(), rtf.as_deref());
        for bytes in [html.as_mut(), rtf.as_mut()].into_iter().flatten() {
            wipe(bytes);
        }
    }
    clip
}

fn read_png_job(png_format: u32) -> Option<Vec<u8>> {
    let hwnd = owner_hwnd()?;
    let open = open_to_read(hwnd)?;
    let image = read_image_open(png_format);
    drop(open);
    image?.into_png()
}

/// The picture on the clipboard, which is already open by this thread: only copied, so that the
/// caller closes the clipboard before the slow conversion.
fn read_image_open(png_format: u32) -> Option<win_formats::ClipImage> {
    let read = |format: u32| -> Option<Vec<u8>> {
        // SAFETY: the clipboard is open by this thread; the handle stays owned by the system.
        let handle = unsafe { GetClipboardData(format) }.ok()?;
        read_global(HGLOBAL(handle.0), READ_IMAGE_LIMIT)
    };
    if png_format != 0
        && let Some(png) = read(png_format)
    {
        return Some(win_formats::ClipImage::Png(png));
    }
    let mut last = 0;
    let listed = std::iter::from_fn(|| {
        // SAFETY: the clipboard is open by this thread; 0 at the end or on failure.
        last = unsafe { EnumClipboardFormats(last) };
        (last != 0).then_some(last)
    });
    win_formats::dibs_in_order(listed)
        .into_iter()
        .find_map(|format| read(format).filter(|dib| win_formats::is_readable_dib(dib)))
        .map(win_formats::ClipImage::Dib)
}

fn read_files_job() -> win_formats::ClipFiles {
    let none = || win_formats::ClipFiles::Files(Vec::new());
    let Some(hwnd) = owner_hwnd() else {
        return none();
    };
    let Some(_open) = open_to_read(hwnd) else {
        return none();
    };
    read_files_open()
}

/// [`read_files_job`] with the clipboard already open by this thread.
fn read_files_open() -> win_formats::ClipFiles {
    let none = || win_formats::ClipFiles::Files(Vec::new());
    // SAFETY: the clipboard is open by this thread; the handle stays owned by the system.
    let Ok(handle) = (unsafe { GetClipboardData(u32::from(CF_HDROP.0)) }) else {
        return none();
    };
    // SAFETY: `handle` is a live global block while the clipboard is open.
    if unsafe { GlobalSize(HGLOBAL(handle.0)) } > READ_FILES_LIMIT {
        return win_formats::ClipFiles::TooMany;
    }
    read_global(HGLOBAL(handle.0), READ_FILES_LIMIT)
        .map_or_else(none, |bytes| win_formats::clip_files(&bytes))
}

fn clear_if_text_job(expected: &str) -> bool {
    let Some(hwnd) = owner_hwnd() else {
        return false;
    };
    let Some(_open) = OpenGuard::open(hwnd, WRITE_OPEN_BUDGET) else {
        return false;
    };
    if clipboard_owner().is_some_and(|owner| is_hung(hwnd, owner)) {
        return false;
    }
    // SAFETY: the clipboard is open by this thread; the handle stays owned by the system.
    let Ok(handle) = (unsafe { GetClipboardData(u32::from(CF_UNICODETEXT.0)) }) else {
        return false;
    };
    let Some(mut bytes) = read_global(HGLOBAL(handle.0), READ_TEXT_LIMIT) else {
        return false;
    };
    let same = win_formats::from_unicode_text(&bytes) == expected;
    wipe(&mut bytes);
    if !same {
        return false;
    }
    // SAFETY: the clipboard is open by this thread with our window as the owner.
    if unsafe { EmptyClipboard() }.is_err() {
        return false;
    }
    // The clear is a write of its own: an older Written no longer matches anything.
    with_owner(|owner| owner.ledger.begin_write());
    true
}

fn clear_if_sequence_job(sequence: u32) -> bool {
    let Some(hwnd) = owner_hwnd() else {
        return false;
    };
    let Some(_open) = OpenGuard::open(hwnd, WRITE_OPEN_BUDGET) else {
        return false;
    };
    // Checked with the clipboard open, so nothing can change it between the check and the clear.
    // SAFETY: no preconditions.
    if unsafe { GetClipboardSequenceNumber() } != sequence {
        return false;
    }
    // SAFETY: the clipboard is open by this thread with our window as the owner.
    if unsafe { EmptyClipboard() }.is_err() {
        return false;
    }
    // The clear is a write of its own: an older Written no longer matches anything.
    with_owner(|owner| owner.ledger.begin_write());
    true
}

/// Takes the `WM_CLIPBOARDUPDATE`s already queued for our window out of the queue (the Recent
/// listener does not hear of them). A foreign change among them is still caught: the ledger
/// compares sequence numbers, not messages.
fn drain_clipboard_updates(hwnd: HWND) {
    let mut msg = MSG::default();
    // SAFETY: `msg` is a valid MSG to write into; the filter only removes WM_CLIPBOARDUPDATE
    // for our window.
    while unsafe {
        PeekMessageW(
            &raw mut msg,
            Some(hwnd),
            WM_CLIPBOARDUPDATE,
            WM_CLIPBOARDUPDATE,
            PM_REMOVE,
        )
    }
    .as_bool()
    {
        // Dropped: the caller holds the clipboard open, and the listener's own open would close
        // it under the caller (the clipboard has no open count).
    }
}

/// Lets Windows deliver messages *sent* to this thread (a Target's `WM_RENDERFORMAT`) without
/// touching posted ones.
fn answer_sent_messages() {
    let mut msg = MSG::default();
    // SAFETY: `msg` is a valid MSG to write into; PM_NOREMOVE | PM_QS_SENDMESSAGE only
    // dispatches sent messages and leaves the queue as it is.
    let _ = unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE) };
}

/// The clipboard, open by this thread with our window as the owner-to-be; closed on drop.
struct OpenGuard;

impl OpenGuard {
    fn open(hwnd: HWND, budget: Duration) -> Option<Self> {
        let started = Instant::now();
        loop {
            // SAFETY: `hwnd` is our live window. It must not be NULL: after
            // OpenClipboard(NULL), EmptyClipboard leaves no owner and SetClipboardData fails.
            if unsafe { OpenClipboard(Some(hwnd)) }.is_ok() {
                return Some(Self);
            }
            if started.elapsed() >= budget {
                return None;
            }
            answer_sent_messages();
            std::thread::sleep(OPEN_RETRY_STEP);
        }
    }
}

impl Drop for OpenGuard {
    fn drop(&mut self) {
        // SAFETY: this thread opened the clipboard (the guard only exists after a successful
        // OpenClipboard) and every GlobalLock taken meanwhile has been unlocked.
        let _ = unsafe { CloseClipboard() };
    }
}

/// Places a copy of `bytes` as `format` now. The clipboard must be open by this thread.
fn set_now(format: u32, bytes: &[u8]) -> bool {
    Global::copy_of(bytes).is_some_and(|global| global.into_clipboard(format))
}

/// A movable global memory block we own until the clipboard takes it.
struct Global(HGLOBAL);

impl Global {
    /// A `GMEM_MOVEABLE` block (required by `SetClipboardData`) holding `bytes`, unlocked.
    fn copy_of(bytes: &[u8]) -> Option<Self> {
        // An empty block would be 0 bytes, which GlobalAlloc treats as discarded; use 1 zero.
        let flags = if bytes.is_empty() {
            GMEM_MOVEABLE | GMEM_ZEROINIT
        } else {
            GMEM_MOVEABLE
        };
        // SAFETY: GlobalAlloc has no memory-safety preconditions.
        let block = Self(unsafe { GlobalAlloc(flags, bytes.len().max(1)) }.ok()?);
        // SAFETY: `block.0` is a live movable block we own.
        let target = unsafe { GlobalLock(block.0) };
        if target.is_null() {
            return None; // `block` drops and is freed.
        }
        // SAFETY: the locked block is at least `bytes.len()` bytes and cannot overlap `bytes`,
        // which lives in Rust-owned memory.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), target.cast::<u8>(), bytes.len()) };
        // SAFETY: balances the GlobalLock above. It reports "error" when the lock count reaches
        // zero, which is the expected outcome.
        let _ = unsafe { GlobalUnlock(block.0) };
        Some(block)
    }

    /// Hands the block to the clipboard as `format`. On success the system owns it and we must
    /// not touch or free it; on failure it is still ours and is zeroed and freed here.
    fn into_clipboard(self, format: u32) -> bool {
        // SAFETY: the clipboard is open by this thread; the block is movable, unlocked and ours.
        let placed = unsafe { SetClipboardData(format, Some(HANDLE(self.0.0))) }.is_ok();
        if placed {
            std::mem::forget(self);
        }
        placed
    }
}

impl Drop for Global {
    fn drop(&mut self) {
        // The block is ours: never accepted by SetClipboardData. Zero it, then free it.
        // SAFETY: `self.0` is a live movable block we own and have not locked.
        let size = unsafe { GlobalSize(self.0) };
        // SAFETY: as above.
        let data = unsafe { GlobalLock(self.0) };
        if !data.is_null() {
            // SAFETY: the locked block is `size` writable bytes until GlobalUnlock below.
            unsafe { std::ptr::write_bytes(data.cast::<u8>(), 0, size) };
            compiler_fence(Ordering::SeqCst);
            // SAFETY: balances the GlobalLock above.
            let _ = unsafe { GlobalUnlock(self.0) };
        }
        // SAFETY: the block is ours and unlocked; it is not used after this.
        let _ = unsafe { GlobalFree(Some(self.0)) };
    }
}

/// Copies a clipboard memory handle's bytes; `None` if it is empty, larger than `limit`, or
/// cannot be locked. The handle stays owned by the system.
fn read_global(handle: HGLOBAL, limit: usize) -> Option<Vec<u8>> {
    // SAFETY: `handle` came from GetClipboardData for a memory format while the clipboard is
    // open by this thread, so it is a live global block.
    let size = unsafe { GlobalSize(handle) };
    if size == 0 || size > limit {
        return None;
    }
    // SAFETY: as above.
    let source = unsafe { GlobalLock(handle) };
    if source.is_null() {
        return None;
    }
    // SAFETY: the locked block is `size` readable bytes until GlobalUnlock below.
    let bytes = unsafe { std::slice::from_raw_parts(source.cast::<u8>(), size) }.to_vec();
    // SAFETY: balances the GlobalLock above.
    let _ = unsafe { GlobalUnlock(handle) };
    Some(bytes)
}

#[cfg(test)]
mod tests {
    //! These use the real clipboard, so they are ignored by default and serialised. Run on
    //! Windows with `cargo test -p snipdeck-platform -- --ignored clipboard`.

    /// The instance id the tests use; no running Snipdeck has it.
    const TEST_INSTANCE: &str = "00000000000000000000000000000000";

    #[test]
    fn paste_files_go_to_the_profile_only_when_packaged() {
        let profile = || Some(std::ffi::OsString::from(r"C:\Users\a"));
        assert_eq!(
            super::paste_base_for(true, profile()),
            std::path::PathBuf::from(r"C:\Users\a").join("Snipdeck paste files")
        );
        let temp = std::env::temp_dir().join("Snipdeck");
        assert_eq!(super::paste_base_for(false, profile()), temp);
        assert_eq!(super::paste_base_for(true, None), temp);
    }

    use std::sync::{Mutex, PoisonError};

    use super::*;

    static CLIPBOARD: Mutex<()> = Mutex::new(());

    fn text(s: &str) -> Payload {
        Payload::new(vec![Data::Text(s.into())]).unwrap()
    }

    fn has_format(clipboard: &WinClipboard, format: u32) -> bool {
        clipboard
            .call(move || {
                let hwnd = owner_hwnd()?;
                let _open = open_to_read(hwnd)?;
                let mut current = 0;
                loop {
                    // SAFETY: the clipboard is open by this thread.
                    current = unsafe { EnumClipboardFormats(current) };
                    if current == 0 || current == format {
                        return Some(current == format);
                    }
                }
            })
            .ok()
            .flatten()
            .unwrap_or(false)
    }

    #[test]
    #[ignore = "uses the real Windows clipboard"]
    fn persistent_text_reads_back_without_markers() {
        let _lock = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
        let mut clipboard = WinClipboard::new(TEST_INSTANCE).unwrap();
        clipboard.write_persistent(&text("hello ü")).unwrap();
        assert_eq!(clipboard.read_text().as_deref(), Some("hello ü"));
        assert!(!has_format(&clipboard, clipboard.formats.history));
    }

    #[test]
    #[ignore = "uses the real Windows clipboard"]
    fn a_private_kept_copy_carries_the_markers() {
        let _lock = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
        let mut clipboard = WinClipboard::new(TEST_INSTANCE).unwrap();
        clipboard
            .write_persistent(&text("secret").private())
            .unwrap();
        for marker in clipboard.formats.markers() {
            assert!(has_format(&clipboard, marker));
        }
    }

    /// PRIVACY-11. UNVERIFIED on Windows (needs the real clipboard).
    #[test]
    #[ignore = "uses the real Windows clipboard"]
    fn a_private_copy_carries_the_viewer_ignore_marker() {
        let _lock = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
        let mut clipboard = WinClipboard::new(TEST_INSTANCE).unwrap();
        assert!(
            clipboard
                .formats
                .markers()
                .contains(&clipboard.formats.viewer_ignore)
        );
        clipboard
            .write_persistent(&text("secret").private())
            .unwrap();
        assert!(has_format(&clipboard, clipboard.formats.viewer_ignore));
        let written = clipboard
            .write_transient(&text("secret").private())
            .unwrap();
        let _ = written;
        assert!(has_format(&clipboard, clipboard.formats.viewer_ignore));
    }

    /// The owner's bug of 2026-12-08: Chromium drops a paste whose clipboard sequence number
    /// changes while it reads. Reading the item must not change it (no delayed rendering).
    #[test]
    #[ignore = "uses the real Windows clipboard"]
    fn reading_a_transient_write_leaves_the_sequence_number_alone() {
        let _lock = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
        let mut clipboard = WinClipboard::new(TEST_INSTANCE).unwrap();
        let mut reader = WinClipboard::new(TEST_INSTANCE).unwrap();
        let _written = clipboard
            .write_transient(
                &Payload::new(vec![
                    Data::Html("<b>item</b>".into()),
                    Data::Text("item".into()),
                ])
                .unwrap(),
            )
            .unwrap();
        let before = reader.sequence_number();
        assert_eq!(reader.read_text().as_deref(), Some("item"));
        assert_eq!(reader.sequence_number(), before);
    }

    /// What `OleSetClipboard` and `OleFlushClipboard` do: promise the text, then open the
    /// clipboard again to put the text there, without looking at messages in between. Answers
    /// how long the second open took.
    fn copy_with_a_promise(content: &'static str) -> Duration {
        std::thread::spawn(move || {
            let hwnd = create_owner_window().unwrap();
            let open = OpenGuard::open(hwnd, Duration::from_secs(1)).unwrap();
            // SAFETY: the clipboard is open by this thread with its own window; no handle is
            // passed, which promises the format.
            unsafe {
                EmptyClipboard().unwrap();
                let _ = SetClipboardData(u32::from(CF_UNICODETEXT.0), None);
            }
            drop(open);
            std::thread::sleep(Duration::from_millis(20));
            let started = Instant::now();
            // SAFETY: `hwnd` is this thread's live window.
            while unsafe { OpenClipboard(Some(hwnd)) }.is_err() {
                assert!(started.elapsed() < Duration::from_secs(3), "never free");
                std::thread::sleep(Duration::from_millis(5));
            }
            let took = started.elapsed();
            let open = OpenGuard;
            // SAFETY: the clipboard is open by this thread.
            unsafe { EmptyClipboard() }.unwrap();
            let units: Vec<u8> = content
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect();
            assert!(set_now(u32::from(CF_UNICODETEXT.0), &units));
            drop(open);
            // The change is announced while this window is still there; it goes before the read.
            std::thread::sleep(Duration::from_millis(40));
            took
        })
        .join()
        .unwrap()
    }

    #[test]
    #[ignore = "uses the real Windows clipboard"]
    fn the_listener_lets_another_program_finish_its_copy() {
        let _lock = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
        let mut clipboard = WinClipboard::new(TEST_INSTANCE).unwrap();
        let gate = WatchGate::new();
        gate.set(true);
        let (sink, seen) = mpsc::channel();
        clipboard.watch(
            gate.clone(),
            Box::new(move |change| drop(sink.send(change))),
        );
        let this = std::env::current_exe().unwrap();
        let this = this.file_name().unwrap().to_string_lossy().to_lowercase();
        let took = copy_with_a_promise("copied");
        assert!(took < Duration::from_millis(50), "held for {took:?}");
        let change = seen.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(change.text.as_deref(), Some("copied"));
        // The window that copied is gone by now; who it was is still known.
        assert_eq!(change.source_app.map(|a| a.to_lowercase()), Some(this));
        // A paste right after a copy: the copy still reaches Recent, and first.
        copy_with_a_promise("quick");
        clipboard.write_transient(&text("item")).unwrap();
        let change = seen.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(change.text.as_deref(), Some("quick"));
        assert!(seen.recv_timeout(Duration::from_secs(2)).unwrap().own);
        // A copy made while the gate is closed stays out, also when it opens right after.
        gate.set(false);
        copy_with_a_promise("not collected");
        gate.set(true);
        assert!(seen.recv_timeout(Duration::from_millis(500)).is_err());
    }

    #[test]
    #[ignore = "uses the real Windows clipboard"]
    fn restore_after_a_read_puts_the_old_content_back() {
        let _lock = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
        let mut clipboard = WinClipboard::new(TEST_INSTANCE).unwrap();
        clipboard.write_persistent(&text("before")).unwrap();
        let snapshot = clipboard.snapshot().unwrap();
        let written = clipboard.write_transient(&text("item")).unwrap();
        assert_eq!(clipboard.read_text().as_deref(), Some("item"));
        assert_eq!(clipboard.restore(snapshot, written), Ok(true));
        assert_eq!(clipboard.read_text().as_deref(), Some("before"));
    }

    #[test]
    #[ignore = "uses the real Windows clipboard"]
    fn restore_never_overwrites_newer_content() {
        let _lock = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
        let mut clipboard = WinClipboard::new(TEST_INSTANCE).unwrap();
        let mut other_app = WinClipboard::new(TEST_INSTANCE).unwrap();
        clipboard.write_persistent(&text("before")).unwrap();
        let snapshot = clipboard.snapshot().unwrap();
        let written = clipboard.write_transient(&text("item")).unwrap();
        other_app.write_persistent(&text("newer")).unwrap();
        assert_eq!(clipboard.restore(snapshot, written), Ok(false));
        assert_eq!(clipboard.read_text().as_deref(), Some("newer"));
    }

    #[test]
    #[ignore = "uses the real Windows clipboard"]
    fn the_item_outlives_its_owner() {
        let _lock = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
        let mut clipboard = WinClipboard::new(TEST_INSTANCE).unwrap();
        clipboard.write_transient(&text("kept")).unwrap();
        drop(clipboard);
        let mut reader = WinClipboard::new(TEST_INSTANCE).unwrap();
        assert_eq!(reader.read_text().as_deref(), Some("kept"));
    }

    #[test]
    #[ignore = "uses the real Windows clipboard"]
    fn two_later_file_pastes_leave_the_files_of_the_copy_that_is_put_back() {
        let _lock = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
        let mut clipboard = WinClipboard::new(TEST_INSTANCE).unwrap();
        let files = |name: &str| {
            Payload::new(vec![Data::Files(vec![FilePayload {
                name: name.into(),
                bytes: b"x".to_vec(),
            }])])
            .unwrap()
        };
        clipboard.write_persistent(&files("a.txt")).unwrap();
        let root = win_formats::instance_paste_root(&paste_base(), TEST_INSTANCE);
        let copied = win_formats::newest_paste_dir(&root).unwrap();
        for name in ["b.txt", "c.txt", "d.txt"] {
            let snapshot = clipboard.snapshot().unwrap();
            let written = clipboard.write_transient(&files(name)).unwrap();
            assert!(clipboard.restore(snapshot, written).unwrap());
            assert!(copied.join("a.txt").is_file(), "after {name}");
        }
    }

    #[test]
    #[ignore = "uses the real Windows clipboard"]
    fn paste_folders_keep_the_previous_and_the_next_start_removes_them() {
        let _lock = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
        let mut clipboard = WinClipboard::new(TEST_INSTANCE).unwrap();
        let files = |name: &str| {
            Payload::new(vec![Data::Files(vec![FilePayload {
                name: name.into(),
                bytes: b"x".to_vec(),
            }])])
            .unwrap()
        };
        for name in ["a.txt", "b.txt", "c.txt"] {
            clipboard.write_persistent(&files(name)).unwrap();
            // The newest folder is told by its time, and two made in one tick of the clock (16 ms) have the same one.
            std::thread::sleep(Duration::from_millis(40));
        }
        let root = win_formats::instance_paste_root(&paste_base(), TEST_INSTANCE);
        let ours: Vec<_> = fs::read_dir(&root)
            .unwrap()
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_str()
                    .is_some_and(win_formats::is_paste_dir_name)
            })
            .collect();
        assert_eq!(ours.len(), 2, "the previous folder and the newest");
        assert!(ours.iter().any(|e| e.path().join("c.txt").is_file()));
        assert!(ours.iter().any(|e| e.path().join("b.txt").is_file()));
        drop(clipboard);
        assert!(
            ours.iter().all(|e| e.path().exists()),
            "a persistent CF_HDROP may still point into them on exit"
        );
        let _next_start = WinClipboard::new(TEST_INSTANCE).unwrap();
        assert!(ours.iter().all(|e| !e.path().exists()), "removed at start");
    }
}
