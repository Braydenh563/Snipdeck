//! Test doubles for the platform traits, shared with the app crate's tests (`testing` feature).

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use crate::{
    edit_box::{Replaced, TextMark},
    error::Error as ServiceError,
    hello::{HelloAuthenticator, HelloAvailability, HelloError, HelloKey, HelloKeyId},
    keys::{Key, KeyEvent, Modifiers},
    payload::Payload,
    pipeline::{Clipboard, Error, Keyboard, PutBack, Timing},
    system_look::{SystemLook, SystemLookSource},
    tray::{Gesture, MenuLine, Reaction, Tray, TrayEntry, TrayEvent, TrayLabels, TrayModel},
};

/// A clipboard that records what the pipeline does to it.
#[allow(
    clippy::struct_excessive_bools,
    reason = "a test double: each flag is one way to make it misbehave"
)]
#[derive(Default)]
pub struct FakeClipboard {
    /// What was done, in order (`snapshot`, `transient:N`, `persistent:N`, `restore`).
    pub log: Vec<String>,
    /// Every payload written, in order, transient or persistent.
    pub written: Vec<Payload>,
    /// How many payloads `written` held at the last `snapshot`: `restore_forced` puts the
    /// clipboard back to them, as the real one puts back what the snapshot held.
    pub snapshot_len: usize,
    /// Which entry of `written` the clipboard holds now, and how long `written` was when that
    /// was noted: a test that pushes to `written` itself (as if the user copied something) makes
    /// the two disagree, and the latest push is the content then.
    pub current_idx: Option<usize>,
    /// How long `written` was when `current_idx` was noted.
    pub known_len: usize,
    /// The entry the clipboard held at the last `snapshot`.
    pub snapshot_idx: Option<usize>,
    /// Make `snapshot` fail.
    pub fail_snapshot: bool,
    /// Make writes fail.
    pub fail_write: bool,
    /// The clipboard thread is stuck: its sequence number cannot be read.
    pub stuck: bool,
    /// How many writes still succeed before they fail (`None`: no limit).
    pub writes_left: Option<u32>,
    /// The snapshot left a format out (`is_complete` is false).
    pub incomplete_snapshot: bool,
    /// How many of the next snapshots leave a format out, before `incomplete_snapshot` counts.
    pub partial_snapshots: u32,
    /// The last snapshot was one of `partial_snapshots`.
    pub snapshot_partial: bool,
    /// What `restore` returns.
    pub restore_result: Option<Result<bool, Error>>,
    /// What `restore_forced` returns (a `Partly` gets the number it left).
    pub restore_forced_result: Option<Result<PutBack, Error>>,
    /// The text on the clipboard cannot be read just now (another program holds it).
    pub unreadable: bool,
    /// How many `read_rich` calls find the clipboard busy.
    pub rich_busy: u32,
    /// The user copies this right before the next `read_rich`.
    pub copied_before_rich: Option<Payload>,
    /// The user copies this text while `restore_forced` waits for the clipboard.
    pub copied_before_restore: Option<Payload>,
    /// Text a Target puts on the clipboard when sent Ctrl+C, once this many text reads have
    /// passed since the latest write (`ClipboardText::read_text`): the selection of the app.
    pub copy_arrives: Option<(u32, String)>,
    /// What the Win+V history holds besides the current text, newest first
    /// (`ClipboardText::read_history`).
    pub held_history: Vec<String>,
    /// The clipboard sequence number: it increases with every write and every clear.
    pub sequence: u32,
    /// How many times the text on the clipboard was read (`ClipboardText::read_text`).
    pub text_reads: u32,
    /// A picture on the clipboard that was copied elsewhere (`ClipboardText::read_png` falls
    /// back to it when the latest write holds none).
    pub held_png: Option<Vec<u8>>,
    /// The HTML flavour (fragment) that rides with the copied text (`ClipboardText::read_rich`).
    pub held_html: Option<String>,
    /// The RTF flavour that rides with the copied text (`ClipboardText::read_rich`).
    pub held_rtf: Option<Vec<u8>>,
    /// The copy carries a "keep me out" marker (a password manager's copy): `read_rich` then
    /// returns no text and sets `excluded`.
    pub held_excluded: bool,
    /// The copy a Target makes when it answers Ctrl+C (`copy_arrives`) carries that marker.
    pub arrival_excluded: bool,
    /// Whether the content `snapshot` found was excluded, kept for the restore.
    pub snapshot_excluded: bool,
    /// After a restore: whether the content put back is itself excluded. The real restore
    /// stamps its own privacy markers on whatever it puts back, and tells them from a source's
    /// own (a password manager's) when the clipboard is read again; `None` while the latest
    /// content is not a restore.
    pub restored: Option<bool>,
    /// Files copied in Explorer (`ClipboardText::read_files`).
    pub held_files: Vec<String>,
    /// The Explorer copy holds more files than a paste takes (`ClipFiles::TooMany`).
    pub files_too_many: bool,
    /// The sequence number at the last `snapshot`.
    pub snapshot_sequence: u32,
    /// The numbers the content on the clipboard had before it was put back.
    pub same_content: crate::win_formats::SameContent,
    /// The sequence number right after the latest write.
    pub write_sequence: Option<u32>,
    /// How many clears fail with "busy" before one works (the clipboard is open elsewhere).
    pub clear_busy: u32,
    /// How many `write_confirmed` checks say "not yet" before one says yes.
    pub unconfirmed_polls: u32,
    /// `write_confirmed` never says yes (the write did not take).
    pub never_confirm: bool,
    /// How many times the app asked to delete the files that pastes left in the temp folder.
    pub pasted_files_forgotten: u32,
    /// How many private payloads were written: each stands for one folder of decrypted files.
    pub pasted_files_made: u64,
    /// The folders up to this one are deleted.
    pub pasted_files_gone: u64,
    /// How many of those asks waited for the deletion to finish (the quit's) instead of leaving
    /// it to a background thread.
    pub pasted_files_forgotten_waited: u32,
}

