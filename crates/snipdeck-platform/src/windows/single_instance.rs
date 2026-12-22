//! One running Snipdeck per user and data folder; a second launch hands its request to the first
//! and waits to hear that it was taken.
//!
//! All objects live in the per-session `Local\` namespace and are named from one id
//! ([`crate::instance_names::instance_id`]: a hash of the user's SID and the data folder), so two
//! users in one session, and two copies on different data folders, run side by side. Every object is
//! created with an explicit DACL that grants the current user only (and a medium integrity label, so
//! a normal launch can still open what an elevated copy made).
//!
//! - A named mutex decides who is first.
//! - A shared memory section holds the [`Mailbox`](crate::handover::Mailbox): the first instance's
//!   process id (so a second launch can call `AllowSetForegroundWindow` for it, and wait on the
//!   process) and one pending [`Request`].
//! - Second launches take a named lock mutex, put their request in the mailbox, set the auto-reset
//!   *request* event and wait for the auto-reset *ack* event, which the first instance sets from its
//!   UI thread once it has acted on the request ([`Ack::send`]). The wait also watches the first
//!   process, so a first instance that is quitting is noticed at once and the second launch starts
//!   over (and usually becomes the first). A wait that times out is reported ([`Delivery`]) so the app
//!   can say that the running instance is not answering. A Save ([`crate::win_logic::waits_for_ack`]) does not wait:
//!   it leaves its files in the box and exits, and the first instance joins the saves of one selection.
//! - A second auto-reset event (*quit*) is how `snipdeck.exe --quit` asks the first to quit.
//!   [`ask_to_quit`] only opens and sets it; it never creates anything.
//!
//! The decisions (retry, give up, what counts as an answer) are in [`crate::win_logic`], the byte
//! layout in [`crate::handover`]. **Unverified on Windows.**

use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS,
    FALSE, GetLastError, HANDLE, HLOCAL, INVALID_HANDLE_VALUE, LocalFree, WAIT_ABANDONED_0,
    WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW, ConvertSidToStringSidW,
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1,
    SE_KERNEL_OBJECT,
};
use windows::Win32::Security::{
    GetTokenInformation, LABEL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, TOKEN_ELEVATION_TYPE, TOKEN_QUERY, TOKEN_USER,
    TokenElevationType, TokenElevationTypeFull, TokenUser,
};
use windows::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
    PAGE_READWRITE, UnmapViewOfFile,
};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, GetCurrentProcess, GetCurrentProcessId,
    INFINITE, OpenEventW, OpenMutexW, OpenProcess, OpenProcessToken, PROCESS_SYNCHRONIZE,
    ReleaseMutex, ResetEvent, SYNCHRONIZATION_SYNCHRONIZE, SetEvent, WaitForMultipleObjects,
    WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::{HSTRING, PCWSTR, PWSTR};

use crate::error::Error;
use crate::handover::{Mailbox, Request, SECTION_BYTES, was_delivered};
use crate::instance_names::{
    AppIdError, ObjectSecurity, ack_event_name, believable, lock_mutex_name, mutex_name,
    quit_event_name, raise_event_name, section_name,
};
use crate::win_logic::{
    ACK_TIMEOUT_MS, HandoverNext, LOCK_TIMEOUT_MS, MAX_HANDOVER_ATTEMPTS, SAVE_JOIN_MS, WaitEvent,
    after_handover, waits_for_ack,
};

/// A kernel handle closed on drop.
struct Handle(HANDLE);

// SAFETY: a kernel object handle is a process-wide token, usable from any thread; the only
// operations performed on it are waiting, setting an event and closing, all thread-safe.
unsafe impl Send for Handle {}
// SAFETY: as above; `&Handle` only exposes the raw value, and the Win32 calls made with it are
// safe to run concurrently.
unsafe impl Sync for Handle {}

impl Handle {
    fn raw(&self) -> HANDLE {
        self.0
    }

    /// A handle that owns nothing; closing it is a harmless failing call.
    fn null() -> Self {
        Self(HANDLE(std::ptr::null_mut::<c_void>()))
    }
}

/// A borrowed handle value for the listener thread. It does not close anything.
#[derive(Clone, Copy)]
struct Borrowed(HANDLE);

// SAFETY: a kernel handle value is usable from any thread; the owner (`SingleInstance`) keeps the
// handle open until the thread has been joined.
unsafe impl Send for Borrowed {}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle came from a successful Win32 call and is closed exactly once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn app_id_error(error: AppIdError) -> Error {
    match error {
        AppIdError::Length => Error::Unavailable("invalid app id length"),
        AppIdError::Character => Error::Unavailable("invalid character in app id"),
    }
}

