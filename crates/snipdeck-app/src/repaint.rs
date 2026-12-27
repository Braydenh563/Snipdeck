//! When a window must be drawn again from scratch (O39, render flicker 2026-11-14).
//!
//! Slint's software renderer presents only what changed since its last frame. Windows can throw
//! away or overwrite a window's pixels without the scene changing: Alt+Tab back, restore from
//! minimise, a display or DPI change, a resize (the class has `CS_HREDRAW | CS_VREDRAW`, so
//! Windows erases the whole client area with the class brush), a part dragged back from off
//! screen, a window shown again whose first frame was drawn before it was mapped. The frame that
//! follows then covers only what Slint thinks changed, and the rest stays as Windows left it
//! (`docs/reviews/render-flicker-2026-11-14.md`).
//!
//! The window-event hooks translate each winit event to a [`Signal`] and ask
//! [`Watch::on_signal`] what to do: nothing, ask for a frame, or damage the whole window before
//! the frame that is about to be drawn. The decision is pure so it is tested on every platform.

/// What happened to a window, reduced to what matters for repainting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// The window gained (`true`) or lost (`false`) the focus (Alt+Tab, `WM_ACTIVATE`).
    Focused(bool),
    /// The window became hidden by others or minimised (`true`) or visible again (`false`).
    Occluded(bool),
    /// The inner size changed; a minimised window reports 0 x 0.
    Resized {
        /// Physical width.
        width: u32,
        /// Physical height.
        height: u32,
    },
    /// The display scale changed (DPI change, moved to another display).
    ScaleFactorChanged,
    /// The system light or dark theme changed.
    ThemeChanged,
    /// The app showed the window (`Window::show` on a hidden one, a Panel brought forward from the
    /// Main window). Its first frames may be drawn before Windows has put the window on screen and
    /// are then thrown away, so the first [`SHOWN_FRAMES`] are drawn whole.
    Shown,
    /// A frame is about to be drawn (`RedrawRequested`). `os_update` says whether Windows holds
    /// an area of the window it invalidated itself (`GetUpdateRect`): pixels it dropped or will
    /// erase, which the frame must cover although nothing in the scene changed.
    Redraw {
        /// Windows invalidated part of the window (always `false` off Windows).
        os_update: bool,
    },
    /// Anything else: moves, pointer, keys, close.
    Other,
}

/// How many frames after a show are drawn whole. A show is the one change whose first frame can be
/// lost without any later event repairing it: the Panel opened from the Main window ("Open in
/// Colours") stayed blank, with only the text caret blinking, until a click (owner, 2026-12-08).
pub const SHOWN_FRAMES: u8 = 3;

/// What the hook does for a [`Signal`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Nothing.
    None,
    /// Ask for a frame; it will be drawn whole (the watch owes one).
    Request,
    /// Damage the whole window now: the frame being drawn covers all of it.
    DamageWhole,
    /// Damage the whole window now and ask for the next frame, which is owed too.
    DamageWholeAndRequest,
}

/// Remembers whether the window was minimised (a restore is told from a resize) and whether the
/// next frame must be drawn whole.
#[derive(Clone, Copy, Debug, Default)]
pub struct Watch {
    minimised: bool,
    /// Whole frames still owed.
    owed: u8,
}