impl FakeClipboard {
    /// Whether the content on the clipboard now is excluded by a marker that is not our own
    /// restore's: a source's (`held_excluded`), a private write of ours, or a restored snapshot
    /// that was excluded itself.
    #[must_use]
    pub fn content_excluded(&self) -> bool {
        let restored = if self.written.len() == self.known_len {
            self.restored
        } else {
            None
        };
        restored.unwrap_or_else(|| {
            self.held_excluded || self.current().is_some_and(Payload::is_private)
        })
    }

    fn index(&self) -> Option<usize> {
        if self.written.len() == self.known_len {
            self.current_idx
        } else {
            self.written.len().checked_sub(1)
        }
    }

    /// What the clipboard holds now: the latest write, or after a restore what the snapshot held
    /// (what the user had). `written` keeps every write: the tests read it afterwards.
    #[must_use]
    pub fn current(&self) -> Option<&Payload> {
        self.index().and_then(|i| self.written.get(i))
    }

    /// Notes that the latest entry of `written` is the content now (a write, a copy arriving).
    pub fn note_written(&mut self) {
        self.current_idx = self.written.len().checked_sub(1);
        self.known_len = self.written.len();
        self.restored = None;
    }

    /// The user, or another program, copies `payload`.
    pub fn user_copies(&mut self, payload: Payload) {
        self.written.push(payload);
        self.note_written();
        self.sequence += 1;
    }

    /// Another program empties the clipboard.
    pub fn is_emptied(&mut self) {
        self.current_idx = None;
        self.known_len = self.written.len();
        self.sequence += 1;
    }

    /// The clipboard is put back to what `snapshot` held.
    fn put_back(&mut self) {
        // Putting it back is a write too, though not one of an item (`write_sequence`).
        self.sequence += 1;
        self.current_idx = self.snapshot_idx;
        self.known_len = self.written.len();
        self.restored = Some(self.snapshot_excluded);
        self.same_content
            .put_back(self.snapshot_sequence, self.sequence);
    }

    /// Whether this write may go through (uses up one of `writes_left`).
    fn may_write(&mut self) -> bool {
        match &mut self.writes_left {
            Some(0) => false,
            Some(left) => {
                *left -= 1;
                true
            }
            None => true,
        }
    }

    /// Whether this clear attempt finds the clipboard busy (uses up one of `clear_busy`).
    pub fn busy_for_clear(&mut self) -> bool {
        if self.clear_busy == 0 {
            return false;
        }
        self.clear_busy -= 1;
        true
    }
}

