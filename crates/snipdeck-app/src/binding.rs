//! Binds a [`Controller`] to the Slint `PanelWindow`: copies a [`View`] into the window's
//! properties and models, and wires every callback of the window to a controller method.
//!
//! The window never holds state of its own beyond what the user is typing and where the
//! selection is, and the controller never touches the window: this file is the only place
//! that knows both.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::{Rc, Weak},
};

use slint::{ComponentHandle, Global, Model, ModelRc, SharedString, VecModel};
use snipdeck_core::{ItemKind, ItemLabel, ListIcon, UseMode};
use snipdeck_platform::{
    pipeline::{Clipboard, Keyboard, Timing},
    system_look::SystemLook,
    tray::TrayEvent,
};
use snipdeck_symbols::Lang;
use snipdeck_ui as ui;

use crate::{
    controller::{
        AppMenuEntry, BoardMenuEntry, ClickKind, Controller, Effect, HelpTopic, ItemMenuEntry,
        Library, OwnFocus, ToastPhase, View,
    },
    dock::DockEvent,
    frame::{Edge, Monitor, Rect},
    host::{ClipboardText, HotkeyProblem},
    item_editor::Origin,
    off_ui::{Done, Job},
    palette::list_color,
    panel::{Footer, Row, Tab},
    placement::PopupHost,
    settings::HotkeyAction,
    wording,
};

mod colours;
mod lazy_rows;

type ProblemsFn = dyn Fn(&[HotkeyProblem]);
type FrameFn = dyn Fn(&Monitor, Rect);
type MonitorFn = dyn Fn(&Monitor);

thread_local! {
    /// Every bound window's redraw, for changes that show in more than one window: the Panel
    /// and the Main window read the same library and share one toast. Weak: a window that is
    /// gone drops out.
    static REDRAW: RefCell<Vec<Weak<dyn Fn()>>> = const { RefCell::new(Vec::new()) };
}

thread_local! {
    /// For the windows that can draw only their toast: their toast-only redraw, by the address of
    /// the window's full redraw (the key in `REDRAW`). A window without one is redrawn whole.
    static TOAST_REDRAW: RefCell<HashMap<usize, Weak<dyn Fn()>>> = RefCell::new(HashMap::new());
}

fn redraw_key(redraw: &Rc<dyn Fn()>) -> usize {
    Rc::as_ptr(redraw).cast::<()>() as usize
}

/// Gives the window whose full redraw is `redraw` a cheaper redraw for a toast tick: it runs
/// `toast_only`, which draws only if the toast changed.
pub(crate) fn register_toast_redraw(redraw: &Rc<dyn Fn()>, toast_only: &Rc<dyn Fn()>) {
    TOAST_REDRAW.with(|all| {
        let mut all = all.borrow_mut();
        all.retain(|_, w| w.strong_count() > 0);
        all.insert(redraw_key(redraw), Rc::downgrade(toast_only));
    });
}

/// Redraws the windows after a toast tick: a window with a toast-only redraw runs that (it
/// draws only when its toast differs from the one it shows), every other window is redrawn
/// whole, as [`redraw_all`] does. Call without a controller borrow held.
pub(crate) fn redraw_toast() {
    let all: Vec<Rc<dyn Fn()>> =
        REDRAW.with(|all| all.borrow().iter().filter_map(Weak::upgrade).collect());
    for redraw in all {
        let cheap =
            TOAST_REDRAW.with(|t| t.borrow().get(&redraw_key(&redraw)).and_then(Weak::upgrade));
        (cheap.as_ref().unwrap_or(&redraw))();
    }
}

/// Adds a window's redraw to the set [`redraw_all`] runs.
pub(crate) fn register_redraw(redraw: &Rc<dyn Fn()>) {
    REDRAW.with(|all| {
        let mut all = all.borrow_mut();
        all.retain(|w| w.strong_count() > 0);
        all.push(Rc::downgrade(redraw));
    });
}

/// Redraws every bound window from its controller (the toast timer, a change made in the
/// other window). Call without a controller borrow held.
pub(crate) fn redraw_all() {
    let all: Vec<Rc<dyn Fn()>> =
        REDRAW.with(|all| all.borrow().iter().filter_map(Weak::upgrade).collect());
    for redraw in all {
        redraw();
    }
}

/// Redraws every bound window from another thread (the eyedropper's, when its run ends).
pub fn redraw_from_any_thread() {
    let _ = slint::invoke_from_event_loop(redraw_all);
}

/// Runs the timer chain of toast `seq`: each tick advances the toast and redraws the windows
/// that show it.
pub(crate) fn arm_toast<S, C, K, T>(
    controller: Weak<RefCell<Controller<S, C, K, T>>>,
    seq: u64,
    delay: std::time::Duration,
) where
    S: Library + 'static,
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    slint::Timer::single_shot(delay, move || {
        let Some(strong) = controller.upgrade() else {
            return;
        };
        let next = strong.borrow_mut().toast_tick(seq);
        redraw_toast();
        if let Some(next) = next {
            arm_toast(controller, seq, next);
        }
    });
}

/// Starts the timer chain that polls a paste waiting for its target, unless one runs: each tick
/// looks once, never sleeps, and redraws the windows when the paste ends.
pub(crate) fn arm_paste<S, C, K, T>(controller: &Rc<RefCell<Controller<S, C, K, T>>>)
where
    S: Library + 'static,
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    if !controller.borrow_mut().claim_paste_timer() {
        return;
    }
    paste_tick_after(Rc::downgrade(controller));
}

/// Has the controller start the paste timer chain the moment a paste begins waiting, whichever
/// window or trigger started it (a redraw would only arm it if a bound window drew then). The
/// chain starts on the next turn of the event loop: the controller is still borrowed when it asks.
pub fn arm_paste_when_waiting<S, C, K, T>(controller: &Rc<RefCell<Controller<S, C, K, T>>>)
where
    S: Library + 'static,
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    let weak = Rc::downgrade(controller);
    controller
        .borrow_mut()
        .set_on_paste_waiting(Rc::new(move || {
            let weak = Weak::clone(&weak);
            slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                if let Some(strong) = weak.upgrade() {
                    arm_paste(&strong);
                }
            });
        }));
}

/// Gives the controller workers for what must not hold up a window ([`crate::off_ui`]): each job
/// runs on a thread of its own, its result is taken up on the UI thread once the controller is
/// free, and the windows are redrawn.
fn run_jobs_on_workers<S, C, K, T>(controller: &Rc<RefCell<Controller<S, C, K, T>>>)
where
    S: Library + 'static,
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    let weak = Rc::downgrade(controller);
    controller.borrow_mut().set_runner(Rc::new(move |job: Job| {
        let weak = Weak::clone(&weak);
        crate::drop_read::on_worker(
            move || job.run(),
            move |done| {
                // `None`: no thread could be started; nothing was done.
                if let Some(done) = done {
                    take_up(weak, done);
                }
            },
        );
    }));
}

fn take_up<S, C, K, T>(controller: Weak<RefCell<Controller<S, C, K, T>>>, done: Done)
where
    S: Library + 'static,
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    let Some(shared) = controller.upgrade() else {
        return;
    };
    let Ok(mut free) = shared.try_borrow_mut() else {
        slint::Timer::single_shot(crate::drop_read::RETRY, move || take_up(controller, done));
        return;
    };
    free.off_ui_done(done);
    drop(free);
    redraw_all();
}

/// Redraws the windows once the timer chain of a paste or a grab has ended, or a tick finished one (a grab that
/// found nothing selected saves at once and the chain goes on for its grace). While it goes on (every 10 ms for the
/// 500 ms restore window) nothing the windows show changes, and each redraw rebuilds the rows of every window.
fn redraw_after_tick(again: bool) {
    if !again {
        redraw_all();
    }
}

fn paste_tick_after<S, C, K, T>(controller: Weak<RefCell<Controller<S, C, K, T>>>)
where
    S: Library + 'static,
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    slint::Timer::single_shot(crate::controller::PASTE_TICK, move || {
        let Some(strong) = controller.upgrade() else {
            return;
        };
        let Ok(mut ctl) = strong.try_borrow_mut() else {
            // Busy in a handler: look again next tick.
            paste_tick_after(controller);
            return;
        };
        let again = ctl.paste_timer_next();
        let changed = ctl.take_tick_changed();
        drop(ctl);
        redraw_after_tick(again && !changed);
        if again {
            paste_tick_after(controller);
        }
    });
}

/// How long after a collapse the handle's frame is asked for once more (see `Core::apply`).
const DOCK_REPLACE_AFTER: std::time::Duration = std::time::Duration::from_millis(50);

/// The edge the collapsed strip's tab faces away from, as the UI's `DockHandle.edge` works it
/// out (1 left, 2 right, 3 top, 4 bottom): the docked edge, or, with none known, right for an
/// upright strip and bottom for a lying one.
fn strip_edge(edge: Option<crate::settings::DockEdge>, vertical: bool) -> u8 {
    match crate::settings_binding::dock_edge_index(edge) {
        index @ 1..=4 => u8::try_from(index).unwrap_or(2),
        _ if vertical => 2,
        _ => 4,
    }
}

/// Moves and sizes the window to `frame`, touching only what differs (a slide moves the Panel on
/// every pointer move; asking for the same size again each time made Windows resize the surface
/// mid-drag), then draws it whole.
fn place(window: &ui::PanelWindow, frame: Rect) {
    let w = window.window();
    let position = slint::PhysicalPosition::new(frame.x, frame.y);
    if w.position() != position {
        w.set_position(position);
    }
    let size = slint::PhysicalSize::new(frame.w, frame.h);
    if w.size() != size {
        w.set_size(size);
    }
    repaint_whole(window);
}

/// Damages the whole Panel so the next frame is drawn in full (O39). Windows drops a hidden
/// window's pixels and Slint's software renderer presents only what changed, so a Panel shown
/// again (after the item editor closes) or moved came back with see-through gaps.
fn repaint_whole(window: &ui::PanelWindow) {
    snipdeck_ui::damage::whole_window(window.window());
}

/// What the host keeps after binding: the entry points for events that do not come from the
/// window (hotkeys, a second launch, the Target changing, the tray icon, Windows' colour mode). Cheap to clone, not `Send`: hand
/// events over with `slint::invoke_from_event_loop`.
#[derive(Clone)]
pub struct Binding {
    hotkey: Rc<dyn Fn(HotkeyAction, u32)>,
    show: Rc<dyn Fn()>,
    target_changed: Rc<dyn Fn()>,
    hotkey_problems: Rc<ProblemsFn>,
    own_focus: Rc<dyn Fn(OwnFocus)>,
    main_raised: Rc<dyn Fn()>,
    tray: Rc<dyn Fn(TrayEvent)>,
    system_look: Rc<dyn Fn(SystemLook)>,
    session_locked: Rc<dyn Fn()>,
    session_resumed: Rc<dyn Fn()>,
    clipboard_changed: Rc<dyn Fn(snipdeck_platform::clipboard_watch::ClipboardChange)>,
    typed_trigger: Rc<dyn Fn(crate::typing_worker::Out)>,
    frame_changed: Rc<FrameFn>,
    frame_moved: Rc<FrameFn>,
    panel_focused: Rc<dyn Fn(bool)>,
    panel_pressed: Rc<dyn Fn()>,
    restore_frame: Rc<MonitorFn>,
    restore_anchor: Rc<dyn Fn()>,
    start_hidden: Rc<dyn Fn()>,
    files_hover: Rc<dyn Fn(bool)>,
    file_dropped: Rc<dyn Fn(String)>,
    explorer_save: Rc<dyn Fn(&snipdeck_platform::handover::SaveBatch)>,
    refuse_elevated: Rc<dyn Fn()>,
}

impl std::fmt::Debug for Binding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Binding").finish_non_exhaustive()
    }
}

impl Binding {
    /// A global hotkey fired.
    pub fn hotkey(&self, action: HotkeyAction) {
        (self.hotkey)(action, 1);
    }

    /// `presses` presses of a global hotkey that queued while the UI thread was busy
    /// ([`PressQueue`](crate::presses::PressQueue)), settled at once.
    pub fn hotkey_presses(&self, action: HotkeyAction, presses: u32) {
        (self.hotkey)(action, presses);
    }

    /// A second launch asked for the app: shows the Panel, or opens the Main window if the
    /// Panel is already up.
    pub fn show(&self) {
        (self.show)();
    }

    /// The foreground window changed.
    pub fn target_changed(&self) {
        (self.target_changed)();
    }

    /// Some hotkeys could not be registered: tell the user.
    pub fn hotkey_problems(&self, problems: &[HotkeyProblem]) {
        (self.hotkey_problems)(problems);
    }

    /// The focus moved to the Main window, another regular Snipdeck window, or away from them
    /// all: the Panel is restacked (see `Controller::set_own_focus`).
    pub fn own_focus(&self, focus: OwnFocus) {
        (self.own_focus)(focus);
    }

    /// Main was raised without the focus: a shown Panel goes back over it
    /// (see `Controller::main_raised`).
    pub fn main_raised(&self) {
        (self.main_raised)();
    }

    /// Draws every bound window again from the controller. For a change made on the
    /// controller from outside a gesture (a toast set by the maintenance run) with no
    /// borrow of it held.
    pub fn redraw(&self) {
        redraw_all();
    }

    /// The user clicked the tray icon or chose an entry of its menu.
    pub fn tray(&self, event: TrayEvent) {
        (self.tray)(event);
    }

    /// The clipboard changed and the Recent inbox is listening: the policy decides whether to
    /// keep it.
    pub fn clipboard_changed(&self, change: snipdeck_platform::clipboard_watch::ClipboardChange) {
        (self.clipboard_changed)(change);
    }

    /// The typing worker has something for the UI thread: a completed trigger, a suggestion to
    /// show or take down, or `Tab` on the hint (see `Typed::password` and `Typed::still_current`).
    pub fn typed_trigger(&self, out: crate::typing_worker::Out) {
        (self.typed_trigger)(out);
    }

    /// Windows locked the session (Win+L) or is going to sleep: a library with a master password
    /// locks now.
    pub fn session_locked(&self) {
        (self.session_locked)();
    }

    /// Windows woke up, was unlocked or connected to: what it may have dropped meanwhile is put
    /// back.
    pub fn session_resumed(&self) {
        (self.session_resumed)();
    }

    /// Windows' light / dark or high-contrast state is `look` (read at start-up, and again on
    /// every change notification; an unchanged look redraws nothing).
    pub fn system_look(&self, look: SystemLook) {
        (self.system_look)(look);
    }

    /// The Panel's frame is now `frame` on `monitor` (physical pixels; after a resize or a
    /// move). It is clamped and remembered for that monitor, and the window is put back inside
    /// the limits if it got out of them ([`Effect::PlaceWindow`]).
    pub fn frame_changed(&self, monitor: &Monitor, frame: Rect) {
        (self.frame_changed)(monitor, frame);
    }

    /// The Panel was moved to `frame` on `monitor`: remembered, never pulled back inside the
    /// work area (a Panel may straddle two monitors while it is dragged across).
    pub fn frame_moved(&self, monitor: &Monitor, frame: Rect) {
        (self.frame_moved)(monitor, frame);
    }

    /// The Panel's window gained or lost the keyboard: a docked Panel that has it stays out.
    pub fn panel_focused(&self, focused: bool) {
        (self.panel_focused)(focused);
    }

    /// A pointer press is about to reach a Panel that has not the keyboard (call it before the
    /// window handles the press). The Panel's focus is set aside so that whatever the press
    /// focuses asks for the keyboard, and the Panel is told once the press has been handled.
    pub fn panel_pressed_without_keyboard(&self) {
        (self.panel_pressed)();
    }

    /// Files are being dragged over the Panel (`true`), or the drag left it (`false`).
    pub fn files_hover(&self, over: bool) {
        (self.files_hover)(over);
    }

    /// A file was dropped on the Panel. The files of one drop arrive one by one; they are
    /// added together, to the list the Panel shows.
    pub fn file_dropped(&self, path: String) {
        (self.file_dropped)(path);
    }

    /// Explorer's "Save contents to Snipdeck" / "Save path to Snipdeck" reached this instance: the files
    /// become items in the list the Panel shows, with a toast. No window is shown.
    pub fn explorer_save(&self, batch: &snipdeck_platform::handover::SaveBatch) {
        (self.explorer_save)(batch);
    }

    /// This copy runs "as administrator" and a later launch asked it to read files: says why not.
    pub fn refuse_elevated(&self) {
        (self.refuse_elevated)();
    }

    /// The Panel is shown on `monitor`: put it where the user left it there, if they did.
    pub fn restore_frame(&self, monitor: &Monitor) {
        (self.restore_frame)(monitor);
    }

    /// The Panel is shown but its window cannot say what monitor it is on (it does not exist
    /// before its first show): place it at the mouse or the text cursor, if the user asked for
    /// that; else, the first time, where it was last left, on a monitor that is still there.
    pub fn restore_anchor(&self) {
        (self.restore_anchor)();
    }

    /// The app started with the Panel not shown; its window is not made yet. A Panel last left
    /// docked, with a dock that tucks, becomes its tab on that monitor (placed here, before
    /// the host shows the window); any other is hidden.
    pub fn start_hidden(&self) {
        (self.start_hidden)();
    }
}

