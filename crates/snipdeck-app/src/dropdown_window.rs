//! A `SelectField`'s list in its own borderless top-level window, so it may pass the edge of the
//! window that opened it.
//!
//! Slint 1.18.1 draws every `PopupWindow` inside its parent window: the winit backend never makes
//! a child window adapter (`create_child_window_adapter` is the default `None`), so a `PopupWindow`
//! is always clipped to its window. On Windows every window with `SelectField`s is served by a
//! [`DetachedDropdown`] instead, which puts the list in a [`ui::DropdownWindow`] through the same
//! `Shell` the Picker and the toast use: placed at the trigger's screen rectangle (under it,
//! over it when there is more room above), given the keyboard, scrolled when it is taller than the
//! room, and closed on Esc, Tab, a choice, the window losing the focus, or anything that moves
//! the field away from it (the parent hiding, moving, scrolling, or a click elsewhere in it).
//!
//! The field and the host talk through the per-window `DropdownBridge` global: the field asks
//! with a token, the host answers with that token and the chosen index (-1 for none).

use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    rc::{Rc, Weak},
    time::Duration,
};

use slint::{ComponentHandle, Model, ModelRc, SharedString};
use snipdeck_ui as ui;

use crate::{
    frame::Rect,
    placement::{GAP, PopupHost},
    popup_window::Shell,
};

/// What gets the keyboard back when the list closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restore {
    /// The window that opened the list (Settings, the editors: ordinary windows the user typed in).
    Parent,
    /// The app the user was in (the Panel, which never keeps the keyboard), unless the Panel held
    /// the keyboard for its search box when the list opened: then the Panel takes it back.
    Target,
}

/// How often an open list checks that its parent window is still where it was.
const WATCH_EVERY: Duration = Duration::from_millis(100);

/// Tells the field holding `token` that its list closed, with the chosen index or -1.
type Answer = Rc<dyn Fn(i32, i32)>;

struct Opened {
    token: i32,
    answer: Answer,
    /// Gives the keyboard back as the list closes.
    restore: Rc<dyn Fn()>,
    /// The trigger in the parent's client coordinates, physical pixels `(x, y, w, h)`: a press
    /// inside it is the field's own click, which closes the list itself.
    trigger: (f64, f64, f64, f64),
    /// The parent's events (so the list can close when it moves, scrolls or is clicked).
    watched: Option<slint::winit_030::winit::window::WindowId>,
    /// Closes the list when the parent has hidden or moved.
    _poll: slint::Timer,
}

/// Lets answers to the fields reach them one to a turn of the event loop. A field acts on the
/// bridge's last answer when its change handler runs, so two answers set in one turn would lose
/// the first: the old field would stay open with a stale token.
#[derive(Default)]
struct Turn {
    /// Nothing was said yet in this turn.
    fresh: Cell<bool>,
    waiting: RefCell<VecDeque<Box<dyn FnOnce()>>>,
}

impl Turn {
    fn new() -> Rc<Self> {
        Rc::new(Self {
            fresh: Cell::new(true),
            waiting: RefCell::default(),
        })
    }

    /// Says `what` now if nothing else was said this turn, else on a later turn.
    fn say(self: &Rc<Self>, what: Box<dyn FnOnce()>) {
        if self.fresh.replace(false) {
            what();
            self.next_turn();
        } else {
            self.waiting.borrow_mut().push_back(what);
        }
    }

    fn next_turn(self: &Rc<Self>) {
        let me = Rc::clone(self);
        slint::Timer::single_shot(Duration::ZERO, move || {
            let next = me.waiting.borrow_mut().pop_front();
            if let Some(next) = next {
                next();
                me.next_turn();
            } else {
                me.fresh.set(true);
            }
        });
    }
}

/// What the parent does when Tab leaves a list (`true`: backwards).
type Advance = Rc<dyn Fn(bool)>;