impl Watch {
    /// A watch for a window that is not minimised and owes nothing.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            minimised: false,
            owed: 0,
        }
    }

    /// Whether the next frame will be drawn whole.
    #[must_use]
    pub const fn owes_whole_frame(&self) -> bool {
        self.owed > 0
    }

    /// What to do after `signal`.
    ///
    /// A change Windows may have drawn over (the focus gained, visible again, restored, any real
    /// resize, a scale or theme change) owes a whole frame and asks for it. The damage is laid
    /// at the frame itself, not at the event: a `Resized` reaches this hook before Slint knows
    /// the new size, so damage laid then would cover the old size only. A frame is drawn whole
    /// when one is owed or when Windows invalidated part of the window; it pays what is owed.
    /// Losing the focus, being hidden, going minimised and moves change nothing. A show owes
    /// [`SHOWN_FRAMES`] frames, each asking for the next, so the frames that follow the show are
    /// drawn whole whenever Windows maps the window.
    pub fn on_signal(&mut self, signal: Signal) -> Action {
        let owe = match signal {
            Signal::Focused(gained) => gained,
            Signal::Occluded(hidden) => !hidden,
            Signal::Resized { width, height } => {
                let empty = width == 0 || height == 0;
                self.minimised = empty;
                !empty
            }
            Signal::ScaleFactorChanged | Signal::ThemeChanged => true,
            Signal::Shown => {
                self.owed = self.owed.max(SHOWN_FRAMES);
                return Action::Request;
            }
            Signal::Redraw { os_update } => {
                let whole = os_update || self.owed > 0;
                self.owed = self.owed.saturating_sub(1);
                return match (whole, self.owed > 0) {
                    (false, _) => Action::None,
                    (true, false) => Action::DamageWhole,
                    (true, true) => Action::DamageWholeAndRequest,
                };
            }
            Signal::Other => false,
        };
        if owe {
            self.owed = self.owed.max(1);
            Action::Request
        } else {
            Action::None
        }
    }
}

/// The signal for a winit window event; `os_update` is asked only for a redraw.
#[must_use]
pub fn signal_of(
    event: &slint::winit_030::winit::event::WindowEvent,
    os_update: impl FnOnce() -> bool,
) -> Signal {
    use slint::winit_030::winit::event::WindowEvent;
    match event {
        WindowEvent::Focused(gained) => Signal::Focused(*gained),
        WindowEvent::Occluded(hidden) => Signal::Occluded(*hidden),
        WindowEvent::Resized(size) => Signal::Resized {
            width: size.width,
            height: size.height,
        },
        WindowEvent::ScaleFactorChanged { .. } => Signal::ScaleFactorChanged,
        WindowEvent::ThemeChanged(_) => Signal::ThemeChanged,
        WindowEvent::RedrawRequested => Signal::Redraw {
            os_update: os_update(),
        },
        _ => Signal::Other,
    }
}

/// Feeds one winit event of `window` to `watch` and acts on it. Every Snipdeck window's event
/// hook calls this, before Slint handles the event: on `RedrawRequested` the whole-window
/// damage is in place for the frame Slint draws next. It only marks there and asks for no frame
/// (Slint always draws on `RedrawRequested`; asking again would draw one more, empty frame).
pub fn follow(
    watch: &mut Watch,
    window: &slint::Window,
    event: &slint::winit_030::winit::event::WindowEvent,
) {
    // A show the app made since the last event is told first, so the frame this event brings is
    // already owed.
    if take_shown(window) {
        watch.on_signal(Signal::Shown);
    }
    let signal = signal_of(event, || os_update(window));
    if matches!(signal, Signal::Redraw { .. }) {
        keep_frame_from_erase(window);
    }
    match watch.on_signal(signal) {
        Action::None => {}
        Action::Request => window.request_redraw(),
        Action::DamageWhole => snipdeck_ui::damage::mark_whole(window),
        Action::DamageWholeAndRequest => {
            snipdeck_ui::damage::mark_whole(window);
            window.request_redraw();
        }
    }
    tell_observer(window, event);
}

/// Called with each winit event of a window that has an observer.
pub type Observer = std::rc::Rc<dyn Fn(&slint::winit_030::winit::event::WindowEvent)>;