// ---- The user's SID and the owner-only security descriptor -----------------------------------

/// The SID string (`S-1-5-21-...`) of the user this process runs as.
///
/// # Errors
///
/// [`Error::Os`] if the process token cannot be read.
pub fn user_sid() -> Result<String, Error> {
    let mut token = HANDLE::default();
    // SAFETY: the pseudo handle of this process, a valid out pointer; the token is closed by `Handle`.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) }
        .map_err(|e| Error::from_windows("OpenProcessToken", &e))?;
    let token = Handle(token);
    let mut needed = 0_u32;
    // SAFETY: the size query: no buffer, a valid out pointer. It fails with "insufficient buffer",
    // which is the expected answer here.
    let _ = unsafe { GetTokenInformation(token.raw(), TokenUser, None, 0, &raw mut needed) };
    // `u64` units: `TOKEN_USER` wants 8-byte alignment.
    let mut buffer = vec![0_u64; (needed as usize).div_ceil(8).max(1)];
    // SAFETY: `buffer` has at least `needed` bytes; `token` has `TOKEN_QUERY`.
    unsafe {
        GetTokenInformation(
            token.raw(),
            TokenUser,
            Some(buffer.as_mut_ptr().cast::<c_void>()),
            needed,
            &raw mut needed,
        )
    }
    .map_err(|e| Error::from_windows("GetTokenInformation", &e))?;
    // SAFETY: the call above filled the buffer with a `TOKEN_USER` (8-aligned, large enough).
    let sid = unsafe { (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    sid_text(sid)
}

/// `sid` (valid for the call) as `S-1-...`.
fn sid_text(sid: PSID) -> Result<String, Error> {
    let mut text = PWSTR::null();
    // SAFETY: the caller's `sid` is alive; `text` receives a `LocalAlloc`ed string.
    unsafe { ConvertSidToStringSidW(sid, &raw mut text) }
        .map_err(|e| Error::from_windows("ConvertSidToStringSidW", &e))?;
    // SAFETY: a NUL-terminated wide string just returned by the call above.
    let result = unsafe { text.to_string() };
    // SAFETY: `text` came from `LocalAlloc` (as the call documents) and is freed once.
    let _ = unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    result.map_err(|_| Error::Unavailable("the user SID is not valid text"))
}

/// Whether this process runs "as administrator": elevated, with a normal token beside it (so not
/// a PC with UAC off). `false` when Windows will not say. **Unverified on Windows.**
#[must_use]
pub fn is_elevated() -> bool {
    let mut token = HANDLE::default();
    // SAFETY: the pseudo handle of this process, a valid out pointer.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) }.is_err() {
        return false;
    }
    let token = Handle(token);
    let mut kind = TOKEN_ELEVATION_TYPE::default();
    let mut needed = 0_u32;
    // SAFETY: `kind` is writable for the stated size; `token` has `TOKEN_QUERY`.
    let read = unsafe {
        GetTokenInformation(
            token.raw(),
            TokenElevationType,
            Some((&raw mut kind).cast::<c_void>()),
            u32::try_from(std::mem::size_of::<TOKEN_ELEVATION_TYPE>()).unwrap_or(0),
            &raw mut needed,
        )
    };
    read.is_ok() && kind == TokenElevationTypeFull
}

/// The owner SID and the mandatory label (as SDDL) of a kernel object, or why they cannot be had.
fn object_security(handle: HANDLE) -> ObjectSecurity {
    let mut owner = PSID::default();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: an open handle and valid out pointers; `owner` points into `descriptor`, which is a
    // `LocalAlloc`ed block freed below.
    let status = unsafe {
        GetSecurityInfo(
            handle,
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION | LABEL_SECURITY_INFORMATION,
            Some(&raw mut owner),
            None,
            None,
            None,
            Some(&raw mut descriptor),
        )
    };
    if status == ERROR_ACCESS_DENIED {
        return ObjectSecurity::Refused;
    }
    if status != ERROR_SUCCESS {
        return ObjectSecurity::Unreadable(format!("GetSecurityInfo: {}", status.0));
    }
    let owner = sid_text(owner).ok();
    let mut text = PWSTR::null();
    // SAFETY: `descriptor` is the block just returned; `text` receives a `LocalAlloc`ed string.
    let converted = unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            descriptor,
            SDDL_REVISION_1,
            LABEL_SECURITY_INFORMATION,
            &raw mut text,
            None,
        )
    };
    let label = converted.ok().and_then(|()| {
        // SAFETY: a NUL-terminated wide string just returned by the call above.
        let label = unsafe { text.to_string() }.ok();
        // SAFETY: `text` came from `LocalAlloc` and is freed once.
        let _ = unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
        label
    });
    // SAFETY: the block came from `GetSecurityInfo` and is freed once.
    let _ = unsafe { LocalFree(Some(HLOCAL(descriptor.0))) };
    match (owner, label) {
        (Some(owner), Some(label)) => ObjectSecurity::Read { owner, label },
        _ => ObjectSecurity::Unreadable("no owner or label in the descriptor".to_owned()),
    }
}

