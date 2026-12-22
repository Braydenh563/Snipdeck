//! `{selection}`: the text selected in the Target, read before the fill form takes the focus.
//!
//! The only way into another app's selection is to ask it to copy: this writes a probe text to the
//! clipboard, sends `Ctrl+C`, waits for the clipboard to stop being the probe, reads the text,
//! and puts the user's own clipboard back. Apps that answer `Ctrl+C` with something else are
//! never asked ([`copy_is_safe`]): a console would take it as an interrupt.
//!
//! **Unverified on Windows:** the sequence runs against fakes only. The owner must try it in
//! Notepad, a browser, Word and Windows Terminal (`tools/windows-test`).

use std::time::Duration;

use snipdeck_platform::{
    clipboard_watch::RichClip,
    keys::copy_sequence,
    payload::{Data, Payload},
    pipeline::{Clipboard, Env, Keyboard, POLL_INTERVAL, RELEASE_WAIT_CAP, Timing},
    route::Route,
};

use crate::host::ClipboardText;

/// The probe the clipboard holds until the Target answers. It starts with a zero-width space
/// so no selection a person makes is equal to it.
const PROBE: &str = "\u{200b}snipdeck-selection-probe";
/// How long between two looks at the clipboard.
const POLL: Duration = Duration::from_millis(25);
/// How many looks (so the Target has 400 ms to copy).
const POLLS: u32 = 16;
/// How long between two tries to put the user's clipboard back while another program holds it.
const RESTORE_RETRY: Duration = Duration::from_millis(100);
/// How long it is tried. By the clock, not by tries: one try may itself wait for the clipboard.
const RESTORE_FOR: Duration = Duration::from_secs(2);
/// Consoles, where `Ctrl+C` interrupts the running program when nothing is selected.
const CONSOLES: &[&str] = &[
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "conhost.exe",
    "openconsole.exe",
    "windowsterminal.exe",
    "wt.exe",
];

/// Whether `Ctrl+C` in the Target means "copy": the paste route is the plain `Ctrl+V` one and
/// the app is no console.
#[must_use]
pub fn copy_is_safe(route: &Route, app: Option<&str>) -> bool {
    matches!(
        route,
        Route::Paste {
            key: snipdeck_platform::keys::PasteKey::CtrlV
        }
    ) && !app.is_some_and(|a| CONSOLES.iter().any(|c| a.eq_ignore_ascii_case(c)))
}

/// How a selection grab ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grab {
    /// The Target copied its selection: the clipboard as the copy left it (text, and the
    /// formatted flavours that came with it).
    Selection(RichClip),
    /// The Target's copy carries a "keep me out" mark (a password manager): nothing is read.
    Excluded,
    /// The Target was asked to copy and did not answer in time: nothing was selected, or it is
    /// slow. A late copy may still land on the clipboard.
    NoAnswer,
    /// The copy could not be asked for (the key did not go out, or the clipboard would not take
    /// the probe): nothing is used.
    Unavailable,
    /// The user's clipboard could not be put back, however often it was tried: nothing is used,
    /// and the user must hear that what they had copied is gone.
    NotPutBack,
}

/// A selection grab in progress: the probe is on the clipboard and the Target is being asked to
/// copy. It never sleeps: [`poll`](Self::poll) is called about every
/// [`POLL_INTERVAL`] and answers `None` until the
/// grab is over, with the user's clipboard put back whatever happened. Another program that
/// holds the clipboard just then only delays that: the snapshot is kept and tried again.
pub struct PendingCapture<C: Clipboard> {
    snapshot: C::Snapshot,
    written: C::Written,
    stage: Stage,
    next_look: Duration,
}

/// Where a grab is.
#[derive(Debug, Clone)]
enum Stage {
    /// Waiting for the probe to be the clipboard's content (this many looks so far).
    Confirming(u32),
    /// Waiting for the user to let go of `Alt` or `Win` (since when), as a paste does.
    Releasing(Duration),
    /// `Ctrl+C` is out; waiting for the clipboard to stop being the probe (looks so far).
    Answering(u32),
    /// The grab is over, but the user's clipboard is not back yet (tried since): the last try
    /// failed and left the clipboard at `sequence`.
    Restoring {
        grab: Grab,
        since: Duration,
        sequence: u32,
    },
}