/// One window's drop-down host: at most one list is open at a time.
pub struct DetachedDropdown {
    turn: Rc<Turn>,
    /// What Tab in the list does once it has closed: the parent moves its focus on (`true`: back).
    advance: RefCell<Option<Advance>>,
    host: Rc<dyn PopupHost>,
    shell: Rc<Shell<ui::DropdownWindow>>,
    opened: RefCell<Option<Opened>>,
    /// The trigger whose list a click outside has just closed: the click that did it may still
    /// toggle that field open, which is not wanted. Cleared a moment later.
    just_closed: Cell<Option<(f64, f64, f64, f64)>>,
}

impl std::fmt::Debug for DetachedDropdown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DetachedDropdown").finish_non_exhaustive()
    }
}

/// The trigger's screen rectangle, physical pixels: the parent window's client origin plus the
/// trigger's logical rectangle `(x, y, w, h)` (window coordinates) times the window's scale.
#[must_use]
pub fn trigger_screen_rect(client: (i32, i32), scale: f32, logical: (f32, f32, f32, f32)) -> Rect {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "screen coordinates are far inside i32 and lengths are clamped to zero"
    )]
    let px = |v: f32| (f64::from(v) * f64::from(scale)).round() as i64;
    let len = |v: f32| u32::try_from(px(v.max(0.0))).unwrap_or(0);
    let at = |o: i32, v: f32| i32::try_from(i64::from(o) + px(v)).unwrap_or(o);
    Rect {
        x: at(client.0, logical.0),
        y: at(client.1, logical.1),
        w: len(logical.2),
        h: len(logical.3),
    }
}

/// The frame of a list of `size` (physical) for `trigger`, inside `area`: under the trigger, `gap`
/// below it, unless it does not fit there and there is more room above, where it goes `gap` above
/// it. Its height is cut to the room on its side (it then clips, as the in-window list does); its
/// left edge is the trigger's, moved to stay inside the area.
#[must_use]
pub fn place_dropdown(size: (u32, u32), trigger: Rect, area: Rect, gap: u32) -> Rect {
    let w = size.0.min(area.w);
    let gap = i64::from(gap);
    let (top, bottom) = (
        i64::from(trigger.y),
        i64::from(trigger.y) + i64::from(trigger.h),
    );
    let (area_top, area_bottom) = (i64::from(area.y), i64::from(area.y) + i64::from(area.h));
    let below = (area_bottom - (bottom + gap)).max(0);
    let above = (top - gap - area_top).max(0);
    let want = i64::from(size.1);
    let (y, h) = if want <= below || below >= above {
        (bottom + gap, want.min(below))
    } else {
        let h = want.min(above);
        (top - gap - h, h)
    };
    let left = i64::from(area.x);
    let right = left + i64::from(area.w) - i64::from(w);
    let x = i64::from(trigger.x).clamp(left, right.max(left));
    Rect {
        x: i32::try_from(x).unwrap_or(area.x),
        y: i32::try_from(y).unwrap_or(area.y),
        w,
        h: u32::try_from(h).unwrap_or(0),
    }
}

/// What a field asked for: its list, and what the host needs to place and watch it.
struct Request {
    token: i32,
    label: SharedString,
    options: ModelRc<SharedString>,
    current: i32,
    /// The trigger on screen, physical pixels.
    trigger: Rect,
    /// The trigger's width, logical.
    width: f32,
    /// The trigger in the parent's client coordinates, physical pixels `(x, y, w, h)`.
    trigger_local: (f64, f64, f64, f64),
    /// The parent's client origin on screen, `None` while it is hidden.
    origin: Rc<dyn Fn() -> Option<(i32, i32)>>,
    look: Look,
    /// Registers an observer of the parent's winit events.
    observe:
        Rc<dyn Fn(crate::repaint::Observer) -> Option<slint::winit_030::winit::window::WindowId>>,
}