/// A security descriptor that grants the current user everything and nobody else anything, with a
/// medium mandatory label so that a launch at normal integrity can open what an elevated copy made.
struct OwnerOnly {
    descriptor: PSECURITY_DESCRIPTOR,
}

impl OwnerOnly {
    fn new(sid: &str) -> Result<Self, Error> {
        Self::from_sddl(&format!("D:(A;;GA;;;{sid})S:(ML;;NW;;;ME)"))
    }

    /// The installer marker's descriptor: also readable by Setup at normal integrity.
    fn marker(sid: &str) -> Result<Self, Error> {
        Self::from_sddl(&crate::instance_names::marker_sddl(sid))
    }

    fn from_sddl(sddl: &str) -> Result<Self, Error> {
        let sddl = HSTRING::from(sddl);
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `sddl` is a NUL-terminated wide string that outlives the call; `descriptor`
        // receives a `LocalAlloc`ed block, freed in `Drop`.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(sddl.as_ptr()),
                SDDL_REVISION_1,
                &raw mut descriptor,
                None,
            )
        }
        .map_err(|e| {
            Error::from_windows("ConvertStringSecurityDescriptorToSecurityDescriptorW", &e)
        })?;
        Ok(Self { descriptor })
    }

    fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: u32::try_from(std::mem::size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
            lpSecurityDescriptor: self.descriptor.0,
            bInheritHandle: FALSE,
        }
    }
}

impl Drop for OwnerOnly {
    fn drop(&mut self) {
        // SAFETY: the block came from `LocalAlloc` in `new` and is freed once.
        let _ = unsafe { LocalFree(Some(HLOCAL(self.descriptor.0))) };
    }
}

// ---- The shared section ----------------------------------------------------------------------

/// The mapped mailbox section.
struct Section {
    view: *mut u8,
    handle: Handle,
    /// `false`: something else made it first. It is not mapped (`view` is null), so nothing is
    /// written into it or believed, and its size cannot stop a start.
    trusted: bool,
}

// SAFETY: the view is plain shared memory; access follows the protocol of this module (second
// launches write under the lock mutex, the first instance reads after the request event), and the
// raw pointer is only turned into a slice for the duration of one call.
unsafe impl Send for Section {}
// SAFETY: as above.
unsafe impl Sync for Section {}

impl Section {
    fn create(
        name: &HSTRING,
        attributes: &SECURITY_ATTRIBUTES,
        own_sid: &str,
    ) -> Result<Self, OpenError> {
        // SAFETY: a pagefile-backed mapping (`INVALID_HANDLE_VALUE`) of `SECTION_BYTES` with a named,
        // owner-only descriptor; `name` outlives the call.
        let handle = unsafe {
            CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                Some(std::ptr::from_ref(attributes)),
                PAGE_READWRITE,
                0,
                u32::try_from(SECTION_BYTES).unwrap_or(0),
                PCWSTR(name.as_ptr()),
            )
        }
        .map_err(|e| {
            if e.code() == ERROR_ACCESS_DENIED.to_hresult() {
                OpenError::Denied
            } else {
                OpenError::Failed(Error::from_windows("CreateFileMappingW", &e))
            }
        })?;
        // SAFETY: reads this thread's last error, set by the call just above.
        let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let handle = Handle(handle);
        if existed && !believable(own_sid, &object_security(handle.raw())) {
            return Ok(Self {
                view: std::ptr::null_mut(),
                handle,
                trusted: false,
            });
        }
        // SAFETY: a valid mapping handle with full access; the whole section.
        let view = unsafe { MapViewOfFile(handle.raw(), FILE_MAP_ALL_ACCESS, 0, 0, SECTION_BYTES) };
        if view.Value.is_null() {
            return Err(OpenError::Failed(Error::Unavailable(
                "could not map the hand-over section",
            )));
        }
        Ok(Self {
            view: view.Value.cast::<u8>(),
            handle,
            trusted: true,
        })
    }

    /// Runs `f` on the mailbox. The caller follows the module's protocol.
    fn with_mailbox<R>(&self, f: impl FnOnce(&mut Mailbox<'_>) -> R) -> Option<R> {
        if self.view.is_null() {
            return None;
        }
        // SAFETY: the view maps `SECTION_BYTES` bytes and stays mapped while `self` lives; the slice
        // does not outlive this call, and the lock / event protocol keeps writers apart.
        let bytes = unsafe { std::slice::from_raw_parts_mut(self.view, SECTION_BYTES) };
        Mailbox::over(bytes).map(|mut mailbox| f(&mut mailbox))
    }
}