thread_local! {
    /// Windows the app has shown and whose hook has not heard of it yet.
    static SHOWN: std::cell::RefCell<Vec<slint::winit_030::winit::window::WindowId>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static OBSERVERS: std::cell::RefCell<Vec<(slint::winit_030::winit::window::WindowId, Observer)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn winit_id(window: &slint::Window) -> Option<slint::winit_030::winit::window::WindowId> {
    use slint::winit_030::WinitWindowAccessor;
    window.with_winit_window(slint::winit_030::winit::window::Window::id)
}

/// Tells `window`'s hook that the app has just shown it: the hook owes the next [`SHOWN_FRAMES`]
/// frames drawn whole (see [`Signal::Shown`]) and asks for the first. A window that has no native
/// window yet (its first show) is covered by the resize and focus events its creation brings.
pub fn owe_after_show(window: &slint::Window) {
    if let Some(id) = winit_id(window) {
        SHOWN.with(|s| {
            let mut s = s.borrow_mut();
            if !s.contains(&id) {
                s.push(id);
            }
        });
    }
    window.request_redraw();
}

fn take_shown(window: &slint::Window) -> bool {
    let Some(id) = winit_id(window) else {
        return false;
    };
    SHOWN.with(|s| {
        let mut s = s.borrow_mut();
        let before = s.len();
        s.retain(|i| *i != id);
        s.len() != before
    })
}

/// Lets `observer` see every event of `window` that [`follow`] sees (a window has one winit hook,
/// so a second reader cannot install its own): the open drop-down list watches the window under
/// it. One observer per window; a second replaces the first. `None` when the window has no native
/// window (the test backend), and nothing is registered.
pub fn observe(
    window: &slint::Window,
    observer: Observer,
) -> Option<slint::winit_030::winit::window::WindowId> {
    let id = winit_id(window)?;
    OBSERVERS.with(|o| {
        let mut o = o.borrow_mut();
        o.retain(|(i, _)| *i != id);
        o.push((id, observer));
    });
    Some(id)
}

/// Stops the observer registered for `id`.
pub fn unobserve(id: slint::winit_030::winit::window::WindowId) {
    OBSERVERS.with(|o| o.borrow_mut().retain(|(i, _)| *i != id));
}

fn tell_observer(window: &slint::Window, event: &slint::winit_030::winit::event::WindowEvent) {
    if OBSERVERS.with(|o| o.borrow().is_empty()) {
        return;
    }
    let Some(id) = winit_id(window) else {
        return;
    };
    // Cloned out first: the observer may register or remove observers.
    let found = OBSERVERS.with(|o| {
        o.borrow()
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, f)| std::rc::Rc::clone(f))
    });
    if let Some(observer) = found {
        observer(event);
    }
}

/// A key that goes down while nothing has the keyboard gives it back first (`give_back`). A key that acts on the
/// focused control then goes no further: the user aimed it at what is gone.
pub fn keep_for_key(
    window: &slint::Window,
    event: &slint::winit_030::winit::event::WindowEvent,
    give_back: impl FnOnce(),
) -> slint::winit_030::EventResult {
    use slint::winit_030::{EventResult, winit::event::WindowEvent};
    match event {
        WindowEvent::KeyboardInput { event, .. } if event.state.is_pressed() => {
            keep_for_pressed(window, &event.logical_key, give_back)
        }
        _ => EventResult::Propagate,
    }
}

/// [`keep_for_key`] for a key that goes down, by its name.
pub fn keep_for_pressed(
    window: &slint::Window,
    key: &slint::winit_030::winit::keyboard::Key,
    give_back: impl FnOnce(),
) -> slint::winit_030::EventResult {
    use slint::winit_030::EventResult;
    snipdeck_ui::layout::reveal_focus(window);
    if snipdeck_ui::layout::keep_keyboard(window, give_back) && acts_on_the_focus(key) {
        return EventResult::PreventDefault;
    }
    EventResult::Propagate
}

fn acts_on_the_focus(key: &slint::winit_030::winit::keyboard::Key) -> bool {
    use slint::winit_030::winit::keyboard::{Key, NamedKey};
    matches!(
        key,
        Key::Named(NamedKey::Delete | NamedKey::Backspace | NamedKey::Enter | NamedKey::Space)
    )
}

#[cfg(test)]
mod key_tests {
    use super::acts_on_the_focus;
    use slint::winit_030::winit::keyboard::{Key, NamedKey};

    #[test]
    fn keys_that_act_on_the_focus_stop_when_it_was_lost() {
        for key in [
            NamedKey::Delete,
            NamedKey::Backspace,
            NamedKey::Enter,
            NamedKey::Space,
        ] {
            assert!(acts_on_the_focus(&Key::Named(key)), "{key:?}");
        }
        assert!(!acts_on_the_focus(&Key::Named(NamedKey::Escape)));
        assert!(!acts_on_the_focus(&Key::Character("f".into())));
    }
}