/// The parent's look, copied to the list's window (a global is per window): dark or light, high
/// contrast, the accent, the text size and the CJK font.
#[allow(
    clippy::struct_excessive_bools,
    reason = "a copy of the parent's look flags, each set on its own global"
)]
struct Look {
    dark: bool,
    high_contrast: bool,
    reduced_motion: bool,
    accent_custom: bool,
    accent_light: ui::AccentSteps,
    accent_dark: ui::AccentSteps,
    text_scale: f32,
    hc: [slint::Color; 5],
    cjk_family: SharedString,
}

impl Look {
    fn of<P>(parent: &P) -> Self
    where
        P: ComponentHandle,
        for<'a> ui::SystemLook<'a>: slint::Global<'a, P>,
        for<'a> ui::Palette<'a>: slint::Global<'a, P>,
        for<'a> ui::Fonts<'a>: slint::Global<'a, P>,
    {
        let look = parent.global::<ui::SystemLook<'_>>();
        Self {
            dark: parent.global::<ui::Palette<'_>>().get_dark(),
            high_contrast: look.get_high_contrast(),
            reduced_motion: look.get_reduced_motion(),
            accent_custom: look.get_accent_custom(),
            accent_light: look.get_accent_light(),
            accent_dark: look.get_accent_dark(),
            text_scale: look.get_text_scale(),
            hc: [
                look.get_hc_window(),
                look.get_hc_window_text(),
                look.get_hc_highlight(),
                look.get_hc_highlight_text(),
                look.get_hc_gray_text(),
            ],
            cjk_family: parent.global::<ui::Fonts<'_>>().get_cjk_family(),
        }
    }

    fn apply(&self, window: &ui::DropdownWindow) {
        window.set_dark(self.dark);
        let look = window.global::<ui::SystemLook<'_>>();
        look.set_high_contrast(self.high_contrast);
        look.set_reduced_motion(self.reduced_motion);
        look.set_accent_custom(self.accent_custom);
        look.set_accent_light(self.accent_light.clone());
        look.set_accent_dark(self.accent_dark.clone());
        look.set_text_scale(self.text_scale);
        look.set_hc_window(self.hc[0]);
        look.set_hc_window_text(self.hc[1]);
        look.set_hc_highlight(self.hc[2]);
        look.set_hc_highlight_text(self.hc[3]);
        look.set_hc_gray_text(self.hc[4]);
        window
            .global::<ui::Fonts<'_>>()
            .set_cjk_family(self.cjk_family.clone());
        // `dark` is set on the window, which sets the palette in its `init` and on a change.
        window.global::<ui::Palette<'_>>().set_dark(self.dark);
    }
}

/// Whether a press at `cursor` (the parent's client coordinates) is outside `trigger`.
#[must_use]
pub fn press_is_outside(trigger: (f64, f64, f64, f64), cursor: (f64, f64)) -> bool {
    let (x, y, w, h) = trigger;
    !(cursor.0 >= x && cursor.0 < x + w && cursor.1 >= y && cursor.1 < y + h)
}

/// Whether a window event of the parent takes the field away from an open list.
pub fn moves_the_field(event: &slint::winit_030::winit::event::WindowEvent) -> bool {
    use slint::winit_030::winit::event::WindowEvent;
    matches!(
        event,
        WindowEvent::Moved(_)
            | WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. }
            | WindowEvent::CloseRequested
            | WindowEvent::Destroyed
            | WindowEvent::Occluded(true)
            // The user came back to the parent (Alt+Tab, a click on its title bar).
            | WindowEvent::Focused(true)
            | WindowEvent::MouseWheel { .. }
    )
}

thread_local! {
    /// The machine's popup host, for the windows that have no host of their own.
    static SHARED_HOST: RefCell<Option<Rc<dyn PopupHost>>> = const { RefCell::new(None) };
}

/// The things still alive out of those it was told about, without keeping any of them alive.
struct Living<T>(Vec<Weak<T>>);

impl<T> Living<T> {
    const fn new() -> Self {
        Self(Vec::new())
    }

