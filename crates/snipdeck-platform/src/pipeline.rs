//! The paste sequence of SPEC §5.1a, written against traits so it runs under test.
//!
//! Paste = snapshot the clipboard, put the item on it with every format rendered, inject the paste
//! key, wait [`RESTORE_DELAY`], restore the snapshot.
//!
//! The item is never offered for delayed rendering, although that would tell us when the Target
//! has read it: answering a render request changes the clipboard sequence number in the middle of
//! the Target's read, and Chromium (Chrome, Edge, Electron apps such as VS Code, `WebView2`)
//! reads the sequence number before it reads the data and drops the paste when it has changed
//! (Blink `ClipboardCommands::Paste` and `DataObjectItem::GetAsString`). Nothing was pasted there
//! (owner, 2026-12-08). Without a read signal the restore waits a fixed time.

use std::time::Duration;

use snipdeck_core::{PasteFailure, UseMode, UseOutcome};

use crate::edit_box::{Replaced, TextMark};
use crate::keys::{Erase, KeyEvent, Modifiers, PasteKey, mask_tap, paste_sequence, unmodified};
use crate::payload::Payload;
use crate::route::{CopyReason, Route};

/// How long a paste waits for the user to let go of `Alt` and `Win` (still held from a global
/// shortcut or an `Alt+click`) before it releases them itself. An injected `Alt` release puts
/// Windows 11 Notepad and other `WinUI` apps into access-key mode, where the `V` of `Ctrl+V` is
/// taken as a `KeyTip` and nothing is pasted; the user's own release, after the shortcut's other
/// key, opens nothing.
pub const RELEASE_WAIT_CAP: Duration = Duration::from_secs(1);
/// The same for a `Ctrl` held on its own. A chord uses the `Ctrl` the user holds, so one let go of
/// just then leaves a bare "c" or "v", typed over the selection. Shorter, because `Ctrl` may stay
/// down on purpose for several uses in a row.
pub const CTRL_WAIT_CAP: Duration = Duration::from_millis(300);
/// How often to look at a waiting paste (and whether `Alt` is still held).
pub const POLL_INTERVAL: Duration = Duration::from_millis(10);
/// How long after the paste key the user's clipboard is put back: the Target's time to read the
/// item. A Target slower than this (a busy Electron app, Remote Desktop over a slow link) pastes
/// the restored, old content. **Unverified** on Windows until the owner's playtest.
pub const RESTORE_DELAY: Duration = Duration::from_millis(500);
/// How long the paste key (and the `Ctrl+C` that reads a selection) stays down. Windows 11's
/// Notepad and Terminal look at whether `Ctrl` is down when they get to the `V`, not at whether it
/// was when `V` was pressed: a chord let go of at once is over by then on a busy PC, and they type
/// a "v" or a `^V`.
pub const CHORD_HOLD: Duration = Duration::from_millis(30);
/// Between the Backspaces of a typed trigger and the paste key: the same apps' time to erase
/// first, so that they get to the `V` sooner.
pub const ERASE_SETTLE: Duration = Duration::from_millis(30);
/// [`CHORD_HOLD`] for the paste after those Backspaces. Longer: the app may still be erasing (a
/// whole expansion when one is undone) when the `V` arrives. The user is typing, but the typing
/// hook lets go of the chord at their next key, so that it never becomes `Ctrl` and that key.
pub const ERASE_CHORD_HOLD: Duration = Duration::from_millis(100);

/// How often to check that our write is on the clipboard before the paste key goes out.
pub const CONFIRM_ATTEMPTS: u32 = 10;

/// The clipboard operations the pipeline needs.
pub trait Clipboard {
    /// A copy of what was on the clipboard before the paste.
    type Snapshot;
    /// Identifies the clipboard contents the pipeline wrote, so a restore can tell whether the
    /// user has copied something newer in the meantime.
    type Written: Copy;

    /// Captures the current contents. A failure only means the paste cannot be undone.
    ///
    /// # Errors
    ///
    /// [`Error::Clipboard`] if the clipboard cannot be opened or read.
    fn snapshot(&mut self) -> Result<Self::Snapshot, Error>;
    /// Writes `payload` with every format rendered now (never delayed: see the module
    /// documentation) and the markers that keep the content out of
    /// clipboard history, clipboard managers and cloud sync.
    ///
    /// # Errors
    ///
    /// [`Error::Clipboard`] if the clipboard cannot be opened or written.
    fn write_transient(&mut self, payload: &Payload) -> Result<Self::Written, Error>;
    /// Writes `payload` for the user to keep: it may appear in clipboard history.
    ///
    /// # Errors
    ///
    /// [`Error::Clipboard`] if the clipboard cannot be opened or written.
    fn write_persistent(&mut self, payload: &Payload) -> Result<(), Error>;
    /// Whether `written` is the clipboard's content now: our write has completed and we still
    /// own the clipboard. The paste key is sent only once this is true, so a Target that reads
    /// early never gets the previous content.
    fn write_confirmed(&mut self, written: &Self::Written) -> bool;
    /// Whether `snapshot` holds everything that was on the clipboard. A snapshot that had to
    /// leave a format out (one too big to keep, or a metafile) is not put back: that would
    /// replace the user's clipboard with part of itself, unannounced.
    fn is_complete(&self, snapshot: &Self::Snapshot) -> bool;
    /// Puts `snapshot` back unless the clipboard changed since `written`; `false` if it changed.
    ///
    /// # Errors
    ///
    /// [`Error::Clipboard`] if the clipboard cannot be opened or written.
    fn restore(&mut self, snapshot: Self::Snapshot, written: Self::Written) -> Result<bool, Error>;
    /// Puts `snapshot` back over content that need not be ours, if the clipboard's sequence number
    /// is still `sequence` once the clipboard is open (waiting for it is when somebody else writes).
    /// Only for a copy this app asked the Target to make (reading the selection), where the
    /// clipboard has changed on purpose. The snapshot stays with the caller, who can try again.
    ///
    /// # Errors
    ///
    /// [`Error::Clipboard`] if the clipboard cannot be opened or emptied (it is as it was), or did
    /// not answer in time (the snapshot may still go back, over `sequence` only).
    fn restore_forced(
        &mut self,
        snapshot: &Self::Snapshot,
        sequence: u32,
    ) -> Result<PutBack, Error>;
}

/// What [`Clipboard::restore_forced`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PutBack {
    /// The snapshot is back.
    Whole,
    /// Only some of its formats are; the clipboard has this sequence number now.
    Partly(u32),
    /// The clipboard changed before it could be opened, or right after a part was back: what is
    /// there now is somebody else's.
    Changed,
}