impl Clipboard for FakeClipboard {
    type Snapshot = ();
    type Written = ();
    fn snapshot(&mut self) -> Result<(), Error> {
        self.log.push("snapshot".into());
        self.snapshot_partial = self.partial_snapshots > 0;
        self.partial_snapshots = self.partial_snapshots.saturating_sub(1);
        if self.fail_snapshot {
            Err(Error::Clipboard("busy".into()))
        } else {
            self.snapshot_len = self.written.len();
            self.snapshot_idx = self.index();
            self.snapshot_sequence = self.sequence;
            self.snapshot_excluded = self.content_excluded();
            Ok(())
        }
    }
    fn write_transient(&mut self, payload: &Payload) -> Result<(), Error> {
        if self.fail_write || !self.may_write() {
            return Err(Error::Clipboard("busy".into()));
        }
        self.pasted_files_made += u64::from(payload.is_private());
        self.written.push(payload.clone());
        self.note_written();
        self.sequence += 1;
        self.write_sequence = Some(self.sequence);
        self.log.push(format!("transient:{}", payload.data().len()));
        Ok(())
    }
    fn write_persistent(&mut self, payload: &Payload) -> Result<(), Error> {
        if self.fail_write || !self.may_write() {
            return Err(Error::Clipboard("busy".into()));
        }
        self.pasted_files_made += u64::from(payload.is_private());
        self.written.push(payload.clone());
        self.note_written();
        self.sequence += 1;
        self.write_sequence = Some(self.sequence);
        self.log
            .push(format!("persistent:{}", payload.data().len()));
        Ok(())
    }
    fn write_confirmed(&mut self, (): &()) -> bool {
        if self.never_confirm {
            return false;
        }
        if self.unconfirmed_polls > 0 {
            self.unconfirmed_polls -= 1;
            return false;
        }
        // Somebody else's content since: Windows says so by the owner.
        self.write_sequence == Some(self.sequence)
    }
    fn is_complete(&self, (): &()) -> bool {
        !self.incomplete_snapshot && !self.snapshot_partial
    }
    fn restore(&mut self, (): (), (): ()) -> Result<bool, Error> {
        self.log.push("restore".into());
        let newer = self.copied_before_restore.take();
        let changed = newer.is_some();
        if let Some(copied) = newer {
            self.user_copies(copied);
        }
        let result = self.restore_result.clone().unwrap_or(Ok(!changed));
        if matches!(result, Ok(true)) {
            self.put_back();
        }
        result
    }
    fn restore_forced(&mut self, (): &(), sequence: u32) -> Result<PutBack, Error> {
        self.log.push("restore_forced".into());
        if let Some(copied) = self.copied_before_restore.take() {
            self.user_copies(copied);
        }
        let result = self
            .restore_forced_result
            .clone()
            .unwrap_or(Ok(PutBack::Whole))?;
        if self.sequence != sequence {
            return Ok(PutBack::Changed);
        }
        if matches!(result, PutBack::Partly(_)) {
            self.written.truncate(self.snapshot_len);
            self.is_emptied();
            return Ok(PutBack::Partly(self.sequence));
        }
        self.written.truncate(self.snapshot_len);
        self.put_back();
        Ok(result)
    }
}

/// A keyboard that records injected events.
#[derive(Default)]
pub struct FakeKeyboard {
    /// The modifiers reported as held.
    pub held: Modifiers,
    /// Readings given out before `held`, first one first (a user letting go of keys).
    pub held_script: Vec<Modifiers>,
    /// Each injected batch.
    pub sent: Vec<Vec<KeyEvent>>,
    /// How long each batch sent with [`Keyboard::send_held`] was to stay down.
    pub held_for: Vec<Duration>,
    /// Make `send` fail.
    pub fail: bool,
    /// Make `send` take only this many events, then fail like Windows does with a part.
    pub accept_only: Option<usize>,
    /// How many more batches go out before `send` fails (`None`: no limit).
    pub sends_left: Option<u32>,
    /// A keyboard for a script written from right to left is set up.
    pub right_to_left: bool,
    /// What the focused text box does when asked to replace a text itself.
    pub replaced: Replaced,
    /// Each text it was asked to replace, and by what.
    pub replacements: Vec<(TextMark, String)>,
}

