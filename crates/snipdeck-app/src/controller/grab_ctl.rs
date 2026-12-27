//! The capture hotkey: saves the text selected in the app the user is in, or else the clipboard.
//!
//! The selection is read by asking the Target to copy (see [`crate::selection`]). That takes up
//! to a second when the Target is slow, so it never waits here: a [`PendingCapture`] is polled on
//! the paste timer chain, like the tail of a paste, and the UI thread stays free.

use std::time::Duration;

use snipdeck_platform::{
    clipboard_watch::RichClip,
    pipeline::{Clipboard, Env, Keyboard, Timing},
    route::Target,
};

use super::{Controller, Library, neutral, use_ctl::in_front};
use crate::{
    paste_create::looks_secret,
    selection::{self, Grab, PendingCapture},
    toast::ToastMessage,
};

/// How long the Recent gate stays shut after a grab that got no answer: a Target that is slow to
/// copy lands its copy late, and that is the app's own, not something the user copied.
const GRAB_GRACE: Duration = Duration::from_secs(1);

/// A selection grab in progress, with what the clipboard held before it (the text to save when
/// there turns out to be no selection).
pub(super) struct PendingGrab<C: Clipboard> {
    capture: PendingCapture<C>,
    /// The window the selection is read from: the copy key goes nowhere else.
    aimed: Option<Target>,
    fallback: RichClip,
    /// The hotkey was pressed in another app: the toast is shown on screen, not only in a
    /// window of Snipdeck that app may cover.
    outside: bool,
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + crate::host::ClipboardText,
    K: Keyboard,
    T: Timing,
{
    /// The capture hotkey: saves the text selected in the app the user is in, or else the text on
    /// the clipboard, as a new item at the top of the list the Panel last showed (pressed in another app: never a
    /// palette, see `capture::outside_list`; pressed in Snipdeck: the default list), and
    /// says so in a toast with Undo. With neither, the toast says what to do. The save happens when
    /// the Target has answered (a few polls of the paste timer later), not before this returns.
    pub fn quick_capture(&mut self) {
        // A second press while the first still waits for its Target changes nothing.
        if self.grab.is_some() {
            return;
        }
        // The foreground may have moved since the last event: the copy goes to what is in front now.
        self.on_target_changed();
        // A paste that still puts the user's clipboard back must finish first: the grab would
        // snapshot the paste text as "the user's clipboard" and restore it for good.
        self.drain_paste();
        // Read before the selection copy borrows the clipboard, so the fallback is what the user
        // had copied, never the copy of the selection.
        let fallback = self.services.clipboard.read_rich();
        let route = self.model.route();
        let app = self.model.target().map(|t| t.app.clone());
        // Ctrl+C sent while Snipdeck itself is in front would copy nothing, in Snipdeck.
        // Pressed in another app, the answer must be seen there: a Panel that is collapsed to its
        // handle, or a Main window behind that app, shows the toast to nobody.
        let outside = !self.target.own_foreground();
        if !selection::copy_is_safe(&route, app.as_deref()) || !outside {
            self.with_outside(outside, |ctl| ctl.save_clip(&fallback));
            return;
        }
        // The copy of the selection is the app's own: the Recent listener must not store it.
        self.shut_recent_gate();
        let mut env = Env {
            clipboard: &mut self.services.clipboard,
            keyboard: &mut self.services.keyboard,
            timing: &mut self.services.timing,
        };
        if let Some(capture) = PendingCapture::begin(&mut env) {
            self.grab = Some(PendingGrab {
                capture,
                aimed: self.model.target().cloned(),
                fallback,
                outside,
            });
            if let Some(wake) = &self.on_paste_waiting {
                wake();
            }
        } else {
            self.sync_recent_gate();
            self.with_outside(outside, |ctl| ctl.save_clip(&fallback));
        }
    }

    /// The Panel's add-from-clipboard button and the Quick capture command: the clipboard text
    /// only. The Panel has the focus then, so a copy would not reach the app the selection is in.
    /// `false` when there was nothing to capture (the toast says so).
    pub fn capture_clipboard(&mut self) -> bool {
        self.drain_paste();
        let clip = self.services.clipboard.read_rich();
        self.save_clip(&clip)
    }

    /// Whether a grab waits for its Target, or the Recent gate is still shut after one.
    pub(super) fn grab_pending(&self) -> bool {
        self.grab.is_some() || self.grab_grace.is_some()
    }

    /// One look at the grab, without sleeping; when it is over the text is saved now.
    pub(super) fn grab_tick(&mut self) {
        let Some(mut pending) = self.grab.take() else {
            self.end_grace();
            return;
        };
        let mut env = Env {
            clipboard: &mut self.services.clipboard,
            keyboard: &mut self.services.keyboard,
            timing: &mut self.services.timing,
        };
        let target = &self.target;
        let front = || in_front(target.as_ref(), pending.aimed.as_ref());
        match pending.capture.poll(&mut env, &front) {
            None => self.grab = Some(pending),
            Some(grab) => self.with_outside(pending.outside, |ctl| {
                ctl.finish_grab(grab, &pending.fallback);
            }),
        }
    }

    fn finish_grab(&mut self, grab: Grab, fallback: &RichClip) {
        self.tick_changed = true;
        match grab {
            Grab::Selection(clip) => {
                self.sync_recent_gate();
                self.save_clip(&clip);
            }
            Grab::Excluded => {
                self.sync_recent_gate();
                self.show_toast(neutral(ToastMessage::NothingToCapture));
            }
            Grab::NoAnswer => {
                // The gate stays shut a moment longer for a late copy.
                self.grab_grace = Some(self.services.timing.now() + GRAB_GRACE);
                self.save_clip(fallback);
            }
            Grab::Unavailable => {
                self.sync_recent_gate();
                self.save_clip(fallback);
            }
            Grab::NotPutBack => {
                self.sync_recent_gate();
                // What was copied is saved as an item, as far as it was text; the rest is lost.
                self.save_clip(fallback);
                self.queue_toast(neutral(ToastMessage::ClipboardNotPutBack));
            }
        }
    }

    fn shut_recent_gate(&mut self) {
        self.grab_grace = None;
        if let Some(gate) = &self.recent_gate {
            gate.set(false);
        }
    }

    fn end_grace(&mut self) {
        if let Some(until) = self.grab_grace
            && self.services.timing.now() >= until
        {
            self.grab_grace = None;
            self.sync_recent_gate();
        }
    }

    /// Saves the text of `clip` as a new item, unless its source asked to be left out or it holds
    /// no text. A text that looks like a password or a key is saved Sensitive (sealed, no
    /// formatting kept), and not at all when the library key cannot be opened.
    fn save_clip(&mut self, clip: &RichClip) -> bool {
        let Some(text) = clip.text.as_deref().filter(|t| !t.trim().is_empty()) else {
            self.show_toast(neutral(ToastMessage::NothingToCapture));
            return false;
        };
        if clip.excluded {
            self.show_toast(neutral(ToastMessage::NothingToCapture));
            return false;
        }
        let Some(sensitive) = self.sealed_as_secret(text) else {
            return false;
        };
        self.save_shaped(
            Some(text),
            clip.html.as_deref(),
            clip.rtf.as_deref(),
            sensitive,
        );
        true
    }

    /// Whether a capture of `text` is stored Sensitive because it looks like a password or a key.
    /// `None`, with the reason on screen, when it does and the library key cannot be opened: then
    /// it is not saved at all. Every capture that asks nothing first goes through this.
    pub(super) fn sealed_as_secret(&mut self, text: &str) -> Option<bool> {
        if looks_secret(text).is_none() {
            return Some(false);
        }
        if self.ensure_key(true).is_err() {
            // Behind a master password "check it, then save" would not help: the unlock does.
            let locked = self.library_locked();
            self.show_toast(neutral(if locked {
                ToastMessage::LooksSecretLocked
            } else {
                ToastMessage::LooksSecret
            }));
            if locked {
                self.request_unlock();
            }
            return None;
        }
        Some(true)
    }
}