impl Drop for Section {
    fn drop(&mut self) {
        if !self.view.is_null() {
            // SAFETY: the view came from `MapViewOfFile` and is unmapped once; the handle closes
            // after.
            let _ = unsafe {
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                    Value: self.view.cast::<c_void>(),
                })
            };
        }
        let _ = &self.handle;
    }
}

// ---- Creating or opening the objects ----------------------------------------------------------

struct Objects {
    mutex: Handle,
    raise: Handle,
    quit: Handle,
    ack: Arc<Handle>,
    /// `false`: something else made the quit event, so a private one stands in and `--quit` cannot
    /// reach this instance.
    quit_trusted: bool,
    lock: Handle,
    section: Arc<Section>,
    already_running: bool,
}

/// Why the objects could not be had.
enum OpenError {
    /// Access denied: another account made them (or an elevated copy of an older build).
    Denied,
    Failed(Error),
}

fn create_event(
    name: &HSTRING,
    attributes: &SECURITY_ATTRIBUTES,
    what: &'static str,
) -> Result<(Handle, bool), OpenError> {
    // SAFETY: `name` is a NUL-terminated wide string that outlives the call; owner-only
    // attributes; auto-reset (`bmanualreset == false`), initially not signaled.
    match unsafe {
        CreateEventW(
            Some(std::ptr::from_ref(attributes)),
            false,
            false,
            PCWSTR(name.as_ptr()),
        )
    } {
        Ok(h) => {
            // SAFETY: reads this thread's last error, set by the call just above.
            let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
            Ok((Handle(h), existed))
        }
        Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => Err(OpenError::Denied),
        Err(e) => Err(OpenError::Failed(Error::from_windows(what, &e))),
    }
}

fn create_mutex(
    name: &HSTRING,
    attributes: &SECURITY_ATTRIBUTES,
    what: &'static str,
) -> Result<(Handle, bool), OpenError> {
    // SAFETY: as `create_event`; the mutex is not owned on creation (existence is what matters).
    match unsafe {
        CreateMutexW(
            Some(std::ptr::from_ref(attributes)),
            false,
            PCWSTR(name.as_ptr()),
        )
    } {
        Ok(h) => {
            // SAFETY: reads this thread's last error, set by the call just above.
            let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
            Ok((Handle(h), existed))
        }
        Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => Err(OpenError::Denied),
        Err(e) => Err(OpenError::Failed(Error::from_windows(what, &e))),
    }
}

/// An unnamed auto-reset event that nothing else can reach.
fn private_event() -> Result<Handle, OpenError> {
    // SAFETY: an anonymous event, initially not signaled, default security.
    unsafe { CreateEventW(None, false, false, PCWSTR::null()) }
        .map(Handle)
        .map_err(|e| OpenError::Failed(Error::from_windows("CreateEventW", &e)))
}

impl Objects {
    /// Creates or opens every object. The events and the section come *before* the mutex so a second
    /// launch can signal even if the first has not started waiting yet.
    fn open(
        app_id: &str,
        attributes: &SECURITY_ATTRIBUTES,
        own_sid: &str,
    ) -> Result<Self, OpenError> {
        let name = |r: Result<String, AppIdError>| {
            r.map(HSTRING::from)
                .map_err(|e| OpenError::Failed(app_id_error(e)))
        };
        let (raise, _) =
            create_event(&name(raise_event_name(app_id))?, attributes, "CreateEventW")?;
        let (mut quit, quit_existed) =
            create_event(&name(quit_event_name(app_id))?, attributes, "CreateEventW")?;
        // Someone else's quit event is not listened to: a private one that is never signaled
        // takes its place.
        let quit_trusted = !quit_existed || believable(own_sid, &object_security(quit.raw()));
        if !quit_trusted {
            quit = private_event()?;
        }
        // The ack is not checked: at worst someone else's makes a launch believe it was
        // delivered, and refusing it would report a launch that worked as unanswered.
        let (ack, _) = create_event(&name(ack_event_name(app_id))?, attributes, "CreateEventW")?;
        let (lock, _) = create_mutex(&name(lock_mutex_name(app_id))?, attributes, "CreateMutexW")?;
        let section = Section::create(&name(section_name(app_id))?, attributes, own_sid)?;
        let (mutex, already_running) =
            create_mutex(&name(mutex_name(app_id))?, attributes, "CreateMutexW")?;
        Ok(Self {
            mutex,
            raise,
            quit,
            ack: Arc::new(ack),
            quit_trusted,
            lock,
            section: Arc::new(section),
            already_running,
        })
    }
}