impl Keyboard for FakeKeyboard {
    fn right_to_left(&mut self) -> bool {
        self.right_to_left
    }
    fn replace_before_caret(&mut self, mark: TextMark, text: &str) -> Replaced {
        self.replacements.push((mark, text.to_owned()));
        self.replaced
    }
    fn held_modifiers(&mut self) -> Modifiers {
        if self.held_script.is_empty() {
            self.held
        } else {
            self.held_script.remove(0)
        }
    }
    fn send(&mut self, events: &[KeyEvent]) -> Result<(), Error> {
        if self.fail {
            return Err(Error::Input("blocked".into()));
        }
        if let Some(left) = &mut self.sends_left {
            if *left == 0 {
                return Err(Error::Input("blocked".into()));
            }
            *left -= 1;
        }
        if let Some(sent) = self.accept_only {
            return Err(Error::PartialInput {
                sent,
                of: events.len(),
                acted: events
                    .iter()
                    .rposition(|e| e.down && !matches!(e.key, Key::Modifier(_)))
                    .is_some_and(|last| last < sent),
            });
        }
        self.sent.push(events.to_vec());
        Ok(())
    }
    fn send_held(&mut self, events: &[KeyEvent], hold: Duration) -> Result<(), Error> {
        self.send(events)?;
        self.held_for.push(hold);
        Ok(())
    }
}

/// A clock that only moves when the pipeline sleeps.
#[derive(Default)]
pub struct FakeTiming {
    /// Elapsed fake time.
    pub now: Duration,
    /// Each requested sleep.
    pub slept: Vec<Duration>,
}

impl Timing for FakeTiming {
    fn now(&mut self) -> Duration {
        self.now
    }
    fn sleep(&mut self, duration: Duration) {
        self.now += duration;
        self.slept.push(duration);
    }
}

/// Locks, ignoring poisoning (a panicking test thread must not hide the real failure).
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct TrayState {
    model: TrayModel,
    /// Whether the icon is in the notification area, as the shell would have it.
    on_screen: bool,
    fail_show: bool,
    menus: Vec<Vec<MenuLine>>,
    log: Vec<String>,
}

type EventSink = Box<dyn Fn(TrayEvent) + Send>;

/// A tray icon that runs the real [`TrayModel`] and records what the backend would do. Cloning
/// shares the icon, so a test keeps a handle after handing the tray to the app.
#[derive(Clone)]
pub struct FakeTray {
    state: Arc<Mutex<TrayState>>,
    on_event: Arc<Mutex<EventSink>>,
}

impl std::fmt::Debug for FakeTray {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeTray").finish_non_exhaustive()
    }
}

impl FakeTray {
    /// A hidden icon; `on_event` hears what the user does to it.
    pub fn new(tooltip: &str, on_event: impl Fn(TrayEvent) + Send + 'static) -> Self {
        Self {
            state: Arc::new(Mutex::new(TrayState {
                model: TrayModel::new(tooltip),
                on_screen: false,
                fail_show: false,
                menus: Vec::new(),
                log: Vec::new(),
            })),
            on_event: Arc::new(Mutex::new(Box::new(on_event))),
        }
    }

    /// Makes adding the icon fail ([`Tray::show`] and the re-add in [`FakeTray::taskbar_created`]),
    /// as when Explorer is not running yet. The icon is still wanted: a later
    /// [`FakeTray::taskbar_created`] with this off adds it.
    pub fn set_fail_show(&self, fail: bool) {
        lock(&self.state).fail_show = fail;
    }

    /// Whether the icon is in the notification area now.
    #[must_use]
    pub fn visible(&self) -> bool {
        lock(&self.state).on_screen
    }

    /// The hover text.
    #[must_use]
    pub fn tooltip(&self) -> String {
        lock(&self.state).model.tooltip().to_owned()
    }

    /// Whether "Pause shortcuts" is checked.
    #[must_use]
    pub fn hotkeys_paused(&self) -> bool {
        lock(&self.state).model.hotkeys_paused()
    }

    /// The menus shown so far, oldest first.
    #[must_use]
    pub fn menus(&self) -> Vec<Vec<MenuLine>> {
        lock(&self.state).menus.clone()
    }

    /// What the backend did, in order (`show`, `hide`, `tooltip:<text>`, `paused:<bool>`,
    /// `labels:<open panel text>`, `readd`).
    #[must_use]
    pub fn log(&self) -> Vec<String> {
        lock(&self.state).log.clone()
    }

    fn emit(&self, event: TrayEvent) {
        (lock(&self.on_event))(event);
    }

    /// Records whether the icon is on screen and tells the app, once per change. Call without
    /// holding the state lock.
    fn set_on_screen(&self, on_screen: bool) {
        let changed = std::mem::replace(&mut lock(&self.state).on_screen, on_screen) != on_screen;
        if changed {
            self.emit(TrayEvent::IconPresent(on_screen));
        }
    }

    /// The user left-clicks the icon.
    pub fn left_click(&self) {
        let _ = self.gesture(Gesture::Select);
    }

    /// The user double-clicks the icon.
    pub fn double_click(&self) {
        let _ = self.gesture(Gesture::DoubleSelect);
    }