    fn add(&mut self, one: &Rc<T>) {
        self.0.retain(|w| w.strong_count() > 0);
        self.0.push(Rc::downgrade(one));
    }

    fn all(&self) -> Vec<Rc<T>> {
        self.0.iter().filter_map(Weak::upgrade).collect()
    }
}

thread_local! {
    /// Every window's drop-down host, for [`dismiss_all_soon`].
    static HOSTS: RefCell<Living<DetachedDropdown>> = const { RefCell::new(Living::new()) };
}

thread_local! {
    /// A list handed the foreground back to the Target a moment ago ([`note_handed_back`]).
    static HANDED_BACK: Cell<bool> = const { Cell::new(false) };
}

/// How long after a list hands the foreground back the system's word of it can still arrive.
const HAND_BACK_GRACE: Duration = Duration::from_millis(400);

/// A list closed and gave the foreground back to the Target: for [`HAND_BACK_GRACE`], a window
/// of another app coming to the front is that, not the user leaving.
fn note_handed_back() {
    HANDED_BACK.set(true);
    slint::Timer::single_shot(HAND_BACK_GRACE, || HANDED_BACK.set(false));
}

/// Closes every open list, choosing nothing, on the next turn of the event loop: the user went
/// to another app (Alt+Tab, a click on the taskbar). A list that has the keyboard closes when it
/// loses it; one Windows refused the keyboard has no focus to lose, and this is what closes it.
/// Later, not now: this is called from the system's foreground hook, which can run inside a
/// window's own event handler.
pub fn dismiss_all_soon() {
    // A list that closed just now gave the foreground back to the Target, and this is Windows
    // saying so, late: the list opened since (Tab went on to the next field) stays.
    if HANDED_BACK.get() {
        return;
    }
    slint::Timer::single_shot(Duration::ZERO, || {
        // Collected first: closing a list runs its parent's code, which may make a host.
        let hosts = HOSTS.with(|h| h.borrow().all());
        for host in hosts {
            host.dismiss();
        }
    });
}

/// Remembers the machine's popup host, for [`serve_regular`].
pub fn set_shared_host(host: Rc<dyn PopupHost>) {
    SHARED_HOST.with(|h| *h.borrow_mut() = Some(host));
}

/// Serves the drop-down fields of an ordinary window (Settings, an editor, a manager) with a host
/// of its own, which lives as long as the window. On Windows only, and only once
/// [`set_shared_host`] has run; the keyboard goes back to the window when a list closes.
pub fn serve_regular<P>(parent: &P)
where
    P: ComponentHandle + 'static,
    for<'a> ui::DropdownBridge<'a>: slint::Global<'a, P>,
    for<'a> ui::SystemLook<'a>: slint::Global<'a, P>,
    for<'a> ui::Palette<'a>: slint::Global<'a, P>,
    for<'a> ui::Fonts<'a>: slint::Global<'a, P>,
{
    let host = SHARED_HOST.with(|h| h.borrow().clone());
    if let Some(host) = host {
        DetachedDropdown::new(host).bind_on_windows(parent, Restore::Parent, |_| false);
    }
}

impl DetachedDropdown {
    /// A host that shows its lists through `host`.
    #[must_use]
    pub fn new(host: Rc<dyn PopupHost>) -> Rc<Self> {
        let shell = Shell::new(Rc::clone(&host), true);
        let me = Rc::new(Self {
            turn: Turn::new(),
            advance: RefCell::new(None),
            host,
            shell,
            opened: RefCell::new(None),
            just_closed: Cell::new(None),
        });
        HOSTS.with(|h| h.borrow_mut().add(&me));
        me
    }