struct Core<S, C: Clipboard, K, T> {
    controller: Rc<RefCell<Controller<S, C, K, T>>>,
    window: slint::Weak<ui::PanelWindow>,
    /// What the Panel asks of the machine: the keyboard for text entry, and to give it back.
    host: Rc<dyn PopupHost>,
    /// The suggestion hint at the caret (made on first use).
    hint: crate::suggest_hint::SuggestHint,
    /// Drop-down lists in their own window (Windows only; the in-window list elsewhere).
    dropdown: Rc<crate::dropdown_window::DetachedDropdown>,
    /// The number of the hint that is up, 0 for none.
    hints: HintIds,
    on_effect: Box<dyn Fn(&Effect)>,
    /// What the window shows now, so a redraw sets only what changed (re-setting the rows
    /// model would reset the list's scroll position on every toast tick).
    shown: RefCell<Option<View>>,
    payloads: PayloadEpoch,
    /// [`crate::language::changes`] when the Panel was last drawn.
    language: Cell<u64>,
    /// Redraws this window (registered with [`register_redraw`]).
    redraw: Rc<dyn Fn()>,
    /// Redraws the window when only the toast changed (registered with
    /// [`register_toast_redraw`](crate::binding::register_toast_redraw)).
    toast_redraw: Rc<dyn Fn()>,
    /// A timer is waiting to write changed settings.
    settings_timer: Cell<bool>,
    /// A timer is waiting to clear a copied sensitive item off the clipboard.
    /// When the timer that clears the clipboard fires.
    clipboard_timer: Cell<Option<std::time::Instant>>,
    /// When the timer of the master password's idle lock fires.
    idle_timer: Cell<Option<std::time::Instant>>,
    /// A single-shot that builds the search index after a frame, while the Panel waits.
    warm_timer: slint::Timer,
    /// Sends the dock its ticks while a hover or leave delay runs.
    dock_timer: slint::Timer,
    /// The interval `dock_timer` runs at.
    dock_pace: Cell<std::time::Duration>,
    /// Set once the Panel has been shown: from then on a hidden Panel is not drawn.
    been_shown: std::cell::Cell<bool>,
    /// The groups the Panel's quick shortcut sheet shows now (drawn only while it is open).
    sheet_shown: RefCell<Vec<crate::shortcuts::Group>>,
    drag_timer: slint::Timer,
    /// Looks at the clipboard while "Take screenshot" waits for its picture.
    screen_clip_timer: slint::Timer,
    /// What the Colours tab remembers between redraws.
    colours: colours::Glue,
    /// A slow search query waiting for the next key (audit 5 M27).
    query_wait: Rc<crate::query_wait::QueryWait>,
}