    /// The user right-clicks the icon and the menu opens; returns it. Nothing is chosen until
    /// [`FakeTray::pick`].
    #[must_use]
    pub fn right_click(&self) -> Option<Vec<MenuLine>> {
        self.gesture(Gesture::ContextMenu)
    }

    fn gesture(&self, gesture: Gesture) -> Option<Vec<MenuLine>> {
        let reaction = {
            let mut state = lock(&self.state);
            if !state.on_screen {
                return None;
            }
            let reaction = state.model.gesture(gesture);
            if let Some(Reaction::PopupMenu(lines)) = &reaction {
                state.menus.push(lines.clone());
            }
            reaction
        };
        match reaction {
            Some(Reaction::Event(event)) => {
                self.emit(event);
                None
            }
            Some(Reaction::PopupMenu(lines)) => Some(lines),
            None => None,
        }
    }

    /// The user chooses `entry` in the open menu.
    pub fn pick(&self, entry: TrayEntry) {
        let event = lock(&self.state).model.pick(entry);
        self.emit(event);
    }

    /// Explorer restarted: the shell dropped every icon, and the backend adds this one again if
    /// it is wanted.
    ///
    /// The app hears `IconPresent(false)` for the dropped icon and `IconPresent(true)` once it is
    /// back (not when the re-add fails: see [`FakeTray::set_fail_show`]).
    pub fn taskbar_created(&self) {
        self.set_on_screen(false);
        let readd = {
            let mut state = lock(&self.state);
            let readd = state.model.on_taskbar_created() && !state.fail_show;
            if readd {
                state.log.push("readd".into());
            }
            readd
        };
        if readd {
            self.set_on_screen(true);
        }
    }
}

impl Tray for FakeTray {
    fn show(&mut self) -> Result<(), ServiceError> {
        {
            let mut state = lock(&self.state);
            state.model.show();
            state.log.push("show".into());
            if state.fail_show {
                return Err(ServiceError::Unavailable("the taskbar is not ready"));
            }
        }
        self.set_on_screen(true);
        Ok(())
    }

    fn hide(&mut self) -> Result<(), ServiceError> {
        {
            let mut state = lock(&self.state);
            state.model.hide();
            state.log.push("hide".into());
        }
        self.set_on_screen(false);
        Ok(())
    }

    fn set_tooltip(&mut self, text: &str) -> Result<(), ServiceError> {
        let mut state = lock(&self.state);
        state.model.set_tooltip(text);
        state.log.push(format!("tooltip:{text}"));
        Ok(())
    }

    fn set_hotkeys_paused(&mut self, paused: bool) -> Result<(), ServiceError> {
        let mut state = lock(&self.state);
        state.model.set_hotkeys_paused(paused);
        state.log.push(format!("paused:{paused}"));
        Ok(())
    }

    fn set_history(&mut self, available: bool, paused: bool) -> Result<(), ServiceError> {
        let mut state = lock(&self.state);
        state.model.set_history(available, paused);
        state.log.push(format!("history:{available}:{paused}"));
        Ok(())
    }

    fn set_lock_available(&mut self, available: bool) -> Result<(), ServiceError> {
        let mut state = lock(&self.state);
        state.model.set_lock_available(available);
        state.log.push(format!("lock:{available}"));
        Ok(())
    }

    fn set_labels(&mut self, labels: TrayLabels) -> Result<(), ServiceError> {
        let mut state = lock(&self.state);
        state.log.push(format!("labels:{}", labels.open_panel));
        state.model.set_labels(labels);
        Ok(())
    }

    fn set_double_click_opens(&mut self, opens: bool) -> Result<(), ServiceError> {
        let mut state = lock(&self.state);
        state.model.set_double_click_opens(opens);
        state.log.push(format!("double-click-opens:{opens}"));
        Ok(())
    }
}

/// A [`SystemLookSource`] a test sets. Cloning shares the value.
#[derive(Debug, Clone, Default)]
pub struct FakeSystemLook(Arc<Mutex<SystemLook>>, Arc<Mutex<Option<u32>>>);

impl FakeSystemLook {
    /// A source that reports `look`.
    #[must_use]
    pub fn new(look: SystemLook) -> Self {
        Self(Arc::new(Mutex::new(look)), Arc::default())
    }

    /// Changes Windows' text size to `percent` (`None`: never changed, 100 %).
    pub fn set_text_scale_percent(&self, percent: Option<u32>) {
        *lock(&self.1) = percent;
    }