// ---- The first instance -----------------------------------------------------------------------

/// The result of [`SingleInstance::acquire`].
#[derive(Debug)]
pub enum Acquired {
    /// This is the first instance. Keep the guard alive for as long as the app runs.
    First(SingleInstance),
    /// Another instance is running. Exit; the value says what to tell the user, if anything.
    Second(Delivery),
}

/// What became of a second launch's request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// The running instance took the request: exit quietly.
    Delivered,
    /// The running instance did not answer in time, or cannot be reached (hung, suspended, or run
    /// as administrator): tell the user.
    Unresponsive,
}

/// Lets the first instance say, from its UI thread, that a request has been acted on. A second
/// launch waits for this; it holds its own handle, so it is safe to use after the guard is gone
/// (it then does nothing useful, and the waiting launch sees the process end instead).
#[derive(Clone)]
pub struct Ack(Arc<Handle>);

impl Ack {
    /// Tells the waiting second launch (if any) that its request was taken.
    pub fn send(&self) {
        // SAFETY: a valid event handle with full access, kept open by the `Arc`.
        let _ = unsafe { SetEvent(self.0.raw()) };
    }
}

impl std::fmt::Debug for Ack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ack").finish_non_exhaustive()
    }
}

/// The first instance's claim. Dropping it stops the listener thread and releases the name.
pub struct SingleInstance {
    // Field order is drop order after `Drop::drop`: the handles close after the thread is joined.
    thread: Option<JoinHandle<()>>,
    stop: Handle,
    raise: Handle,
    quit: Handle,
    _ack: Arc<Handle>,
    _lock: Handle,
    _section: Arc<Section>,
    _mutex: Handle,
    /// Fixed-name marker the installer's `AppMutex` looks for (unverified on Windows). Best effort.
    _marker: Option<Handle>,
    /// Why the marker could not be created (the app logs it; Setup then cannot see a running app).
    marker_error: Option<String>,
    /// Why the hand-over section could not be checked or believed (the app logs it).
    check_warning: Option<String>,
}

impl std::fmt::Debug for SingleInstance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SingleInstance").finish_non_exhaustive()
    }
}

impl SingleInstance {
    /// Why the installer marker mutex could not be created, if it could not (for the log).
    #[must_use]
    pub fn marker_error(&self) -> Option<&str> {
        self.marker_error.as_deref()
    }

    /// Why the hand-over section could not be checked, or was not believed, if so (for the log).
    #[must_use]
    pub fn check_warning(&self) -> Option<&str> {
        self.check_warning.as_deref()
    }