/// Keyboard state and injection.
pub trait Keyboard {
    /// The modifiers physically held now.
    fn held_modifiers(&mut self) -> Modifiers;
    /// Injects `events` in order.
    ///
    /// # Errors
    ///
    /// [`Error::Input`] if Windows accepted fewer events than were sent.
    fn send(&mut self, events: &[KeyEvent]) -> Result<(), Error>;
    /// [`send`](Self::send), with `hold` between the last press and the releases after it. Shorter
    /// if the user types or clicks meanwhile and the typing hook is there to see it.
    ///
    /// # Errors
    ///
    /// As [`send`](Self::send). One for the releases alone says that the keys
    /// [acted](Error::keys_acted).
    fn send_held(&mut self, events: &[KeyEvent], hold: Duration) -> Result<(), Error>;
    /// Whether the user has a keyboard for a script written from right to left, so that the text
    /// around the caret may run that way ([`Erase::events`]).
    fn right_to_left(&mut self) -> bool {
        false
    }
    /// Puts `text` in place of the text of `mark` right before the caret, by asking the focused
    /// text box itself. [`Replaced::No`] when it is not one known to answer, or the text is not
    /// there (it is waited for a moment): then it has to be keys.
    fn replace_before_caret(&mut self, mark: TextMark, text: &str) -> Replaced;
}

/// Time, injected so tests do not depend on the real clock.
pub trait Timing {
    /// A monotonic reading.
    fn now(&mut self) -> Duration;
    /// Blocks for `duration`.
    fn sleep(&mut self, duration: Duration);
}

/// [`Timing`] on the system clock.
#[derive(Debug)]
pub struct SystemTiming(std::time::Instant);

impl SystemTiming {
    /// A clock that reads zero now.
    #[must_use]
    pub fn new() -> Self {
        Self(std::time::Instant::now())
    }
}

impl Default for SystemTiming {
    fn default() -> Self {
        Self::new()
    }
}

impl Timing for SystemTiming {
    fn now(&mut self) -> Duration {
        self.0.elapsed()
    }
    fn sleep(&mut self, duration: Duration) {
        std::thread::sleep(duration);
    }
}

/// A platform call failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The clipboard could not be opened or written (another app holds it).
    #[error("the clipboard is unavailable: {0}")]
    Clipboard(String),
    /// Windows refused the injected input.
    #[error("key injection failed: {0}")]
    Input(String),
    /// Windows accepted only part of the key events: the first `sent` of `of` went out.
    #[error("Windows accepted {sent} of {of} key events")]
    PartialInput {
        /// How many events reached the window.
        sent: usize,
        /// How many were sent.
        of: usize,
        /// The press of the last key that is no modifier (the `V` of a paste) was among them: the
        /// window has what was meant for it, only releases are missing.
        acted: bool,
    },
    /// The use was called off before any key went out (the user typed on or switched window).
    #[error("the use was called off")]
    Superseded,
    /// Called off like [`Error::Superseded`], but the item stayed on the clipboard: there was no
    /// snapshot to put back, it was incomplete, or the restore failed. A sensitive item must
    /// still be cleared later.
    #[error("the use was called off and the item is still on the clipboard")]
    SupersededLeft,
}

impl Error {
    /// Whether the keys did their work although Windows did not take them all.
    #[must_use]
    pub const fn keys_acted(&self) -> bool {
        matches!(self, Self::PartialInput { acted: true, .. })
    }
}

/// The platform services a use needs.
pub struct Env<'a, C, K, T> {
    /// The clipboard.
    pub clipboard: &'a mut C,
    /// The keyboard.
    pub keyboard: &'a mut K,
    /// The clock.
    pub timing: &'a mut T,
}

/// Uses an item: pastes it into the Target, or copies it, as `mode` and `route` allow.
///
/// Returns the outcome for the toast. Blocks until the paste is over; the app starts the paste
/// with [`begin_item_erasing`] instead and polls the rest, so the UI thread never waits.
///
/// # Errors
///
/// [`Error::Clipboard`] if not even a copy was possible.
pub fn use_item<C: Clipboard, K: Keyboard, T: Timing>(
    env: &mut Env<'_, C, K, T>,
    payload: &Payload,
    mode: UseMode,
    route: &Route,
) -> Result<UseOutcome, Error> {
    use_item_erasing(env, payload, mode, route, 0, &|| true)
}

/// [`use_item`] for a typed trigger: when the item is pasted, the keys that `erase` it go out
/// right before the paste key, so they are sent only once the clipboard holds the item.
/// A use that fails first (the clipboard is busy) erases nothing, and a copy erases nothing.
///
/// `proceed` is asked right before the keys go out, and again between the Backspaces and the
/// paste key (after the clipboard write was
/// confirmed, which can take a while), and answers with a [`Go`]: send, leave the item as a copy,
/// or call the use off and put the clipboard back.
///
/// # Errors
///
/// [`Error::Clipboard`] if not even a copy was possible; [`Error::Superseded`] if `proceed`
/// called it off.
pub fn use_item_erasing<C: Clipboard, K: Keyboard, T: Timing, G: Into<Go>>(
    env: &mut Env<'_, C, K, T>,
    payload: &Payload,
    mode: UseMode,
    route: &Route,
    erase: impl Into<Erase>,
    proceed: &dyn Fn() -> G,
) -> Result<UseOutcome, Error> {
    let began = begin_item_erasing(env, payload, mode, route, erase, proceed)?;
    Ok(wait_out(env, began))
}

/// Pastes `payload` with `key` like [`use_item_erasing`], but leaves it on the clipboard: for the
/// rest of an item whose first part had to stay there. That part is the item's own text, not the
/// user's clipboard, and putting it back would bring a sensitive text back under a number nobody
/// waits for.
///
/// # Errors
///
/// As [`use_item_erasing`].
pub fn paste_and_leave<C: Clipboard, K: Keyboard, T: Timing, G: Into<Go>>(
    env: &mut Env<'_, C, K, T>,
    payload: &Payload,
    key: PasteKey,
    proceed: &dyn Fn() -> G,
) -> Result<UseOutcome, Error> {
    let began = paste_over(env, payload, key, Erase::default(), proceed, None)?;
    Ok(wait_out(env, began))
}

/// Waits for the end of a use that has begun.
fn wait_out<C: Clipboard, K: Keyboard, T: Timing>(
    env: &mut Env<'_, C, K, T>,
    began: Began<C>,
) -> UseOutcome {
    match began {
        Began::Done(outcome) => outcome,
        Began::Waiting(mut waiting) => loop {
            if let Some(outcome) = waiting.poll(env.clipboard, env.timing) {
                return outcome;
            }
            env.timing.sleep(POLL_INTERVAL);
        },
    }
}

/// What a use does once its item is on the clipboard, asked right before its keys go out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go {
    /// Send the keys: the Target is in front.
    Send,
    /// Send nothing and leave the item on the clipboard: another window came to the front, and
    /// the user is told the item was copied.
    CopyInstead,
    /// Send nothing and put the clipboard back, as if nothing had been used.
    CallOff,
    /// The user typed on, with the Target still in front. Nothing erased yet: as
    /// [`Go::CallOff`], the Backspaces would erase the wrong text. The trigger already gone: the
    /// paste goes on, or its code would be lost for nothing.
    TypedOn,
}

impl Go {
    /// For a typed trigger: `fresh` (no key typed since) is asked first and `in_front` last, so
    /// that the window is looked at as close to the keys as can be.
    pub fn for_typed(fresh: impl Fn() -> bool, in_front: impl Fn() -> bool) -> Self {
        let fresh = fresh();
        if !in_front() {
            Self::CallOff
        } else if fresh {
            Self::Send
        } else {
            Self::TypedOn
        }
    }
}

