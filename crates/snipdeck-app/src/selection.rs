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
    /// the probe), or the clipboard could not be put back whole: nothing is used.
    Unavailable,
}

/// A selection grab in progress: the probe is on the clipboard and the Target is being asked to
/// copy. It never sleeps: [`poll`](Self::poll) is called about every
/// [`POLL_INTERVAL`](snipdeck_platform::pipeline::POLL_INTERVAL) and answers `None` until the
/// grab is over, with the user's clipboard put back whatever happened.
pub struct PendingCapture<C: Clipboard> {
    snapshot: Option<C::Snapshot>,
    written: C::Written,
    stage: Stage,
    next_look: Duration,
}

/// Where a grab is.
#[derive(Debug, Clone, Copy)]
enum Stage {
    /// Waiting for the probe to be the clipboard's content (this many looks so far).
    Confirming(u32),
    /// Waiting for the user to let go of `Alt` or `Win` (since when), as a paste does.
    Releasing(Duration),
    /// `Ctrl+C` is out; waiting for the clipboard to stop being the probe (looks so far).
    Answering(u32),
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
            snapshot: Some(snapshot),
            written,
            stage: Stage::Confirming(0),
            next_look: env.timing.now(),
        })
    }

    /// One look, without waiting: `None` while the grab goes on, the answer when it is over.
    pub fn poll<K: Keyboard, T: Timing>(&mut self, env: &mut Env<'_, C, K, T>) -> Option<Grab> {
        let now = env.timing.now();
        if now < self.next_look {
            return None;
        }
        loop {
            match self.stage {
                Stage::Confirming(looks) => {
                    if env.clipboard.write_confirmed(&self.written) {
                        self.stage = Stage::Releasing(now);
                    } else if looks + 1 >= POLLS {
                        return Some(self.finish(env, Grab::Unavailable));
                    } else {
                        self.stage = Stage::Confirming(looks + 1);
                        self.next_look = now + POLL;
                        return None;
                    }
                }
                Stage::Releasing(since) => {
                    let held = env.keyboard.held_modifiers();
                    if (held.alt || held.win) && now.saturating_sub(since) < RELEASE_WAIT_CAP {
                        self.next_look = now + POLL_INTERVAL;
                        return None;
                    }
                    if env.keyboard.send(&copy_sequence(held)).is_err() {
                        return Some(self.finish(env, Grab::Unavailable));
                    }
                    self.stage = Stage::Answering(0);
                    self.next_look = now + POLL;
                    return None;
                }
                Stage::Answering(looks) => {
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
                        return Some(self.finish(env, grab));
                    }
                    if looks + 1 >= POLLS {
                        return Some(self.finish(env, Grab::NoAnswer));
                    }
                    self.stage = Stage::Answering(looks + 1);
                    self.next_look = now + POLL;
                    return None;
                }
            }
        }
    }

    /// Puts the user's clipboard back whatever happened. A failure to put it back is the
    /// clipboard's own error: there is nothing better to do than not use the text.
    fn finish<K: Keyboard, T: Timing>(&mut self, env: &mut Env<'_, C, K, T>, grab: Grab) -> Grab {
        let Some(snapshot) = self.snapshot.take() else {
            return Grab::Unavailable;
        };
        if env.clipboard.restore_forced(snapshot).is_err() {
            return Grab::Unavailable;
        }
        grab
    }
}

/// The text selected in the Target, or `None` when nothing is selected, the Target does not
/// answer, or the clipboard could not be kept whole (then nothing is touched). Waits for the
/// answer: for a caller that needs the text before it goes on (`{selection}`); the capture
/// hotkey polls a [`PendingCapture`] instead.
pub fn capture<C, K, T>(env: &mut Env<'_, C, K, T>) -> Option<String>
where
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    let mut pending = PendingCapture::begin(env)?;
    loop {
        if let Some(grab) = pending.poll(env) {
            return match grab {
                Grab::Selection(clip) => clip.text.filter(|t| !t.is_empty()),
                _ => None,
            };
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
            capture(&mut Env {
                clipboard: &mut self.clipboard,
                keyboard: &mut self.keyboard,
                timing: &mut self.timing,
            })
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
        grab.poll(&mut Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        })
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
}