impl<S, C, K, T> Core<S, C, K, T>
where
    S: Library + 'static,
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    /// The core for `window`, registered for redraws (see [`register_redraw`]).
    fn new(
        controller: &Rc<RefCell<Controller<S, C, K, T>>>,
        window: &ui::PanelWindow,
        host: Rc<dyn PopupHost>,
        on_effect: Box<dyn Fn(&Effect)>,
    ) -> Rc<Self> {
        let core = Rc::new_cyclic(|weak: &Weak<Self>| {
            let weak = weak.clone();
            let toast_weak = weak.clone();
            Self {
                controller: Rc::clone(controller),
                window: window.as_weak(),
                hint: crate::suggest_hint::SuggestHint::new(Rc::clone(&host)),
                dropdown: crate::dropdown_window::DetachedDropdown::new(Rc::clone(&host)),
                hints: HintIds::default(),
                host,
                on_effect,
                shown: RefCell::new(None),
                payloads: PayloadEpoch::default(),
                language: Cell::new(crate::language::changes()),
                toast_redraw: Rc::new(move || {
                    if let Some(core) = toast_weak.upgrade() {
                        core.toast_changed();
                    }
                }),
                redraw: Rc::new(move || {
                    if let Some(core) = weak.upgrade() {
                        core.sync();
                    }
                }),
                settings_timer: Cell::new(false),
                clipboard_timer: Cell::new(None),
                idle_timer: Cell::new(None),
                warm_timer: slint::Timer::default(),
                dock_timer: slint::Timer::default(),
                dock_pace: Cell::new(crate::dock::TICK),
                been_shown: std::cell::Cell::new(false),
                sheet_shown: RefCell::new(Vec::new()),
                drag_timer: slint::Timer::default(),
                screen_clip_timer: slint::Timer::default(),
                colours: colours::Glue::default(),
                query_wait: Rc::new(crate::query_wait::QueryWait::default()),
            }
        });
        register_redraw(&core.redraw);
        register_toast_redraw(&core.redraw, &core.toast_redraw);
        core
    }

    /// Takes the suggestion hint down (if one is up) and lets the keyboard hook have `Tab`
    /// back.
    fn hint_down(&self) {
        self.hint.hide_hint();
        let id = self.hints.take();
        if id != 0 {
            self.controller.borrow_mut().hint_down(id);
        }
    }

    /// What the typing worker found (SPEC slice 5b and 6): an expansion, or the suggestion hint.
    fn typed(self: &Rc<Self>, out: crate::typing_worker::Out) {
        use crate::{controller::HintOutcome, typing_worker::Out};
        // Anything from a worker that is no longer the running one is stale.
        if let Out::Show(_, id) | Out::Hide(id) | Out::Accept(_, id) = &out
            && self.controller.borrow().hint_is_stale(*id)
        {
            return;
        }
        match out {
            Out::Expand(typed) => {
                self.hint_down();
                self.act(|ctl| {
                    let _ = ctl.expand_typed(&typed);
                });
            }
            Out::Undo(typed) => {
                self.act(|ctl| {
                    let _ = ctl.undo_expansion(&typed);
                });
            }
            // Only the hint that is on screen is accepted: anything else was passed on or is
            // old, and inserts nothing.
            Out::Accept(typed, id) => {
                let on_screen = self.hints.is_current(id);
                if on_screen {
                    self.hint_down();
                }
                let _ = self.act(|ctl| ctl.accept_hinted(&typed, on_screen));
            }
            // A hide for an older hint (a worker that was switched off and on again) is stale.
            Out::Hide(id) if self.hints.is_current(id) => self.hint_down(),
            Out::Hide(_) => {}
            // A show older than one already seen is stale too.
            Out::Show(_, id) if !self.hints.admit(id) => {}
            Out::Show(typed, id) => {
                let (outcome, look) = {
                    let mut ctl = self.controller.borrow_mut();
                    let outcome = ctl.suggest_typed(&typed);
                    let view = ctl.view();
                    let look = crate::suggest_hint::HintLook {
                        dark: view.dark,
                        high_contrast: view.high_contrast,
                        accent: view.accent,
                        reduced_motion: view.reduced_motion,
                    };
                    (outcome, look)
                };
                let up = match outcome {
                    HintOutcome::Show { title, caret } => {
                        self.hint.show_hint(&title, Some(caret), &look)
                    }
                    HintOutcome::Hide => {
                        self.hint.hide_hint();
                        false
                    }
                };
                let replaced = self.hints.shown(if up { id } else { 0 });
                let mut ctl = self.controller.borrow_mut();
                if replaced != 0 && replaced != id {
                    // The hint it replaces no longer takes a Tab.
                    ctl.hint_down(replaced);
                }
                if up {
                    // On screen for real: now the hook may take a Tab for it.
                    ctl.hint_up(id);
                }
            }
        }
    }

    fn act<R>(self: &Rc<Self>, f: impl FnOnce(&mut Controller<S, C, K, T>) -> R) -> R {
        let mut ctl = self.controller.borrow_mut();
        // Whatever is done now is done on the query the box shows, not the one before it.
        if let Some(query) = self.query_wait.take() {
            ctl.set_query(&query);
        }
        let result = f(&mut ctl);
        drop(ctl);
        redraw_all();
        result
    }

    /// Reads the files of `run` (dropped, or pasted from Explorer) off the UI thread; the Panel
    /// stays alive, and each result is applied here when the controller is free.
    fn read_run(self: &Rc<Self>, run: crate::controller::DropRun) {
        let core = Rc::clone(self);
        crate::drop_read::drive(
            run,
            Rc::new(move |run, done| {
                if core.controller.try_borrow_mut().is_err() {
                    return Err(Box::new((run, done)));
                }
                Ok(core.act(|ctl| ctl.drop_read_done(run, done)))
            }),
        );
    }

    /// Row `index` of the open item or symbol menu was chosen. "Save as" of a symbol runs its
    /// dialog here, between two short borrows of the controller (the dialog has its own message
    /// loop, during which timers and hotkeys reach the controller).
    fn item_menu_chosen(self: &Rc<Self>, index: usize, dark: bool) {
        if !self.controller.borrow().symbol_menu_open() {
            let copy = self
                .window
                .upgrade()
                .is_some_and(|w| w.get_item_menu_shift());
            self.act_effects(|ctl| ctl.choose_item_menu_as(index, copy));
            return;
        }
        let choice =
            self.act(|ctl| ctl.choose_symbol_menu(index, crate::symbols_binding::ink(dark)));
        match choice {
            crate::controller::SymbolChoice::Done(effects) => self.apply(&effects),
            crate::controller::SymbolChoice::None => {}
            crate::controller::SymbolChoice::Save(id, export) => {
                let prepared = self.controller.borrow().prepare_icon_save(&id, export);
                let Ok(prepared) = prepared else {
                    return;
                };
                let owner = self
                    .window
                    .upgrade()
                    .and_then(|w| crate::native_window::handle_of(w.window()));
                let prepared = Rc::new(prepared);
                let prepared_for_finish = Rc::clone(&prepared);
                let this = Rc::clone(self);
                let back = crate::ui_thread::back_on_ui(
                    move |answer: snipdeck_platform::file_dialog::Answer| {
                        this.act(|ctl| ctl.finish_icon_save(&prepared_for_finish, answer));
                    },
                );
                prepared.ask(owner, Box::new(back));
            }
        }
    }

    /// "Export …" of a palette: the Save dialog runs here, between two short borrows of the
    /// controller, as for an icon ("Save as" of a symbol).
    fn save_palette(self: &Rc<Self>, file: snipdeck_colour::PaletteFile) {
        let prepared = self.act(|ctl| ctl.prepare_palette_save(file));
        let Ok(prepared) = prepared else {
            return;
        };
        let owner = self
            .window
            .upgrade()
            .and_then(|w| crate::native_window::handle_of(w.window()));
        let prepared = Rc::new(prepared);
        let prepared_for_finish = Rc::clone(&prepared);
        let this = Rc::clone(self);
        let back =
            crate::ui_thread::back_on_ui(move |answer: snipdeck_platform::file_dialog::Answer| {
                this.act(|ctl| ctl.finish_icon_save(&prepared_for_finish, answer));
            });
        prepared.ask(owner, Box::new(back));
    }

    /// Runs `f` and applies the effects it returns.
    fn act_effects(self: &Rc<Self>, f: impl FnOnce(&mut Controller<S, C, K, T>) -> Vec<Effect>) {
        let effects = self.act(f);
        for effect in &effects {
            if let Effect::SavePalette(file) = effect {
                self.save_palette(*file);
            }
        }
        self.apply(&effects);
    }

    /// (`Effect::SavePalette` is asked by `act_effects`: its dialog needs the shared handle.)
    fn apply(&self, effects: &[Effect]) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        for effect in effects {
            crate::trace!("effect {effect:?}");
            match effect {
                Effect::ShowPanel => {
                    // A failure to show leaves the Panel hidden; the next hotkey tries again.
                    window.window().set_minimized(false);
                    self.been_shown.set(true);
                    let shown = window.show();
                    crate::trace!(
                        "show panel: {shown:?}, visible now {}",
                        window.window().is_visible()
                    );
                    // A hidden Panel comes back where it was in the stack, behind the app in
                    // use; and one that is "shown" already (a second Open Panel) may be buried.
                    crate::native_window::raise(&window);
                    redraw_all();
                    // This frame whole now; the first frames after may reach a window Windows has
                    // not put on screen yet, so the window's hook draws the next few whole too,
                    // whenever it is.
                    repaint_whole(&window);
                    crate::repaint::owe_after_show(window.window());
                    // Shown on purpose (the hotkey, the tray, a second launch): the user types
                    // next, so the Panel takes the keyboard. A dock-hover reveal never comes
                    // here, so the pointer passing over the edge steals nothing.
                    self.activate_soon();
                }
                // Main took the focus and came in front of an unpinned Panel: back over it.
                Effect::RaisePanel => crate::native_window::raise(&window),
                Effect::ShowShortcutSheet => {
                    window.set_shortcuts_open(true);
                    self.sync_shortcut_sheet(&window);
                }
                Effect::ShowSymbols => window.invoke_open_symbols(),
                Effect::ShowColours => {
                    window.invoke_open_colours();
                    // The tab replaces the whole list area; with the Panel shown in the same breath
                    // (Open in Colours from the Main window) its first frame may have been drawn
                    // before the window was mapped.
                    repaint_whole(&window);
                }
                Effect::HideColours => window.invoke_close_colours(),
                Effect::HidePanel => {
                    // A list open over the Panel goes with it, and so does the shortcut sheet: kept, it would come back over
                    // the list holding the keys (blind test 5, M15).
                    self.dropdown.dismiss();
                    window.set_shortcuts_open(false);
                    // Back to the Target first, while the Panel still holds the foreground:
                    // hiding it first would leave the choice of the next window to Windows.
                    self.host.release();
                    window.invoke_dismiss_tip();
                    let _ = window.hide();
                    // What was opened from the Panel closes with it (O53), unless the Panel only
                    // lost the focus (to one of those windows, most likely).
                    if !self.controller.borrow_mut().take_blur_hide() {
                        crate::ownership::owner_closed(crate::ownership::Win::Panel);
                    }
                }
                // The item editor is its own window; the controller opens it and every bound
                // window (the editor's included) is redrawn from it.
                Effect::NewItem => {
                    self.controller.borrow_mut().open_new_item(Origin::Panel);
                    redraw_all();
                }
                Effect::EditItem(id) => {
                    self.controller.borrow_mut().open_item_editor(*id);
                    redraw_all();
                }
                Effect::EditItemTag(id) => {
                    self.controller
                        .borrow_mut()
                        .open_item_editor_on_new_tag(*id);
                    redraw_all();
                }
                Effect::EditItemTitle(id) => {
                    self.controller.borrow_mut().open_item_editor_on_title(*id);
                    redraw_all();
                }
                Effect::MoveWindow(x, y) => {
                    let position = slint::PhysicalPosition::new(*x, *y);
                    if window.window().position() != position {
                        self.dropdown.dismiss();
                        window.window().set_position(position);
                        // Drawn whole after every move: no see-through gaps while it travels.
                        repaint_whole(&window);
                    }
                }
                Effect::PlaceWindow(frame) => {
                    self.dropdown.dismiss();
                    place(&window, *frame);
                    if window.get_dock_collapsed() {
                        // The window's minimum size is lifted by the redraw that follows, so
                        // a size asked for now may still be held up to the old minimum: ask
                        // again once it is.
                        let (weak, frame) = (self.window.clone(), *frame);
                        slint::Timer::single_shot(DOCK_REPLACE_AFTER, move || {
                            if let Some(window) = weak.upgrade()
                                && window.get_dock_collapsed()
                            {
                                place(&window, frame);
                            }
                        });
                    }
                }
                _ => {}
            }
            (self.on_effect)(effect);
        }
    }

    /// Takes the keyboard for the Panel once the event loop has run (a `--hidden` start has no
    /// native window until then). The host remembers the Target before it takes the foreground,
    /// so the Panel itself is never the Target.
    fn activate_soon(&self) {
        let (weak, host) = (self.window.clone(), Rc::clone(&self.host));
        let controller = Rc::downgrade(&self.controller);
        slint::Timer::single_shot(std::time::Duration::ZERO, move || {
            // Still open: a press that came before this turn may have hidden or tucked the
            // Panel (a spammed hotkey), and a 6 px tab must not take the keyboard.
            let open = controller.upgrade().is_some_and(|c| {
                c.try_borrow()
                    .is_ok_and(|c| c.visible() && !c.dock_collapsed())
            });
            if open
                && let Some(window) = weak.upgrade()
                && window.window().is_visible()
            {
                // Typing goes to the search, whatever held the focus when the Panel was last up.
                window.invoke_take_typing();
                let taken = host.activate(window.window());
                crate::trace!("panel takes the keyboard: {taken}");
                if !taken {
                    // Windows refused (a foreground lock still running): once more shortly, as
                    // the popups do, or "open the Panel, then type" types into the other app.
                    slint::Timer::single_shot(crate::popup_window::ACTIVATE_RETRY, move || {
                        let open = controller.upgrade().is_some_and(|c| {
                            c.try_borrow()
                                .is_ok_and(|c| c.visible() && !c.dock_collapsed())
                        });
                        if open
                            && let Some(window) = weak.upgrade()
                            && window.window().is_visible()
                        {
                            let taken = host.activate(window.window());
                            crate::trace!("panel takes the keyboard (retry): {taken}");
                        }
                    });
                }
            }
        });
    }

    /// A toast tick: draws only if the toast differs from the one the window shows.
    fn toast_changed(self: &Rc<Self>) {
        let now = self.controller.borrow().toast_view();
        let same = self
            .shown
            .borrow()
            .as_ref()
            .is_some_and(|view| view.toast == now);
        if !same {
            self.sync();
        }
    }

    /// Draws the quick shortcut sheet (`?`, F1, Ctrl+/) while it is open: the chords the settings
    /// hold now, so a chord changed in Settings shows at once.
    fn sync_shortcut_sheet(&self, window: &ui::PanelWindow) {
        if !window.get_shortcuts_open() {
            return;
        }
        let groups = crate::help_binding::panel_sheet_groups(window, &self.controller.borrow());
        if *self.sheet_shown.borrow() == groups {
            return;
        }
        window.set_shortcut_groups(model(
            groups
                .iter()
                .map(|g| crate::help_binding::ui_group(window, g)),
        ));
        *self.sheet_shown.borrow_mut() = groups;
    }

    /// Copies the controller's view into the window and keeps the toast timer running.
    fn sync(self: &Rc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        // Only a Panel that has the keyboard: a focused field asks the host for the foreground, and
        // a redraw must never take it from the app the user is typing in.
        snipdeck_ui::layout::keep_keyboard_soon(&window, |panel: &ui::PanelWindow| {
            if snipdeck_ui::layout::has_keyboard(panel.window()) {
                panel.invoke_take_keyboard_back();
            }
        });
        // The eyedropper's result first: its toast is part of the view built below, so it shows
        // with this frame and not with the next unrelated redraw.
        let picked = self.controller.borrow_mut().poll_eyedropper();
        if !picked.is_empty() {
            self.apply(&picked);
        }
        // A hidden Panel is not drawn: showing it draws (see `Effect::ShowPanel`).
        let visible = window.window().is_visible() || !self.been_shown.get();
        // A one-time hint is offered only to a Panel that can be seen, and goes when the Panel hides: a hint nobody saw
        // would be marked seen all the same.
        if visible {
            let colours_open = window.get_colours_open();
            self.controller.borrow_mut().offer_panel_hints(colours_open);
        } else {
            self.controller.borrow_mut().hide_panel_hint();
        }
        let view = self.controller.borrow().view();
        if visible {
            window.set_secrets_exist(self.controller.borrow().has_sensitive());
        }
        // The text size is not part of the view: a size chosen in Settings reaches the Panel with the next redraw, not
        // with its next change of view (blind test 2, H3: it waited for a restart).
        if visible {
            crate::text_scale::apply(&window.global::<ui::SystemLook<'_>>());
        }
        // A new language: everything worded here is worded again, changed or not.
        if visible && crate::language::changed_since(&self.language) {
            *self.shown.borrow_mut() = None;
        }
        // A view equal to the one shown draws nothing (one comparison instead of one per field).
        if visible && self.shown.borrow().as_ref() != Some(&view) {
            render(
                &window,
                self.shown.borrow().as_ref(),
                &view,
                self.query_wait.waiting(),
            );
        }
        if visible {
            self.sync_shortcut_sheet(&window);
        }
        // A new group's name follows the language the window is in now.
        self.controller
            .borrow_mut()
            .set_group_name(&window.invoke_group_default_name());
        Self::refresh_words(&mut self.controller.borrow_mut(), &window);
        // The width floor follows the text size: the frame limits hold it (panel 8).
        crate::frame::set_panel_floor(window.get_floor_width());
        // Placements decided by another window (Settings docking the Panel, the dock being
        // switched off) are carried out here, where the Panel's window is.
        let pending = self.controller.borrow_mut().take_pending();
        if !pending.is_empty() {
            self.apply(&pending);
        }
        self.arm_dock();
        self.arm_screen_clip();
        self.sync_colours(&window);
        if let Some(toast) = &view.toast
            && self.controller.borrow_mut().claim_toast_timer(
                toast.seq,
                wording::toast_text(&window, &toast.message).chars().count(),
            )
        {
            arm_toast(
                Rc::downgrade(&self.controller),
                toast.seq,
                crate::controller::TOAST_ENTER,
            );
        }
        if visible {
            *self.shown.borrow_mut() = Some(view);
            self.payloads.changed();
        }
        self.arm_settings();
        self.arm_clipboard_clear();
        arm_paste(&self.controller);
        self.arm_idle_lock();
        self.arm_warm();
    }

    /// Builds the search index shortly after a frame when it is not built (the library was read
    /// again), so the first keystroke finds it ready. Runs only while the Panel is on screen.
    fn arm_warm(self: &Rc<Self>) {
        if self.warm_timer.running() || self.controller.borrow().search_ready() {
            return;
        }
        let core = Rc::downgrade(self);
        self.warm_timer.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(60),
            move || {
                if let Some(core) = core.upgrade()
                    && let Ok(ctl) = core.controller.try_borrow()
                {
                    ctl.warm_search();
                }
            },
        );
    }

    /// Runs the dock's timer while the Panel is docked, may tuck and is on screen, and only
    /// then: each tick reads the pointer and runs the hover and leave delays. A tick that
    /// changes nothing redraws nothing.
    fn arm_dock(self: &Rc<Self>) {
        let (needed, interval) = {
            let ctl = self.controller.borrow();
            (ctl.dock_live(), ctl.dock_interval())
        };
        if needed == self.dock_timer.running() && (!needed || interval == self.dock_pace.get()) {
            return;
        }
        if needed {
            self.dock_pace.set(interval);
            let core = Rc::downgrade(self);
            self.dock_timer
                .start(slint::TimerMode::Repeated, interval, move || {
                    let Some(core) = core.upgrade() else {
                        return;
                    };
                    let Ok(mut ctl) = core.controller.try_borrow_mut() else {
                        return;
                    };
                    let topmost = ctl.topmost();
                    let effects = ctl.dock_tick();
                    // A full-screen app came in front or left: the window steps down or back up.
                    let stepped = topmost != ctl.topmost();
                    drop(ctl);
                    if stepped || !effects.is_empty() {
                        redraw_all();
                        core.apply(&effects);
                    }
                    // The pace follows what the tick found (a pointer near the tab, a delay).
                    core.arm_dock();
                });
        } else {
            self.dock_timer.stop();
        }
    }

    /// Runs the drag's timer while the Panel is dragged: the window follows the cursor even
    /// when no pointer event arrives (the window moving under a still pointer reports none).
    fn arm_drag(self: &Rc<Self>) {
        if !self.controller.borrow().dragging() {
            self.drag_timer.stop();
            return;
        }
        if self.drag_timer.running() {
            return;
        }
        let core = Rc::downgrade(self);
        self.drag_timer.start(
            slint::TimerMode::Repeated,
            crate::dock::DRAG_TICK,
            move || {
                let Some(core) = core.upgrade() else {
                    return;
                };
                let let_go = core
                    .controller
                    .try_borrow_mut()
                    .is_ok_and(|mut ctl| ctl.drag_let_go());
                if let_go {
                    core.drag_finish();
                } else {
                    core.drag_step(None);
                }
            },
        );
    }

    /// One step of the drag: the window goes where the controller says. Only a step that
    /// changes what the Panel shows (the dock offered or taken away) redraws it.
    fn drag_step(self: &Rc<Self>, pointer: Option<(i32, i32)>) {
        let Ok(mut ctl) = self.controller.try_borrow_mut() else {
            return;
        };
        let effects = ctl.drag_move(pointer);
        let dragging = ctl.dragging();
        drop(ctl);
        if effects.iter().any(|e| matches!(e, Effect::PlaceWindow(_))) {
            redraw_all();
        }
        self.apply(&effects);
        if !dragging {
            self.drag_timer.stop();
        }
    }

    /// The button came up: the Panel docks or floats where it is.
    fn drag_finish(self: &Rc<Self>) {
        self.drag_timer.stop();
        if self.controller.try_borrow_mut().is_ok() {
            self.act_effects(Controller::drag_end);
        }
    }

    /// One look at the clipboard for the screenshot: the windows are redrawn only when it changed
    /// something (a poll that finds nothing yet is every 100 ms or so).
    fn screen_clip_poll(self: &Rc<Self>) {
        let (effects, waiting) = {
            let mut ctl = self.controller.borrow_mut();
            let effects = ctl.screen_clip_tick();
            (effects, ctl.screen_clip_waiting())
        };
        // A poll that ended the wait (a toast, the Panel back) redraws; one that only waited
        // does not.
        redraw_after_tick(waiting && effects.is_empty());
        self.apply(&effects);
    }

    /// Runs the screenshot timer while "Take screenshot" waits for its picture, and only then:
    /// each tick looks at the clipboard and brings the Panel back when the picture is there.
    fn arm_screen_clip(self: &Rc<Self>) {
        let needed = self.controller.borrow().screen_clip_waiting();
        if needed == self.screen_clip_timer.running() {
            return;
        }
        if needed {
            let core = Rc::downgrade(self);
            self.screen_clip_timer.start(
                slint::TimerMode::Repeated,
                crate::screen_clip::POLL,
                move || {
                    if let Some(core) = core.upgrade() {
                        core.screen_clip_poll();
                    }
                },
            );
        } else {
            self.screen_clip_timer.stop();
        }
    }

    /// Keeps one timer running while a copied sensitive item waits to come off the clipboard;
    /// the controller's clock decides whether it is due.
    fn arm_clipboard_clear(self: &Rc<Self>) {
        let Some(wait) = self.controller.borrow().clipboard_clear_wait() else {
            return;
        };
        let at = std::time::Instant::now() + wait;
        // One that fires later than this does not do (a clear tried again soon after the lock);
        // when that one fires it finds nothing due.
        if self.clipboard_timer.get().is_some_and(|armed| armed <= at) {
            return;
        }
        self.clipboard_timer.set(Some(at));
        let core = Rc::downgrade(self);
        slint::Timer::single_shot(wait, move || {
            let Some(core) = core.upgrade() else {
                return;
            };
            core.clipboard_timer.set(None);
            core.controller.borrow_mut().clear_clipboard_if_due();
            core.sync();
        });
    }

    /// Windows locked the session or is going to sleep: a library with a master password locks at
    /// once, instead of waiting for the idle time.
    fn session_locked(self: &Rc<Self>) {
        self.controller.borrow_mut().lock_now();
        self.sync();
        redraw_all();
    }

    fn session_resumed(self: &Rc<Self>) {
        self.controller.borrow_mut().session_resumed();
    }

    /// Keeps one timer running while a master password is set and the library is open; the
    /// controller's clock decides whether the idle time is up. Using the library moves the
    /// deadline, so the timer may fire early and then waits again for what is left.
    fn arm_idle_lock(self: &Rc<Self>) {
        let Some(wait) = self.controller.borrow().idle_lock_wait() else {
            return;
        };
        let least = std::time::Duration::from_millis(250);
        let wait = wait.max(least);
        let at = std::time::Instant::now() + wait;
        // One that fires later than this does not do ("Lock after" was made shorter). The two
        // clocks are not read at one instant: a hair's difference is the same deadline.
        if self
            .idle_timer
            .get()
            .is_some_and(|armed| armed <= at + least)
        {
            return;
        }
        self.idle_timer.set(Some(at));
        let core = Rc::downgrade(self);
        slint::Timer::single_shot(wait, move || {
            let Some(core) = core.upgrade() else {
                return;
            };
            if core.idle_timer.get() != Some(at) {
                // A shorter one took its place.
                return;
            }
            core.idle_timer.set(None);
            let locked = core.controller.borrow_mut().lock_if_idle();
            core.sync();
            if locked {
                // The other windows hide what they revealed.
                redraw_all();
            }
        });
    }

    /// Keeps one timer running while changed settings wait to be written: when it fires the
    /// controller writes them if they are due (its clock decides) and the timer is re-armed
    /// for whatever is still waiting, such as a retry after a failed write.
    fn arm_settings(self: &Rc<Self>) {
        if self.settings_timer.get() {
            return;
        }
        let Some(wait) = self.controller.borrow().settings_wait() else {
            return;
        };
        self.settings_timer.set(true);
        let core = Rc::downgrade(self);
        slint::Timer::single_shot(wait, move || {
            let Some(core) = core.upgrade() else {
                return;
            };
            core.settings_timer.set(false);
            core.controller.borrow_mut().save_settings_if_due();
            core.sync();
        });
    }
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library + 'static,
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    /// Draws the controller in `window` and routes the window's gestures to it.
    ///
    /// `on_effect` is called with every [`Effect`] after the window has acted on it (a
    /// `ShowPanel` has shown the window, a `HidePanel` has hidden it); the host handles the
    /// rest (`OpenPicker`, `StartCapture`, `PasteNext`).
    ///
    #[allow(
        clippy::too_many_lines,
        reason = "one flat list of the window's callbacks, each a single line"
    )]
    pub fn bind(
        this: &Rc<RefCell<Self>>,
        window: &ui::PanelWindow,
        host: Rc<dyn PopupHost>,
        on_effect: impl Fn(&Effect) + 'static,
    ) -> Binding {
        let core = Core::new(this, window, host, Box::new(on_effect));
        run_jobs_on_workers(this);
        core.act(|ctl| ctl.set_group_name(&window.invoke_group_default_name()));
        core.wire_colours(window);
        // The Colours lists open in a window of their own on Windows, where the host can place
        // them past the Panel's edge; elsewhere (and in the goldens) the fields keep their
        // in-window list. The search box's keyboard goes back to it when a list closes.
        core.dropdown.bind_on_windows(
            window,
            crate::dropdown_window::Restore::Target,
            ui::PanelWindow::get_search_focused,
        );
        core.sync();
        {
            // Where the other windows open over the Panel, while it is shown.
            let weak = window.as_weak();
            crate::native_window::register_surface(
                crate::native_window::Surface::Panel,
                move || {
                    weak.upgrade()
                        .and_then(|w| crate::native_window::shown_frame(w.window()))
                },
            );
        }

        // Wires `ui.on_<name>(|args| ...)` to a controller call, redrawing afterwards.
        macro_rules! wire {
            ($on:ident, |$ctl:ident $(, $arg:ident)*| $body:expr) => {{
                let core = Rc::clone(&core);
                window.$on(move |$($arg),*| {
                    crate::trace!("callback {}{}", stringify!($on), Shown(&[$(&$arg as &dyn Loggable),*]));
                    crate::native_window::note_opener(crate::native_window::Surface::Panel);
                    core.act(|$ctl| {
                        let _ = $body;
                    });
                });
            }};
        }
        macro_rules! wire_effects {
            ($on:ident, |$ctl:ident $(, $arg:ident)*| $body:expr) => {{
                let core = Rc::clone(&core);
                window.$on(move |$($arg),*| {
                    crate::trace!("callback {}{}", stringify!($on), Shown(&[$(&$arg as &dyn Loggable),*]));
                    crate::native_window::note_opener(crate::native_window::Surface::Panel);
                    core.act_effects(|$ctl| $body);
                });
            }};
        }

        // A one- or two-character CJK/Thai word scans every item's text: it waits 120 ms for the next
        // key like Main's (audit 5 M27); any act taken meanwhile runs it first (`Core::act`).
        {
            let core = Rc::clone(&core);
            window.on_query_changed(move |query| {
                crate::trace!(
                    "callback on_query_changed{}",
                    Shown(&[&query as &dyn Loggable])
                );
                crate::native_window::note_opener(crate::native_window::Surface::Panel);
                let query = query.to_string();
                if crate::query_wait::is_slow_query(&query) {
                    let again = Rc::clone(&core);
                    core.query_wait.hold(query, move |query| {
                        again.act(|ctl| ctl.set_query(query));
                    });
                } else {
                    core.query_wait.cancel();
                    core.act(|ctl| ctl.set_query(&query));
                }
            });
        }
        crate::wire_suggestions!(window, core.controller, panel_suggestions);
        wire_effects!(on_row_activated, |ctl, i| {
            let used = ctl.activate_row(index(i), UseMode::Paste);
            ctl.after_use(&used)
        });
        wire_effects!(on_row_clicked, |ctl, i| ctl
            .click_row(index(i), ClickKind::Click));
        wire_effects!(on_row_double_clicked, |ctl, i| ctl
            .click_row(index(i), ClickKind::DoubleClick));
        wire_effects!(on_row_middle_clicked, |ctl, i| ctl
            .click_row(index(i), ClickKind::Middle));
        wire_effects!(on_row_entered, |ctl, i| ctl
            .click_row(index(i), ClickKind::Enter));
        wire_effects!(on_row_copied, |ctl, i| {
            let used = ctl.activate_row(index(i), UseMode::Copy);
            ctl.after_use(&used)
        });
        wire_effects!(on_row_plain, |ctl, i| {
            let used = ctl.activate_row(index(i), UseMode::PastePlain);
            ctl.after_use(&used)
        });
        wire_effects!(on_quick_use, |ctl, n| {
            let used = ctl.quick_use(u8::try_from(n).unwrap_or(0));
            ctl.after_use(&used)
        });
        wire!(on_context_menu_requested, |ctl, i, _x, _y| ctl
            .open_item_menu(index(i), false));
        wire!(on_pinned_context_menu_requested, |ctl, i, _x, _y| ctl
            .open_item_menu(index(i), true));
        wire_effects!(on_palette_used, |ctl, i, copy| ctl
            .use_palette_swatch(index(i), copy));
        wire!(on_palette_menu_requested, |ctl| ctl.open_palette_menu());
        {
            let core = Rc::clone(&core);
            window.on_item_menu_activated(move |i| {
                crate::trace!("callback on_item_menu_activated({i})");
                crate::native_window::note_opener(crate::native_window::Surface::Panel);
                let dark = core.window.upgrade().is_some_and(|w| w.get_dark());
                core.item_menu_chosen(index(i), dark);
            });
        }
        wire!(on_item_menu_dismissed, |ctl| ctl.close_item_menu());
        wire!(on_item_menu_back, |ctl| ctl.back_item_menu());
        wire_effects!(on_stack_pasted_next, |ctl| ctl.stack_next_clicked());
        wire!(on_stack_back, |ctl| ctl.stack_back_clicked());
        wire!(on_stack_restart, |ctl| ctl.stack_restart_clicked());
        wire!(on_stack_ended, |ctl| ctl.clear_stack());
        wire_effects!(on_frame_key, |ctl, dx, dy, coarse| ctl
            .frame_key(dx, dy, coarse));
        wire_effects!(on_frame_ended, |ctl, keep| ctl.end_frame_mode(keep));
        wire!(on_list_menu_requested, |ctl, i| ctl
            .open_list_menu(index(i)));
        wire_effects!(on_list_menu_activated, |ctl, i| ctl
            .choose_list_menu(index(i)));
        wire!(on_list_menu_dismissed, |ctl| ctl.close_list_menu());
        wire_effects!(on_list_edit_requested, |ctl, i| ctl.edit_list_tab(index(i)));
        wire!(on_reveal_requested, |ctl, i, on| ctl
            .reveal_row(index(i), on));
        wire!(on_viewer_requested, |ctl, i| ctl
            .open_panel_viewer(index(i)));
        wire!(on_viewer_closed, |ctl| ctl.close_panel_viewer());
        wire!(on_row_pointed, |ctl, i| ctl.point_row(index(i)));
        wire!(on_selection_moved, |ctl, delta| ctl
            .move_selection(isize::try_from(delta).unwrap_or(0)));
        wire!(on_tab_selected, |ctl, i| ctl.select_tab(index(i)));
        wire!(on_unlock_requested, |ctl| ctl.request_unlock());
        wire!(on_recent_toggled, |ctl, open| ctl.set_recent_open(open));
        wire!(on_recent_question_answered, |ctl, yes| ctl
            .set_recent_history(yes));
        wire_effects!(on_recent_used, |ctl, id| {
            let used = ctl.recent_use(i64::from(id), UseMode::Paste);
            ctl.after_use(&used)
        });
        wire_effects!(on_recent_clicked, |ctl, id, kind| ctl.recent_click(
            i64::from(id),
            match kind {
                1 => ClickKind::DoubleClick,
                2 => ClickKind::Enter,
                _ => ClickKind::Click,
            }
        ));
        wire_effects!(on_recent_plain, |ctl, id| {
            let used = ctl.recent_use(i64::from(id), UseMode::PastePlain);
            ctl.after_use(&used)
        });
        wire_effects!(on_recent_copied, |ctl, id| {
            let used = ctl.recent_use(i64::from(id), UseMode::Copy);
            ctl.after_use(&used)
        });
        wire!(on_recent_deleted, |ctl, id| ctl
            .recent_delete(i64::from(id)));
        wire!(on_recent_saved, |ctl, id, target| ctl
            .recent_promote_to(i64::from(id), index(target)));
        wire!(on_recent_saved_sensitive, |ctl, id, target| ctl
            .recent_promote_sensitive_to(i64::from(id), index(target)));

        // ---- The Symbols tab: its state lives in `symbols_binding`; uses go through the controller ----
        let symbols = Rc::new(crate::symbols_binding::Glue::default());
        {
            // Everything that rebuilds the grid needs the recents and the language.
            let rebuild = {
                let core = Rc::clone(&core);
                let symbols = Rc::clone(&symbols);
                move |f: crate::symbols_binding::Step<'_>| {
                    let Some(window) = core.window.upgrade() else {
                        return;
                    };
                    let (recents, lang) = {
                        let ctl = core.controller.borrow();
                        (
                            ctl.symbol_recents(None),
                            Lang::from_tag(&ctl.settings().language),
                        )
                    };
                    f(&symbols, &window, &recents, lang);
                }
            };
            let rebuild = Rc::new(rebuild);
            let r = Rc::clone(&rebuild);
            window.on_symbols_toggled(move |open| {
                if open {
                    r(&|g, w, recents, lang| g.opened(w, recents, lang));
                }
            });
            let r = Rc::clone(&rebuild);
            window.on_symbol_query_changed(move |q| {
                r(&|g, w, recents, lang| g.query(w, q.as_str(), recents, lang));
            });
            let r = Rc::clone(&rebuild);
            window.on_symbol_kind_changed(move |k| {
                r(&|g, w, recents, lang| g.kind(w, k, recents, lang));
            });
            let r = Rc::clone(&rebuild);
            window.on_symbol_columns_changed(move |n| {
                r(&|g, w, recents, lang| g.columns(w, n, recents, lang));
            });
            // The Styles tab's editor: selection, Undo, Copy / Paste of the whole text, find and replace.
            let (weak, g) = (window.as_weak(), Rc::clone(&symbols));
            window.on_symbol_selection_changed(move |a, b| {
                if let Some(w) = weak.upgrade() {
                    g.style_selection(&w, a, b);
                }
            });
            let (weak, g) = (window.as_weak(), Rc::clone(&symbols));
            window.on_symbol_style_undo(move || {
                if let Some(w) = weak.upgrade() {
                    g.style_undo(&w);
                }
            });
            let (weak, g) = (window.as_weak(), Rc::clone(&symbols));
            window.on_symbol_style_reset(move || {
                if let Some(w) = weak.upgrade() {
                    g.style_reset(&w);
                }
            });
            let (g, core) = (Rc::clone(&symbols), Rc::clone(&core));
            window.on_symbol_text_used(move |copy| {
                let text = g.text();
                if text.trim().is_empty() {
                    return;
                }
                let mode = if copy { UseMode::Copy } else { UseMode::Paste };
                core.act_effects(|ctl| {
                    let used = ctl.use_styled_text(text, mode);
                    ctl.after_use(&used)
                });
            });
            let (weak, g) = (window.as_weak(), Rc::clone(&symbols));
            window.on_symbol_find_step(move |find, flags, forward| {
                if let Some(w) = weak.upgrade() {
                    g.find_step(&w, find.as_str(), flags, forward);
                }
            });
            let (weak, g) = (window.as_weak(), Rc::clone(&symbols));
            window.on_symbol_replace_one(move |find, with, flags| {
                if let Some(w) = weak.upgrade() {
                    g.replace_one(&w, find.as_str(), with.as_str(), flags);
                }
            });
            let (weak, g) = (window.as_weak(), Rc::clone(&symbols));
            window.on_symbol_replace_all(move |find, with, flags| {
                if let Some(w) = weak.upgrade() {
                    g.replace_all(&w, find.as_str(), with.as_str(), flags);
                }
            });
            // Pure answers for the find bar: they read the text the field passes, never the host's copy.
            window.on_symbol_match_count(|text, find, flags| {
                let n = snipdeck_core::text_tools::count_matches(
                    text.as_str(),
                    find.as_str(),
                    snipdeck_core::text_tools::FindOpts::from_bits(flags),
                );
                i32::try_from(n).unwrap_or(i32::MAX)
            });
            window.on_symbol_match_position(|text, find, flags, from| {
                let at = usize::try_from(from).unwrap_or(0);
                let hit = snipdeck_core::text_tools::find_all(
                    text.as_str(),
                    find.as_str(),
                    snipdeck_core::text_tools::FindOpts::from_bits(flags),
                )
                .iter()
                .position(|m| m.start == at);
                hit.map_or(0, |i| i32::try_from(i + 1).unwrap_or(0))
            });
            window.on_symbol_invalid_pattern(|find, flags| {
                snipdeck_core::text_tools::invalid_pattern(
                    find.as_str(),
                    snipdeck_core::text_tools::FindOpts::from_bits(flags),
                )
            });
            let symbols_for_art = Rc::clone(&symbols);
            window.on_symbol_art(move |i| symbols_for_art.art(i));
            let (weak, g) = (window.as_weak(), Rc::clone(&symbols));
            window.on_symbol_move(move |code| {
                if let Some(w) = weak.upgrade() {
                    g.mv(&w, code, 5);
                }
            });
            let (weak, g) = (window.as_weak(), Rc::clone(&symbols));
            window.on_symbol_group_picked(move |group| {
                if let Some(w) = weak.upgrade() {
                    g.group(&w, group);
                }
            });
        }
        // A click or Enter pastes (or copies) a symbol: an emoji or kaomoji as text, an icon as a picture.
        for mode in [UseMode::Paste, UseMode::Copy] {
            let (g, weak) = (Rc::clone(&symbols), window.as_weak());
            let core = Rc::clone(&core);
            let run = move |flat: i32| {
                // On the Styles tab a row writes its style into the editor's selection (or all of its text); a Formatted row
                // pastes or copies it as real formatting instead.
                if g.styled_at(flat).is_some() {
                    if let Some(w) = weak.upgrade() {
                        g.select(&w, flat);
                        // A Formatted row pastes (or copies) the selection as real formatting; the others rewrite it.
                        if g.formatted_at(flat).is_none() {
                            g.style_apply(&w, flat);
                        }
                    }
                    if let Some((format, text)) = g.formatted_at(flat) {
                        core.act_effects(|ctl| {
                            let used = ctl.use_formatted_text(&text, format, mode);
                            ctl.after_use(&used)
                        });
                    }
                    return;
                }
                let Some(id) = g.id_at(flat) else {
                    return;
                };
                if let Some(w) = weak.upgrade() {
                    g.select(&w, flat);
                }
                let dark = weak.upgrade().is_some_and(|w| w.get_dark());
                core.act_effects(|ctl| {
                    let used = ctl.activate_symbol(&id, mode, crate::symbols_binding::ink(dark));
                    ctl.after_use(&used)
                });
            };
            if mode == UseMode::Paste {
                window.on_symbol_used(run);
            } else {
                window.on_symbol_copied(run);
            }
        }
        {
            let (g, core) = (Rc::clone(&symbols), Rc::clone(&core));
            window.on_symbol_menu_requested(move |flat| {
                if let Some(id) = g.id_at(flat) {
                    core.act(|ctl| ctl.open_symbol_menu(id));
                }
            });
        }
        {
            let (g, core) = (Rc::clone(&symbols), Rc::clone(&core));
            window.on_symbol_add_requested(move |flat| {
                if let Some(id) = g.id_at(flat) {
                    core.act(|ctl| ctl.add_symbol_to_list(&id, crate::item_editor::Origin::Panel));
                }
            });
        }
        wire_effects!(on_pinned_used, |ctl, i| {
            let used = ctl.activate_pinned(index(i), UseMode::Paste);
            ctl.after_use(&used)
        });
        wire_effects!(on_pinned_copied, |ctl, i| {
            let used = ctl.activate_pinned(index(i), UseMode::Copy);
            ctl.after_use(&used)
        });
        wire!(on_board_menu_requested, |ctl| ctl.open_board_menu());
        wire_effects!(on_board_menu_activated, |ctl, i| ctl.choose_board(index(i)));
        wire!(on_board_menu_dismissed, |ctl| ctl.close_board_menu());
        wire!(on_pin_toggled, |ctl, on| ctl.choose_on_top(on));
        wire_effects!(on_add_list_requested, |ctl| ctl.panel_new_list());
        wire!(on_add_from_clipboard, |ctl| ctl.quick_capture_clicked());
        wire!(on_row_picked, |ctl, i, shift, ctrl| ctl.panel_mark(
            index(i),
            if shift {
                crate::main_window::SelectMode::Extend
            } else if ctrl {
                crate::main_window::SelectMode::Toggle
            } else {
                crate::main_window::SelectMode::Replace
            }
        ));
        wire!(on_group_requested, |ctl, i| ctl.group_marked(index(i)));
        wire!(on_group_toggled, |ctl, i| ctl
            .group_collapse(index(i), None));
        wire!(on_group_collapsed_set, |ctl, i, collapsed| ctl
            .group_collapse(index(i), Some(collapsed)));
        wire!(on_group_renamed, |ctl, i, name| ctl
            .group_rename(index(i), name.as_str()));
        wire!(on_group_rename_ended, |ctl| ctl.group_rename_ended());
        wire!(on_select_all_requested, |ctl| ctl.panel_mark_all());
        wire!(on_select_mode_changed, |ctl, on| ctl.panel_select_mode(on));
        wire!(on_delete_mode_changed, |ctl, on| ctl.panel_delete_mode(on));
        wire!(on_modes_ended, |ctl| ctl.panel_end_modes());
        wire!(on_row_delete_requested, |ctl, i| ctl
            .panel_delete_row(index(i)));
        wire!(on_row_undo_requested, |ctl, i| ctl.panel_undo_row(index(i)));
        wire!(on_clear_list_requested, |ctl| ctl.panel_clear_list());
        wire!(on_selection_extended, |ctl, d| ctl
            .panel_extend_marks(isize::try_from(d).unwrap_or(0)));
        wire!(on_selection_cleared, |ctl| ctl.panel_clear_marks());
        wire!(on_bulk_move_requested, |ctl| ctl.bulk_open_move());
        wire!(on_bulk_colour_requested, |ctl| ctl.bulk_open_colour());
        wire!(on_bulk_delete_requested, |ctl| ctl.bulk_delete());
        wire!(on_bulk_copy_requested, |ctl| ctl.bulk_copy());
        // The box keeps its text when the host did not take it (a failed save, an editor already open):
        // `quick-keep-ticks` goes up before the callback returns and the box compares it.
        {
            let core = Rc::clone(&core);
            window.on_quick_add_requested(move |text, title, kind, sensitive| {
                crate::native_window::note_opener(crate::native_window::Surface::Panel);
                let taken = core.act(|ctl| {
                    ctl.quick_add_taken(
                        text.as_str(),
                        title.as_str(),
                        Some(kind_of_index(kind)),
                        sensitive,
                        crate::item_editor::Origin::Panel,
                    )
                });
                if !taken && let Some(w) = core.window.upgrade() {
                    w.set_quick_keep_ticks(w.get_quick_keep_ticks().wrapping_add(1));
                }
            });
        }
        wire!(on_new_text_item_requested, |ctl| ctl
            .open_new_item(crate::item_editor::Origin::Panel));
        {
            let core = Rc::clone(&core);
            window.on_quick_add_full(move |text, title, kind, sensitive| {
                crate::native_window::note_opener(crate::native_window::Surface::Panel);
                let taken = core.act(|ctl| {
                    ctl.open_new_item_with_taken(
                        crate::item_editor::Origin::Panel,
                        text.as_str(),
                        title.as_str(),
                        Some(kind_of_index(kind)),
                        sensitive,
                    )
                });
                if !taken && let Some(w) = core.window.upgrade() {
                    w.set_quick_keep_ticks(w.get_quick_keep_ticks().wrapping_add(1));
                }
            });
        }
        {
            // Read and emptied by the lock, which holds the controller: only the window is touched.
            let weak = window.as_weak();
            core.controller.borrow_mut().set_quick_box(
                crate::item_editor::Origin::Panel,
                Rc::new(move || {
                    let w = weak.upgrade()?;
                    let (text, title) = (w.get_quick_text(), w.get_quick_title());
                    if !w.get_quick_sensitive() {
                        return None;
                    }
                    let kind = if w.get_quick_kind_touched() {
                        w.get_quick_chosen_kind()
                    } else {
                        detect_kind_index(&text)
                    };
                    empty_field(
                        &w,
                        ui::PanelWindow::get_quick_text,
                        ui::PanelWindow::set_quick_text,
                    );
                    empty_field(
                        &w,
                        ui::PanelWindow::get_quick_title,
                        ui::PanelWindow::set_quick_title,
                    );
                    w.set_quick_kind_touched(false);
                    // Sensitive stays on: whoever types on is still typing a secret.
                    if text.trim().is_empty() && title.trim().is_empty() {
                        return None;
                    }
                    Some(crate::controller::QuickText {
                        text: text.to_string(),
                        title: title.to_string(),
                        kind: kind_of_index(kind),
                    })
                }),
            );
        }
        window.on_detect_kind(|text| detect_kind_index(text.as_str()));
        window.on_is_multi_line(|text| text.contains('\n'));
        window.on_payload_text(|data| {
            data.plain_text()
                .map(|t| t.to_string())
                .unwrap_or_default()
                .into()
        });
        {
            let core = Rc::clone(&core);
            window.on_row_payload(move |row| {
                core.payloads.track();
                core.shown
                    .borrow()
                    .as_ref()
                    .and_then(|view| view.rows.get(index(row)))
                    .map_or_else(slint::DataTransfer::default, |r| {
                        Payload::Item(r.id).into_transfer()
                    })
            });
        }
        {
            let core = Rc::clone(&core);
            window.on_payload_row(move |data| match Payload::of(&data) {
                Some(Payload::Item(id)) => core.shown.borrow().as_ref().map_or(-1, |view| {
                    view.rows.iter().position(|r| r.id == id).map_or(-1, to_i32)
                }),
                _ => -1,
            });
        }
        wire!(on_item_reorder_requested, |ctl, delta| ctl
            .panel_move_selected(isize::try_from(delta).unwrap_or(0)));
        crate::row_drag::wire_panel(window);
        wire!(on_row_dropped, |ctl, from, onto| ctl
            .panel_drop_row(index(from), index(onto)));
        wire!(on_row_dropped_above, |ctl, from, onto| ctl
            .panel_drop_row_above(index(from), index(onto)));
        wire!(on_row_dropped_below, |ctl, from, onto| ctl
            .panel_drop_row_below(index(from), index(onto)));
        wire!(on_row_dropped_on_tab, |ctl, row, tab| ctl
            .panel_drop_on_tab(index(row), index(tab)));
        wire!(on_text_dropped, |ctl, text| ctl
            .panel_drop_text(text.as_str()));
        wire!(on_app_menu_requested, |ctl| ctl.open_app_menu());
        wire_effects!(on_app_menu_activated, |ctl, i| ctl
            .choose_app_menu(index(i)));
        wire_effects!(on_help_requested, |ctl| ctl.open_help(HelpTopic::Guide));
        wire_effects!(on_shortcuts_requested, |_ctl| vec![
            Effect::ShowShortcutSheet
        ]);
        wire_effects!(on_commands_requested, |ctl| ctl.ask_commands());
        wire!(on_app_menu_dismissed, |ctl| ctl.close_app_menu());
        wire_effects!(on_edit_requested, |ctl, i| ctl.edit_row(index(i)));
        wire_effects!(on_rename_requested, |ctl, i| ctl.rename_row(index(i)));
        wire!(on_duplicate_requested, |ctl, i| ctl.duplicate_row(index(i)));
        wire!(on_pin_requested, |ctl, i| ctl.pin_row(index(i)));
        wire!(on_delete_requested, |ctl, i| ctl.delete_row(index(i)));
        wire!(on_toast_undo, |ctl| ctl.toast_action());
        wire_effects!(on_toast_edit, |ctl| ctl.toast_edit());
        wire!(on_toast_dismissed, |ctl| ctl.toast_dismiss());
        wire!(on_hint_dismissed, |ctl| ctl.dismiss_hint());
        {
            let core = Rc::clone(&core);
            window.on_paste_create_requested(move || {
                crate::trace!("callback on_paste_create_requested");
                crate::native_window::note_opener(crate::native_window::Surface::Panel);
                let started = core.act(|ctl| ctl.paste_begin(crate::item_editor::Origin::Panel));
                if let Some(run) = started {
                    core.read_run(run);
                }
            });
        }
        wire_effects!(on_copy_selection_requested, |ctl| {
            match ctl.panel_copy_selection() {
                Some(used) => ctl.after_use(&used),
                None => Vec::new(),
            }
        });
        wire_effects!(on_open_requested, |ctl| ctl.open_main_window());
        wire!(on_lock_requested, |ctl| ctl.lock_now());
        wire!(on_undo_requested, |ctl| ctl.panel_undo_key());
        wire!(on_redo_requested, |ctl| ctl.redo());
        wire_effects!(on_settings_requested, |_ctl| vec![Effect::OpenSettings]);
        {
            let core = Rc::clone(&core);
            window.on_toast_hover_changed(move |on| core.controller.borrow_mut().toast_hover(on));
        }
        {
            // The header's drag. The app moves the window itself: the controller reads the
            // cursor on screen (the pointer the window reports is only the fallback), a timer
            // keeps the window following it, and the release is the window's own pointer-up or,
            // where the host can tell, the button being up.
            let on_screen = |w: &ui::PanelWindow, x: f32, y: f32| {
                let (at, scale) = (w.window().position(), w.window().scale_factor());
                #[allow(
                    clippy::cast_possible_truncation,
                    reason = "a pointer offset inside the window, rounded"
                )]
                let px = |v: f32| (v * scale).round() as i32;
                (at.x.saturating_add(px(x)), at.y.saturating_add(px(y)))
            };
            {
                let (core, weak) = (Rc::clone(&core), window.as_weak());
                window.on_drag_began(move |x, y| {
                    let Some(w) = weak.upgrade() else {
                        return;
                    };
                    let (at, size) = (w.window().position(), w.window().size());
                    let frame = Rect {
                        x: at.x,
                        y: at.y,
                        w: size.width,
                        h: size.height,
                    };
                    core.act(|ctl| ctl.drag_begin(on_screen(&w, x, y), frame));
                    core.arm_drag();
                });
            }
            {
                let (core, weak) = (Rc::clone(&core), window.as_weak());
                window.on_drag_moved(move |x, y| {
                    if let Some(w) = weak.upgrade() {
                        core.drag_step(Some(on_screen(&w, x, y)));
                    }
                });
            }
            let core = Rc::clone(&core);
            window.on_drag_ended(move || core.drag_finish());
        }
        wire_effects!(on_resize_requested, |ctl, edge| ctl.resize(edge_of(edge)));
        wire_effects!(on_handle_hovered, |ctl, on| ctl
            .dock_hover(DockEvent::HandleHover(on)));
        wire_effects!(on_handle_clicked, |ctl| ctl
            .dock_event(DockEvent::HandleClick));
        wire_effects!(on_panel_hovered, |ctl, on| ctl.panel_hover(on));
        // A click into a text field (search, quick add, symbol search) is input to this process, so
        // Windows lets the Panel take the keyboard for it (the window never activates on a click by
        // itself); without it Ctrl+V and typing go to the app that holds the foreground.
        {
            let core = Rc::clone(&core);
            window.on_keyboard_requested(move || {
                if let Some(window) = core.window.upgrade() {
                    let _ = core.host.activate(window.window());
                }
            });
        }
        wire_effects!(on_close_requested, |ctl| ctl.close());
        // An OS close (Alt+F4, WM_CLOSE) goes the same way as the close button: the controller
        // decides between hiding to the tray and quitting, and keeps `visible` in step.
        {
            let core = Rc::clone(&core);
            window.window().on_close_requested(move || {
                core.act_effects(Controller::close);
                slint::CloseRequestResponse::KeepWindowShown
            });
        }

        Binding {
            hotkey: {
                let core = Rc::clone(&core);
                Rc::new(move |action, presses| {
                    crate::trace!("hotkey {action:?} x{presses}");
                    if action == HotkeyAction::TogglePanel
                        && let Some(window) = core.window.upgrade()
                        && (!window.window().is_visible() || window.window().is_minimized())
                    {
                        // The controller may still think the Panel is up (minimised from
                        // its taskbar button): the press must show it, not hide it.
                        core.controller.borrow_mut().panel_window_gone();
                    }
                    core.act_effects(|ctl| ctl.on_hotkey_presses(action, presses));
                })
            },
            show: {
                let core = Rc::clone(&core);
                Rc::new(move || {
                    crate::trace!("show requested");
                    core.act_effects(Controller::second_launch);
                })
            },
            target_changed: {
                let core = Rc::clone(&core);
                Rc::new(move || {
                    // The tracker can call this from inside a controller call; skip then.
                    if core.controller.try_borrow_mut().is_ok() {
                        crate::trace!("target changed");
                        core.act_effects(Controller::on_foreground_changed);
                    } else {
                        crate::trace!("target changed during a controller call: skipped");
                    }
                })
            },
            hotkey_problems: {
                let core = Rc::clone(&core);
                Rc::new(move |problems: &[HotkeyProblem]| {
                    core.act(|ctl| ctl.report_hotkey_problems(problems));
                })
            },
            own_focus: {
                let core = Rc::clone(&core);
                Rc::new(move |focus: OwnFocus| {
                    crate::trace!("own window focus {focus:?}");
                    core.act_effects(|ctl| ctl.set_own_focus(focus));
                })
            },
            main_raised: {
                let core = Rc::clone(&core);
                Rc::new(move || {
                    crate::trace!("main raised without the focus");
                    core.act_effects(|ctl| ctl.main_raised());
                })
            },
            tray: {
                let core = Rc::clone(&core);
                Rc::new(move |event| {
                    crate::trace!("tray {event:?}");
                    core.act_effects(|ctl| ctl.on_tray(event));
                })
            },
            system_look: {
                let core = Rc::clone(&core);
                Rc::new(move |look| core.act(|ctl| ctl.set_system_look(look)))
            },
            session_locked: {
                let core = Rc::clone(&core);
                Rc::new(move || core.session_locked())
            },
            session_resumed: {
                let core = Rc::clone(&core);
                Rc::new(move || core.session_resumed())
            },
            clipboard_changed: {
                let core = Rc::clone(&core);
                Rc::new(
                    move |change: snipdeck_platform::clipboard_watch::ClipboardChange| {
                        core.act(|ctl| {
                            ctl.on_clipboard_change(&crate::recent::ClipboardObservation::from(
                                change,
                            ));
                        });
                    },
                )
            },
            typed_trigger: {
                let core = Rc::clone(&core);
                Rc::new(move |out: crate::typing_worker::Out| core.typed(out))
            },
            frame_changed: {
                let core = Rc::clone(&core);
                Rc::new(move |monitor: &Monitor, frame| {
                    // Placing the window can report its new frame from inside a controller
                    // call; that frame is already clamped, so skip it.
                    if core.controller.try_borrow_mut().is_ok() {
                        core.act_effects(|ctl| ctl.frame_changed(monitor, frame));
                    }
                })
            },
            frame_moved: {
                let core = Rc::clone(&core);
                Rc::new(move |monitor: &Monitor, frame| {
                    if core.controller.try_borrow_mut().is_ok() {
                        core.act_effects(|ctl| ctl.frame_moved(monitor, frame));
                    }
                })
            },
            panel_focused: {
                let core = Rc::clone(&core);
                Rc::new(move |focused| {
                    if let Ok(mut ctl) = core.controller.try_borrow_mut() {
                        ctl.set_panel_focused(focused);
                    }
                    // After the window has heard of it too: a focus set aside by a press goes
                    // where typing lands. Both ways through the timer, so they keep their order.
                    let weak = core.window.clone();
                    slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                        if let Some(window) = weak.upgrade() {
                            if focused {
                                window.invoke_keyboard_arrived();
                            } else {
                                window.invoke_keyboard_left();
                            }
                        }
                    });
                })
            },
            panel_pressed: {
                let core = Rc::clone(&core);
                Rc::new(move || {
                    let Some(window) = core.window.upgrade() else {
                        return;
                    };
                    window.invoke_park_focus();
                    let weak = core.window.clone();
                    slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                        if let Some(window) = weak.upgrade() {
                            window.invoke_press_settled();
                        }
                    });
                })
            },
            restore_frame: {
                let core = Rc::clone(&core);
                Rc::new(move |monitor: &Monitor| {
                    crate::trace!("restore frame");
                    core.act_effects(|ctl| ctl.restore_frame(monitor));
                })
            },
            restore_anchor: {
                let core = Rc::clone(&core);
                Rc::new(move || core.act_effects(Controller::restore_anchor))
            },
            start_hidden: {
                let core = Rc::clone(&core);
                Rc::new(move || core.act_effects(Controller::start_hidden))
            },
            files_hover: {
                let core = Rc::clone(&core);
                Rc::new(move |over| {
                    if core.controller.try_borrow_mut().is_ok() {
                        core.act(|ctl| {
                            if over {
                                ctl.drop_hover(crate::item_editor::Origin::Panel, None);
                            } else {
                                ctl.drop_end();
                            }
                        });
                    }
                })
            },
            file_dropped: {
                let core = Rc::clone(&core);
                let batch = crate::drop_batch::DropBatch::default();
                Rc::new(move |path| {
                    let core = Rc::clone(&core);
                    batch.push(path, move |paths| {
                        if core.controller.try_borrow_mut().is_err() {
                            return false;
                        }
                        let started = core.act(|ctl| {
                            ctl.drop_begin(paths, crate::item_editor::Origin::Panel, None)
                        });
                        if let Some(run) = started {
                            core.read_run(run);
                        }
                        true
                    });
                })
            },
            explorer_save: {
                let core = Rc::clone(&core);
                Rc::new(move |batch| core.act(|ctl| ctl.explorer_save(batch)))
            },
            refuse_elevated: {
                let core = Rc::clone(&core);
                Rc::new(move || core.act(Controller::refuse_elevated))
            },
        }
    }
}

