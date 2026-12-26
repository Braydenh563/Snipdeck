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
    clipboard_watch::{Holds, RichClip},
    keys::copy_sequence,
    payload::{Data, Payload},
    pipeline::{CHORD_HOLD, Clipboard, Env, Keyboard, POLL_INTERVAL, PutBack, ReleaseWait, Timing},
    route::Route,
};

use crate::{controller::ClipboardDigest, host::ClipboardText};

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
/// Whether `Ctrl+C` in the Target means "copy": the paste route is the plain `Ctrl+V` one and
/// the app is no console.
#[must_use]
pub fn copy_is_safe(route: &Route, app: Option<&str>) -> bool {
    matches!(
        route,
        Route::Paste {
            key: snipdeck_platform::keys::PasteKey::CtrlV
        }
    ) && !app.is_some_and(snipdeck_platform::keys::is_console)
}

/// How a selection grab ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grab {
    /// The Target copied its selection: the clipboard as the copy left it (text, and the
    /// formatted flavours that came with it).
    Selection(RichClip),
    /// The Target's copy carries a "keep me out" mark (a password manager), or whether it does
    /// could not be seen: nothing is used.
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
/// holds the clipboard just then only delays that: the snapshot is kept and tried again. The one
/// thing it does not go over is something the user copied meanwhile.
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
    /// Waiting for the user to let go of `Alt`, `Win` and `Ctrl`, as a paste does.
    Releasing(ReleaseWait),
    /// `Ctrl+C` is out; waiting for the clipboard to stop being the probe (looks so far).
    /// With what the Target answered once its text was read but not yet its marks.
    Answering(u32, Option<Over>),
    /// The grab is over, but the user's clipboard is not back yet (tried since).
    Restoring {
        grab: Grab,
        since: Duration,
        over: Over,
    },
}

/// What the user's clipboard may be put back over. Anything else on the clipboard is newer, the
/// user's own, and stays.
#[derive(Debug, Clone)]
enum Over {
    /// The probe: the Target was not asked to copy.
    Probe,
    /// The Target's copy: this number (from just before the text was read), or this text.
    /// A changed number alone proves nothing: it also rises when a delayed format is rendered, for
    /// a clipboard manager as much as for our own read.
    Answer {
        sequence: u32,
        text: ClipboardDigest,
    },
    /// Our own put-back that lacks a format, at this number.
    Part(u32),
    /// Whatever is there: a Target that never answered may copy late, and that cannot be told
    /// from a copy of the user's.
    Anything,
}

impl Over {
    /// Whether `text` is the Target's copy.
    fn is_answer(&self, text: &str) -> bool {
        matches!(self, Self::Answer { text: answer, .. } if answer.matches(text))
    }
}