    /// Claims the instance for `app_id`, or hands `request` to the instance that has it.
    ///
    /// `on_request` runs on the listener thread for every request a later launch hands over (a plain
    /// launch is [`Request::Show`]); hand it to the UI thread, act on it there, and call
    /// [`Ack::send`] when done. A panic in it is caught and ignored. It is never called for the
    /// launch that returns [`Acquired::Second`]. `on_quit` runs on the same thread each time
    /// `snipdeck.exe --quit` ([`ask_to_quit`]) signals this instance.
    ///
    /// A second launch blocks for up to [`ACK_TIMEOUT_MS`] (a few times over if the first instance
    /// is quitting under it).
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] for an invalid `app_id` or if the listener thread cannot be started;
    /// [`Error::Os`] if an object cannot be created for a reason other than access denied.
    pub fn acquire(
        app_id: &str,
        request: &Request,
        on_request: impl Fn(Request, Ack) + Send + 'static,
        on_quit: impl Fn() + Send + 'static,
    ) -> Result<Acquired, Error> {
        let sid = user_sid()?;
        let owner_only = OwnerOnly::new(&sid)?;
        let attributes = owner_only.attributes();
        for attempt in 0..MAX_HANDOVER_ATTEMPTS {
            let objects = match Objects::open(app_id, &attributes, &sid) {
                Ok(objects) => objects,
                Err(OpenError::Denied) => return Ok(Acquired::Second(Delivery::Unresponsive)),
                Err(OpenError::Failed(e)) => return Err(e),
            };
            if !objects.already_running {
                return Self::become_first(objects, &sid, on_request, on_quit);
            }
            let event = hand_over(&objects, request);
            match after_handover(attempt, event) {
                HandoverNext::Done => {
                    let delivered = was_delivered(objects.section.trusted, request);
                    return Ok(Acquired::Second(if delivered {
                        Delivery::Delivered
                    } else {
                        Delivery::Unresponsive
                    }));
                }
                HandoverNext::Unresponsive => {
                    return Ok(Acquired::Second(Delivery::Unresponsive));
                }
                HandoverNext::Retry => {
                    // Close every handle so the dying instance's names go away, then start over.
                    drop(objects);
                    std::thread::sleep(Duration::from_millis(150));
                }
            }
        }
        Ok(Acquired::Second(Delivery::Unresponsive))
    }

    fn become_first(
        objects: Objects,
        own_sid: &str,
        on_request: impl Fn(Request, Ack) + Send + 'static,
        on_quit: impl Fn() + Send + 'static,
    ) -> Result<Acquired, Error> {
        // Checked even when this launch made it, so a check that does not work shows in the log.
        let check_warning = match object_security(objects.section.handle.raw()) {
            ObjectSecurity::Unreadable(why) => Some(why),
            security if !believable(own_sid, &security) => {
                Some("the hand-over section is not believed".to_owned())
            }
            _ => None,
        }
        .or_else(|| (!objects.quit_trusted).then(|| "the quit event is not believed".to_owned()));
        // SAFETY: no arguments.
        let pid = unsafe { GetCurrentProcessId() };
        objects
            .section
            .with_mailbox(|mailbox| mailbox.set_owner(pid));

        // SAFETY: an anonymous manual-reset event, initially not signaled, default security.
        let stop = match unsafe { CreateEventW(None, true, false, PCWSTR::null()) } {
            Ok(h) => Handle(h),
            Err(e) => return Err(Error::from_windows("CreateEventW", &e)),
        };
        let thread = {
            // The thread borrows the raw handle values. They stay valid because `Drop` joins the
            // thread before the `Handle`s close.
            let raise_raw = Borrowed(objects.raise.raw());
            let quit_raw = Borrowed(objects.quit.raw());
            let stop_raw = Borrowed(stop.raw());
            let ack = Ack(Arc::clone(&objects.ack));
            let section = Arc::clone(&objects.section);
            std::thread::Builder::new()
                .name("snipdeck-single-instance".into())
                .spawn(move || {
                    listen(
                        raise_raw,
                        quit_raw,
                        stop_raw,
                        &section,
                        &ack,
                        &on_request,
                        &on_quit,
                    );
                })
                .map_err(|_| Error::Unavailable("could not start the single-instance thread"))?
        };
        // The installer cannot compute the per-folder id, so every first instance also holds the
        // fixed marker name (squatting it only makes Setup ask to close the app: harmless).
        let marker = HSTRING::from(crate::instance_names::INSTALLER_MARKER_MUTEX);
        // Its own descriptor (unverified on Windows): Setup at normal integrity must be able to open
        // it even when this copy runs elevated. A failure is kept for the caller to log.
        let created = user_sid()
            .and_then(|sid| OwnerOnly::marker(&sid))
            .and_then(|descriptor| {
                let attributes = descriptor.attributes();
                // SAFETY: a named mutex with an explicit descriptor that outlives the call (it is
                // dropped after); the name is a valid NUL-terminated HSTRING.
                unsafe { CreateMutexW(Some(&raw const attributes), false, PCWSTR(marker.as_ptr())) }
                    .map_err(|e| Error::from_windows("CreateMutexW (installer marker)", &e))
            });
        let (marker, marker_error) = match created {
            Ok(h) => (Some(Handle(h)), None),
            Err(e) => (None, Some(e.to_string())),
        };
        let Objects {
            mutex,
            raise,
            quit,
            ack,
            lock,
            section,
            ..
        } = objects;
        Ok(Acquired::First(Self {
            thread: Some(thread),
            stop,
            raise,
            quit,
            _ack: ack,
            _lock: lock,
            _section: section,
            _mutex: mutex,
            _marker: marker,
            marker_error,
            check_warning,
        }))
    }
}