/// A callback argument as the diagnostic log shows it: numbers and flags as they are, text only
/// by its length (it is what the user typed).
pub(crate) trait Loggable {
    fn log(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result;
}

impl Loggable for i32 {
    fn log(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self}")
    }
}

impl Loggable for f32 {
    fn log(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self}")
    }
}

impl Loggable for bool {
    fn log(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self}")
    }
}

impl Loggable for ui::ResizeEdge {
    fn log(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", edge_of(*self).name())
    }
}

impl Loggable for SharedString {
    fn log(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<{} chars>", self.chars().count())
    }
}

/// A callback's arguments for the log: ` (3, true)`, or nothing without arguments.
pub(crate) struct Shown<'a>(pub(crate) &'a [&'a dyn Loggable]);

impl std::fmt::Display for Shown<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0.is_empty() {
            return Ok(());
        }
        f.write_str(" (")?;
        for (i, arg) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            arg.log(f)?;
        }
        f.write_str(")")
    }
}

/// The grip the window reported, as the controller names it.
fn edge_of(edge: ui::ResizeEdge) -> Edge {
    match edge {
        ui::ResizeEdge::Left => Edge::Left,
        ui::ResizeEdge::Right => Edge::Right,
        ui::ResizeEdge::Top => Edge::Top,
        ui::ResizeEdge::Bottom => Edge::Bottom,
        ui::ResizeEdge::TopLeft => Edge::TopLeft,
        ui::ResizeEdge::TopRight => Edge::TopRight,
        ui::ResizeEdge::BottomLeft => Edge::BottomLeft,
        ui::ResizeEdge::BottomRight => Edge::BottomRight,
    }
}