/// Gives `window` a hook that only [`follow`]s its events: for the popup windows (the Picker, a
/// toast, the suggestion hint), which have no hook of their own. A window has one hook, so a
/// window that has its own calls [`follow`] from it instead.
pub fn watch(window: &slint::Window) {
    watch_keys(window, |_, _| slint::winit_030::EventResult::Propagate);
}

/// [`watch`], and `then` sees every event after it and says whether it goes on (it replaces the hook `watch` set).
pub fn watch_keys(
    window: &slint::Window,
    mut then: impl FnMut(
        &slint::Window,
        &slint::winit_030::winit::event::WindowEvent,
    ) -> slint::winit_030::EventResult
    + 'static,
) {
    use slint::winit_030::WinitWindowAccessor;
    let mut watch = Watch::new();
    window.on_winit_window_event(move |slint_window, event| {
        follow(&mut watch, slint_window, event);
        then(slint_window, event)
    });
}

/// The frame Slint draws for this `RedrawRequested` is presented before `DefWindowProcW` runs the
/// erase Windows may owe: the window's subclass skips that erase, so the class brush never covers
/// the new frame (a dark blink while the Panel is dragged). Installed on the window's first frame.
fn keep_frame_from_erase(window: &slint::Window) {
    #[cfg(windows)]
    if let Some(hwnd) = crate::native_window::handle_of(window) {
        use snipdeck_platform::windows::erase;
        erase::guard_presented_frames(hwnd);
        erase::frame_presented(hwnd);
    }
    #[cfg(not(windows))]
    let _ = window;
}