/// Releases the lock mutex on drop.
struct Locked<'a>(&'a Handle);

impl Drop for Locked<'_> {
    fn drop(&mut self) {
        // SAFETY: this thread owns the mutex (it waited on it successfully).
        let _ = unsafe { ReleaseMutex(self.0.raw()) };
    }
}

/// One hand-over attempt of a second launch: lock, write, signal, wait.
fn hand_over(objects: &Objects, request: &Request) -> WaitEvent {
    // SAFETY: a valid mutex handle.
    let got = unsafe { WaitForSingleObject(objects.lock.raw(), LOCK_TIMEOUT_MS) };
    if got != WAIT_OBJECT_0 && got != WAIT_ABANDONED_0 {
        return WaitEvent::TimedOut;
    }
    let _locked = Locked(&objects.lock);
    // An Explorer save left in the box is not overwritten by a launch that cannot join it (a plain
    // start, a file to open): wait for the first instance to take it, a little longer than its
    // join window. Past that the request goes in anyway.
    let mut waited = 0;
    while waited <= SAVE_JOIN_MS * 4
        && objects
            .section
            .with_mailbox(|mailbox| !mailbox.accepts(request))
            == Some(true)
    {
        std::thread::sleep(Duration::from_millis(25));
        waited += 25;
    }
    let written = objects.section.with_mailbox(|mailbox| {
        mailbox.put(request);
        mailbox.owner()
    });
    // Someone else's section holds nothing of ours: the signal alone shows the running Panel.
    let owner = match written {
        Some(owner) => owner,
        None if !objects.section.trusted => None,
        None => return WaitEvent::NotReached,
    };
    // SAFETY: a valid auto-reset event: drop an answer left over from an earlier, timed-out launch.
    let _ = unsafe { ResetEvent(objects.ack.raw()) };
    if let Some(pid) = owner {
        // The first instance should be allowed to take the foreground when it raises its window.
        // SAFETY: plain call; failure only means the window may flash instead of coming forward.
        let _ = unsafe { AllowSetForegroundWindow(pid) };
    }
    // SAFETY: a valid event handle with full access.
    if unsafe { SetEvent(objects.raise.raw()) }.is_err() {
        return WaitEvent::NotReached;
    }
    // A Save is not waited for: the files are in the box and the first instance joins them with
    // the other launches of the same selection (see `listen`).
    // SAFETY: `SYNCHRONIZE` only, not inheritable. `None` when the pid is not known yet or the
    // process is already gone; the ack alone is waited for then.
    let process = owner
        .and_then(|pid| unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.ok())
        .map(Handle);
    if objects.section.trusted && !waits_for_ack(request) {
        // A first instance that has already exited cannot take the files: start over, as for any
        // other request.
        // SAFETY: a valid process handle with `SYNCHRONIZE`; a zero wait only reads its state.
        let gone = process
            .as_ref()
            .is_some_and(|p| unsafe { WaitForSingleObject(p.raw(), 0) } == WAIT_OBJECT_0);
        return if gone {
            WaitEvent::FirstExited
        } else {
            WaitEvent::Acked
        };
    }
    let mut handles = vec![objects.ack.raw()];
    if let Some(process) = &process {
        handles.push(process.raw());
    }
    // SAFETY: every handle is valid and open; `bwaitall == false`.
    let signaled = unsafe { WaitForMultipleObjects(&handles, false, ACK_TIMEOUT_MS) };
    if signaled == WAIT_OBJECT_0 {
        WaitEvent::Acked
    } else if signaled.0 == WAIT_OBJECT_0.0 + 1 && process.is_some() {
        WaitEvent::FirstExited
    } else if signaled == WAIT_TIMEOUT {
        WaitEvent::TimedOut
    } else {
        WaitEvent::NotReached
    }
}

/// Whether a Snipdeck is running for `app_id`. Only an error that says the mutex is not there
/// counts as no: a copy that cannot be asked about is one to leave alone.
#[must_use]
pub fn is_running(app_id: &str) -> bool {
    let Ok(name) = mutex_name(app_id) else {
        return false;
    };
    let name = HSTRING::from(name);
    // SAFETY: `name` is a NUL-terminated wide string that outlives the call; the handle is not
    // inheritable and is closed by `Handle`. Opening does not take the mutex.
    match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(name.as_ptr())) } {
        Ok(handle) => {
            drop(Handle(handle));
            true
        }
        Err(e) => e.code() != ERROR_FILE_NOT_FOUND.to_hresult(),
    }
}