/// `false` calls the use off.
impl From<bool> for Go {
    fn from(send: bool) -> Self {
        if send { Self::Send } else { Self::CallOff }
    }
}

/// A use that has put its keys out and is waiting, without blocking, for the Target to read the
/// item: see [`Waiting::poll`].
pub enum Began<C: Clipboard> {
    /// Over: a copy, a paste that failed before its keys, or a paste whose keys could not be sent.
    Done(UseOutcome),
    /// The paste key is out. The clipboard still holds the item until [`Waiting::poll`] says
    /// the paste is over.
    Waiting(Waiting<C>),
}

/// The tail of a paste: the Target has been told to paste and the clipboard still holds the
/// item. It is polled until [`RESTORE_DELAY`] has passed since the keys went out, then the user's
/// clipboard is put back (SPEC §5.1a).
pub struct Waiting<C: Clipboard> {
    written: Option<C::Written>,
    snapshot: Option<C::Snapshot>,
    restore_at: Duration,
}

impl<C: Clipboard> Waiting<C> {
    /// One look, without waiting: `None` until [`RESTORE_DELAY`] after the keys went out; the
    /// outcome when the paste is over. Call it about every [`POLL_INTERVAL`] until it answers.
    pub fn poll<T: Timing>(&mut self, clipboard: &mut C, timing: &mut T) -> Option<UseOutcome> {
        if timing.now() < self.restore_at {
            return None;
        }
        let written = self.written.take()?;
        let Some(snapshot) = self.snapshot.take() else {
            return Some(UseOutcome::PastedNotRestored);
        };
        if !clipboard.is_complete(&snapshot) {
            // The item stays on the clipboard, and the outcome says the previous clipboard is
            // gone, instead of reporting a restore that put back only some of it.
            return Some(UseOutcome::PastedNotRestored);
        }
        // `Ok(false)`: the user copied something newer, so our item is already gone. A restore
        // that errs leaves our item on the clipboard: not worth failing the paste for, but it
        // is reported.
        Some(match clipboard.restore(snapshot, written) {
            Ok(_) => UseOutcome::Pasted,
            Err(_) => UseOutcome::PastedNotRestored,
        })
    }
}

/// [`use_item_erasing`] up to the paste key: everything that must happen before the Target is
/// told to paste, and none of the waiting after it ([`Began::Waiting`]).
///
/// # Errors
///
/// As [`use_item_erasing`].
pub fn begin_item_erasing<C: Clipboard, K: Keyboard, T: Timing, G: Into<Go>>(
    env: &mut Env<'_, C, K, T>,
    payload: &Payload,
    mode: UseMode,
    route: &Route,
    erase: impl Into<Erase>,
    proceed: &dyn Fn() -> G,
) -> Result<Began<C>, Error> {
    let payload = if mode == UseMode::PastePlain {
        payload.plain_text()
    } else {
        payload.clone()
    };
    match (mode, route) {
        (UseMode::Copy, _) => {
            env.clipboard.write_persistent(&payload)?;
            Ok(Began::Done(UseOutcome::Copied))
        }
        (_, Route::Copy(reason)) => {
            env.clipboard.write_persistent(&payload)?;
            Ok(Began::Done(copy_outcome(reason)))
        }
        (_, Route::Paste { key }) => paste_begin(env, &payload, *key, erase.into(), proceed),
    }
}

/// Nothing was sent: what was cut for the Target goes back on, for the user to paste where they
/// like. Not over anything copied since, and best-effort.
fn put_uncut_back<C: Clipboard>(clipboard: &mut C, payload: &Payload, written: C::Written) {
    if let Some(uncut) = payload.uncut()
        && clipboard.write_confirmed(&written)
    {
        let _ = clipboard.write_transient(&uncut);
    }
}

fn copy_outcome(reason: &CopyReason) -> UseOutcome {
    reason
        .failure()
        .map_or(UseOutcome::Copied, UseOutcome::CopiedInstead)
}

fn paste_begin<C: Clipboard, K: Keyboard, T: Timing, G: Into<Go>>(
    env: &mut Env<'_, C, K, T>,
    payload: &Payload,
    key: PasteKey,
    erase: Erase,
    proceed: &dyn Fn() -> G,
) -> Result<Began<C>, Error> {
    // A failed snapshot only costs the restore; the paste itself still works, but the outcome says
    // the item was left on the clipboard so a sensitive item can still be cleared later.
    let snapshot = env.clipboard.snapshot().ok();
    paste_over(env, payload, key, erase, proceed, snapshot)
}

/// Waits until our write is confirmed to be the clipboard's content. No paste key before: a
/// `Ctrl+V` that lands first would paste whatever was copied before (the item on top of the
/// history).
fn confirm<C: Clipboard, K: Keyboard, T: Timing>(
    env: &mut Env<'_, C, K, T>,
    written: &C::Written,
) -> bool {
    for _ in 0..CONFIRM_ATTEMPTS {
        if env.clipboard.write_confirmed(written) {
            return true;
        }
        env.timing.sleep(POLL_INTERVAL);
    }
    false
}