    /// Changes what Windows "says".
    pub fn set(&self, look: SystemLook) {
        *lock(&self.0) = look;
    }
}

impl SystemLookSource for FakeSystemLook {
    fn read(&self) -> SystemLook {
        *lock(&self.0)
    }

    fn text_scale(&self) -> f32 {
        crate::system_look::text_scale_from_percent(*lock(&self.1))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    fn tray() -> (FakeTray, mpsc::Receiver<TrayEvent>) {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let tray = FakeTray::new("Snipdeck", move |e| {
            let _ = lock(&tx).send(e);
        });
        (tray, rx)
    }

    #[test]
    fn a_hidden_tray_hears_nothing() {
        let (tray, rx) = tray();
        tray.left_click();
        assert!(tray.right_click().is_none());
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn clicks_and_menu_picks_reach_the_app_as_events() {
        let (mut tray, rx) = tray();
        tray.show().unwrap();
        assert!(tray.visible());
        assert_eq!(rx.try_recv(), Ok(TrayEvent::IconPresent(true)));
        tray.left_click();
        assert_eq!(rx.try_recv(), Ok(TrayEvent::TogglePanel));
        assert!(tray.right_click().is_some());
        assert_eq!(tray.menus().len(), 1);
        tray.pick(TrayEntry::PauseHotkeys);
        assert_eq!(rx.try_recv(), Ok(TrayEvent::HotkeysPaused(true)));
        assert!(tray.hotkeys_paused());
        tray.pick(TrayEntry::Quit);
        assert_eq!(rx.try_recv(), Ok(TrayEvent::Quit));
    }

    #[test]
    fn a_double_click_asks_for_the_main_window() {
        let (mut tray, rx) = tray();
        tray.show().unwrap();
        assert_eq!(rx.try_recv(), Ok(TrayEvent::IconPresent(true)));
        tray.double_click();
        assert_eq!(rx.try_recv(), Ok(TrayEvent::OpenSnipdeck));
    }

    #[test]
    fn explorer_restarting_brings_back_a_wanted_icon_even_after_a_failed_show() {
        let (mut tray, _rx) = tray();
        tray.set_fail_show(true);
        assert!(tray.show().is_err());
        assert!(!tray.visible());
        tray.set_fail_show(false);
        tray.taskbar_created();
        assert!(tray.visible());
        tray.hide().unwrap();
        tray.taskbar_created();
        assert!(!tray.visible(), "a hidden icon stays hidden");
    }

    #[test]
    fn the_app_hears_when_the_icon_appears_and_goes_once_per_change() {
        let (mut tray, rx) = tray();
        tray.set_fail_show(true);
        assert!(tray.show().is_err());
        assert!(rx.try_recv().is_err(), "a failed add changes nothing");
        tray.set_fail_show(false);
        tray.taskbar_created();
        assert_eq!(rx.try_recv(), Ok(TrayEvent::IconPresent(true)));
        assert!(rx.try_recv().is_err());
        tray.show().unwrap();
        assert!(rx.try_recv().is_err(), "showing a shown icon is silent");
        tray.taskbar_created();
        assert_eq!(rx.try_recv(), Ok(TrayEvent::IconPresent(false)));
        assert_eq!(rx.try_recv(), Ok(TrayEvent::IconPresent(true)));
        tray.hide().unwrap();
        assert_eq!(rx.try_recv(), Ok(TrayEvent::IconPresent(false)));
        tray.hide().unwrap();
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn a_failed_re_add_leaves_the_icon_gone() {
        let (mut tray, rx) = tray();
        tray.show().unwrap();
        assert_eq!(rx.try_recv(), Ok(TrayEvent::IconPresent(true)));
        tray.set_fail_show(true);
        tray.taskbar_created();
        assert_eq!(rx.try_recv(), Ok(TrayEvent::IconPresent(false)));
        assert!(rx.try_recv().is_err());
        assert!(!tray.visible());
    }

    #[test]
    fn the_fake_look_follows_what_the_test_sets() {
        let look = FakeSystemLook::default();
        assert!(!look.read().dark);
        let handle = look.clone();
        handle.set(SystemLook {
            dark: true,
            high_contrast: None,
            accent: None,
            reduce_motion: true,
        });
        assert!(look.read().dark);
        assert!(look.read().reduce_motion);
    }

    #[test]
    fn the_fake_text_scale_follows_what_the_test_sets() {
        let look = FakeSystemLook::default();
        assert!((look.text_scale() - 1.0).abs() < f32::EPSILON);
        look.clone().set_text_scale_percent(Some(150));
        assert!((look.text_scale() - 1.5).abs() < f32::EPSILON);
    }
}

/// A deterministic Hello for tests: set the outcomes, count the prompts. One fake stands for one
/// Windows user: libraries that share it see each other's keys. `Debug` hides the secret.
pub struct FakeHello {
    state: Mutex<FakeHelloState>,
}

struct FakeHelloState {
    availability: HelloAvailability,
    ensure: Result<(), HelloError>,
    sign: Result<(), HelloError>,
    secret: Vec<u8>,
    jitter: bool,
    prompts: usize,
    creates: usize,
    /// The keys that exist (made by `ensure_credential`, gone after `delete_credential`).
    keys: std::collections::BTreeSet<HelloKey>,
    deletions: usize,
    delete: Result<(), HelloError>,
}

impl std::fmt::Debug for FakeHello {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeHello")
            .field("prompts", &self.prompts())
            .finish_non_exhaustive()
    }
}

impl Default for FakeHello {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeHello {
    /// Ready, everything succeeds, no key yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: Mutex::new(FakeHelloState {
                availability: HelloAvailability::Ready,
                ensure: Ok(()),
                sign: Ok(()),
                secret: b"fake-credential-1".to_vec(),
                jitter: false,
                prompts: 0,
                creates: 0,
                keys: std::collections::BTreeSet::new(),
                deletions: 0,
                delete: Ok(()),
            }),
        }
    }

    fn with<T>(&self, f: impl FnOnce(&mut FakeHelloState) -> T) -> T {
        f(&mut self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner))
    }

    /// Sets what `availability` says.
    pub fn set_availability(&self, value: HelloAvailability) {
        self.with(|s| s.availability = value);
    }

    /// Sets the outcome of `ensure_credential`.
    pub fn set_ensure(&self, value: Result<(), HelloError>) {
        self.with(|s| s.ensure = value);
    }

    /// Sets the outcome of `delete_credential`; the key stays when it is an error.
    pub fn set_delete(&self, value: Result<(), HelloError>) {
        self.with(|s| s.delete = value);
    }

    /// Sets the outcome of `sign_challenge` (`Ok` signs normally).
    pub fn set_sign(&self, value: Result<(), HelloError>) {
        self.with(|s| s.sign = value);
    }

    /// Replaces the credential: later signatures differ, like a re-made Hello credential.
    pub fn replace_credential(&self, secret: &[u8]) {
        self.with(|s| s.secret = secret.to_vec());
    }

    /// Makes every signature different from the last, like a Hello that is not deterministic.
    pub fn set_non_deterministic(&self, on: bool) {
        self.with(|s| s.jitter = on);
    }

    /// How many times the credential was deleted.
    #[must_use]
    pub fn deletions(&self) -> usize {
        self.with(|s| s.deletions)
    }

    /// How many times the credential was asked to be made (`ensure_credential`, one OS prompt each
    /// on Windows when it makes one).
    #[must_use]
    pub fn creates(&self) -> usize {
        self.with(|s| s.creates)
    }

    /// Whether any key exists now.
    #[must_use]
    pub fn credential_exists(&self) -> bool {
        self.with(|s| !s.keys.is_empty())
    }

    /// The keys that exist now.
    #[must_use]
    pub fn keys(&self) -> Vec<HelloKey> {
        self.with(|s| s.keys.iter().cloned().collect())
    }

    /// Makes the key that earlier builds shared between libraries.
    pub fn add_shared_key(&self) {
        self.with(|s| s.keys.insert(HelloKey::Shared));
    }

    /// Windows loses every key, as after a PIN reset.
    pub fn lose_keys(&self) {
        self.with(|s| s.keys.clear());
    }

    /// Every OS prompt so far: credentials made plus signatures asked for.
    #[must_use]
    pub fn os_prompts(&self) -> usize {
        self.with(|s| s.creates + s.prompts)
    }

    /// How many times a signature was asked for.
    #[must_use]
    pub fn prompts(&self) -> usize {
        self.with(|s| s.prompts)
    }
}