    /// [`bind`](Self::bind), on Windows only: elsewhere (the dev build, the goldens) the fields
    /// keep their in-window list.
    pub fn bind_on_windows<P>(
        self: &Rc<Self>,
        parent: &P,
        restore: Restore,
        keyboard_held: fn(&P) -> bool,
    ) where
        P: ComponentHandle + 'static,
        for<'a> ui::DropdownBridge<'a>: slint::Global<'a, P>,
        for<'a> ui::SystemLook<'a>: slint::Global<'a, P>,
        for<'a> ui::Palette<'a>: slint::Global<'a, P>,
        for<'a> ui::Fonts<'a>: slint::Global<'a, P>,
    {
        if cfg!(windows) {
            self.bind(parent, restore, keyboard_held);
        }
    }

    /// Serves the `DropdownBridge` of `parent`: its fields open their lists here.
    /// `keyboard_held` says whether the parent has the keyboard for a text field as a list opens
    /// (the Panel's search box); with [`Restore::Target`] the parent takes the keyboard back then.
    pub fn bind<P>(self: &Rc<Self>, parent: &P, restore: Restore, keyboard_held: fn(&P) -> bool)
    where
        P: ComponentHandle + 'static,
        for<'a> ui::DropdownBridge<'a>: slint::Global<'a, P>,
        for<'a> ui::SystemLook<'a>: slint::Global<'a, P>,
        for<'a> ui::Palette<'a>: slint::Global<'a, P>,
        for<'a> ui::Fonts<'a>: slint::Global<'a, P>,
    {
        let bridge = parent.global::<ui::DropdownBridge<'_>>();
        bridge.set_detached(true);
        // Tab in the list: the keyboard is back in the field, and the field's window takes the
        // key, so its focus moves to the next control (the in-window list passes Tab on the same way).
        let tab_parent = parent.as_weak();
        self.on_tab(move |back| {
            let tab_parent = tab_parent.clone();
            slint::Timer::single_shot(Duration::ZERO, move || {
                let Some(parent) = tab_parent.upgrade() else {
                    return;
                };
                let text: SharedString = if back {
                    slint::platform::Key::Backtab
                } else {
                    slint::platform::Key::Tab
                }
                .into();
                let window = parent.window();
                // The press moves the focus; the key's own release arrives from the keyboard.
                window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text });
            });
        });
        // Strong: the host lives as long as the window whose global holds this callback (it owns
        // the list's window, not the parent, so there is no cycle).
        let me = Rc::clone(self);
        let weak = parent.as_weak();
        bridge.on_open(move |token, label, options, current, x, y, w, h| {
            let Some(parent) = weak.upgrade() else {
                return;
            };
            let scale = parent.window().scale_factor();
            let client = client_origin(parent.window());
            let trigger = trigger_screen_rect(client, scale, (x, y, w, h));
            let to_field = parent.as_weak();
            let answer: Answer = Rc::new(move |token, index| {
                if let Some(parent) = to_field.upgrade() {
                    let bridge = parent.global::<ui::DropdownBridge<'_>>();
                    bridge.set_answer_token(token);
                    bridge.set_answer_index(index);
                    bridge.set_answer_serial(bridge.get_answer_serial().wrapping_add(1));
                }
            });
            let host = Rc::clone(&me.host);
            let back = parent.as_weak();
            let held = keyboard_held(&parent);
            let restore: Rc<dyn Fn()> = Rc::new(move || match restore {
                Restore::Target if held => {
                    if let Some(parent) = back.upgrade() {
                        let _ = host.activate(parent.window());
                    }
                }
                Restore::Target => host.release(),
                Restore::Parent => {
                    if let Some(parent) = back.upgrade() {
                        crate::native_window::activate_regular(&parent);
                    }
                }
            });
            let probe = parent.as_weak();
            let origin: Rc<dyn Fn() -> Option<(i32, i32)>> = Rc::new(move || {
                let parent = probe.upgrade()?;
                parent
                    .window()
                    .is_visible()
                    .then(|| client_origin(parent.window()))
            });
            let look = Look::of(&parent);
            let observing = parent.as_weak();
            let local = |v: f32| f64::from(v) * f64::from(scale);
            let request = Request {
                token,
                label,
                options,
                current,
                trigger,
                width: w,
                trigger_local: (local(x), local(y), local(w), local(h)),
                origin,
                look,
                observe: Rc::new(move |observer| {
                    let parent = observing.upgrade()?;
                    crate::repaint::observe(parent.window(), observer)
                }),
            };
            me.open(request, answer, restore);
        });
        let me = Rc::clone(self);
        bridge.on_close(move |token| me.close_token(token));
    }

    /// Shows the list asked for in `request`. A list that was open for another field is closed
    /// first (its field is told).
    fn open(self: &Rc<Self>, request: Request, answer: Answer, restore: Rc<dyn Fn()>) {
        let Request {
            token,
            label,
            options,
            current,
            trigger,
            width,
            trigger_local,
            origin,
            look,
            observe,
        } = request;
        if self.just_closed.get() == Some(trigger_local) {
            self.turn.say(Box::new(move || answer(token, -1)));
            return;
        }
        let old = self.opened.borrow_mut().take();
        if let Some(old) = old {
            Self::stop_watching(&old);
            let told = Rc::clone(&old.answer);
            let stale = old.token;
            self.turn.say(Box::new(move || told(stale, -1)));
        }
        let Ok((window, made)) = self.shell.ensure(ui::DropdownWindow::new) else {
            crate::trace!("cannot make the drop-down window");
            self.turn.say(Box::new(move || answer(token, -1)));
            return;
        };
        if made {
            self.wire(&window);
        }
        // The look first: the list's height depends on the text size.
        look.apply(&window);
        let count = i32::try_from(options.row_count()).unwrap_or(i32::MAX);
        window.set_label(label);
        window.set_options(options);
        window.set_current(current);
        let start = current.clamp(0, (count - 1).max(0));
        window.set_hl(start);
        let logical = (width, window.get_content_height());
        let frame = self.host.monitor_at(trigger.x, trigger.y).map(|monitor| {
            let scale = if monitor.scale.is_finite() && monitor.scale > 0.0 {
                monitor.scale
            } else {
                1.0
            };
            let px = |v: f32| {
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a window length is far below u32::MAX and never negative"
                )]
                let p = (f64::from(v.max(0.0)) * f64::from(scale)).ceil() as u32;
                p
            };
            let size = (trigger.w.max(px(logical.0)), px(logical.1));
            place_dropdown(size, trigger, monitor.work_area, px(GAP))
        });
        let at_open = origin();
        let poll = slint::Timer::default();
        let me = Rc::downgrade(self);
        let probe = Rc::clone(&origin);
        poll.start(slint::TimerMode::Repeated, WATCH_EVERY, move || {
            // The parent hid (the Panel's auto-hide, a close) or moved: the field is not where the
            // list was put.
            if probe() != at_open
                && let Some(me) = me.upgrade()
            {
                me.dismiss_later(token);
            }
        });
        let watched = observe(self.parent_observer(token));
        *self.opened.borrow_mut() = Some(Opened {
            token,
            answer,
            restore,
            trigger: trigger_local,
            watched,
            _poll: poll,
        });
        if let Err(e) = self.shell.show(&window, frame, logical) {
            crate::trace!("cannot show the drop-down: {e}");
            let shown = self.opened.borrow_mut().take();
            if let Some(opened) = shown {
                Self::stop_watching(&opened);
                self.shell.release();
                let (answer, token) = (opened.answer, opened.token);
                self.turn.say(Box::new(move || answer(token, -1)));
            }
            return;
        }
        window.invoke_start_at(start);
    }

    /// What the parent's event hook (see [`crate::repaint::observe`]) tells the open list: close on
    /// what takes the field away from it, and on a click anywhere in the parent but on the field.
    fn parent_observer(self: &Rc<Self>, token: i32) -> crate::repaint::Observer {
        use slint::winit_030::winit::event::{ElementState, WindowEvent};
        let me = Rc::downgrade(self);
        let cursor = Cell::new((0.0, 0.0));
        Rc::new(move |event: &WindowEvent| match event {
            WindowEvent::CursorMoved { position, .. } => cursor.set((position.x, position.y)),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            } => {
                if let Some(me) = me.upgrade() {
                    me.parent_pressed(cursor.get());
                }
            }
            event if moves_the_field(event) => {
                if let Some(me) = me.upgrade() {
                    me.dismiss_later(token);
                }
            }
            _ => {}
        })
    }

    /// Sets what happens after a Tab in the list closed it: `f(back)`.
    pub fn on_tab(&self, f: impl Fn(bool) + 'static) {
        *self.advance.borrow_mut() = Some(Rc::new(f));
    }

    fn stop_watching(opened: &Opened) {
        if let Some(id) = opened.watched {
            crate::repaint::unobserve(id);
        }
    }

    /// The field holding `token` closed its list itself.
    pub fn close_token(&self, token: i32) {
        let ours = self
            .opened
            .borrow()
            .as_ref()
            .is_some_and(|o| o.token == token);
        if ours {
            self.finish(-1, false);
        }
    }

    /// Closes the open list (the parent hid or moved), choosing nothing and leaving the keyboard
    /// where it is.
    pub fn dismiss(&self) {
        self.finish(-1, false);
    }

    /// Closes the list for `token`, if it is still the open one, on the next turn of the event
    /// loop (hiding a window from inside its parent's event handler re-enters winit). A list a
    /// click has opened for another field by then stays.
    fn dismiss_later(self: &Rc<Self>, token: i32) {
        let me = Rc::downgrade(self);
        slint::Timer::single_shot(Duration::ZERO, move || {
            if let Some(me) = me.upgrade() {
                let trigger = me
                    .opened
                    .borrow()
                    .as_ref()
                    .filter(|o| o.token == token)
                    .map(|o| o.trigger);
                if trigger.is_some() {
                    me.just_closed.set(trigger);
                    let later = Rc::downgrade(&me);
                    slint::Timer::single_shot(Duration::from_millis(400), move || {
                        if let Some(me) = later.upgrade() {
                            me.just_closed.set(None);
                        }
                    });
                }
                me.close_token(token);
            }
        });
    }

    /// A press at `cursor` (the parent's client coordinates, physical): anywhere but on the field
    /// closes the list. This is how a click closes it when Windows refused to give the list the
    /// keyboard, so the list never had a focus to lose.
    pub fn parent_pressed(self: &Rc<Self>, cursor: (f64, f64)) {
        let token = self
            .opened
            .borrow()
            .as_ref()
            .filter(|o| press_is_outside(o.trigger, cursor))
            .map(|o| o.token);
        if let Some(token) = token {
            self.dismiss_later(token);
        }
    }

    /// Whether a list is on screen.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.shell.is_open()
    }

    /// Where the list was last put, physical pixels.
    #[must_use]
    pub fn placed(&self) -> Option<Rect> {
        self.shell.frame()
    }

    /// The list's window, while one is shown.
    #[must_use]
    pub fn window(&self) -> Option<ui::DropdownWindow> {
        self.shell.window()
    }

    /// Closes the list and answers its field with `index` (-1: nothing chosen). The keyboard goes
    /// back first, while the list still holds the foreground: hiding it first would leave the
    /// next window to Windows, which may not pick the Target.
    fn finish(&self, index: i32, restore: bool) {
        let taken = self.opened.borrow_mut().take();
        let Some(opened) = taken else {
            return;
        };
        Self::stop_watching(&opened);
        // Only a close from inside the list (a choice, Esc, Tab) gives the keyboard back: a click
        // elsewhere or a switch to another app has already put it where the user wants it.
        if restore {
            note_handed_back();
            (opened.restore)();
        }
        // Let go of the window, so a closed list does not stay in a screen reader's window list.
        self.shell.release();
        (opened.answer)(opened.token, index);
    }

    fn wire(self: &Rc<Self>, window: &ui::DropdownWindow) {
        use slint::winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent};
        let me = Rc::downgrade(self);
        window.on_chosen(move |i| {
            if let Some(me) = me.upgrade() {
                me.finish(i, true);
            }
        });
        let me = Rc::downgrade(self);
        window.on_tabbed(move |back| {
            if let Some(me) = me.upgrade() {
                me.finish(-1, true);
                let advance = me.advance.borrow().clone();
                if let Some(advance) = advance {
                    advance(back);
                }
            }
        });
        let me = Rc::downgrade(self);
        window.on_dismissed(move || {
            if let Some(me) = me.upgrade() {
                me.finish(-1, true);
            }
        });
        // A click outside takes the focus from the list (it was given the keyboard): close it. The
        // window has one hook, so this one also does the repaint work `Shell::ensure` installed.
        let me = Rc::downgrade(self);
        let mut watch = crate::repaint::Watch::new();
        // Losing a focus it never had (the window's first events) is not a click outside.
        let mut had_focus = false;
        window
            .window()
            .on_winit_window_event(move |slint_window, event| {
                crate::repaint::follow(&mut watch, slint_window, event);
                match event {
                    WindowEvent::Focused(true) => had_focus = true,
                    WindowEvent::Focused(false) if had_focus => {
                        if let Some(me) = me.upgrade() {
                            let token = me.opened.borrow().as_ref().map(|o| o.token);
                            if let Some(token) = token {
                                me.dismiss_later(token);
                            }
                        }
                    }
                    _ => {}
                }
                EventResult::Propagate
            });
    }
}