/// Pastes `payload` over the clipboard `snapshot` holds aside (`None`: nothing to put back).
fn paste_over<C: Clipboard, K: Keyboard, T: Timing, G: Into<Go>>(
    env: &mut Env<'_, C, K, T>,
    payload: &Payload,
    key: PasteKey,
    erase: Erase,
    proceed: &dyn Fn() -> G,
    snapshot: Option<C::Snapshot>,
) -> Result<Began<C>, Error> {
    let written = env.clipboard.write_transient(payload)?;
    if !confirm(env, &written) {
        // Best effort, and only over our own write (a clipboard that was stuck and answers again):
        // what another program put there instead cannot be told from a copy of the user's.
        if let Some(snapshot) = snapshot
            && env.clipboard.is_complete(&snapshot)
        {
            let _ = env.clipboard.restore(snapshot, written);
        }
        return Err(Error::Clipboard(
            "the clipboard did not take the item".into(),
        ));
    }

    // Before the last look at the window in front: this may wait for the user to let go of Alt or
    // Win, and Alt+Tab is how the window in front changes.
    held_after_release(env.keyboard, env.timing);
    let mut go = proceed().into();
    if go == Go::Send
        && let Some(mark) = erase.mark
        && let Some(text) = payload.text()
    {
        match env.keyboard.replace_before_caret(mark, text) {
            Replaced::Yes => {
                // Nothing will read the clipboard for this paste: it goes back at the next tick.
                return Ok(Began::Waiting(Waiting {
                    written: Some(written),
                    snapshot,
                    restore_at: env.timing.now(),
                }));
            }
            Replaced::Unsure => {
                put_uncut_back(env.clipboard, payload, written);
                return Ok(Began::Done(UseOutcome::CopiedInstead(
                    PasteFailure::PartlySent,
                )));
            }
            // The wait for the text takes a moment.
            Replaced::No => go = proceed().into(),
        }
    }
    if go == Go::CopyInstead {
        put_uncut_back(env.clipboard, payload, written);
        return Ok(Began::Done(UseOutcome::CopiedInstead(
            PasteFailure::TargetUnavailable,
        )));
    }
    if matches!(go, Go::CallOff | Go::TypedOn) {
        // The user typed on or changed window while we waited: Backspaces now would erase the
        // wrong text. Put the clipboard back and send nothing.
        let put_back = match snapshot {
            Some(snapshot) if env.clipboard.is_complete(&snapshot) => {
                env.clipboard.restore(snapshot, written).is_ok()
            }
            _ => false,
        };
        if put_back {
            return Err(Error::Superseded);
        }
        // Only now: a write before the restore could fail and leave nothing to restore over.
        put_uncut_back(env.clipboard, payload, written);
        return Err(Error::SupersededLeft);
    }
    // Read again: the look above takes a moment, and the user may just be letting go of a hotkey.
    if erase.chars > 0 {
        let events = erase.events(env.keyboard.right_to_left());
        let events = unmodified(env.keyboard.held_modifiers(), events);
        let sent = env.keyboard.send(&events);
        if let Err(error) = sent
            && !error.keys_acted()
        {
            put_uncut_back(env.clipboard, payload, written);
            return Ok(Began::Done(UseOutcome::CopiedInstead(match error {
                Error::PartialInput { sent: 1.., .. } => PasteFailure::PartlySent,
                _ => PasteFailure::TargetUnavailable,
            })));
        }
        env.timing.sleep(ERASE_SETTLE);
        // Another window may have come to the front: the item is not for that one.
        if matches!(proceed().into(), Go::CopyInstead | Go::CallOff) {
            put_uncut_back(env.clipboard, payload, written);
            return Ok(Began::Done(UseOutcome::CopiedInstead(
                PasteFailure::PartlySent,
            )));
        }
    }
    let events = paste_sequence(env.keyboard.held_modifiers(), key);
    let hold = if erase.chars > 0 {
        ERASE_CHORD_HOLD
    } else {
        CHORD_HOLD
    };
    if let Err(error) = env.keyboard.send_held(&events, hold)
        && !error.keys_acted()
    {
        // The item is still on the clipboard from the transient write. Writing it again would
        // overwrite anything the user copied meanwhile, so it is only done for a cut text, over
        // our own write.
        // The Backspaces went out: say so, the code is gone.
        let failure = if erase.chars > 0 {
            PasteFailure::PartlySent
        } else {
            PasteFailure::TargetUnavailable
        };
        if !matches!(error, Error::PartialInput { sent: 1.., .. }) {
            put_uncut_back(env.clipboard, payload, written);
        }
        return Ok(Began::Done(UseOutcome::CopiedInstead(failure)));
    }
    Ok(Began::Waiting(Waiting {
        written: Some(written),
        snapshot,
        restore_at: env.timing.now().saturating_add(RESTORE_DELAY),
    }))
}

/// A wait for the user to let go of `Alt`, `Win` and `Ctrl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReleaseWait {
    since: Duration,
    /// When `Ctrl` was first seen held without `Alt` or `Win`.
    ctrl_since: Option<Duration>,
}

impl ReleaseWait {
    /// A wait that starts `now`.
    #[must_use]
    pub fn new(now: Duration) -> Self {
        Self {
            since: now,
            ctrl_since: None,
        }
    }

    /// Whether the keys may go out `now`, with `held` still down: nothing to wait for, or waited
    /// for long enough ([`RELEASE_WAIT_CAP`], and [`CTRL_WAIT_CAP`] for a `Ctrl` on its own).
    pub fn is_over(&mut self, held: Modifiers, now: Duration) -> bool {
        if held.alt || held.win {
            self.ctrl_since = None;
            now.saturating_sub(self.since) >= RELEASE_WAIT_CAP
        } else if held.ctrl {
            now.saturating_sub(*self.ctrl_since.get_or_insert(now)) >= CTRL_WAIT_CAP
        } else {
            true
        }
    }
}