/// Asks the Snipdeck running for `app_id` to quit, as the tray's Quit does. Returns at once; it does
/// not wait for the app to go.
///
/// `Ok(true)`: the request was delivered. `Ok(false)`: nothing to ask: no Snipdeck is running for
/// this user and data folder (the event does not exist), or this process may not signal it (access
/// denied). Nothing is created: only an existing event is opened. **Unverified on Windows.**
///
/// # Errors
///
/// [`Error::Unavailable`] for an invalid `app_id`; [`Error::Os`] for any other failure to open or
/// set the event.
pub fn ask_to_quit(app_id: &str) -> Result<bool, Error> {
    let name = HSTRING::from(quit_event_name(app_id).map_err(app_id_error)?);
    // SAFETY: `name` is a NUL-terminated wide string that outlives the call; the handle is not
    // inheritable and is closed below through `Handle`.
    let opened = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr())) };
    let event = match opened {
        Ok(h) => Handle(h),
        Err(e)
            if e.code() == ERROR_FILE_NOT_FOUND.to_hresult()
                || e.code() == ERROR_ACCESS_DENIED.to_hresult() =>
        {
            return Ok(false);
        }
        Err(e) => return Err(Error::from_windows("OpenEventW", &e)),
    };
    // SAFETY: `event` is a valid event handle opened with `EVENT_MODIFY_STATE`.
    unsafe { SetEvent(event.raw()) }.map_err(|e| Error::from_windows("SetEvent", &e))?;
    Ok(true)
}

/// Waits for the request event (take the mailbox, call `on_request`), the quit event (call
/// `on_quit`) or the stop event (return). Never panics.
fn listen(
    raise: Borrowed,
    quit: Borrowed,
    stop: Borrowed,
    section: &Section,
    ack: &Ack,
    on_request: &dyn Fn(Request, Ack),
    on_quit: &dyn Fn(),
) {
    // Stop and quit come first (the lowest signaled index wins), so a request event that is kept
    // signaled cannot hide them.
    let handles = [stop.0, quit.0, raise.0];
    loop {
        // SAFETY: all handles are valid, open event handles (owned by the `SingleInstance`, which
        // joins this thread before closing them); the slice has three elements,
        // `bwaitall == false`.
        let signaled = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
        if signaled.0 == WAIT_OBJECT_0.0 + 2 {
            // Something else may have made the event, as a manual-reset one: reset it, before the
            // box is read so that no later request is lost.
            // SAFETY: a valid event handle with full access.
            let _ = unsafe { ResetEvent(raise.0) };
            // What someone else's section holds is not acted on: a signal only shows the Panel.
            if !section.trusted {
                let _ = catch_unwind(AssertUnwindSafe(|| on_request(Request::Show, ack.clone())));
                continue;
            }
            // Explorer starts one launch per selected file (classic menu). Each puts its files in
            // the box and signals; wait a moment so they arrive as one request.
            if section
                .with_mailbox(|mailbox| mailbox.save_pending())
                .unwrap_or(false)
            {
                std::thread::sleep(Duration::from_millis(SAVE_JOIN_MS));
            }
            // A box that cannot be read is a plain launch. An empty one means an earlier take
            // already joined this launch's request: nothing to do (a launch always writes one).
            #[allow(
                clippy::redundant_closure_for_method_calls,
                reason = "the method path does not fit the mailbox's elided lifetime"
            )]
            let request = match section.with_mailbox(|mailbox| mailbox.take()) {
                Some(Some(request)) => request,
                Some(None) => continue,
                None => Request::Show,
            };
            let ack = ack.clone();
            let _ = catch_unwind(AssertUnwindSafe(|| on_request(request, ack)));
        } else if signaled.0 == WAIT_OBJECT_0.0 + 1 {
            let _ = catch_unwind(AssertUnwindSafe(on_quit));
        } else {
            // The stop event (index 0), or WAIT_FAILED / abandoned: stop listening.
            break;
        }
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        // SAFETY: `self.stop` is a valid event handle created with full access.
        if unsafe { SetEvent(self.stop.raw()) }.is_err() {
            // The thread cannot be told to stop. Joining would hang, and closing the handles under
            // it would be a use-after-close, so leak both (process exit reclaims them).
            std::mem::forget(thread);
            std::mem::forget(std::mem::replace(&mut self.stop, Handle::null()));
            std::mem::forget(std::mem::replace(&mut self.raise, Handle::null()));
            std::mem::forget(std::mem::replace(&mut self.quit, Handle::null()));
            return;
        }
        let _ = thread.join();
    }
}