/// Which suggestion hint is on screen, and the newest hint number seen. A worker that was
/// switched off and on again may still deliver for its old hints; their numbers tell them apart.
#[derive(Default)]
struct HintIds {
    shown: std::cell::Cell<u64>,
    newest: std::cell::Cell<u64>,
}

impl HintIds {
    /// Whether a show for hint `id` is current (not older than one already seen); records it.
    fn admit(&self, id: u64) -> bool {
        if id < self.newest.get() {
            return false;
        }
        self.newest.set(id);
        true
    }

    /// Hint `id` is on screen (0: none is); returns the number it replaced, 0 for none.
    fn shown(&self, id: u64) -> u64 {
        self.shown.replace(id)
    }

    /// Whether hint `id` is the one on screen.
    fn is_current(&self, id: u64) -> bool {
        id != 0 && id == self.shown.get()
    }

    /// Takes the shown hint's number, leaving none.
    fn take(&self) -> u64 {
        self.shown.replace(0)
    }
}

#[cfg(test)]
mod hint_id_tests {
    use super::HintIds;

    #[test]
    fn an_old_hide_accept_or_show_is_ignored() {
        let ids = HintIds::default();
        assert!(ids.admit(5));
        assert_eq!(ids.shown(5), 0);
        assert!(ids.is_current(5));
        // A newer hint replaces it; everything addressed to the old number is stale.
        assert!(ids.admit(9));
        assert_eq!(ids.shown(9), 5, "the replaced hint is reported");
        assert!(!ids.is_current(5), "an old Hide/Accept does not match");
        assert!(!ids.admit(5), "an old Show is refused");
        assert!(ids.is_current(9));
        assert_eq!(ids.take(), 9);
        assert!(!ids.is_current(9), "nothing is on screen after a take");
        assert!(!ids.is_current(0));
    }
}

/// The Recent inbox's tab and list.
fn render_recent(window: &ui::PanelWindow, previous: Option<&View>, view: &View) {
    let differs = |same: &dyn Fn(&View) -> bool| previous.is_none_or(|p| !same(p));
    let available = view.recent.is_some();
    if window.get_recent_available() != available {
        window.set_recent_available(available);
    }
    let locked = view.recent.as_ref().is_some_and(|r| r.locked);
    if window.get_recent_locked() != locked {
        window.set_recent_locked(locked);
    }
    if window.get_recent_question_open() != view.recent_question {
        window.set_recent_question_open(view.recent_question);
    }
    let (max_entries, days) = (
        i32::try_from(view.recent_max_entries).unwrap_or(i32::MAX),
        i32::try_from(view.recent_days).unwrap_or(i32::MAX),
    );
    if window.get_recent_max_entries() != max_entries {
        window.set_recent_max_entries(max_entries);
    }
    if window.get_recent_days() != days {
        window.set_recent_days(days);
    }
    let paused = view.recent.as_ref().is_some_and(|r| r.paused);
    if window.get_recent_paused() != paused {
        window.set_recent_paused(paused);
    }
    if differs(&|p| p.viewer == view.viewer && p.dark == view.dark) {
        let mut data = crate::main_binding::viewer_data(view.viewer.as_ref());
        if let Some((v, grid)) = view
            .viewer
            .as_ref()
            .and_then(|v| v.grid.as_ref().map(|g| (v, g)))
        {
            let words = wording::palette_grid_words(window, &v.title, grid);
            data.title = words.title.into();
            data.note = words.note.into();
            data.grid_n = i32::try_from(grid.colours.len()).unwrap_or(0);
            data.grid = slint::ModelRc::new(slint::VecModel::from(words.cells));
        }
        window.set_viewer(data);
    }
    if differs(&|p| p.recent == view.recent && p.dark == view.dark) {
        let (rows, targets) = view.recent.as_ref().map_or((&[][..], &[][..]), |r| {
            (r.rows.as_slice(), r.targets.as_slice())
        });
        // The cursor stays on the entry it was on when a copy adds rows above it.
        let old_ids = ids_of(&window.get_recent_rows());
        let cursor = window.get_recent_selected();
        window.set_recent_rows(model(rows.iter().map(|r| ui::RecentRow {
            id: i32::try_from(r.id).unwrap_or(i32::MAX),
            preview: r.preview.as_str().into(),
            app: r.app.as_str().into(),
            age_minutes: i32::try_from(r.age_minutes).unwrap_or(i32::MAX),
            kind: crate::binding::recent_kind(r.kind),
            image: crate::binding::recent_thumb(r.id, r.thumb.as_deref()),
        })));
        let new_ids = ids_of(&window.get_recent_rows());
        if let Some(at) = cursor_after(&old_ids, cursor, &new_ids) {
            window.set_recent_selected(at);
        }
        window.set_recent_targets(model(targets.iter().map(|t| ui::ChoiceEntry {
            mixed: false,
            label: t.label.as_str().into(),
            count: 0,
            color: list_color(t.accent, view.dark),
            icon: slint::Image::default(),
            checked: false,
        })));
    }
}

pub(crate) fn ids_of(rows: &slint::ModelRc<ui::RecentRow>) -> Vec<i32> {
    use slint::Model;
    rows.iter().map(|r| r.id).collect()
}

/// Where the Recent cursor goes when the rows change: the new position of the entry it was on, if
/// it is not at the top and that entry is still listed. `None` leaves it where it is.
pub(crate) fn cursor_after(old: &[i32], cursor: i32, new: &[i32]) -> Option<i32> {
    let at = usize::try_from(cursor).ok().filter(|&at| at > 0)?;
    let id = old.get(at)?;
    let now = new.iter().position(|n| n == id)?;
    i32::try_from(now).ok()
}

#[cfg(test)]
mod recent_cursor_tests {
    use super::cursor_after;

    #[test]
    fn the_cursor_follows_its_entry_when_a_copy_is_added_above() {
        assert_eq!(cursor_after(&[5, 4, 3, 2], 2, &[6, 5, 4, 3, 2]), Some(3));
    }

    #[test]
    fn a_cursor_at_the_top_or_on_a_removed_entry_stays_put() {
        assert_eq!(cursor_after(&[5, 4], 0, &[6, 5, 4]), None);
        assert_eq!(cursor_after(&[5, 4, 3], 2, &[6, 5, 4]), None);
        assert_eq!(cursor_after(&[], 3, &[1]), None);
    }
}

/// Empties a text field of `w`, its own undo history included. Slint forgets that history when the
/// app gives the field another text than the one it has, one turn of the event loop later. So a
/// field that is empty already, where Ctrl+Z would bring back what was deleted, gets a space first.
pub(crate) fn empty_field<W: ComponentHandle + 'static>(
    w: &W,
    get: fn(&W) -> slint::SharedString,
    set: fn(&W, slint::SharedString),
) {
    if !get(w).is_empty() {
        set(w, slint::SharedString::new());
        return;
    }
    set(w, " ".into());
    let weak = w.as_weak();
    // The first timer may fire in the turn that also tells the field; the second one is after it.
    slint::Timer::single_shot(std::time::Duration::ZERO, move || {
        slint::Timer::single_shot(std::time::Duration::ZERO, move || {
            if let Some(w) = weak.upgrade()
                && get(&w) == " "
            {
                set(&w, slint::SharedString::new());
            }
        });
    });
}