/// The modifiers held once the user has let go of `Alt`, `Win` and `Ctrl`, or after the cap of
/// [`ReleaseWait`] if they still hold one (the paste sequence then masks and releases `Alt` and
/// `Win`, and uses the `Ctrl`).
///
/// An `Alt` or `Win` let go of during the wait would be a tap to the Target: it opens its menu
/// bar, or Windows the Start menu, and the paste lands there. One
/// [`Key::Mask`](crate::keys::Key::Mask) press while it is
/// down keeps that away. Also with `Ctrl` down: Windows 11's Notepad shows its key tips then too.
pub fn held_after_release<K: Keyboard + ?Sized, T: Timing + ?Sized>(
    keyboard: &mut K,
    timing: &mut T,
) -> Modifiers {
    let mut wait = ReleaseWait::new(timing.now());
    let mut masked = false;
    loop {
        let held = keyboard.held_modifiers();
        if wait.is_over(held, timing.now()) {
            return held;
        }
        if !masked && (held.alt || held.win) {
            masked = true;
            // Best effort: without it the paste still goes out, as it did before.
            let _ = keyboard.send(&mask_tap());
        }
        timing.sleep(POLL_INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::{Key, Modifier};
    use crate::payload::Data;
    use crate::route::CopyReason;
    use crate::testing::{FakeClipboard, FakeKeyboard, FakeTiming};

    fn text_and_html() -> Payload {
        Payload::new(vec![
            Data::Html("<b>hello</b>".into()),
            Data::Text("hello".into()),
        ])
        .unwrap()
    }

    struct World {
        clipboard: FakeClipboard,
        keyboard: FakeKeyboard,
        timing: FakeTiming,
    }

    impl World {
        fn new() -> Self {
            Self {
                clipboard: FakeClipboard::default(),
                keyboard: FakeKeyboard::default(),
                timing: FakeTiming::default(),
            }
        }
        fn run(&mut self, mode: UseMode, route: &Route) -> Result<UseOutcome, Error> {
            self.run_erasing(mode, route, 0)
        }
        fn run_erasing(
            &mut self,
            mode: UseMode,
            route: &Route,
            erase: usize,
        ) -> Result<UseOutcome, Error> {
            let mut env = Env {
                clipboard: &mut self.clipboard,
                keyboard: &mut self.keyboard,
                timing: &mut self.timing,
            };
            use_item_erasing(&mut env, &text_and_html(), mode, route, erase, &|| true)
        }
    }

    const PASTE: Route = Route::Paste {
        key: PasteKey::CtrlV,
    };

    /// Pastes "dir" cut from "dir\n" and returns what is last on the clipboard.
    fn cut_paste(w: &mut World, go: Go) -> String {
        let payload = Payload::new(vec![Data::Text("dir\n".into())])
            .unwrap()
            .without_final_breaks(0);
        let mut env = Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        };
        let _ = use_item_erasing(&mut env, &payload, UseMode::Paste, &PASTE, 0, &|| go);
        match w.clipboard.written.last().unwrap().data() {
            [Data::Text(text)] => text.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_cut_text_goes_back_whole_only_when_no_key_went_out() {
        assert_eq!(cut_paste(&mut World::new(), Go::Send), "dir");
        assert_eq!(cut_paste(&mut World::new(), Go::CopyInstead), "dir\n");

        // Called off and the clipboard could not be put back: the item stays, whole.
        let mut w = World::new();
        w.clipboard.restore_result = Some(Err(Error::Clipboard("busy".into())));
        assert_eq!(cut_paste(&mut w, Go::CallOff), "dir\n");

        let mut w = World::new();
        w.keyboard.fail = true;
        assert_eq!(cut_paste(&mut w, Go::Send), "dir\n");

        // Part of the keys went out: the paste may yet happen, with the cut text.
        let mut w = World::new();
        w.keyboard.accept_only = Some(2);
        assert_eq!(cut_paste(&mut w, Go::Send), "dir");
    }

    #[test]
    fn a_called_off_cut_text_is_not_written_again_before_the_clipboard_is_put_back() {
        // A second write that Windows refuses would leave the clipboard empty, with our first
        // write gone and so nothing for the restore to go over.
        let mut w = World::new();
        cut_paste(&mut w, Go::CallOff);
        assert_eq!(w.clipboard.log, ["snapshot", "transient:1", "restore"]);
        assert_eq!(w.clipboard.current(), None, "what was there before");
    }

    #[test]
    fn a_called_off_cut_text_never_goes_over_a_newer_copy() {
        let newer = Payload::new(vec![Data::Text("newer".into())]).unwrap();
        for restore_result in [None, Some(Err(Error::Clipboard("busy".into())))] {
            let mut w = World::new();
            w.clipboard.copied_before_restore = Some(newer.clone());
            w.clipboard.restore_result = restore_result;
            assert_eq!(cut_paste(&mut w, Go::CallOff), "newer");
            assert_eq!(w.clipboard.current(), Some(&newer));
            assert_eq!(w.clipboard.log, ["snapshot", "transient:1", "restore"]);
        }
    }

    #[test]
    fn erased_characters_go_out_with_the_paste_key_once_the_write_is_confirmed() {
        let mut w = World::new();
        assert_eq!(
            w.run_erasing(UseMode::Paste, &PASTE, 3),
            Ok(UseOutcome::Pasted)
        );
        // Windows 11's Notepad reads whether Ctrl is down only when it gets to the V: the
        // Backspaces need to be done by then.
        assert_eq!(
            w.keyboard.sent,
            [
                crate::keys::backspaces(3),
                paste_sequence(Modifiers::default(), PasteKey::CtrlV)
            ]
        );
        assert_eq!(w.timing.slept.first(), Some(&ERASE_SETTLE));
        let mut plain = World::new();
        plain.run(UseMode::Paste, &PASTE).unwrap();
        assert_eq!(plain.keyboard.sent.len(), 1, "nothing to erase");
        assert!(!plain.timing.slept.contains(&ERASE_SETTLE));
        // Ctrl is still down when a slow app gets to the V, slower still after an erase.
        assert_eq!(plain.keyboard.held_for, [CHORD_HOLD]);
        assert_eq!(w.keyboard.held_for, [ERASE_CHORD_HOLD]);
    }

    #[test]
    fn a_code_in_notepad_is_selected_and_deleted_unless_text_may_run_right_to_left() {
        let erase = Erase::in_app(3, TextMark::of(";rc"), Some("notepad.exe"));
        for right_to_left in [false, true] {
            let mut w = World::new();
            w.keyboard.right_to_left = right_to_left;
            let mut env = Env {
                clipboard: &mut w.clipboard,
                keyboard: &mut w.keyboard,
                timing: &mut w.timing,
            };
            let out = use_item_erasing(
                &mut env,
                &text_and_html(),
                UseMode::Paste,
                &PASTE,
                erase,
                &|| true,
            );
            assert_eq!(out, Ok(UseOutcome::Pasted));
            assert_eq!(w.keyboard.sent[0], erase.events(right_to_left));
        }
    }

    /// Uses the item for a trigger of three characters; `answers` are what `proceed` says.
    fn asked_twice(w: &mut World, answers: [Go; 2]) -> Result<UseOutcome, Error> {
        let asked = std::cell::Cell::new(0);
        let mut env = Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        };
        use_item_erasing(
            &mut env,
            &text_and_html(),
            UseMode::Paste,
            &PASTE,
            3,
            &|| answers[asked.replace(asked.get() + 1)],
        )
    }

    /// A code in Notepad, whose box answers `replaced`; the window in front and the keys typed are
    /// as `go` says, one answer for each question.
    fn in_notepad(w: &mut World, replaced: Replaced, go: &[Go]) -> Result<UseOutcome, Error> {
        w.keyboard.replaced = replaced;
        let asked = std::cell::Cell::new(0);
        let answer = || {
            asked.set(asked.get() + 1);
            go[asked.get() - 1]
        };
        let mut env = Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        };
        let erase = Erase::in_app(3, TextMark::of(";rc"), Some("Notepad.exe"));
        let out = use_item_erasing(
            &mut env,
            &text_and_html(),
            UseMode::Paste,
            &PASTE,
            erase,
            &answer,
        );
        assert_eq!(asked.get(), go.len(), "looks at the window in front");
        out
    }

    // Windows 11's Notepad on a slow machine loses one paste in six, whatever the keys (measured 2026-12-26).
    #[test]
    fn a_box_that_replaces_the_code_itself_gets_no_keys() {
        let mut w = World::new();
        let out = in_notepad(&mut w, Replaced::Yes, &[Go::Send]);
        assert_eq!(out, Ok(UseOutcome::Pasted));
        assert_eq!(w.keyboard.sent.len(), 0);
        let mark = TextMark::of(";rc").unwrap();
        assert_eq!(w.keyboard.replacements, [(mark, "hello".to_owned())]);
        assert_eq!(w.clipboard.log, ["snapshot", "transient:2", "restore"]);
        assert!(w.timing.now < RESTORE_DELAY, "nothing is left to read it");
    }

    #[test]
    fn a_box_that_cannot_replace_the_code_gets_the_keys_after_another_look() {
        let mut w = World::new();
        let out = in_notepad(&mut w, Replaced::No, &[Go::Send, Go::Send, Go::Send]);
        assert_eq!(out, Ok(UseOutcome::Pasted));
        assert_eq!(w.keyboard.sent.len(), 2, "the erase and the paste");

        let mut w = World::new();
        let out = in_notepad(&mut w, Replaced::No, &[Go::Send, Go::TypedOn]);
        assert_eq!(out, Err(Error::Superseded), "typed on during the wait");
        assert_eq!(w.keyboard.sent.len(), 0);
    }

    #[test]
    fn a_box_that_stops_answering_leaves_the_item_on_the_clipboard() {
        let mut w = World::new();
        let out = in_notepad(&mut w, Replaced::Unsure, &[Go::Send]);
        let partly = UseOutcome::CopiedInstead(PasteFailure::PartlySent);
        assert_eq!(out, Ok(partly));
        assert_eq!(w.keyboard.sent.len(), 0);
        assert_eq!(w.clipboard.log, ["snapshot", "transient:2"]);
    }

    #[test]
    fn the_box_is_only_asked_with_the_target_in_front_and_only_in_notepad() {
        let mut w = World::new();
        let out = in_notepad(&mut w, Replaced::Yes, &[Go::CallOff]);
        assert_eq!(out, Err(Error::Superseded));
        assert_eq!(w.keyboard.replacements.len(), 0);
        let elsewhere = Erase::in_app(3, TextMark::of(";rc"), Some("winword.exe"));
        assert_eq!(elsewhere, Erase::from(3));
    }

    #[test]
    fn a_key_typed_after_the_backspaces_does_not_cost_the_paste() {
        let mut w = World::new();
        let out = asked_twice(&mut w, [Go::Send, Go::TypedOn]);
        assert_eq!(out, Ok(UseOutcome::Pasted));
        assert_eq!(w.keyboard.sent.len(), 2);

        let mut w = World::new();
        let out = asked_twice(&mut w, [Go::TypedOn, Go::Send]);
        assert_eq!(out, Err(Error::Superseded), "typed before them: no erase");
        assert_eq!(w.keyboard.sent.len(), 0);
        assert_eq!(w.clipboard.log, ["snapshot", "transient:2", "restore"]);
    }

    #[test]
    fn a_window_that_comes_to_the_front_after_the_backspaces_gets_no_paste() {
        for gone in [Go::CallOff, Go::CopyInstead] {
            let mut w = World::new();
            assert_eq!(
                asked_twice(&mut w, [Go::Send, gone]),
                Ok(UseOutcome::CopiedInstead(PasteFailure::PartlySent))
            );
            assert_eq!(w.keyboard.sent, [crate::keys::backspaces(3)]);
            assert_eq!(w.clipboard.log, ["snapshot", "transient:2"], "it stays");
        }
    }

    #[test]
    fn a_paste_key_refused_after_the_backspaces_is_reported_as_partly_sent() {
        let mut w = World::new();
        w.keyboard.sends_left = Some(1);
        assert_eq!(
            w.run_erasing(UseMode::Paste, &PASTE, 3),
            Ok(UseOutcome::CopiedInstead(PasteFailure::PartlySent))
        );
        assert_eq!(w.clipboard.log, ["snapshot", "transient:2"]);
    }

    #[test]
    fn a_modifier_held_for_the_trigger_is_released_before_the_backspaces() {
        // Shift for the last character of the code, let go of by then.
        let mut w = World::new();
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        w.keyboard.held_script = vec![shift, shift];
        w.run_erasing(UseMode::Paste, &PASTE, 1).unwrap();
        assert_eq!(
            w.keyboard.sent,
            [
                unmodified(shift, crate::keys::backspaces(1)),
                paste_sequence(Modifiers::default(), PasteKey::CtrlV)
            ]
        );
    }

    #[test]
    fn a_use_called_off_before_the_keys_go_out_sends_nothing_and_restores_the_clipboard() {
        let mut w = World::new();
        let mut env = Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        };
        let out = use_item_erasing(
            &mut env,
            &text_and_html(),
            UseMode::Paste,
            &PASTE,
            3,
            &|| false,
        );
        assert_eq!(out, Err(Error::Superseded));
        assert!(w.keyboard.sent.is_empty(), "no Backspace, no paste key");
        assert_eq!(w.clipboard.log, ["snapshot", "transient:2", "restore"]);
    }

    fn called_off(w: &mut World) -> Result<UseOutcome, Error> {
        let mut env = Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        };
        use_item_erasing(
            &mut env,
            &text_and_html(),
            UseMode::Paste,
            &PASTE,
            0,
            &|| false,
        )
    }

    #[test]
    fn a_use_called_off_with_the_item_left_on_the_clipboard_says_so() {
        let mut no_snapshot = World::new();
        no_snapshot.clipboard.fail_snapshot = true;
        assert_eq!(called_off(&mut no_snapshot), Err(Error::SupersededLeft));
        let mut incomplete = World::new();
        incomplete.clipboard.incomplete_snapshot = true;
        assert_eq!(called_off(&mut incomplete), Err(Error::SupersededLeft));
        let mut failed = World::new();
        failed.clipboard.restore_result = Some(Err(Error::Clipboard("busy".into())));
        assert_eq!(called_off(&mut failed), Err(Error::SupersededLeft));
        let mut newer = World::new();
        newer.clipboard.restore_result = Some(Ok(false));
        assert_eq!(
            called_off(&mut newer),
            Err(Error::Superseded),
            "the user copied something newer: our item is gone"
        );
    }

    #[test]
    fn a_use_that_fails_before_the_paste_erases_nothing() {
        let mut lost = World::new();
        lost.clipboard.never_confirm = true;
        assert!(matches!(
            lost.run_erasing(UseMode::Paste, &PASTE, 3),
            Err(Error::Clipboard(_))
        ));
        assert!(lost.keyboard.sent.is_empty(), "the typed code stays");
        // A copy (no paste route) erases nothing either.
        let mut copy = World::new();
        let _ = copy.run_erasing(UseMode::Copy, &PASTE, 3);
        assert!(copy.keyboard.sent.is_empty(), "a copy sends no keys");
    }

    #[test]
    fn paste_snapshots_writes_sends_waits_and_restores_in_order() {
        let mut w = World::new();
        assert_eq!(w.run(UseMode::Paste, &PASTE), Ok(UseOutcome::Pasted));
        assert_eq!(w.clipboard.log, ["snapshot", "transient:2", "restore"]);
        assert_eq!(w.keyboard.sent.len(), 1);
        let waited: Duration = w.timing.slept.iter().sum();
        assert!(
            waited >= RESTORE_DELAY,
            "the Target gets {RESTORE_DELAY:?} to read before the restore"
        );
    }

    /// The paste key is out and the clipboard still holds the item: what the app polls.
    fn waiting(w: &mut World) -> Waiting<FakeClipboard> {
        let mut env = Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        };
        match begin_item_erasing(
            &mut env,
            &text_and_html(),
            UseMode::Paste,
            &PASTE,
            0,
            &|| true,
        ) {
            Ok(Began::Waiting(waiting)) => waiting,
            _ => panic!("the paste key should be out and the paste still waiting"),
        }
    }

    #[test]
    fn a_ctrl_let_go_during_the_last_look_is_pressed_again_for_the_paste() {
        let mut w = World::new();
        let ctrl = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        // Held past the wait for it, up to the look at the window in front.
        let looks = CTRL_WAIT_CAP.as_millis() / POLL_INTERVAL.as_millis() + 1;
        w.keyboard.held_script = vec![ctrl; usize::try_from(looks).unwrap()];
        let _ = waiting(&mut w);
        assert_eq!(
            w.keyboard.sent,
            [crate::keys::paste_sequence(
                Modifiers::default(),
                PasteKey::CtrlV
            )],
            "never a bare V"
        );
    }

    #[test]
    fn beginning_a_paste_sends_the_key_and_never_sleeps_through_the_wait() {
        let mut w = World::new();
        let _ = waiting(&mut w);
        assert_eq!(w.keyboard.sent.len(), 1, "the paste key went out");
        assert!(
            w.timing.slept.is_empty(),
            "no sleep before the key: {:?}",
            w.timing.slept
        );
        assert_eq!(
            w.clipboard.log,
            ["snapshot", "transient:2"],
            "not restored yet"
        );
    }

    #[test]
    fn polling_restores_only_once_the_restore_delay_has_passed_since_the_key() {
        assert_eq!(RESTORE_DELAY, Duration::from_millis(500));
        let mut w = World::new();
        w.timing.now = Duration::from_secs(7);
        let mut tail = waiting(&mut w);
        assert_eq!(tail.poll(&mut w.clipboard, &mut w.timing), None);
        w.timing.now += RESTORE_DELAY.saturating_sub(Duration::from_millis(1));
        assert_eq!(
            tail.poll(&mut w.clipboard, &mut w.timing),
            None,
            "still reading"
        );
        assert_eq!(w.clipboard.log, ["snapshot", "transient:2"]);
        w.timing.now += Duration::from_millis(1);
        assert_eq!(
            tail.poll(&mut w.clipboard, &mut w.timing),
            Some(UseOutcome::Pasted)
        );
        assert_eq!(w.clipboard.log, ["snapshot", "transient:2", "restore"]);
        assert!(w.timing.slept.is_empty(), "polling never sleeps");
    }

    #[test]
    fn the_clipboard_does_not_change_between_the_key_and_the_restore() {
        // Chromium drops a paste whose clipboard sequence number moved while it read: nothing
        // but the restore may touch the clipboard after the key (no delayed rendering).
        let mut w = World::new();
        let mut tail = waiting(&mut w);
        let at_key = w.clipboard.sequence;
        w.timing.now += RESTORE_DELAY.saturating_sub(Duration::from_millis(1));
        assert_eq!(tail.poll(&mut w.clipboard, &mut w.timing), None);
        assert_eq!(w.clipboard.sequence, at_key);
    }

    #[test]
    fn no_paste_key_goes_out_until_our_write_is_confirmed() {
        // A write that takes a moment to land: the keys wait for it, then the paste is normal.
        let mut slow = World::new();
        slow.clipboard.unconfirmed_polls = 3;
        assert_eq!(slow.run(UseMode::Paste, &PASTE), Ok(UseOutcome::Pasted));
        assert_eq!(slow.keyboard.sent.len(), 1);
        assert!(
            slow.timing
                .slept
                .iter()
                .filter(|d| **d == POLL_INTERVAL)
                .count()
                >= 3,
            "waited for the write: {:?}",
            slow.timing.slept
        );

        // A write that never lands: nothing is injected (the Target would paste the previous
        // clipboard content) and the use fails.
        let mut lost = World::new();
        lost.clipboard.never_confirm = true;
        assert!(matches!(
            lost.run(UseMode::Paste, &PASTE),
            Err(Error::Clipboard(_))
        ));
        assert!(lost.keyboard.sent.is_empty(), "no stale paste");
    }

    #[test]
    fn a_failed_snapshot_still_pastes_but_does_not_restore_and_says_so() {
        let mut w = World::new();
        w.clipboard.fail_snapshot = true;
        assert_eq!(
            w.run(UseMode::Paste, &PASTE),
            Ok(UseOutcome::PastedNotRestored)
        );
        assert!(!w.clipboard.log.contains(&"restore".to_string()));
    }

    #[test]
    fn a_snapshot_that_left_a_format_out_is_not_put_back_and_says_so() {
        let mut w = World::new();
        w.clipboard.incomplete_snapshot = true;
        assert_eq!(
            w.run(UseMode::Paste, &PASTE),
            Ok(UseOutcome::PastedNotRestored)
        );
        assert!(
            !w.clipboard.log.contains(&"restore".to_string()),
            "a partial clipboard is never put back as if it were the whole"
        );
    }

    #[test]
    fn a_failed_restore_is_reported_as_not_restored() {
        let mut w = World::new();
        w.clipboard.restore_result = Some(Err(Error::Clipboard("busy".into())));
        assert_eq!(
            w.run(UseMode::Paste, &PASTE),
            Ok(UseOutcome::PastedNotRestored)
        );
    }

    #[test]
    fn a_restore_that_finds_newer_content_is_a_plain_paste() {
        let mut w = World::new();
        w.clipboard.restore_result = Some(Ok(false));
        assert_eq!(w.run(UseMode::Paste, &PASTE), Ok(UseOutcome::Pasted));
    }

    #[test]
    fn blocked_input_copies_instead() {
        let mut w = World::new();
        w.keyboard.fail = true;
        assert_eq!(
            w.run(UseMode::Paste, &PASTE),
            Ok(UseOutcome::CopiedInstead(PasteFailure::TargetUnavailable))
        );
        assert_eq!(w.clipboard.log, ["snapshot", "transient:2"]);
    }

    #[test]
    fn part_of_an_erase_reaching_the_target_is_reported_as_partly_sent() {
        let mut w = World::new();
        w.keyboard.accept_only = Some(2);
        assert_eq!(
            w.run_erasing(UseMode::Paste, &PASTE, 3),
            Ok(UseOutcome::CopiedInstead(PasteFailure::PartlySent))
        );
        // No erase asked: nothing of the user's text can be gone.
        w.keyboard.accept_only = Some(1);
        assert_eq!(
            w.run(UseMode::Paste, &PASTE),
            Ok(UseOutcome::CopiedInstead(PasteFailure::TargetUnavailable))
        );
    }

    #[test]
    fn a_paste_key_that_went_down_is_a_paste_although_its_releases_did_not_go_out() {
        // Ctrl and V are down: the window pastes, and the item must not be offered again.
        let mut w = World::new();
        w.keyboard.accept_only = Some(2);
        assert_eq!(w.run(UseMode::Paste, &PASTE), Ok(UseOutcome::Pasted));
        assert_eq!(w.clipboard.log, ["snapshot", "transient:2", "restore"]);
        // After three Backspaces (a press and a release each).
        let mut w = World::new();
        w.keyboard.accept_only = Some(8);
        assert_eq!(
            w.run_erasing(UseMode::Paste, &PASTE, 3),
            Ok(UseOutcome::Pasted)
        );
    }

    #[test]
    fn a_write_that_is_never_confirmed_puts_the_whole_clipboard_back() {
        let mut lost = World::new();
        lost.clipboard.never_confirm = true;
        assert!(lost.run(UseMode::Paste, &PASTE).is_err());
        assert_eq!(lost.clipboard.log, ["snapshot", "transient:2", "restore"]);
        // One that could not be kept whole is not put back as if it were.
        let mut part = World::new();
        part.clipboard.never_confirm = true;
        part.clipboard.incomplete_snapshot = true;
        assert!(part.run(UseMode::Paste, &PASTE).is_err());
        assert_eq!(part.clipboard.log, ["snapshot", "transient:2"]);
    }

    #[test]
    fn a_refused_or_failed_restore_does_not_fail_the_paste() {
        // Refused (newer content): our item is gone, a plain paste. Failed: it may still be there.
        for (result, outcome) in [
            (Ok(false), UseOutcome::Pasted),
            (
                Err(Error::Clipboard("busy".into())),
                UseOutcome::PastedNotRestored,
            ),
        ] {
            let mut w = World::new();
            w.clipboard.restore_result = Some(result);
            assert_eq!(w.run(UseMode::Paste, &PASTE), Ok(outcome));
            assert_eq!(w.clipboard.log, ["snapshot", "transient:2", "restore"]);
        }
    }

    #[test]
    fn a_failed_transient_write_is_an_error_and_sends_no_keys() {
        let mut w = World::new();
        w.clipboard.fail_write = true;
        assert!(w.run(UseMode::Paste, &PASTE).is_err());
        assert_eq!(w.keyboard.sent, Vec::<Vec<KeyEvent>>::new());
    }

    #[test]
    fn copy_mode_never_injects_keys() {
        let mut w = World::new();
        assert_eq!(w.run(UseMode::Copy, &PASTE), Ok(UseOutcome::Copied));
        assert_eq!(w.keyboard.sent, Vec::<Vec<KeyEvent>>::new());
        assert_eq!(w.clipboard.log, ["persistent:2"]);
    }

    #[test]
    fn copy_routes_report_why() {
        let mut w = World::new();
        let elevated = Route::Copy(CopyReason::Elevated {
            app: "taskmgr.exe".into(),
        });
        assert_eq!(
            w.run(UseMode::Paste, &elevated),
            Ok(UseOutcome::CopiedInstead(PasteFailure::TargetElevated))
        );
        let none = Route::Copy(CopyReason::NoTarget);
        assert_eq!(w.run(UseMode::Paste, &none), Ok(UseOutcome::Copied));
        assert_eq!(w.keyboard.sent, Vec::<Vec<KeyEvent>>::new());
    }

    #[test]
    fn plain_paste_writes_only_the_text_format() {
        let mut w = World::new();
        w.run(UseMode::PastePlain, &PASTE).unwrap();
        assert_eq!(w.clipboard.log[1], "transient:1");
    }

    #[test]
    fn held_alt_is_masked_in_the_injected_sequence() {
        let mut w = World::new();
        w.keyboard.held = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        w.run(UseMode::PastePlain, &PASTE).unwrap();
        let events = w.keyboard.sent.last().unwrap();
        assert!(events.contains(&KeyEvent {
            key: Key::Mask,
            down: true
        }));
        assert!(events.contains(&KeyEvent {
            key: Key::Modifier(Modifier::Alt),
            down: false
        }));
    }

    #[test]
    fn a_held_alt_let_go_of_soon_is_waited_for_and_never_released_by_us() {
        // Windows 11 Notepad takes an injected Alt-up as its access-key mode, then V as a KeyTip.
        let mut w = World::new();
        let alt = Modifiers {
            alt: true,
            ctrl: true,
            ..Modifiers::default()
        };
        w.keyboard.held_script = vec![alt, alt, alt];
        let before = w.timing.now;
        w.run(UseMode::Paste, &PASTE).unwrap();
        // Ctrl keeps nothing away: letting go of Ctrl+Alt+C opened the key tips there as well.
        assert_eq!(w.keyboard.sent.len(), 2, "one mask, then the paste");
        assert_eq!(w.keyboard.sent[0], mask_tap());
        let events = &w.keyboard.sent[1];
        assert!(events.iter().all(|e| e.key != Key::Mask));
        assert!(events.iter().all(|e| e.key != Key::Modifier(Modifier::Alt)));
        assert!(w.timing.now.saturating_sub(before) >= POLL_INTERVAL * 3);
    }

    #[test]
    fn a_held_win_is_waited_for_too() {
        let mut w = World::new();
        let win = Modifiers {
            win: true,
            ..Modifiers::default()
        };
        w.keyboard.held_script = vec![win];
        w.run(UseMode::Paste, &PASTE).unwrap();
        // Masked while it was down, so that letting go opens no Start menu; not in the paste itself.
        assert_eq!(w.keyboard.sent.len(), 2);
        assert_eq!(w.keyboard.sent[0], mask_tap());
        assert!(w.keyboard.sent[1].iter().all(|e| e.key != Key::Mask));
    }

    #[test]
    fn an_alt_pressed_on_its_own_is_masked_once_while_it_is_down() {
        // The 1.0 check, step 9: Alt pressed straight after a typed trigger opened Notepad's menu bar.
        let mut w = World::new();
        let alt = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        w.keyboard.held_script = vec![alt, alt, alt];
        w.run(UseMode::Paste, &PASTE).unwrap();
        assert_eq!(w.keyboard.sent.len(), 2, "one mask, then the paste");
        assert_eq!(w.keyboard.sent[0], mask_tap());
        let paste = &w.keyboard.sent[1];
        assert!(paste.iter().all(|e| e.key != Key::Mask));
        assert!(paste.iter().all(|e| e.key != Key::Modifier(Modifier::Alt)));
    }

    #[test]
    fn a_mask_that_cannot_be_sent_does_not_stop_the_wait() {
        let mut w = World::new();
        w.keyboard.held_script = vec![Modifiers {
            alt: true,
            ..Modifiers::default()
        }];
        w.keyboard.fail = true;
        let held = held_after_release(&mut w.keyboard, &mut w.timing);
        assert_eq!(held, Modifiers::default());
    }

    #[test]
    fn an_alt_held_past_the_cap_is_masked_after_waiting_the_cap() {
        let mut w = World::new();
        w.keyboard.held = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        let before = w.timing.now;
        w.run(UseMode::Paste, &PASTE).unwrap();
        let waited = w.timing.now.saturating_sub(before);
        assert!(waited >= RELEASE_WAIT_CAP, "{waited:?}");
        assert!(w.keyboard.sent.last().unwrap().contains(&KeyEvent {
            key: Key::Mask,
            down: true
        }));
    }

    #[test]
    fn a_held_shift_alone_is_not_waited_for() {
        let mut w = World::new();
        w.keyboard.held = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        let _ = waiting(&mut w);
        assert!(w.timing.slept.is_empty(), "{:?}", w.timing.slept);
    }

    #[test]
    fn a_ctrl_let_go_of_after_the_alt_is_waited_for() {
        // Ctrl+Alt+C on Windows: Alt was up, Ctrl was just coming up, and a bare "c" went out.
        let (ctrl_alt, ctrl) = (
            Modifiers {
                ctrl: true,
                alt: true,
                ..Modifiers::default()
            },
            Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
        );
        let mut w = World::new();
        // Alt stays down longer than Ctrl alone is waited for.
        w.keyboard.held_script = vec![ctrl_alt; 50];
        w.keyboard.held_script.extend([ctrl; 3]);
        w.run(UseMode::Paste, &PASTE).unwrap();
        assert_eq!(
            w.keyboard.sent,
            [
                mask_tap().to_vec(),
                paste_sequence(Modifiers::default(), PasteKey::CtrlV),
            ],
            "with a Ctrl of our own"
        );
    }

    #[test]
    fn a_ctrl_that_stays_down_is_waited_for_only_a_moment() {
        let ctrl = Modifiers {
            ctrl: true,
            ..Modifiers::default()
        };
        let mut w = World::new();
        w.keyboard.held = ctrl;
        let before = w.timing.now;
        assert_eq!(held_after_release(&mut w.keyboard, &mut w.timing), ctrl);
        let waited = w.timing.now.saturating_sub(before);
        assert!(waited >= CTRL_WAIT_CAP, "{waited:?}");
        assert!(waited < CTRL_WAIT_CAP + POLL_INTERVAL * 2, "{waited:?}");
        assert!(w.keyboard.sent.is_empty(), "nothing to mask");
    }

    #[test]
    fn an_unwritable_clipboard_is_an_error() {
        let mut w = World::new();
        w.clipboard.fail_write = true;
        assert!(w.run(UseMode::Paste, &PASTE).is_err());
        assert!(w.run(UseMode::Copy, &PASTE).is_err());
    }
}