impl HelloAuthenticator for FakeHello {
    fn availability(&self) -> HelloAvailability {
        self.with(|s| s.availability)
    }

    fn ensure_credential(&self, id: &HelloKeyId) -> Result<(), HelloError> {
        self.with(|s| {
            s.creates += 1;
            s.ensure?;
            s.keys.insert(HelloKey::Own(id.clone()));
            Ok(())
        })
    }

    fn delete_credential(&self, id: &HelloKeyId) -> Result<(), HelloError> {
        self.with(|s| {
            s.deletions += 1;
            s.delete?;
            s.keys.remove(&HelloKey::Own(id.clone()));
            Ok(())
        })
    }

    fn sign_challenge(
        &self,
        key: &HelloKey,
        challenge: &[u8],
    ) -> Result<zeroize::Zeroizing<Vec<u8>>, HelloError> {
        self.with(|s| {
            // Like Windows: a missing credential is found before any prompt.
            if !s.keys.contains(key) {
                return Err(HelloError::Removed);
            }
            s.prompts += 1;
            s.sign?;
            let mut out = s.secret.clone();
            out.extend_from_slice(key.windows_name().as_bytes());
            out.extend_from_slice(challenge);
            if s.jitter {
                out.extend_from_slice(&s.prompts.to_le_bytes());
            }
            Ok(zeroize::Zeroizing::new(out))
        })
    }
}