impl<C: Clipboard + ClipboardText> PendingCapture<C> {
    /// Saves the user's clipboard and puts the probe on it. `None` when the clipboard could not
    /// be kept whole or the probe could not be written (then nothing is touched).
    pub fn begin<K: Keyboard, T: Timing>(env: &mut Env<'_, C, K, T>) -> Option<Self> {
        let snapshot = env.clipboard.snapshot().ok()?;
        if !env.clipboard.is_complete(&snapshot) {
            return None;
        }
        let probe = Payload::new(vec![Data::Text(PROBE.to_owned())])?;
        let written = env.clipboard.write_transient(&probe).ok()?;
        Some(Self {
            snapshot,
            written,
            stage: Stage::Confirming(0),
            next_look: env.timing.now(),
        })
    }

    /// One look, without waiting: `None` while the grab goes on, the answer when it is over.
    /// `in_front` is asked right before `Ctrl+C` goes out: whether the window the selection is
    /// read from is still in front. In another window the key is not sent.
    pub fn poll<K: Keyboard, T: Timing>(
        &mut self,
        env: &mut Env<'_, C, K, T>,
        in_front: &dyn Fn() -> bool,
    ) -> Option<Grab> {
        let now = env.timing.now();
        if now < self.next_look {
            return None;
        }
        loop {
            match &self.stage {
                &Stage::Confirming(looks) => {
                    if env.clipboard.write_confirmed(&self.written) {
                        self.stage = Stage::Releasing(now);
                    } else if looks + 1 >= POLLS {
                        return self.restore(env, Grab::Unavailable, None);
                    } else {
                        self.stage = Stage::Confirming(looks + 1);
                        self.next_look = now + POLL;
                        return None;
                    }
                }
                &Stage::Releasing(since) => {
                    let held = env.keyboard.held_modifiers();
                    if (held.alt || held.win) && now.saturating_sub(since) < RELEASE_WAIT_CAP {
                        self.next_look = now + POLL_INTERVAL;
                        return None;
                    }
                    if !in_front() || env.keyboard.send(&copy_sequence(held)).is_err() {
                        return self.restore(env, Grab::Unavailable, None);
                    }
                    self.stage = Stage::Answering(0);
                    self.next_look = now + POLL;
                    return None;
                }
                Stage::Restoring {
                    grab,
                    since,
                    sequence,
                } => {
                    let (grab, since) = (grab.clone(), *since);
                    // Something new since the last try: the user copied it, and it stays. A Target
                    // that never answered may be the one that wrote, late: that copy goes.
                    if grab != Grab::NoAnswer {
                        match env.clipboard.sequence_number() {
                            None => return Some(Grab::NotPutBack),
                            Some(now) if now != *sequence => return Some(grab),
                            Some(_) => {}
                        }
                    }
                    return self.restore(env, grab, Some(since));
                }
                &Stage::Answering(looks) => {
                    if let Some(text) = env.clipboard.read_text()
                        && text != PROBE
                    {
                        let rich = env.clipboard.read_rich();
                        let grab = if rich.excluded {
                            Grab::Excluded
                        } else if text.trim().is_empty() {
                            Grab::NoAnswer
                        } else {
                            // The text read first is the one to keep when the second read
                            // raced a newer copy and found none.
                            Grab::Selection(RichClip {
                                text: rich.text.or(Some(text)),
                                ..rich
                            })
                        };
                        return self.restore(env, grab, None);
                    }
                    if looks + 1 >= POLLS {
                        return self.restore(env, Grab::NoAnswer, None);
                    }
                    self.stage = Stage::Answering(looks + 1);
                    self.next_look = now + POLL;
                    return None;
                }
            }
        }
    }

    /// Puts the user's clipboard back whatever happened and answers `grab`. When that fails
    /// (another program holds the clipboard) the snapshot stays for the next try. `since` is when
    /// the first try began (`None`: this is it; the reads before it do not count).
    fn restore<K: Keyboard, T: Timing>(
        &mut self,
        env: &mut Env<'_, C, K, T>,
        grab: Grab,
        since: Option<Duration>,
    ) -> Option<Grab> {
        let since = since.unwrap_or_else(|| env.timing.now());
        if env.clipboard.restore_forced(&self.snapshot).is_ok() {
            return Some(grab);
        }
        if env.timing.now().saturating_sub(since) >= RESTORE_FOR {
            return Some(Grab::NotPutBack);
        }
        // No number: the clipboard thread is stuck. A later try could not tell the user's own
        // newer copy from what is there now, and would block again.
        let Some(sequence) = env.clipboard.sequence_number() else {
            return Some(Grab::NotPutBack);
        };
        self.stage = Stage::Restoring {
            grab,
            since,
            sequence,
        };
        self.next_look = env.timing.now() + RESTORE_RETRY;
        None
    }
}