/// What `text` looks like, as the quick-add box's kind chip (0 Text, 1 Link, 2 Template, 3 Code).
pub(crate) fn detect_kind_index(text: &str) -> i32 {
    match crate::capture::detect_kind(text) {
        snipdeck_core::ItemKind::Link => 1,
        snipdeck_core::ItemKind::Template => 2,
        snipdeck_core::ItemKind::Code => 3,
        _ => 0,
    }
}

/// The quick-add box's kind chips (0 Text, 1 Link, 2 Template) as an item kind.
pub(crate) fn kind_of_index(i: i32) -> snipdeck_core::ItemKind {
    match i {
        1 => snipdeck_core::ItemKind::Link,
        2 => snipdeck_core::ItemKind::Template,
        3 => snipdeck_core::ItemKind::Code,
        _ => snipdeck_core::ItemKind::Text,
    }
}

pub(crate) fn index(i: i32) -> usize {
    usize::try_from(i).unwrap_or(usize::MAX)
}

// ---- View -> window ------------------------------------------------------------------------

/// The theme's window colour (`Theme.bg-app`) for `view`: the high-contrast window colour, or
/// the palette's in the view's light or dark.
fn window_colour(window: &ui::PanelWindow, view: &View) -> (u8, u8, u8) {
    if let Some(hc) = &view.high_contrast {
        return (hc.window.r, hc.window.g, hc.window.b);
    }
    let palette = window.global::<ui::Palette<'_>>();
    palette.set_dark(view.dark);
    let colour = palette.get_bg_app();
    (colour.red(), colour.green(), colour.blue())
}

/// Sets the window's properties from `view`, skipping what `previous` already shows.
#[allow(
    clippy::too_many_lines,
    reason = "one flat pass over the view, a few lines per property"
)]
pub fn render(window: &ui::PanelWindow, previous: Option<&View>, view: &View, query_waits: bool) {
    let differs = |same: &dyn Fn(&View) -> bool| previous.is_none_or(|p| !same(p));

    if differs(&|p| p.dark == view.dark) {
        window.set_dark(view.dark);
    }
    // Not behind `differs`: the text size is not part of the view (`sync` also applies it on every redraw).
    crate::text_scale::apply(&window.global::<ui::SystemLook<'_>>());
    if differs(&|p| (p.dark, p.high_contrast) == (view.dark, view.high_contrast)) {
        crate::native_window::set_erase_colour(window.window(), window_colour(window, view));
        // The title bars of the regular windows follow Snipdeck's theme, not the Windows app
        // mode (high contrast keeps the system's own frame colours).
        crate::native_window::set_title_theme(window.window(), view.dark);
    }
    if differs(&|p| {
        (p.high_contrast, p.accent, p.reduced_motion)
            == (view.high_contrast, view.accent, view.reduced_motion)
    }) {
        crate::popup_window::set_look_globals(
            &window.global::<ui::SystemLook<'_>>(),
            view.high_contrast.as_ref(),
            view.accent.as_ref(),
            view.reduced_motion,
        );
    }
    if differs(&|p| p.frame_mode == view.frame_mode) {
        window.set_frame_mode(match view.frame_mode {
            None => 0,
            Some(crate::controller::FrameMode::Move) => 1,
            Some(crate::controller::FrameMode::Size) => 2,
        });
    }
    if differs(&|p| p.stack == view.stack) {
        window.set_stack_visible(view.stack.is_some());
        let stack = view.stack.clone().unwrap_or_default();
        window.set_stack_running(stack.running);
        window.set_stack_chord_failed(stack.chord_failed);
        window.set_stack_count(to_i32(stack.count));
        window.set_stack_position(to_i32(stack.position));
        window.set_stack_next_title(stack.next_title.as_str().into());
        window.set_stack_chord(stack.chord.as_str().into());
        window.set_stack_back_chord(stack.back_chord.as_str().into());
        window.set_stack_restart_chord(stack.restart_chord.as_str().into());
    }
    if differs(&|p| p.board_name == view.board_name) {
        window.set_board_name(view.board_name.as_str().into());
    }
    if differs(&|p| p.board_look == view.board_look && p.dark == view.dark) {
        let (icon, accent) = view.board_look;
        window.set_board_has_icon(icon.is_some() || accent.is_some());
        let icons = ui::ListIcons::get(window).get_all();
        window.set_board_icon(list_icon_image(
            &icons,
            icon.or(Some(snipdeck_core::ListIcon::Folder)),
        ));
        window.set_board_color(crate::palette::list_icon_tint(accent, view.dark));
    }
    if differs(&|p| p.tabs == view.tabs && p.dark == view.dark) {
        let icons = ui::ListIcons::get(window).get_all();
        let palette_glyph = ui::Icons::get(window).get_palette();
        window.set_tabs(model(
            view.tabs
                .iter()
                .map(|t| tab_item(t, view.dark, &icons, &palette_glyph)),
        ));
        // The dock's handle wears the colour of the list on show.
        let accent = view.tabs.iter().find(|t| t.active).and_then(|t| t.accent);
        let strip = crate::palette::dock_tint(accent, view.dark);
        window.set_dock_has_list_color(strip.alpha() != 0);
        window.set_dock_list_color(strip);
        window.set_grip_list_color(crate::palette::grip_tint(accent, view.dark));
        window.set_bar_list_color(crate::palette::row_bar_tint(accent, view.dark));
    }
    if differs(&|p| p.dock_collapsed == view.dock_collapsed) {
        window.set_dock_collapsed(view.dock_collapsed);
    }
    if differs(&|p| {
        (p.dock_collapsed, p.dock_edge, p.dock_vertical)
            == (view.dock_collapsed, view.dock_edge, view.dock_vertical)
    }) {
        crate::native_window::set_strip_look(
            window,
            view.dock_collapsed,
            strip_edge(view.dock_edge, view.dock_vertical),
        );
    }
    window.set_reorder_offer(view.reorder_offer);
    if differs(&|p| p.rows_reorderable == view.rows_reorderable) {
        window.set_rows_reorderable(view.rows_reorderable);
    }
    if differs(&|p| p.dock_vertical == view.dock_vertical) {
        window.set_dock_vertical(view.dock_vertical);
    }
    if differs(&|p| p.dock_edge == view.dock_edge) {
        window.set_dock_edge(crate::settings_binding::dock_edge_index(view.dock_edge));
    }
    if differs(&|p| (p.dock_full_edge, p.dragging) == (view.dock_full_edge, view.dragging)) {
        window.set_dock_full_edge(view.dock_full_edge);
        window.set_dragging(view.dragging);
    }
    if differs(&|p| p.dock_preview == view.dock_preview) {
        window.set_dock_preview(crate::settings_binding::dock_edge_index(view.dock_preview));
    }
    if differs(&|p| p.pinned == view.pinned) {
        window.set_pinned(model(view.pinned.iter().map(|r| ui::PinnedItem {
            title: r.title.as_str().into(),
            kind: item_kind(r),
        })));
        // The pinned items past the strip's two chips, for its "+N more" menu.
        window.set_pinned_more_entries(model(view.pinned.iter().skip(2).map(|r| ui::MenuEntry {
            text: r.title.as_str().into(),
            ..Default::default()
        })));
    }
    // The label names in the language selected now: the rows are built later, on demand.
    let label_names: Vec<String> = ItemLabel::ALL
        .iter()
        .map(|l| wording::item_label_name(window, *l))
        .collect();
    if let Some(lazy) = window
        .get_rows()
        .as_any()
        .downcast_ref::<lazy_rows::LazyRows>()
    {
        lazy.set_label_names(label_names.clone());
    }
    if differs(&|p| {
        (Rc::ptr_eq(&p.rows, &view.rows) || p.rows == view.rows)
            && p.dark == view.dark
            && p.stack.as_ref().map(|s| &s.items) == view.stack.as_ref().map(|s| &s.items)
    }) {
        let marked = view.stack.as_ref().map_or(&[][..], |s| s.items.as_slice());
        let extra = lazy_rows::extras(&view.rows, marked);
        let current = window.get_rows();
        if let Some(lazy) = current.as_any().downcast_ref::<lazy_rows::LazyRows>() {
            lazy.update(Rc::clone(&view.rows), extra, view.dark, view.revealed);
        } else {
            let lazy =
                lazy_rows::LazyRows::new(Rc::clone(&view.rows), extra, view.dark, view.revealed);
            lazy.set_label_names(label_names);
            window.set_rows(ModelRc::new(lazy));
        }
        // Where the live row for Alt+1 to Alt+9 sits among the rows shown (ghosts are stepped over).
        let quick: Vec<i32> = view
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.deleted_pending)
            .take(9)
            .map(|(i, _)| to_i32(i))
            .collect();
        window.set_quick_rows(model(quick.into_iter()));
    }
    render_recent(window, previous, view);
    let revealed = view.revealed.map_or(-1, to_i32);
    if window.get_revealed_index() != revealed {
        window.set_revealed_index(revealed);
    }
    if window.get_current_tab() != to_i32(view.current_tab) {
        window.set_current_tab(to_i32(view.current_tab));
    }
    if window.get_selected_index() != to_i32(view.selected) {
        window.set_selected_index(to_i32(view.selected));
    }
    if !query_waits && window.get_query().as_str() != view.query {
        window.set_query(view.query.as_str().into());
    }
    if window.get_on_top() != view.on_top {
        window.set_on_top(view.on_top);
    }
    if window.get_topmost() != view.topmost {
        window.set_topmost(view.topmost);
        if !view.topmost {
            if view.own_focus == OwnFocus::Main {
                // Unpinned while Main is active: the Panel stays above Main.
                crate::native_window::raise(window);
            } else {
                // winit's step-down raises the Panel above every regular window: put it back
                // behind the active one (an editor, Settings, or another app).
                crate::native_window::settle_behind_active(window);
            }
        }
    }
    if differs(&|p| p.footer == view.footer) {
        let (app, title) = match &view.footer {
            Footer::PastesInto { app, title } => (app.as_str(), title.as_str()),
            Footer::Copies => ("", ""),
        };
        window.set_target_name(app.into());
        window.set_target_title(title.into());
    }
    if differs(&|p| p.board_menu == view.board_menu) {
        let entries = view
            .board_menu
            .iter()
            .flatten()
            .map(|entry| board_menu_entry(window, entry, view.dark));
        window.set_board_menu_entries(model(entries));
        window.set_board_menu_open(view.board_menu.is_some());
    }
    if differs(&|p| {
        p.app_menu == view.app_menu
            && p.app_menu_group == view.app_menu_group
            && p.hotkeys_paused == view.hotkeys_paused
            && p.stack == view.stack
            && p.history == view.history
            && p.library_lock == view.library_lock
    }) || window.get_app_menu_open() != view.app_menu.is_some()
    {
        render_app_menu(window, view);
    }
    if differs(&|p| {
        p.item_menu == view.item_menu
            && p.choose_menu == view.choose_menu
            && p.symbol_menu == view.symbol_menu
    }) || window.get_item_menu_open()
        != (view.item_menu.is_some() || view.choose_menu.is_some() || view.symbol_menu.is_some())
    {
        if let Some(entries) = &view.symbol_menu {
            let entries = entries
                .iter()
                .map(|e| wording::symbol_menu_entry(window, e));
            window.set_item_menu_entries(model(entries));
            window.set_item_menu_label(SharedString::new());
            window.set_item_menu_open(true);
        } else if let Some(choose) = &view.choose_menu {
            // The second level is named after the row that opened it (blind test 1 H10), not "Item actions" again.
            let shades = matches!(
                choose.entries.first().map(|e| &e.label),
                Some(crate::controller::ChooseLabel::PaletteColour(_))
            );
            let parent = if shades {
                // The shades list is a level below the palette menu: named after its own row.
                wording::palette_choice(window, wording::PaletteChoice::Shades)
            } else {
                choose_menu_parent(choose)
                    .map_or_else(String::new, |entry| wording::item_menu_label(window, entry))
            };
            let parent: SharedString = parent.trim_end_matches(['…', '.']).into();
            window.set_item_menu_label(parent);
            // The second level (Move to… / Colour): one row per list or colour, checked when every
            // target already has it.
            let entries = choose.entries.iter().map(|e| ui::MenuEntry {
                text: match &e.label {
                    crate::controller::ChooseLabel::Order { down: false, .. } => {
                        window.global::<ui::ToastTexts<'_>>().invoke_menu_move_up()
                    }
                    crate::controller::ChooseLabel::Order { down: true, .. } => window
                        .global::<ui::ToastTexts<'_>>()
                        .invoke_menu_move_down(),
                    crate::controller::ChooseLabel::List(name) => name.as_str().into(),
                    crate::controller::ChooseLabel::Colour(Some(label)) => {
                        wording::item_label_name(window, *label).into()
                    }
                    crate::controller::ChooseLabel::Colour(None) => {
                        window.global::<ui::MenuTexts<'_>>().invoke_item_no_label()
                    }
                    crate::controller::ChooseLabel::Tag(path) => path.as_str().into(),
                    crate::controller::ChooseLabel::NewTag => {
                        window.global::<ui::MenuTexts<'_>>().invoke_item_new_tag()
                    }
                    crate::controller::ChooseLabel::ColourFormat(f, value) => {
                        let name: SharedString = if *f == snipdeck_colour::Format::Name {
                            window.global::<ui::ColourTexts<'_>>().invoke_format_name()
                        } else {
                            f.label().into()
                        };
                        format!("{name}  {value}").into()
                    }
                    crate::controller::ChooseLabel::Transform(t) => {
                        wording::transform_name(window, *t).into()
                    }
                    crate::controller::ChooseLabel::PaletteCopy(c) => {
                        wording::palette_choice(window, wording::PaletteChoice::Copy(*c)).into()
                    }
                    crate::controller::ChooseLabel::PaletteFile(f) => {
                        wording::palette_choice(window, wording::PaletteChoice::Export(*f)).into()
                    }
                    crate::controller::ChooseLabel::PaletteGrid => {
                        wording::palette_choice(window, wording::PaletteChoice::Grid).into()
                    }
                    crate::controller::ChooseLabel::PaletteShades => {
                        wording::palette_choice(window, wording::PaletteChoice::Shades).into()
                    }
                    crate::controller::ChooseLabel::PaletteColour(tip) => tip.as_str().into(),
                },
                checked: e.checked,
                shortcut: match e.label {
                    crate::controller::ChooseLabel::Order { down: false, .. } => "Alt+Up".into(),
                    crate::controller::ChooseLabel::Order { down: true, .. } => "Alt+Down".into(),
                    _ => SharedString::new(),
                },
                disabled: matches!(
                    e.label,
                    crate::controller::ChooseLabel::Order { enabled: false, .. }
                ),
                ..Default::default()
            });
            window.set_item_menu_entries(model(entries));
            window.set_item_menu_open(true);
        } else {
            let entries = view.item_menu.iter().flatten().map(|&entry| ui::MenuEntry {
                text: wording::item_menu_label(window, entry).into(),
                shortcut: wording::item_menu_shortcut(entry).into(),
                disabled: matches!(
                    entry,
                    ItemMenuEntry::GroupUp { enabled: false }
                        | ItemMenuEntry::GroupDown { enabled: false }
                ),
                separator: entry == ItemMenuEntry::Separator,
                // The rows that open a second level: a caret, and Right opens them.
                expandable: matches!(
                    entry,
                    ItemMenuEntry::MoveTo
                        | ItemMenuEntry::Colour
                        | ItemMenuEntry::Tags
                        | ItemMenuEntry::PasteAs
                        | ItemMenuEntry::Palette
                ),
                destructive: matches!(entry, ItemMenuEntry::Trash | ItemMenuEntry::DeleteGroup),
                ..Default::default()
            });
            window.set_item_menu_entries(model(entries));
            window.set_item_menu_label(SharedString::new());
            window.set_item_menu_open(view.item_menu.is_some());
        }
    }
    window.set_add_list_name(
        view.tabs
            .get(view.current_tab)
            .map_or_else(SharedString::new, |t| t.name.as_str().into()),
    );
    window.set_marked_count(to_i32(view.marked_count));
    window.set_hint(view.hint.map_or(-1, |h| to_i32(h.index())));
    window.set_trash_focus_row(view.focus_row.map_or(-1, to_i32));
    window.set_has_groups(view.rows.iter().any(|r| r.header.is_some()));
    window.set_palette(model(palette_swatches(&view.palette).into_iter()));
    window.set_rename_row(view.rename_row.map_or(-1, to_i32));
    window.set_rename_seq(i32::try_from(view.rename_seq).unwrap_or(i32::MAX));
    window.set_trash_focus_seq(i32::try_from(view.focus_seq).unwrap_or(i32::MAX));
    window.set_select_mode(view.select_mode);
    window.set_delete_mode(view.delete_mode);
    window.set_show_numbers(view.show_numbers);
    window.set_symbols_available(view.symbols_available);
    window.set_colours_available(view.colours_available);
    window.set_layout(match view.layout {
        crate::settings::PanelLayout::List => ui::PanelLayout::List,
        crate::settings::PanelLayout::Cards => ui::PanelLayout::Cards,
        crate::settings::PanelLayout::Compact => ui::PanelLayout::Compact,
    });
    window.set_search_always(view.search_always);
    window.set_lists_in_menu(view.lists_in_menu);
    window.set_click_mode(view.click_mode);
    if differs(&|p| p.list_menu == view.list_menu)
        || window.get_list_menu_open() != view.list_menu.is_some()
    {
        window.set_list_menu_open(view.list_menu.is_some());
    }
    window.set_list_menu_sort(crate::main_binding::sort_index(view.list_menu_sort));
    window.set_list_menu_css(view.list_menu_css);
    window.set_list_menu_palette(view.list_menu_palette);
    if differs(&|p| p.toast == view.toast) {
        if let Some(toast) = &view.toast {
            {
                window.set_toast_undo_label(wording::toast_button_text(window, toast).into());
                window.set_toast_edit_label(if toast.edit {
                    wording::toast_edit_label(window, toast).into()
                } else {
                    SharedString::new()
                });
                window.set_toast_kind(match toast.kind {
                    crate::toast::ToastKind::Neutral => ui::ToastKind::Neutral,
                    crate::toast::ToastKind::Success => ui::ToastKind::Success,
                    crate::toast::ToastKind::Danger => ui::ToastKind::Danger,
                });
                window.set_toast_phase(match toast.phase {
                    ToastPhase::Enter => ui::ToastPhase::Enter,
                    ToastPhase::Hold => ui::ToastPhase::Hold,
                    ToastPhase::Exit => ui::ToastPhase::Exit,
                });
                window.set_toast_text(wording::toast_text(window, &toast.message).into());
            }
        } else {
            window.set_toast_text(SharedString::new());
            window.set_toast_undo_label(SharedString::new());
            window.set_toast_edit_label(SharedString::new());
            window.set_toast_phase(ui::ToastPhase::Exit);
        }
    }
}