#[cfg(test)]
mod hello_tests {
    use super::*;

    fn id() -> HelloKeyId {
        HelloKeyId::parse(&"a".repeat(32)).unwrap()
    }

    fn own() -> HelloKey {
        HelloKey::Own(id())
    }

    #[test]
    fn keys_are_apart() {
        let hello = FakeHello::new();
        hello.add_shared_key();
        hello.ensure_credential(&id()).unwrap();
        assert_ne!(
            hello.sign_challenge(&own(), b"c").unwrap(),
            hello.sign_challenge(&HelloKey::Shared, b"c").unwrap()
        );
        hello.delete_credential(&id()).unwrap();
        assert_eq!(hello.keys(), [HelloKey::Shared]);
    }

    #[test]
    fn signatures_are_repeatable_until_the_credential_changes() {
        let hello = FakeHello::new();
        hello.ensure_credential(&id()).unwrap();
        let a = hello.sign_challenge(&own(), b"c").unwrap();
        assert_eq!(a, hello.sign_challenge(&own(), b"c").unwrap());
        hello.replace_credential(b"other");
        assert_ne!(a, hello.sign_challenge(&own(), b"c").unwrap());
        assert_eq!(hello.prompts(), 3);
    }

    #[test]
    fn non_deterministic_mode_differs_each_time() {
        let hello = FakeHello::new();
        hello.ensure_credential(&id()).unwrap();
        hello.set_non_deterministic(true);
        assert_ne!(
            hello.sign_challenge(&own(), b"c").unwrap(),
            hello.sign_challenge(&own(), b"c").unwrap()
        );
    }

    #[test]
    fn cancel_and_removed_map_to_errors() {
        let hello = FakeHello::new();
        hello.ensure_credential(&id()).unwrap();
        hello.set_sign(Err(HelloError::Cancelled));
        assert_eq!(
            hello.sign_challenge(&own(), b"c"),
            Err(HelloError::Cancelled)
        );
        hello.set_sign(Err(HelloError::Removed));
        assert_eq!(hello.sign_challenge(&own(), b"c"), Err(HelloError::Removed));
    }

    #[test]
    fn availability_and_ensure_follow_the_fake() {
        let hello = FakeHello::new();
        assert_eq!(hello.availability(), HelloAvailability::Ready);
        hello.set_availability(HelloAvailability::NotSetUp);
        assert_eq!(hello.availability(), HelloAvailability::NotSetUp);
        hello.set_ensure(Err(HelloError::Cancelled));
        assert_eq!(hello.ensure_credential(&id()), Err(HelloError::Cancelled));
    }

    #[test]
    fn a_missing_credential_is_removed_without_a_prompt() {
        let hello = FakeHello::new();
        assert_eq!(hello.sign_challenge(&own(), b"c"), Err(HelloError::Removed));
        hello.ensure_credential(&id()).unwrap();
        assert!(hello.credential_exists());
        hello.delete_credential(&id()).unwrap();
        assert_eq!(hello.sign_challenge(&own(), b"c"), Err(HelloError::Removed));
        assert_eq!(
            (hello.creates(), hello.prompts(), hello.os_prompts()),
            (1, 0, 1)
        );
    }

    #[test]
    fn debug_hides_the_secret() {
        let hello = FakeHello::new();
        assert!(!format!("{hello:?}").contains("fake-credential"));
        assert!(!format!("{hello:?}").contains("102"));
    }
}