/// The text selected in the Target. [`Grab::Unavailable`] with nothing touched when the clipboard
/// could not be kept whole. Waits for the answer: for a caller that needs the text before it goes on
/// (`{selection}`); the capture hotkey polls a [`PendingCapture`] instead.
pub fn capture<C, K, T>(env: &mut Env<'_, C, K, T>, in_front: &dyn Fn() -> bool) -> Grab
where
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    let Some(mut pending) = PendingCapture::begin(env) else {
        return Grab::Unavailable;
    };
    loop {
        if let Some(grab) = pending.poll(env, in_front) {
            return grab;
        }
        env.timing.sleep(POLL_INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use snipdeck_platform::{
        keys::{Key, PasteKey},
        pipeline::Error,
        testing::{FakeClipboard, FakeKeyboard, FakeTiming},
    };

    use super::*;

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
        fn capture(&mut self) -> Option<String> {
            let grab = capture(
                &mut Env {
                    clipboard: &mut self.clipboard,
                    keyboard: &mut self.keyboard,
                    timing: &mut self.timing,
                },
                &|| true,
            );
            match grab {
                Grab::Selection(clip) => clip.text,
                _ => None,
            }
        }
    }

    #[test]
    fn library_23_the_selection_is_copied_read_and_the_clipboard_put_back() {
        let mut w = World::new();
        w.clipboard.copy_arrives = Some((2, "chosen words".into()));
        assert_eq!(w.capture().as_deref(), Some("chosen words"));
        assert_eq!(
            w.clipboard.log.first().map(String::as_str),
            Some("snapshot")
        );
        assert_eq!(
            w.clipboard.log.last().map(String::as_str),
            Some("restore_forced")
        );
        let sent = &w.keyboard.sent;
        assert_eq!(sent.len(), 1);
        assert!(sent[0].iter().any(|e| e.key == Key::C && e.down));
        assert!(!sent[0].iter().any(|e| e.key == Key::V));
        // The wait was made with the fake clock only.
        assert!(w.timing.now < Duration::from_millis(400));
    }

    #[test]
    fn library_23_nothing_selected_gives_nothing_and_still_restores() {
        let mut w = World::new();
        assert_eq!(w.capture(), None);
        assert_eq!(
            w.clipboard.log.last().map(String::as_str),
            Some("restore_forced")
        );
        assert!(w.timing.now >= Duration::from_millis(400));
    }

    #[test]
    fn library_23_a_clipboard_that_cannot_be_kept_is_not_touched() {
        let mut w = World::new();
        w.clipboard.fail_snapshot = true;
        assert_eq!(w.capture(), None);
        assert_eq!(w.keyboard.sent.len(), 0);
        assert_eq!(w.clipboard.written.len(), 0);

        let mut partial = World::new();
        partial.clipboard.incomplete_snapshot = true;
        assert_eq!(partial.capture(), None);
        assert_eq!(partial.keyboard.sent.len(), 0);
        assert_eq!(partial.clipboard.written.len(), 0);

        let mut lost = World::new();
        lost.clipboard.copy_arrives = Some((0, "x".into()));
        lost.clipboard.restore_forced_result = Some(Err(Error::Clipboard("busy".into())));
        assert_eq!(lost.capture(), None);

        let mut blocked = World::new();
        blocked.keyboard.fail = true;
        blocked.clipboard.copy_arrives = Some((0, "x".into()));
        assert_eq!(blocked.capture(), None);
    }

    #[test]
    fn library_23_consoles_and_other_paste_keys_are_never_asked_to_copy() {
        let ctrl_v = Route::Paste {
            key: PasteKey::CtrlV,
        };
        assert!(copy_is_safe(&ctrl_v, Some("notepad.exe")));
        assert!(copy_is_safe(&ctrl_v, None));
        assert!(!copy_is_safe(&ctrl_v, Some("WindowsTerminal.exe")));
        assert!(!copy_is_safe(&ctrl_v, Some("pwsh.exe")));
        assert!(!copy_is_safe(
            &Route::Paste {
                key: PasteKey::CtrlShiftV
            },
            Some("alacritty.exe")
        ));
    }

    /// One poll of a grab at the fake clock's current time.
    fn poll(w: &mut World, grab: &mut PendingCapture<FakeClipboard>) -> Option<Grab> {
        grab.poll(
            &mut Env {
                clipboard: &mut w.clipboard,
                keyboard: &mut w.keyboard,
                timing: &mut w.timing,
            },
            &|| true,
        )
    }

    #[test]
    fn a_polled_grab_never_sleeps_and_answers_when_the_target_has() {
        let mut w = World::new();
        w.clipboard.copy_arrives = Some((2, "chosen words".into()));
        let mut grab = PendingCapture::begin(&mut Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        })
        .expect("begun");
        let mut answer = None;
        for _ in 0..200 {
            answer = poll(&mut w, &mut grab);
            if answer.is_some() {
                break;
            }
            // The host's timer moves the clock between looks; nothing here waits.
            w.timing.now += Duration::from_millis(10);
        }
        assert!(
            matches!(&answer, Some(Grab::Selection(c)) if c.text.as_deref() == Some("chosen words")),
            "{answer:?}"
        );
        assert!(w.timing.slept.is_empty(), "a poll never sleeps");
        assert_eq!(
            w.clipboard.log.last().map(String::as_str),
            Some("restore_forced")
        );
    }

    #[test]
    fn a_polled_grab_before_its_next_look_does_nothing() {
        let mut w = World::new();
        let mut grab = PendingCapture::begin(&mut Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        })
        .expect("begun");
        assert_eq!(poll(&mut w, &mut grab), None);
        let sent = w.keyboard.sent.len();
        // The same instant again: no look is due, so nothing more is sent.
        assert_eq!(poll(&mut w, &mut grab), None);
        assert_eq!(w.keyboard.sent.len(), sent);
    }

    #[test]
    fn a_polled_grab_with_no_answer_ends_as_no_answer_and_puts_the_clipboard_back() {
        let mut w = World::new();
        let mut grab = PendingCapture::begin(&mut Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        })
        .expect("begun");
        let mut answer = None;
        for _ in 0..400 {
            answer = poll(&mut w, &mut grab);
            if answer.is_some() {
                break;
            }
            w.timing.now += Duration::from_millis(10);
        }
        assert_eq!(answer, Some(Grab::NoAnswer));
        assert_eq!(
            w.clipboard.log.last().map(String::as_str),
            Some("restore_forced")
        );
    }

    /// A grab whose selection was read while another program holds the clipboard: the first try
    /// to put the user's own back has failed.
    fn held_up(w: &mut World) -> PendingCapture<FakeClipboard> {
        let mut grab = begun_held_up(w);
        while tries(w) == 0 {
            assert_eq!(poll(w, &mut grab), None);
            w.timing.now += Duration::from_millis(10);
        }
        grab
    }

    fn begun_held_up(w: &mut World) -> PendingCapture<FakeClipboard> {
        w.clipboard.written = vec![Payload::new(vec![Data::Text("mine".into())]).expect("text")];
        w.clipboard.copy_arrives = Some((0, "chosen words".into()));
        w.clipboard.restore_forced_result = Some(Err(Error::Clipboard("busy".into())));
        PendingCapture::begin(&mut Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        })
        .expect("begun")
    }

    fn tries(w: &World) -> usize {
        let log = &w.clipboard.log;
        log.iter().filter(|l| *l == "restore_forced").count()
    }

    fn finish(w: &mut World, grab: &mut PendingCapture<FakeClipboard>) -> Grab {
        for _ in 0..1_000 {
            if let Some(answer) = poll(w, grab) {
                return answer;
            }
            w.timing.now += Duration::from_millis(10);
        }
        panic!("the grab never ends");
    }

    #[test]
    fn a_busy_clipboard_is_put_back_once_it_is_free() {
        let mut w = World::new();
        let mut grab = held_up(&mut w);
        for _ in 0..50 {
            assert_eq!(poll(&mut w, &mut grab), None, "still held, not given up");
            w.timing.now += Duration::from_millis(10);
        }
        assert!(tries(&w) > 2, "tried again meanwhile");
        w.clipboard.restore_forced_result = None;
        assert!(matches!(finish(&mut w, &mut grab), Grab::Selection(_)));
        let now = w.clipboard.current().map(|p| p.data()[0].clone());
        assert_eq!(now, Some(Data::Text("mine".into())));
    }

    #[test]
    fn a_newer_copy_of_the_users_is_not_replaced_by_the_old_one() {
        let mut w = World::new();
        let mut grab = held_up(&mut w);
        let before = tries(&w);
        w.clipboard.restore_forced_result = None;
        w.clipboard.sequence += 1;
        assert!(matches!(finish(&mut w, &mut grab), Grab::Selection(_)));
        assert_eq!(tries(&w), before, "the newer copy stays");
    }

    #[test]
    fn a_clipboard_that_never_comes_free_ends_the_grab_and_is_reported() {
        let mut w = World::new();
        let mut grab = held_up(&mut w);
        let since = w.timing.now;
        assert_eq!(finish(&mut w, &mut grab), Grab::NotPutBack);
        assert!(w.timing.now < since + Duration::from_secs(3));
    }

    #[test]
    fn a_stuck_clipboard_is_reported_and_not_taken_for_a_newer_copy() {
        // Stuck at the first try: one try, and the user is told.
        let mut w = World::new();
        let mut grab = begun_held_up(&mut w);
        w.clipboard.stuck = true;
        assert_eq!(finish(&mut w, &mut grab), Grab::NotPutBack);
        assert_eq!(tries(&w), 1);
        // Stuck from the second look on.
        let mut w = World::new();
        let mut grab = held_up(&mut w);
        w.clipboard.stuck = true;
        assert_eq!(finish(&mut w, &mut grab), Grab::NotPutBack);
        assert_eq!(tries(&w), 1);
    }

    /// A clock whose readings are given, as when the calls between them are slow; the last stays.
    struct Readings(Vec<Duration>);

    impl Timing for Readings {
        fn now(&mut self) -> Duration {
            if self.0.len() > 1 {
                self.0.remove(0)
            } else {
                self.0[0]
            }
        }
        fn sleep(&mut self, _: Duration) {}
    }

    /// The look that first tries to put the clipboard back, its clock read at these seconds: as
    /// the look begins, as the try begins, after the try.
    fn first_try(seconds: [u64; 3]) -> Option<Grab> {
        let mut w = World::new();
        let mut grab = begun_held_up(&mut w);
        loop {
            w.timing.now += Duration::from_millis(100);
            let now = w.timing.now;
            let end = grab.poll(
                &mut Env {
                    clipboard: &mut w.clipboard,
                    keyboard: &mut w.keyboard,
                    timing: &mut Readings(seconds.map(|s| now + Duration::from_secs(s)).to_vec()),
                },
                &|| true,
            );
            if tries(&w) > 0 {
                return end;
            }
            assert_eq!(end, None);
        }
    }

    #[test]
    fn slow_reads_do_not_use_up_the_time_to_put_the_clipboard_back() {
        assert_eq!(first_try([0, 3, 3]), None, "it is tried again");
    }

    #[test]
    fn a_first_try_that_takes_too_long_is_the_last() {
        assert_eq!(first_try([0, 0, 5]), Some(Grab::NotPutBack));
    }

    #[test]
    fn slow_tries_to_put_the_clipboard_back_do_not_add_up() {
        let mut w = World::new();
        let mut grab = held_up(&mut w);
        let since = w.timing.now;
        let end = loop {
            // Each try waits for the clipboard itself.
            w.timing.now += Duration::from_millis(250);
            let mut env = Env {
                clipboard: &mut w.clipboard,
                keyboard: &mut w.keyboard,
                timing: &mut w.timing,
            };
            if let Some(end) = grab.poll(&mut env, &|| true) {
                break end;
            }
        };
        assert_eq!(end, Grab::NotPutBack);
        assert!(w.timing.now < since + Duration::from_secs(3));
    }

    #[test]
    fn the_copy_key_goes_to_no_other_window() {
        let mut w = World::new();
        w.clipboard.copy_arrives = Some((0, "not this".into()));
        let mut env = Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        };
        assert_eq!(capture(&mut env, &|| false), Grab::Unavailable);
        assert_eq!(
            w.keyboard.sent,
            [] as [Vec<snipdeck_platform::keys::KeyEvent>; 0]
        );
        assert_eq!(tries(&w), 1, "and the clipboard is back");
    }
}