/// The kebab menu's rows and whether it is open. "Pause shortcuts" carries a check mark while
/// the hotkeys are paused.
fn render_app_menu(window: &ui::PanelWindow, view: &View) {
    let pin_in_menu = window.get_pin_in_menu();
    let entries = view.app_menu.iter().flatten().map(|&entry| ui::MenuEntry {
        text: match entry {
            AppMenuEntry::Undo => wording::undo_tip(window, view.history.undo).into(),
            AppMenuEntry::Redo => wording::redo_tip(window, view.history.redo).into(),
            AppMenuEntry::PasteStack if view.stack.is_none() => {
                wording::paste_stack_idle_text(window).into()
            }
            _ => wording::app_menu_text(window, entry, view.dock_edge.is_some(), view.dock_target)
                .into(),
        },
        disabled: (entry == AppMenuEntry::Undo && view.history.undo.is_none())
            || (entry == AppMenuEntry::Redo && view.history.redo.is_none())
            || (entry == AppMenuEntry::PasteStack && view.stack.is_none())
            // A docked Panel keeps to its edge: it has no keyboard move or size.
            || (matches!(entry, AppMenuEntry::MoveFrame | AppMenuEntry::SizeFrame)
                && view.dock_edge.is_some()),
        checked: (entry == AppMenuEntry::PauseHotkeys && view.hotkeys_paused)
            || (entry == AppMenuEntry::KeepOnTop && view.on_top),
        shortcut: wording::app_menu_shortcut(entry).into(),
        separator: entry == AppMenuEntry::Separator,
        // The header's pin is there below 150 % text: the row would only repeat it. The rows of a group
        // that is not open are folded away (their indexes stay).
        hidden: (entry == AppMenuEntry::KeepOnTop && !pin_in_menu)
            // Offered only while a master password is set and the sensitive items are unlocked.
            || (entry == AppMenuEntry::LockNow && view.library_lock != Some(false))
            || entry
                .group()
                .is_some_and(|group| view.app_menu_group != Some(group)),
        expandable: matches!(entry, AppMenuEntry::Group(_)),
        expanded: matches!(entry, AppMenuEntry::Group(group) if view.app_menu_group == Some(group)),
        ..Default::default()
    });
    window.set_app_menu_entries(model(entries));
    window.set_app_menu_open(view.app_menu.is_some());
    window.set_library_lock(match view.library_lock {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    });
}

pub(crate) fn model<T: Clone + 'static>(items: impl Iterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items.collect::<Vec<_>>()))
}

/// Brings the model a window already shows up to date with `rows`. The same number of rows
/// changes only the rows that differ, so a selection or pin change does not rebuild the list (a
/// rebuilt model resets the list's scroll position and focus). Anything else, or a model that is
/// not ours, gets a fresh model back to set.
pub(crate) fn refreshed_model<T: Clone + PartialEq + 'static>(
    current: &ModelRc<T>,
    rows: Vec<T>,
) -> Option<ModelRc<T>> {
    let Some(vec) = current.as_any().downcast_ref::<VecModel<T>>() else {
        return Some(ModelRc::new(VecModel::from(rows)));
    };
    let old = vec.row_count();
    let new = rows.len();
    // Rows kept at the head and at the tail are left alone; only the middle is touched.
    let mut head = 0;
    while head < old.min(new) && vec.row_data(head).as_ref() == Some(&rows[head]) {
        head += 1;
    }
    let mut tail = 0;
    while tail < old.min(new) - head
        && vec.row_data(old - 1 - tail).as_ref() == Some(&rows[new - 1 - tail])
    {
        tail += 1;
    }
    let (old_mid, new_mid) = (old - head - tail, new - head - tail);
    if old_mid.abs_diff(new_mid) > BULK_ROWS {
        // Many rows come or go (a long list replaced by a short one): one reset instead of one
        // notification per row removed.
        vec.set_vec(rows);
        return None;
    }
    let shared = old_mid.min(new_mid);
    let mut rows = rows.into_iter().skip(head);
    for i in 0..shared {
        if let Some(row) = rows.next() {
            // An unchanged row is not set again: each set notifies the view.
            if vec.row_data(head + i).as_ref() != Some(&row) {
                vec.set_row_data(head + i, row);
            }
        }
    }
    // Deleted rows go from the back, added ones go in after the rows just set.
    for _ in shared..old_mid {
        vec.remove(head + shared);
    }
    for (k, row) in rows.take(new_mid - shared).enumerate() {
        vec.insert(head + shared + k, row);
    }
    None
}

/// More rows than this added or removed at once are replaced in one reset.
const BULK_ROWS: usize = 16;
/// A configured limit as the `int` a window property takes.
pub(crate) fn limit(n: u32) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

pub(crate) fn to_i32(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

fn tab_item(
    tab: &Tab,
    dark: bool,
    icons: &ModelRc<slint::Image>,
    palette_glyph: &slint::Image,
) -> ui::TabItem {
    ui::TabItem {
        text: tab.name.as_str().into(),
        accent: list_color(tab.accent, dark),
        icon: list_glyph(icons, tab.icon, tab.palette, palette_glyph),
    }
}

/// The glyph a list wears: its own icon, else the palette icon when it is a palette (so a palette
/// never looks like a plain list), else none.
pub(crate) fn list_glyph(
    icons: &ModelRc<slint::Image>,
    icon: Option<ListIcon>,
    palette: bool,
    palette_glyph: &slint::Image,
) -> slint::Image {
    match icon {
        None if palette => palette_glyph.clone(),
        icon => list_icon_image(icons, icon),
    }
}

/// The image of a list's icon from the UI's `ListIcons.all` (in the order of [`ListIcon::ALL`]);
/// an empty image when the list has none.
/// A board menu row: a board shows its own icon (or a dot) in its own colour, and a tick when open.
pub(crate) fn board_menu_entry<C>(window: &C, entry: &BoardMenuEntry, dark: bool) -> ui::MenuEntry
where
    for<'a> ui::MenuTexts<'a>: slint::Global<'a, C>,
    for<'a> ui::ListIcons<'a>: slint::Global<'a, C>,
{
    let mut row = ui::MenuEntry {
        text: wording::board_menu_text(window, entry).into(),
        separator: matches!(entry, BoardMenuEntry::Separator),
        ..Default::default()
    };
    if let BoardMenuEntry::Board {
        accent,
        icon,
        current,
        ..
    } = entry
    {
        row.checked = *current;
        let icons = ui::ListIcons::get(window).get_all();
        row.icon = list_icon_image(&icons, icon.or(Some(ListIcon::Folder)));
        row.tint = crate::palette::list_icon_tint(*accent, dark);
        row.tinted = accent.is_some();
    }
    if let BoardMenuEntry::Clear { empty } = entry {
        row.disabled = *empty;
    }
    if let BoardMenuEntry::AllBoards { current } = entry {
        row.checked = *current;
    }
    row
}

pub(crate) fn list_icon_image(
    icons: &ModelRc<slint::Image>,
    icon: Option<ListIcon>,
) -> slint::Image {
    icon.and_then(|icon| ListIcon::ALL.iter().position(|x| *x == icon))
        .and_then(|i| icons.row_data(i))
        .unwrap_or_default()
}

/// The swatch of a card: the colour the item's text is, for a plain (not sensitive) text item, as
/// the colour and whether there is one.
pub(crate) fn swatch_fields(preview: &str, sensitive: bool) -> (slint::Color, bool) {
    if sensitive {
        return (slint::Color::default(), false);
    }
    snipdeck_colour::literal(preview).map_or((slint::Color::default(), false), |c| {
        (slint::Color::from_argb_u8(c.a, c.r, c.g, c.b), true)
    })
}

/// The palette strip's swatches for the colours the Panel view holds (red, green, blue, alpha).
pub(crate) fn palette_swatches(
    swatches: &[crate::controller::PaletteSwatchView],
) -> Vec<ui::PaletteSwatch> {
    swatches
        .iter()
        .map(|s| {
            let [r, g, b, a] = s.colour;
            ui::PaletteSwatch {
                color: slint::Color::from_argb_u8(a, r, g, b),
                tip: s.tip.as_str().into(),
            }
        })
        .collect()
}

/// The row's colour label as the windows take it: -1 for none, else the position in
/// [`ItemLabel::ALL`], with the label's name (`name` words it in the language selected now).
pub(crate) fn label_fields(
    label: Option<ItemLabel>,
    name: &dyn Fn(ItemLabel) -> String,
) -> (i32, SharedString) {
    label
        .and_then(|l| {
            ItemLabel::ALL
                .iter()
                .position(|x| *x == l)
                .map(|i| (to_i32(i), SharedString::from(name(l))))
        })
        .unwrap_or((-1, SharedString::new()))
}

/// The item editor's label index: -1 for none, else the position in [`ItemLabel::ALL`].
pub(crate) fn label_index(label: Option<ItemLabel>) -> i32 {
    label
        .and_then(|l| ItemLabel::ALL.iter().position(|x| *x == l))
        .map_or(-1, to_i32)
}

/// The label an index stands for (`None` for -1 or anything out of range).
pub(crate) fn label_of(index: i32) -> Option<ItemLabel> {
    usize::try_from(index)
        .ok()
        .and_then(|i| ItemLabel::ALL.get(i).copied())
}

/// The text shown instead of a sensitive item's preview in the Panel, the Picker and the fill
/// form: twelve dots, no trailing characters, because these open over the app being shared
/// (DESIGN.md §4, shared-look spec decision 2).
pub const MASKED_PREVIEW: &str = "••••••••••••";

/// The longest tooltip a row shows (characters of text, before the ellipsis).
pub const ROW_TIP_MAX_CHARS: usize = 600;

/// The tooltip of a row: its title, then its text (cut at [`ROW_TIP_MAX_CHARS`] with an ellipsis); a picture or
/// files show their name; empty for a sensitive item, whose text is never shown (owner, blind test 2 H7/L5).
pub(crate) fn row_tip(kind: ItemKind, sensitive: bool, title: &str, preview: &str) -> String {
    if sensitive {
        return String::new();
    }
    let title = title.trim();
    // Only blank lines around the text go: the first line's indent is part of code.
    let first = preview
        .split_inclusive('\n')
        .scan(0, |at, line| {
            let start = *at;
            *at += line.len();
            Some((start, line))
        })
        .find(|(_, line)| !line.trim().is_empty())
        .map_or(preview.len(), |(start, _)| start);
    let body = preview[first..].trim_end();
    let whole = if matches!(kind, ItemKind::Image | ItemKind::File) || body.trim().is_empty() {
        title.to_owned()
    } else if title.is_empty() || body.lines().next().map(str::trim) == Some(title) {
        // An untitled item's title is the first line of its text: say it once.
        body.to_owned()
    } else {
        format!("{title}\n{body}")
    };
    let mut chars = whole.char_indices().skip(ROW_TIP_MAX_CHARS);
    match chars.next() {
        Some((cut, _)) => format!("{}\u{2026}", &whole[..cut]),
        None => whole,
    }
}

/// One [`Row`] as the window's `PanelRow`.
#[must_use]
pub fn panel_row(row: &Row, dark: bool, label_name: &dyn Fn(ItemLabel) -> String) -> ui::PanelRow {
    let (list_name, list_color) = row.list.as_ref().map_or_else(
        || (SharedString::new(), slint::Color::default()),
        |label| {
            let name = if label.board.is_empty() {
                label.name.clone()
            } else {
                format!("{} · {}", label.board, label.name)
            };
            (name.as_str().into(), list_color(label.accent, dark))
        },
    );
    let (mark_before, mark_text) = row.title_mark.as_ref().map_or_else(
        || (SharedString::new(), SharedString::new()),
        |(before, found)| (before.as_str().into(), found.as_str().into()),
    );
    // The windowed first line replaces the preview only for a marked row; a sensitive row never has one.
    let marked = row.preview_mark.as_ref().filter(|_| !row.sensitive);
    let (label, label_name) = label_fields(row.label, label_name);
    let (swatch, has_swatch) =
        crate::colour_words::swatch_of_kind(row.kind, &row.preview, row.sensitive);
    ui::PanelRow {
        kind: item_kind(row),
        title: row.title.as_str().into(),
        mark_before,
        mark_text,
        // Never rely on the store keeping a sensitive preview empty.
        preview: if row.sensitive {
            SharedString::new()
        } else if let Some((before, found, after)) = marked {
            format!("{before}{found}{after}").into()
        } else if let Some(words) = &row.subtitle {
            words.as_str().into()
        } else {
            row.preview.as_str().into()
        },
        preview_before: marked
            .map_or_else(SharedString::new, |(before, ..)| before.as_str().into()),
        preview_match: marked.map_or_else(SharedString::new, |(_, found, _)| found.as_str().into()),
        swatch,
        has_swatch,
        tag_hit: row
            .tag_hit
            .as_deref()
            .filter(|_| !row.sensitive)
            .unwrap_or_default()
            .into(),
        masked_preview: if row.sensitive {
            MASKED_PREVIEW.into()
        } else {
            SharedString::new()
        },
        tip: if row.header.is_some() {
            SharedString::new()
        } else {
            row_tip(row.kind, row.sensitive, &row.title, &row.preview).into()
        },
        list_name,
        list_color,
        label,
        label_name,
        tags: row.tags.join(", ").into(),
        image: slint::Image::default(),
        stack_position: 0,
        marked: row.marked,
        deleted_pending: row.deleted_pending,
        formatted: row.formatted && !row.sensitive,
        ghosts_before: 0,
        is_header: row.header.is_some(),
        group_count: row.header.as_ref().map_or(0, |h| to_i32(h.count)),
        group_collapsed: row.header.as_ref().is_some_and(|h| h.collapsed),
        group_colour: crate::main_binding::accent_index(row.header.as_ref().and_then(|h| h.colour)),
        depth: i32::try_from(row.depth).unwrap_or(i32::MAX),
        set_position: 0,
        set_size: 0,
    }
}

fn item_kind(row: &Row) -> ui::ItemKind {
    item_kind_of(row.kind, row.sensitive)
}

/// The card kind of a Recent entry: text, a picture or files.
pub(crate) fn recent_kind(kind: snipdeck_store::RecentKind) -> ui::ItemKind {
    match kind {
        snipdeck_store::RecentKind::Text => ui::ItemKind::Text,
        snipdeck_store::RecentKind::Image => ui::ItemKind::Image,
        snipdeck_store::RecentKind::Files => ui::ItemKind::File,
    }
}

thread_local! {
    /// The image made for each Recent entry's thumbnail, by entry id (a thumbnail never changes
    /// once captured, and [`forget_recent_thumbs`] empties this with the library): a Recent change builds an image only for an entry not seen before.
    static THUMBS: RefCell<HashMap<i64, slint::Image>> = RefCell::new(HashMap::new());
    /// How many images [`recent_thumb`] has built (for tests).
    static THUMBS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The most thumbnails kept: the inbox holds fewer entries than this, so only a long session
/// of copies reaches it, and the cache then starts over.
const THUMBS_KEPT: usize = 512;

/// A thumbnail's pixels as an image; empty when there are none. For the views that cache the
/// pixels themselves (the Main list and the detail pane), as opposed to [`recent_thumb`].
pub(crate) fn thumb_image(thumb: Option<&snipdeck_store::RecentThumb>) -> slint::Image {
    thumb.map_or_else(slint::Image::default, |t| {
        slint::Image::from_rgba8(
            slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                &t.rgba, t.width, t.height,
            ),
        )
    })
}

/// A Recent picture's thumbnail as an image; empty when it has none. Built once per entry `id`.
pub(crate) fn recent_thumb(id: i64, thumb: Option<&snipdeck_store::RecentThumb>) -> slint::Image {
    let Some(t) = thumb else {
        return slint::Image::default();
    };
    THUMBS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(image) = cache.get(&id) {
            return image.clone();
        }
        if cache.len() >= THUMBS_KEPT {
            cache.clear();
        }
        THUMBS_BUILT.with(|n| n.set(n.get() + 1));
        let image = slint::Image::from_rgba8(
            slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                &t.rgba, t.width, t.height,
            ),
        );
        cache.insert(id, image.clone());
        image
    })
}

/// Drops the images [`recent_thumb`] kept: another library numbers its entries from 1 again.
pub(crate) fn forget_recent_thumbs() {
    THUMBS.with(|cache| cache.borrow_mut().clear());
}

/// Thumbnail images built so far on this thread (for tests).
#[cfg(test)]
pub(crate) fn thumbs_built() -> usize {
    THUMBS_BUILT.with(std::cell::Cell::get)
}

/// The item menu row whose second level `choose` is: what its rows are names it.
fn choose_menu_parent(choose: &crate::controller::ChooseMenu) -> Option<ItemMenuEntry> {
    use crate::controller::ChooseLabel;
    match &choose.entries.first()?.label {
        ChooseLabel::List(_) | ChooseLabel::Order { .. } => Some(ItemMenuEntry::MoveTo),
        ChooseLabel::Colour(_) => Some(ItemMenuEntry::Colour),
        ChooseLabel::Transform(_) | ChooseLabel::ColourFormat(..) => Some(ItemMenuEntry::PasteAs),
        ChooseLabel::Tag(_) | ChooseLabel::NewTag => Some(ItemMenuEntry::Tags),
        ChooseLabel::PaletteCopy(_)
        | ChooseLabel::PaletteFile(_)
        | ChooseLabel::PaletteGrid
        | ChooseLabel::PaletteShades
        | ChooseLabel::PaletteColour(_) => Some(ItemMenuEntry::Palette),
    }
}