/// The client area's top-left corner on screen, physical pixels (a framed window's
/// `position()` is its outer frame's).
fn client_origin(window: &slint::Window) -> (i32, i32) {
    use slint::winit_030::WinitWindowAccessor;
    window
        .with_winit_window(|w| w.inner_position().ok().map(|p| (p.x, p.y)))
        .flatten()
        .unwrap_or_else(|| {
            let p = window.position();
            (p.x, p.y)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_living_are_those_not_yet_dropped() {
        let mut living = Living::new();
        let (a, b) = (Rc::new(1), Rc::new(2));
        living.add(&a);
        living.add(&b);
        drop(a);
        assert_eq!(living.all(), [Rc::clone(&b)]);
        // The dropped one is forgotten at the next add, so the list does not grow for ever.
        living.add(&b);
        assert_eq!(living.0.len(), 2);
    }

    #[test]
    fn a_list_that_handed_the_foreground_back_is_not_the_user_leaving() {
        i_slint_backend_testing::init_no_event_loop();
        assert!(!HANDED_BACK.get());
        note_handed_back();
        assert!(HANDED_BACK.get());
        i_slint_backend_testing::mock_elapsed_time(HAND_BACK_GRACE - Duration::from_millis(1));
        assert!(HANDED_BACK.get(), "still within the grace");
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(1));
        assert!(
            !HANDED_BACK.get(),
            "after it, a foreign window in front closes the lists"
        );
    }

    #[test]
    fn answers_set_in_one_turn_reach_the_fields_one_to_a_turn() {
        i_slint_backend_testing::init_no_event_loop();
        let said = Rc::new(RefCell::new(Vec::new()));
        let turn = Turn::new();
        for n in 1..=3 {
            let said = Rc::clone(&said);
            turn.say(Box::new(move || said.borrow_mut().push(n)));
        }
        assert_eq!(*said.borrow(), [1], "the first at once");
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(1));
        assert_eq!(*said.borrow(), [1, 2], "the next one turn later");
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(1));
        assert_eq!(*said.borrow(), [1, 2, 3]);
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(1));
        let again = Rc::clone(&said);
        turn.say(Box::new(move || again.borrow_mut().push(4)));
        assert_eq!(*said.borrow(), [1, 2, 3, 4], "a quiet turn says at once");
    }
}