/// Whether the clipboard may be replaced now.
enum Replace {
    Yes,
    No,
    /// It holds a text that cannot be read just now.
    Unknown,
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
            match &mut self.stage {
                &mut Stage::Confirming(looks) => {
                    if env.clipboard.write_confirmed(&self.written) {
                        self.stage = Stage::Releasing(ReleaseWait::new(now));
                    } else if looks + 1 >= POLLS {
                        return self.restore(env, Grab::Unavailable, Over::Probe, None);
                    } else {
                        self.stage = Stage::Confirming(looks + 1);
                        self.next_look = now + POLL;
                        return None;
                    }
                }
                Stage::Releasing(wait) => {
                    let held = env.keyboard.held_modifiers();
                    if !wait.is_over(held, now) {
                        self.next_look = now + POLL_INTERVAL;
                        return None;
                    }
                    // Something the user copied during the wait: its text would be taken for the
                    // selection, and the Target's copy would replace it.
                    let asked = self.holds_probe(env.clipboard)
                        && in_front()
                        && match env.keyboard.send_held(&copy_sequence(held), CHORD_HOLD) {
                            Ok(()) => true,
                            Err(error) => error.keys_acted(),
                        };
                    if !asked {
                        return self.restore(env, Grab::Unavailable, Over::Probe, None);
                    }
                    self.stage = Stage::Answering(0, None);
                    self.next_look = now + POLL;
                    return None;
                }
                Stage::Restoring { grab, since, over } => {
                    let (grab, since, over) = (grab.clone(), *since, over.clone());
                    return self.restore(env, grab, over, Some(since));
                }
                Stage::Answering(looks, first) => {
                    let looks = *looks;
                    let mut first = first.clone();
                    // Before the reads: a copy the user makes during them has another number.
                    // No number: the clipboard is stuck, and a read would only block again.
                    if let Some(sequence) = env.clipboard.sequence_number()
                        && let Some(text) = env.clipboard.read_text()
                        && text != PROBE
                    {
                        let over = first.take().unwrap_or_else(|| Over::Answer {
                            sequence,
                            text: ClipboardDigest::of(&text),
                        });
                        let rich = env.clipboard.read_rich();
                        // Something newer took the answer's place before its marks were seen:
                        // whether it asked to be kept out is not known, and the newer one is not
                        // the selection.
                        let newer = !over.is_answer(&text)
                            || rich.text.as_ref().is_some_and(|t| !over.is_answer(t));
                        if newer || rich.excluded {
                            return self.restore(env, Grab::Excluded, over, None);
                        }
                        if rich.text.is_some() {
                            let grab = if text.trim().is_empty() {
                                Grab::NoAnswer
                            } else {
                                Grab::Selection(rich)
                            };
                            return self.restore(env, grab, over, None);
                        }
                        // Busy just then: its marks are looked for again.
                        first = Some(over);
                    }
                    if looks + 1 >= POLLS {
                        let (grab, over) = match first {
                            Some(over) => (Grab::Excluded, over),
                            None => (Grab::NoAnswer, Over::Anything),
                        };
                        return self.restore(env, grab, over, None);
                    }
                    self.stage = Stage::Answering(looks + 1, first);
                    self.next_look = now + POLL;
                    return None;
                }
            }
        }
    }

    /// Whether the probe is still on the clipboard, also when a clipboard manager wrote it anew.
    fn holds_probe(&self, clipboard: &mut C) -> bool {
        clipboard.write_confirmed(&self.written) || clipboard.read_text().as_deref() == Some(PROBE)
    }

    /// Whether what the clipboard holds now, at number `now`, is what `over` allows to replace.
    fn may_replace(&self, clipboard: &mut C, over: &Over, now: u32) -> Replace {
        let known = match over {
            Over::Part(sequence) if *sequence != now => return Replace::No,
            Over::Anything | Over::Part(_) => true,
            Over::Answer { sequence, .. } => *sequence == now,
            Over::Probe => clipboard.write_confirmed(&self.written),
        };
        if known {
            return Replace::Yes;
        }
        let same = match (clipboard.read_text(), over) {
            (Some(text), Over::Answer { .. }) => over.is_answer(&text),
            (Some(text), _) => text == PROBE,
            (None, _) => match clipboard.holds() {
                Holds::Text => return Replace::Unknown,
                Holds::Other => false,
                // Emptied: nothing of the user's to lose there, and the snapshot is.
                Holds::Nothing => true,
            },
        };
        if same { Replace::Yes } else { Replace::No }
    }

    /// Puts the user's clipboard back over what `over` allows and answers `grab`. When that fails
    /// (another program holds the clipboard) the snapshot stays for the next try. `since` is when
    /// the first try began (`None`: this is it; the reads before it do not count).
    fn restore<K: Keyboard, T: Timing>(
        &mut self,
        env: &mut Env<'_, C, K, T>,
        grab: Grab,
        mut over: Over,
        since: Option<Duration>,
    ) -> Option<Grab> {
        let since = since.unwrap_or_else(|| env.timing.now());
        // No number: the clipboard thread is stuck, and a try would block again.
        let Some(sequence) = env.clipboard.sequence_number() else {
            return Some(Grab::NotPutBack);
        };
        match self.may_replace(env.clipboard, &over, sequence) {
            Replace::No => return Some(grab),
            Replace::Unknown => {}
            // `sequence` was read before the look at the content, so a copy made since is seen.
            Replace::Yes => match env.clipboard.restore_forced(&self.snapshot, sequence) {
                Ok(PutBack::Whole) => return Some(grab),
                Ok(PutBack::Partly(now)) if !matches!(over, Over::Anything) => {
                    over = Over::Part(now);
                }
                Ok(PutBack::Partly(_) | PutBack::Changed) | Err(_) => {}
            },
        }
        let now = env.timing.now();
        if now.saturating_sub(since) >= RESTORE_FOR {
            return Some(Grab::NotPutBack);
        }
        self.stage = Stage::Restoring { grab, since, over };
        self.next_look = now + RESTORE_RETRY;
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
        keys::{Key, Modifiers, PasteKey},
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
        // An app that reads Ctrl late would type a "c" over the selection.
        assert_eq!(w.keyboard.held_for, [CHORD_HOLD]);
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
        w.clipboard.user_copies(text("newer"));
        assert!(matches!(finish(&mut w, &mut grab), Grab::Selection(_)));
        assert_eq!(tries(&w), before, "the newer copy stays");
        assert_eq!(held(&w), Some(Data::Text("newer".into())));
    }

    fn text(text: &str) -> Payload {
        Payload::new(vec![Data::Text(text.into())]).expect("text")
    }

    fn held(w: &World) -> Option<Data> {
        w.clipboard.current().map(|p| p.data()[0].clone())
    }

    /// A grab about to put "mine" back over the Target's "chosen words".
    fn answered() -> World {
        let mut w = World::new();
        w.clipboard.written = vec![text("mine")];
        w.clipboard.copy_arrives = Some((0, "chosen words".into()));
        w
    }

    #[test]
    fn a_copy_the_user_makes_before_the_first_try_stays() {
        for newer in [
            text("newer"),
            Payload::new(vec![Data::Png(vec![9])]).expect("picture"),
        ] {
            let mut w = answered();
            w.clipboard.copied_before_restore = Some(newer.clone());
            assert_eq!(w.capture().as_deref(), Some("chosen words"));
            assert_eq!(held(&w), Some(newer.data()[0].clone()));
        }
    }

    #[test]
    fn a_new_number_with_the_same_text_is_still_the_targets_copy() {
        // Win+V's history or a clipboard manager read a delayed format, or wrote it anew.
        let mut w = answered();
        w.clipboard.copied_before_restore = Some(text("chosen words"));
        assert_eq!(w.capture().as_deref(), Some("chosen words"));
        assert_eq!(held(&w), Some(Data::Text("mine".into())));
    }

    #[test]
    fn a_part_that_was_put_back_is_completed() {
        let mut w = World::new();
        let mut grab = held_up(&mut w);
        w.clipboard.restore_forced_result = Some(Ok(PutBack::Partly(0)));
        w.timing.now += Duration::from_millis(100);
        assert_eq!(poll(&mut w, &mut grab), None, "a format is missing: again");
        assert_eq!(held(&w), None);
        w.clipboard.restore_forced_result = None;
        assert!(matches!(finish(&mut w, &mut grab), Grab::Selection(_)));
        assert_eq!(held(&w), Some(Data::Text("mine".into())));
    }

    #[test]
    fn an_emptied_clipboard_gets_the_users_own_back() {
        let mut w = World::new();
        let mut grab = held_up(&mut w);
        w.clipboard.restore_forced_result = None;
        w.clipboard.is_emptied();
        assert!(matches!(finish(&mut w, &mut grab), Grab::Selection(_)));
        assert_eq!(held(&w), Some(Data::Text("mine".into())));
    }

    #[test]
    fn a_new_text_that_cannot_be_read_yet_is_neither_replaced_nor_given_up() {
        for (now_there, stays) in [("newer", "newer"), ("chosen words", "mine")] {
            let mut w = World::new();
            let mut grab = held_up(&mut w);
            let before = tries(&w);
            w.clipboard.restore_forced_result = None;
            w.clipboard.user_copies(text(now_there));
            w.clipboard.unreadable = true;
            for _ in 0..30 {
                assert_eq!(poll(&mut w, &mut grab), None);
                w.timing.now += Duration::from_millis(10);
            }
            assert_eq!(tries(&w), before);
            w.clipboard.unreadable = false;
            assert!(matches!(finish(&mut w, &mut grab), Grab::Selection(_)));
            assert_eq!(held(&w), Some(Data::Text(stays.into())));
        }
    }

    #[test]
    fn a_text_whose_marks_could_not_be_read_is_read_again() {
        let mut w = answered();
        w.clipboard.arrival_excluded = true;
        w.clipboard.rich_busy = 2;
        assert_eq!(w.capture(), None, "a password manager's copy");
        let mut w = answered();
        w.clipboard.rich_busy = 2;
        assert_eq!(w.capture().as_deref(), Some("chosen words"));
        assert_eq!(held(&w), Some(Data::Text("mine".into())));
    }

    #[test]
    fn an_answer_whose_marks_stay_unread_is_not_used_and_a_newer_copy_stays() {
        // Never readable: ends without the text, and not as if nothing had been answered.
        let mut w = answered();
        w.clipboard.rich_busy = u32::MAX;
        w.clipboard.copied_before_restore = Some(text("newer"));
        let mut grab = PendingCapture::begin(&mut Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        })
        .expect("begun");
        assert_eq!(finish(&mut w, &mut grab), Grab::Excluded);
        assert_eq!(held(&w), Some(Data::Text("newer".into())));
        // Replaced before the next look: the newer copy is not the selection.
        let mut w = answered();
        w.clipboard.rich_busy = 1;
        let mut grab = PendingCapture::begin(&mut Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        })
        .expect("begun");
        while w.clipboard.rich_busy > 0 {
            assert_eq!(poll(&mut w, &mut grab), None);
            w.timing.now += Duration::from_millis(10);
        }
        w.clipboard.user_copies(text("newer"));
        assert_eq!(finish(&mut w, &mut grab), Grab::Excluded);
        assert_eq!(held(&w), Some(Data::Text("newer".into())));
    }

    #[test]
    fn a_copy_made_between_the_two_reads_is_not_the_selection_and_stays() {
        let mut w = answered();
        w.clipboard.copied_before_rich = Some(text("newer"));
        assert_eq!(w.capture(), None);
        assert_eq!(held(&w), Some(Data::Text("newer".into())));
    }

    #[test]
    fn a_copy_made_after_a_part_was_put_back_stays() {
        let mut w = World::new();
        let mut grab = held_up(&mut w);
        w.clipboard.restore_forced_result = Some(Ok(PutBack::Partly(0)));
        w.timing.now += Duration::from_millis(100);
        assert_eq!(poll(&mut w, &mut grab), None);
        w.clipboard.restore_forced_result = None;
        w.clipboard.user_copies(text("newer"));
        assert!(matches!(finish(&mut w, &mut grab), Grab::Selection(_)));
        assert_eq!(held(&w), Some(Data::Text("newer".into())));
    }

    #[test]
    fn a_ctrl_still_held_from_the_hotkey_is_waited_for() {
        // Ctrl+Alt+C with Alt let go of first: the user's Ctrl is about to come up too, and the
        // "c" would be typed over the selection.
        let mut w = World::new();
        w.clipboard.copy_arrives = Some((2, "chosen words".into()));
        w.keyboard.held.ctrl = true;
        let mut grab = PendingCapture::begin(&mut Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        })
        .expect("begun");
        assert_eq!(poll(&mut w, &mut grab), None);
        assert_eq!(w.keyboard.sent.len(), 0, "not with the user's Ctrl");
        w.keyboard.held.ctrl = false;
        assert!(matches!(finish(&mut w, &mut grab), Grab::Selection(_)));
        assert_eq!(w.keyboard.sent, [copy_sequence(Modifiers::default())]);
    }

    /// A grab waiting for the user to let go of Alt, when `newer` gets on the clipboard.
    fn copied_during_the_wait(newer: &str) -> (World, Grab) {
        let mut w = World::new();
        w.clipboard.written = vec![text("mine")];
        w.keyboard.held.alt = true;
        let mut grab = PendingCapture::begin(&mut Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        })
        .expect("begun");
        assert_eq!(poll(&mut w, &mut grab), None);
        w.clipboard.user_copies(text(newer));
        w.keyboard.held.alt = false;
        let end = finish(&mut w, &mut grab);
        (w, end)
    }

    #[test]
    fn a_copy_made_before_the_target_is_asked_stays_and_no_key_goes_out() {
        let (w, end) = copied_during_the_wait("newer");
        assert_eq!(end, Grab::Unavailable);
        assert_eq!(w.keyboard.sent.len(), 0);
        assert_eq!(held(&w), Some(Data::Text("newer".into())));
    }

    #[test]
    fn a_probe_written_anew_by_a_clipboard_manager_does_not_stop_the_grab() {
        let (w, end) = copied_during_the_wait(PROBE);
        assert_eq!(end, Grab::NoAnswer, "asked");
        assert_eq!(w.keyboard.sent.len(), 1);
        assert_eq!(held(&w), Some(Data::Text("mine".into())));
    }

    #[test]
    fn a_probe_that_is_never_confirmed_is_not_left_on_the_clipboard() {
        let mut w = answered();
        w.clipboard.copy_arrives = None;
        w.clipboard.never_confirm = true;
        assert_eq!(w.capture(), None);
        assert_eq!(held(&w), Some(Data::Text("mine".into())));
    }

    #[test]
    fn a_copy_key_that_went_down_counts_although_its_releases_did_not_go_out() {
        let mut w = answered();
        w.keyboard.accept_only = Some(2);
        assert_eq!(w.capture().as_deref(), Some("chosen words"));
        assert_eq!(held(&w), Some(Data::Text("mine".into())));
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
        // Stuck before the first try: a try would only block again, and the user is told.
        let mut w = World::new();
        let mut grab = begun_held_up(&mut w);
        w.clipboard.stuck = true;
        assert_eq!(finish(&mut w, &mut grab), Grab::NotPutBack);
        assert_eq!(tries(&w), 0);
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