/// The window's kind for an item: a sensitive item is its own kind whatever it holds.
pub(crate) fn item_kind_of(kind: ItemKind, sensitive: bool) -> ui::ItemKind {
    if sensitive {
        return ui::ItemKind::Sensitive;
    }
    match kind {
        ItemKind::Text => ui::ItemKind::Text,
        ItemKind::Template => ui::ItemKind::Template,
        ItemKind::Code => ui::ItemKind::Code,
        ItemKind::Link => ui::ItemKind::Link,
        ItemKind::Image => ui::ItemKind::Image,
        ItemKind::File => ui::ItemKind::File,
    }
}

/// What an in-window drag carries: the item or the list being dragged, by id, so a row that
/// moves while the drag is in flight cannot change what is dropped. It rides as user data, so
/// it never reaches another app as text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Payload {
    Item(snipdeck_core::ItemId),
    List(snipdeck_core::ListId),
    /// A group's header, dragged in the Main window.
    Group(snipdeck_core::GroupId),
}

/// What the drag payloads of a window depend on besides their row number. A window keeps a card's
/// payload until something it was made from changes; without this a card whose row number stays the
/// same after a move, a fold or a sort would drag the item that was there before.
pub(crate) struct PayloadEpoch(VecModel<u32>);

impl Default for PayloadEpoch {
    fn default() -> Self {
        Self(VecModel::from(vec![0]))
    }
}

impl PayloadEpoch {
    /// Ties the payload being made to the rows shown now.
    pub(crate) fn track(&self) {
        self.0.model_tracker().track_row_data_changes(0);
    }

    /// The window shows other rows (or may): every payload is made again when it is next needed.
    pub(crate) fn changed(&self) {
        self.0.set_row_data(0, 0);
    }
}

impl Payload {
    pub(crate) fn into_transfer(self) -> slint::DataTransfer {
        let mut data = slint::DataTransfer::default();
        data.set_user_data(Rc::new(self));
        data
    }

    pub(crate) fn of(data: &slint::DataTransfer) -> Option<Self> {
        data.user_data()?.downcast_ref::<Self>().copied()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_panel_menu_shows_the_settings_shortcut() {
        // Blind test 1, L10: Ctrl+, works in the Panel; its menu row now says so.
        assert_eq!(
            wording::app_menu_shortcut(crate::controller::AppMenuEntry::Settings),
            "Ctrl+,"
        );
    }

    #[test]
    fn the_strip_edge_is_the_docked_edge_or_follows_the_orientation() {
        use crate::settings::DockEdge;
        assert_eq!(strip_edge(Some(DockEdge::Left), true), 1);
        assert_eq!(strip_edge(Some(DockEdge::Right), true), 2);
        assert_eq!(strip_edge(Some(DockEdge::Top), false), 3);
        assert_eq!(strip_edge(Some(DockEdge::Bottom), false), 4);
        assert_eq!(strip_edge(None, true), 2);
        assert_eq!(strip_edge(None, false), 4);
    }

    #[test]
    fn a_second_level_item_menu_is_named_after_the_row_that_opened_it() {
        use crate::controller::{ChooseEntry, ChooseLabel, ChooseMenu, ItemMenuEntry};
        let menu = |label| ChooseMenu {
            entries: vec![ChooseEntry {
                label,
                checked: false,
            }],
        };
        assert_eq!(
            super::choose_menu_parent(&menu(ChooseLabel::List("Work".into()))),
            Some(ItemMenuEntry::MoveTo)
        );
        assert_eq!(
            super::choose_menu_parent(&menu(ChooseLabel::Colour(None))),
            Some(ItemMenuEntry::Colour)
        );
        assert_eq!(
            super::choose_menu_parent(&menu(ChooseLabel::Tag("work".into()))),
            Some(ItemMenuEntry::Tags)
        );
        assert_eq!(
            super::choose_menu_parent(&ChooseMenu { entries: vec![] }),
            None
        );
    }

    #[test]
    fn a_paste_chain_redraws_once_when_it_ends_not_on_every_tick() {
        use std::{cell::Cell, rc::Rc};
        super::REDRAW.with(|r| r.borrow_mut().clear());
        let drawn = Rc::new(Cell::new(0_u32));
        let redraw: Rc<dyn Fn()> = {
            let drawn = Rc::clone(&drawn);
            Rc::new(move || drawn.set(drawn.get() + 1))
        };
        super::register_redraw(&redraw);
        // The restore window of a paste: 50 ticks of 10 ms that go on, then the one that ends.
        for _ in 0..50 {
            super::redraw_after_tick(true);
        }
        assert_eq!(drawn.get(), 0, "no redraw while the chain goes on");
        super::redraw_after_tick(false);
        assert_eq!(drawn.get(), 1, "one redraw when it ends");
        super::REDRAW.with(|r| r.borrow_mut().clear());
    }

    #[test]
    fn a_toast_tick_runs_the_toast_redraw_or_else_the_full_one() {
        use std::{cell::Cell, rc::Rc};
        super::REDRAW.with(|r| r.borrow_mut().clear());
        super::TOAST_REDRAW.with(|r| r.borrow_mut().clear());
        let count = |c: &Rc<Cell<u32>>| {
            let c = Rc::clone(c);
            let f: Rc<dyn Fn()> = Rc::new(move || c.set(c.get() + 1));
            f
        };
        let (full_a, toast_a, full_b) = (
            Rc::new(Cell::new(0_u32)),
            Rc::new(Cell::new(0_u32)),
            Rc::new(Cell::new(0_u32)),
        );
        // Window A has a toast-only redraw; window B (Help, say) has only the full one.
        let (redraw_a, toast_only_a, redraw_b) = (count(&full_a), count(&toast_a), count(&full_b));
        super::register_redraw(&redraw_a);
        super::register_redraw(&redraw_b);
        super::register_toast_redraw(&redraw_a, &toast_only_a);
        super::redraw_toast();
        assert_eq!(
            (full_a.get(), toast_a.get(), full_b.get()),
            (0, 1, 1),
            "A draws its toast only; B, with no toast-only redraw, is redrawn whole"
        );
        drop(toast_only_a);
        super::redraw_toast();
        assert_eq!(
            full_a.get(),
            1,
            "a gone toast-only redraw falls back to the full one"
        );
        super::REDRAW.with(|r| r.borrow_mut().clear());
        super::TOAST_REDRAW.with(|r| r.borrow_mut().clear());
    }

    #[test]
    fn a_recent_thumbnail_is_built_once_per_entry() {
        let thumb = snipdeck_store::RecentThumb {
            width: 2,
            height: 2,
            rgba: vec![255; 16],
        };
        let before = super::thumbs_built();
        for _ in 0..50 {
            let _ = super::recent_thumb(9_001, Some(&thumb));
        }
        let _ = super::recent_thumb(9_002, Some(&thumb));
        let _ = super::recent_thumb(9_003, None);
        assert_eq!(super::thumbs_built() - before, 2, "one image per entry id");
    }

    #[test]
    fn refreshed_model_adds_and_deletes_rows_in_place() {
        fn ints(m: &ModelRc<i32>) -> Vec<i32> {
            (0..m.row_count()).filter_map(|i| m.row_data(i)).collect()
        }
        let current = ModelRc::new(VecModel::from(vec![1, 2, 3, 4]));
        let same = current.clone();
        for rows in [
            vec![1, 2, 3, 4],
            vec![1, 2, 9, 3, 4],
            vec![0, 1, 2, 9, 3, 4],
            vec![0, 1, 2, 9, 3, 4, 7],
            vec![1, 2, 3, 4],
            vec![2, 3],
            vec![5, 6, 7, 8],
            vec![],
            vec![1],
        ] {
            assert!(
                refreshed_model(&current, rows.clone()).is_none(),
                "{rows:?}"
            );
            assert_eq!(ints(&same), rows);
        }
        // A model that is not a VecModel is replaced.
        let other: ModelRc<i32> = ModelRc::default();
        assert!(refreshed_model(&other, vec![1]).is_some());
    }

    /// Audit G26: one add or delete in a 10 000-row list touches one row, not all of them, and
    /// the list stays the same model (so its scroll position survives).
    #[test]
    fn one_add_or_delete_in_ten_thousand_rows_is_cheap_and_in_place() {
        let rows: Vec<i32> = (0..10_000).collect();
        let current = ModelRc::new(VecModel::from(rows.clone()));
        let start = std::time::Instant::now();
        let mut added = rows.clone();
        added.insert(5_000, -1);
        assert!(refreshed_model(&current, added.clone()).is_none());
        assert_eq!(current.row_count(), 10_001);
        assert!(refreshed_model(&current, rows.clone()).is_none());
        assert_eq!(current.row_count(), 10_000);
        assert_eq!(current.row_data(5_000), Some(5_000));
        // Generous bound for a loaded CI machine: the work is two linear scans, a few ms.
        assert!(
            start.elapsed() < std::time::Duration::from_secs(2),
            "{:?}",
            start.elapsed()
        );
    }

    #[test]
    fn swatch_follows_a_colour_literal_and_never_a_secret() {
        let (c, on) = swatch_fields("#3a7bd5", false);
        assert!(on);
        assert_eq!(c, slint::Color::from_argb_u8(255, 0x3a, 0x7b, 0xd5));
        assert!(!swatch_fields("#3a7bd5", true).1);
        assert!(!swatch_fields("red", false).1);
        assert!(!swatch_fields("see #3a7bd5 here", false).1);
    }

    use super::*;
    use crate::panel::ListLabel;

    #[test]
    fn palette_swatches_are_the_colours_in_order_and_none_for_none() {
        assert_eq!(palette_swatches(&[]).len(), 0);
        let view = |colour: [u8; 4], tip: &str| crate::controller::PaletteSwatchView {
            colour,
            tip: tip.to_owned(),
        };
        let s = palette_swatches(&[
            view([255, 0, 0, 255], "red  #ff0000"),
            view([1, 2, 3, 128], "x"),
        ]);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].tip, "red  #ff0000");
        assert_eq!(s[0].color, slint::Color::from_argb_u8(255, 255, 0, 0));
        assert_eq!(s[1].color, slint::Color::from_argb_u8(128, 1, 2, 3));
    }
    use slint::Model;
    use snipdeck_core::{ItemId, ListAccent};

    fn row(kind: ItemKind, sensitive: bool, preview: &str) -> Row {
        Row {
            id: ItemId::generate(),
            number: 1,
            kind,
            sensitive,
            title: "Title".into(),
            preview: preview.into(),
            list: None,
            title_mark: None,
            preview_mark: None,
            subtitle: None,
            tag_hit: None,
            pinned: false,
            tags: Vec::new(),
            label: None,
            marked: false,
            deleted_pending: false,
            formatted: false,
            header: None,
            depth: 0,
        }
    }

    #[test]
    fn a_rows_tags_reach_the_window_as_one_comma_joined_string() {
        let mut r = row(ItemKind::Text, false, "p");
        assert_eq!(panel_row(&r, false, &|_| String::new()).tags.as_str(), "");
        r.tags = vec!["billing".into(), "sql".into()];
        assert_eq!(
            panel_row(&r, false, &|_| String::new()).tags.as_str(),
            "billing, sql"
        );
    }

    #[test]
    fn a_sensitive_row_is_masked_and_never_carries_a_preview_kind() {
        let mapped = panel_row(&row(ItemKind::Text, true, "hunter2"), false, &|_| {
            String::new()
        });
        assert_eq!(mapped.kind, ui::ItemKind::Sensitive);
        assert_eq!(mapped.masked_preview.as_str(), MASKED_PREVIEW);
        assert_eq!(mapped.preview.as_str(), "");
    }

    #[test]
    fn a_row_tip_carries_the_title_then_the_full_text() {
        let mapped = panel_row(
            &row(ItemKind::Text, false, "Dear Sam,\nThanks."),
            false,
            &|_| String::new(),
        );
        assert_eq!(mapped.tip.as_str(), "Title\nDear Sam,\nThanks.");
        // No title of its own: the first line is the title, so it is said once.
        let mut untitled = row(ItemKind::Text, false, "rest of it");
        untitled.title = "First line".into();
        assert_eq!(
            panel_row(&untitled, false, &|_| String::new()).tip.as_str(),
            "First line\nrest of it"
        );
        // A title with nothing under it, and a picture or files: the name.
        let mut bare = row(ItemKind::Image, false, "");
        bare.title = "Screenshot.png".into();
        assert_eq!(
            panel_row(&bare, false, &|_| String::new()).tip.as_str(),
            "Screenshot.png"
        );
    }

    /// Low #10: the first line of a code snippet keeps its indent in the tooltip.
    #[test]
    fn a_row_tip_keeps_the_indent_of_the_first_line_of_code() {
        let code = "    if x {\n        y();\n    }\n";
        assert_eq!(
            row_tip(ItemKind::Text, false, "", code),
            "    if x {\n        y();\n    }"
        );
        assert_eq!(
            row_tip(ItemKind::Text, false, "Snippet", code),
            "Snippet\n    if x {\n        y();\n    }"
        );
        assert_eq!(
            row_tip(ItemKind::Text, false, "", "\n\n  a\nb\n\n"),
            "  a\nb"
        );
        assert_eq!(
            row_tip(
                ItemKind::Text,
                false,
                "$ cargo build",
                "\r\n   \r\n  $ cargo build\r\n"
            ),
            "  $ cargo build"
        );
    }

    #[test]
    fn a_row_tip_never_carries_a_sensitive_text_or_its_title_and_is_cut_when_long() {
        let sensitive = panel_row(&row(ItemKind::Text, true, "hunter2"), false, &|_| {
            String::new()
        });
        assert_eq!(sensitive.tip.as_str(), "");
        let long = "x".repeat(2000);
        let tip = row_tip(ItemKind::Text, false, "T", &long);
        assert_eq!(tip.chars().count(), ROW_TIP_MAX_CHARS + 1);
        assert!(tip.ends_with('\u{2026}'));
        // A group header is not an item.
        assert_eq!(row_tip(ItemKind::Text, false, "", ""), "");
    }

    #[test]
    fn a_group_header_carries_its_colour_and_every_row_its_nesting_depth() {
        use crate::panel::GroupHeader;
        let header = |colour, depth| {
            let mut r = row(ItemKind::Text, false, "");
            r.depth = depth;
            r.header = Some(GroupHeader {
                group: snipdeck_core::GroupId::generate(),
                name: "Replies".into(),
                count: 1,
                collapsed: false,
                colour,
                depth,
            });
            r
        };
        let none = |r: &Row| panel_row(r, false, &|_| String::new());
        let teal = none(&header(Some(ListAccent::Teal), 1));
        assert_eq!((teal.group_colour, teal.depth), (1, 1));
        assert_eq!(none(&header(None, 0)).group_colour, -1);
        let mut member = row(ItemKind::Text, false, "x");
        member.depth = 2;
        let member = none(&member);
        assert_eq!((member.group_colour, member.depth), (-1, 2));
        assert_eq!(none(&row(ItemKind::Text, false, "x")).depth, 0);
    }

    #[test]
    fn a_sensitive_row_never_carries_a_preview_mark_or_a_tag_hit() {
        let mut sensitive = row(ItemKind::Text, true, "hunter2");
        sensitive.preview_mark = Some((String::new(), "hunter".into(), "2".into()));
        sensitive.tag_hit = Some("login".into());
        let mapped = panel_row(&sensitive, false, &|_| String::new());
        assert_eq!(
            (
                mapped.preview.as_str(),
                mapped.preview_before.as_str(),
                mapped.preview_match.as_str(),
                mapped.tag_hit.as_str()
            ),
            ("", "", "", "")
        );
        let mut plain = row(ItemKind::Text, false, "say hello now");
        plain.preview_mark = Some(("say ".into(), "hello".into(), " now".into()));
        let mapped = panel_row(&plain, false, &|_| String::new());
        assert_eq!(
            (
                mapped.preview.as_str(),
                mapped.preview_before.as_str(),
                mapped.preview_match.as_str()
            ),
            ("say hello now", "say ", "hello")
        );
    }

    #[test]
    fn kinds_map_one_to_one() {
        for (core, expected) in [
            (ItemKind::Text, ui::ItemKind::Text),
            (ItemKind::Template, ui::ItemKind::Template),
            (ItemKind::Code, ui::ItemKind::Code),
            (ItemKind::Link, ui::ItemKind::Link),
            (ItemKind::Image, ui::ItemKind::Image),
            (ItemKind::File, ui::ItemKind::File),
        ] {
            assert_eq!(
                panel_row(&row(core, false, "x"), false, &|_| String::new()).kind,
                expected
            );
        }
    }

    #[test]
    fn a_mixed_view_row_carries_its_list_name_and_colour() {
        let mut r = row(ItemKind::Text, false, "x");
        r.list = Some(ListLabel {
            board: String::new(),
            name: "Links".into(),
            accent: Some(ListAccent::Violet),
        });
        let mapped = panel_row(&r, false, &|_| String::new());
        assert_eq!(mapped.list_name, "Links");
        assert_eq!(
            mapped.list_color,
            list_color(Some(ListAccent::Violet), false)
        );
        assert_eq!(
            panel_row(&row(ItemKind::Text, false, "x"), false, &|_| String::new()).list_name,
            ""
        );
    }

    #[test]
    fn indexes_never_wrap() {
        assert_eq!(index(3), 3);
        assert_eq!(index(-1), usize::MAX);
        assert_eq!(to_i32(5), 5);
    }

    #[test]
    fn models_keep_their_order() {
        let m = model([1, 2, 3].into_iter());
        assert_eq!(m.row_count(), 3);
        assert_eq!(m.row_data(2), Some(3));
    }
}