/// Whether Windows holds an invalid area of `window` that it made itself (read in the middle of
/// `WM_PAINT`, before `BeginPaint` empties it).
fn os_update(window: &slint::Window) -> bool {
    #[cfg(windows)]
    {
        crate::native_window::handle_of(window)
            .is_some_and(snipdeck_platform::windows::update_region::has_update_region)
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn size(width: u32, height: u32) -> Signal {
        Signal::Resized { width, height }
    }

    const PLAIN: Signal = Signal::Redraw { os_update: false };
    const OS: Signal = Signal::Redraw { os_update: true };

    #[test]
    fn gaining_the_focus_owes_a_whole_frame_and_losing_it_does_not() {
        let mut w = Watch::new();
        assert_eq!(w.on_signal(Signal::Focused(false)), Action::None);
        assert_eq!(w.on_signal(PLAIN), Action::None);
        assert_eq!(w.on_signal(Signal::Focused(true)), Action::Request);
        assert_eq!(w.on_signal(PLAIN), Action::DamageWhole);
    }

    #[test]
    fn becoming_visible_again_owes_a_whole_frame_and_being_hidden_does_not() {
        let mut w = Watch::new();
        assert_eq!(w.on_signal(Signal::Occluded(true)), Action::None);
        assert!(!w.owes_whole_frame());
        assert_eq!(w.on_signal(Signal::Occluded(false)), Action::Request);
        assert!(w.owes_whole_frame());
    }

    #[test]
    fn going_minimised_owes_nothing_and_the_restore_owes_a_whole_frame() {
        let mut w = Watch::new();
        assert_eq!(w.on_signal(size(0, 0)), Action::None, "going minimised");
        assert_eq!(w.on_signal(size(1040, 640)), Action::Request, "the restore");
        assert_eq!(w.on_signal(PLAIN), Action::DamageWhole);
    }

    #[test]
    fn every_real_resize_owes_a_whole_frame_at_the_new_size() {
        // A dock, an undock, the dock preview and a fit all resize; Windows erases the whole
        // client area then (CS_HREDRAW | CS_VREDRAW), so the frame after must cover all of it.
        let mut w = Watch::new();
        for (width, height) in [(320, 480), (280, 1040), (6, 480), (320, 481)] {
            assert_eq!(w.on_signal(size(width, height)), Action::Request);
            assert_eq!(w.on_signal(PLAIN), Action::DamageWhole, "{width}x{height}");
        }
    }

    #[test]
    fn a_width_or_height_of_zero_counts_as_minimised() {
        let mut w = Watch::new();
        assert_eq!(w.on_signal(size(0, 600)), Action::None);
        assert_eq!(w.on_signal(size(800, 0)), Action::None);
        assert_eq!(w.on_signal(PLAIN), Action::None);
        assert_eq!(w.on_signal(size(800, 600)), Action::Request);
    }

    #[test]
    fn a_frame_after_windows_invalidated_an_area_is_drawn_whole() {
        // The Panel shown again after the item editor saved: its first frame was drawn before it
        // was mapped, and Windows then asks for the whole window with nothing dirty in Slint.
        let mut w = Watch::new();
        assert_eq!(w.on_signal(OS), Action::DamageWhole);
        assert_eq!(
            w.on_signal(OS),
            Action::DamageWhole,
            "every time it happens"
        );
    }

    #[test]
    fn an_owed_frame_is_paid_once_and_later_frames_stay_partial() {
        let mut w = Watch::new();
        assert_eq!(w.on_signal(Signal::ScaleFactorChanged), Action::Request);
        assert_eq!(w.on_signal(Signal::ThemeChanged), Action::Request);
        assert_eq!(w.on_signal(PLAIN), Action::DamageWhole);
        assert!(!w.owes_whole_frame());
        // Hover and typing redraw only what changed: full frames there would cost every frame.
        for _ in 0..3 {
            assert_eq!(w.on_signal(PLAIN), Action::None);
        }
    }

    #[test]
    fn a_show_owes_the_first_frames_whole_each_asking_for_the_next() {
        // Open in Colours from the Main window: the frame drawn in the show's own turn can be
        // lost, and no focus or resize event follows to repair it (owner, 2026-12-08).
        let mut w = Watch::new();
        assert_eq!(w.on_signal(Signal::Shown), Action::Request);
        assert!(w.owes_whole_frame());
        for _ in 1..SHOWN_FRAMES {
            assert_eq!(w.on_signal(PLAIN), Action::DamageWholeAndRequest);
        }
        assert_eq!(
            w.on_signal(PLAIN),
            Action::DamageWhole,
            "the last owed frame"
        );
        assert!(!w.owes_whole_frame());
        assert_eq!(
            w.on_signal(PLAIN),
            Action::None,
            "then partial frames again"
        );
    }

    #[test]
    fn a_focus_gain_during_a_show_does_not_shorten_what_the_show_owes() {
        let mut w = Watch::new();
        w.on_signal(Signal::Shown);
        assert_eq!(w.on_signal(Signal::Focused(true)), Action::Request);
        let frames = (0..10)
            .filter(|_| w.on_signal(PLAIN) != Action::None)
            .count();
        assert_eq!(frames, usize::from(SHOWN_FRAMES));
    }

    #[test]
    fn an_os_invalidated_frame_also_pays_what_is_owed() {
        let mut w = Watch::new();
        assert_eq!(w.on_signal(size(300, 400)), Action::Request);
        assert_eq!(w.on_signal(OS), Action::DamageWhole);
        assert_eq!(w.on_signal(PLAIN), Action::None);
    }

    #[test]
    fn moves_and_other_events_owe_nothing() {
        let mut w = Watch::new();
        assert_eq!(w.on_signal(Signal::Other), Action::None);
        assert_eq!(w.on_signal(PLAIN), Action::None);
    }

    #[test]
    fn winit_events_map_to_signals() {
        use slint::winit_030::winit::{
            dpi::{PhysicalPosition, PhysicalSize},
            event::WindowEvent,
        };
        let never = || -> bool { panic!("asked only for a redraw") };
        assert_eq!(
            signal_of(&WindowEvent::Focused(true), never),
            Signal::Focused(true)
        );
        assert_eq!(
            signal_of(&WindowEvent::Occluded(true), never),
            Signal::Occluded(true)
        );
        assert_eq!(
            signal_of(&WindowEvent::Resized(PhysicalSize::new(3, 4)), never),
            size(3, 4)
        );
        assert_eq!(
            signal_of(&WindowEvent::Moved(PhysicalPosition::new(5, 6)), never),
            Signal::Other
        );
        assert_eq!(
            signal_of(&WindowEvent::CloseRequested, never),
            Signal::Other
        );
        assert_eq!(signal_of(&WindowEvent::RedrawRequested, || true), OS);
        assert_eq!(signal_of(&WindowEvent::RedrawRequested, || false), PLAIN);
    }
}
