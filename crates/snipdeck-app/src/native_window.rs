//! Native windows: the Panel's handle and bringing it to the front, the monitor a window is
//! on, and keeping a regular window inside the screen.
//!
//! The Panel is created un-activated and never takes the focus (ADR-0003), so Windows does not
//! raise it when `show()` runs again after a hide: it comes back where it was in the stack,
//! behind the app the user has used since. [`raise`] puts it in front without activating it.
//! Off Windows (and under the headless test backend) there is no native handle and both
//! functions do nothing.

use slint::winit_030::{WinitWindowAccessor, winit};
use snipdeck_ui::PanelWindow;

use crate::controller::OwnFocus;
use crate::frame::{self, Monitor, Rect};

/// The Win32 window handle of a winit window; none off Windows or without a handle.
#[cfg(windows)]
fn hwnd_of(window: &winit::window::Window) -> Option<isize> {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

/// The Win32 window handle of `window`, once its native window exists.
#[cfg(windows)]
#[must_use]
pub fn handle_of(window: &slint::Window) -> Option<isize> {
    window.with_winit_window(hwnd_of).flatten()
}

/// The Win32 window handle of `window`: none off Windows.
#[cfg(not(windows))]
#[must_use]
pub fn handle_of(_window: &slint::Window) -> Option<isize> {
    None
}

/// The Win32 window handle of the Panel, once its window exists (none off Windows).
#[must_use]
pub fn handle(window: &PanelWindow) -> Option<isize> {
    use slint::ComponentHandle;
    handle_of(window.window())
}

/// Gives the Panel a taskbar button and Alt+Tab entry (`on`) or takes them away, live. Windows
/// refreshes the taskbar only when the window is hidden and shown again, which the platform call
/// does for a visible Panel without activating it.
#[cfg(windows)]
pub fn set_panel_taskbar(window: &PanelWindow, on: bool) {
    use slint::{ComponentHandle, winit_030::winit::platform::windows::WindowExtWindows};
    window
        .window()
        .with_winit_window(|w| w.set_skip_taskbar(!on));
    if let Some(hwnd) = handle(window) {
        let changed = snipdeck_platform::windows::window_style::set_panel_taskbar(hwnd, on);
        crate::trace!("panel taskbar button {on} on {hwnd:#x}: {changed}");
    }
}

/// The Panel has no taskbar button off Windows: nothing to change.
#[cfg(not(windows))]
pub fn set_panel_taskbar(_window: &PanelWindow, _on: bool) {}

/// Brings the shown Panel in front of the other windows without activating it.
pub fn raise(window: &PanelWindow) {
    use slint::ComponentHandle;
    raise_window(window.window());
}

/// Brings the shown window in front of the other windows without activating it.
#[cfg(windows)]
pub fn raise_window(window: &slint::Window) {
    if let Some(hwnd) = handle_of(window) {
        let raised = snipdeck_platform::windows::window_style::raise_without_activating(hwnd);
        crate::trace!("raise window {hwnd:#x}: {raised}");
    }
}

/// After the Panel stepped down from topmost (a Snipdeck window other than Main took the focus,
/// or the pin went off while another app is in front), puts it back just behind the active
/// window. winit's step-down raises the Panel above every non-topmost window, so without this it
/// would land on top of an editor or Settings a moment after it was activated. Runs
/// a little later, once winit has applied the step-down; does nothing if the Panel is topmost
/// again by then. Windows only, and not verified on Windows yet.
#[cfg(windows)]
pub fn settle_behind_active(window: &PanelWindow) {
    use slint::ComponentHandle;
    let weak = window.as_weak();
    slint::Timer::single_shot(STEP_DOWN_SETTLE, move || {
        let Some(window) = weak.upgrade() else {
            return;
        };
        if window.get_topmost() {
            return;
        }
        if let Some(hwnd) = handle(&window) {
            let placed = snipdeck_platform::windows::window_style::place_behind_foreground(hwnd);
            crate::trace!("panel behind the active window {hwnd:#x}: {placed}");
        }
    });
}

/// Nothing to reorder off Windows.
#[cfg(not(windows))]
pub fn settle_behind_active(_window: &PanelWindow) {}

/// How long winit gets to apply the topmost step-down before the Panel is put behind the active
/// window (longer than a window message round trip, shorter than anything a user notices).
#[cfg(windows)]
const STEP_DOWN_SETTLE: std::time::Duration = std::time::Duration::from_millis(30);

/// The work area of the monitor holding `window`: without the taskbar on Windows, none
/// elsewhere (winit reports only the whole monitor).
#[cfg(windows)]
fn work_area_of(window: &winit::window::Window) -> Option<Rect> {
    let (x, y, w, h) = snipdeck_platform::windows::window_style::work_area_of(hwnd_of(window)?)?;
    Some(Rect { x, y, w, h })
}

#[cfg(not(windows))]
#[allow(
    clippy::unnecessary_wraps,
    reason = "same signature as the Windows version"
)]
fn work_area_of(_window: &winit::window::Window) -> Option<Rect> {
    None
}

thread_local! {
    /// The work area last read per monitor (UI thread).
    static WORK_AREAS: std::cell::RefCell<frame::WorkAreaMemory> =
        std::cell::RefCell::new(frame::WorkAreaMemory::default());
}

/// The monitor `window` is on, with the area a window may use (without the taskbar on
/// Windows; the whole monitor where the host cannot tell).
#[must_use]
pub fn monitor_of(window: &winit::window::Window) -> Option<Monitor> {
    let monitor = window.current_monitor()?;
    let (size, at) = (monitor.size(), monitor.position());
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a display scale such as 1.5 fits an f32"
    )]
    let scale = monitor.scale_factor() as f32;
    let whole = Rect {
        x: at.x,
        y: at.y,
        w: size.width,
        h: size.height,
    };
    let id = Monitor::id_of(&monitor.name().unwrap_or_default(), size.width, size.height);
    // The system sometimes fails to answer. The whole monitor is the wrong stand-in on Windows
    // (a docked Panel would reach under the taskbar): keep the last good work area, and with
    // none yet place nothing. Off Windows nothing can be read, so the whole monitor it is.
    let work_area = WORK_AREAS.with(|memory| {
        memory.borrow_mut().resolve(
            &id,
            work_area_of(window),
            cfg!(not(windows)).then_some(whole),
        )
    })?;
    Some(Monitor::on(
        &monitor.name().unwrap_or_default(),
        whole,
        work_area,
        scale,
    ))
}

/// The monitor the mouse pointer is on, for sizing a window before it exists. Windows only.
#[cfg(windows)]
fn monitor_near_cursor() -> Option<Monitor> {
    let ((x, y, w, h), (mx, my, mw, mh), dpi) =
        snipdeck_platform::windows::window_style::work_area_near_cursor()?;
    #[allow(clippy::cast_precision_loss, reason = "a DPI value is far below 2^24")]
    let scale = dpi as f32 / 96.0;
    let work_area = Rect { x, y, w, h };
    let bounds = Rect {
        x: mx,
        y: my,
        w: mw,
        h: mh,
    };
    Some(Monitor {
        id: Monitor::id_of("cursor", w, h),
        work_area,
        taskbar: frame::taskbar_edge(bounds, work_area),
        scale,
    })
}

#[cfg(not(windows))]
fn monitor_near_cursor() -> Option<Monitor> {
    None
}

/// `wanted` (logical pixels) cut to the work area of the monitor under the pointer, or as it is
/// where the host cannot tell. The size is traced under `SNIPDECK_LOG=1`.
#[must_use]
pub fn fit_logical(wanted: (f32, f32)) -> (f32, f32) {
    let Some(monitor) = monitor_near_cursor() else {
        return wanted;
    };
    let fitted = frame::open_size(wanted, &monitor);
    crate::trace!(
        "open size {wanted:?} -> {fitted:?} in work area {:?} at scale {}",
        monitor.work_area,
        monitor.scale
    );
    fitted
}

/// Gives a regular window that does not exist yet its size, before its first `show()`: `wanted`
/// cut to the screen (see [`fit_logical`]). Setting a size makes Slint keep it instead of
/// applying the preferred size, which on a small or scaled screen is taller than the screen.
/// [`fit_to_screen`] stays as the fallback once the window exists.
pub fn size_before_show(window: &slint::Window, wanted: (f32, f32)) {
    let (w, h) = fit_logical(wanted);
    window.set_size(slint::LogicalSize::new(w, h));
}

/// Sets a regular window's height to `wanted_h` logical pixels, cut to the work area, keeping its
/// width. For a window whose content grows or shrinks (the item editor's More options).
pub fn set_height_fitted(window: &slint::Window, wanted_h: f32) {
    let now = window.size().to_logical(window.scale_factor());
    if let Some((w, h)) = frame::refit_size(
        (now.width, now.height),
        wanted_h,
        monitor_near_cursor().as_ref(),
    ) {
        window.set_size(slint::LogicalSize::new(w, h));
    }
}

/// Keeps a shown regular window (Main, Settings, an editor) inside its monitor's work area:
/// one that opened taller or wider than the screen, or under the taskbar, is cut to the area
/// and moved onto it. Call it right after `show()`; nothing happens without a native window.
pub fn fit_to_screen(window: &slint::Window) {
    let _ = window.with_winit_window(|w| {
        // A maximised window reaches past the work area by its frame; Windows keeps it there.
        if w.is_maximized() {
            return;
        }
        let Some(monitor) = monitor_of(w) else {
            return;
        };
        let Ok(at) = w.outer_position() else {
            return;
        };
        let (outer, inner) = (w.outer_size(), w.inner_size());
        let chrome = (
            outer.width.saturating_sub(inner.width),
            outer.height.saturating_sub(inner.height),
        );
        let now = Rect {
            x: at.x,
            y: at.y,
            w: outer.width,
            h: outer.height,
        };
        let fitted = frame::fit(now, monitor.work_area);
        if fitted == now {
            return;
        }
        crate::trace!(
            "fit window {now:?} -> {fitted:?} in {:?}",
            monitor.work_area
        );
        let _ = w.request_inner_size(winit::dpi::PhysicalSize::new(
            fitted.w.saturating_sub(chrome.0).max(1),
            fitted.h.saturating_sub(chrome.1).max(1),
        ));
        w.set_outer_position(winit::dpi::PhysicalPosition::new(fitted.x, fitted.y));
    });
}

/// [`fit_to_screen`] right after `show()`, and once more a moment later: the window's final
/// size (its minimum, the monitor's scale) is applied by the event loop after the show, so a
/// window that fitted at first can reach past the screen edge a few milliseconds on.
pub fn fit_when_settled<T: slint::ComponentHandle + 'static>(component: &T) {
    fit_to_screen(component.window());
    let weak = component.as_weak();
    slint::Timer::single_shot(FIT_SETTLE, move || {
        if let Some(component) = weak.upgrade() {
            fit_to_screen(component.window());
        }
    });
}

const FIT_SETTLE: std::time::Duration = std::time::Duration::from_millis(120);

// ---- Opening a secondary window near the one it was opened from --------------------------------

/// A window the others open over: the Main window or the Panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// The Main window.
    Main,
    /// The Panel.
    Panel,
}

/// Where a surface is now, if it is shown: its outer frame, and the monitor it is on (none
/// where the host cannot tell).
type SurfaceFn = dyn Fn() -> Option<(Rect, Option<Monitor>)>;

thread_local! {
    static SURFACES: std::cell::RefCell<Vec<(Surface, Box<SurfaceFn>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static OPENER: std::cell::Cell<Option<Surface>> = const { std::cell::Cell::new(None) };
}

/// The frame and monitor of `window` while it is shown (none when hidden or without a native
/// window).
#[must_use]
pub fn shown_frame(window: &slint::Window) -> Option<(Rect, Option<Monitor>)> {
    if !window.is_visible() {
        return None;
    }
    let (at, size) = (window.position(), window.size());
    let monitor = window.with_winit_window(monitor_of).flatten();
    Some((
        Rect {
            x: at.x,
            y: at.y,
            w: size.width,
            h: size.height,
        },
        monitor,
    ))
}

/// Tells [`place_over_owner`] where `surface` is: `frame` reports it while it is shown.
pub fn register_surface(
    surface: Surface,
    frame: impl Fn() -> Option<(Rect, Option<Monitor>)> + 'static,
) {
    SURFACES.with(|all| {
        let mut all = all.borrow_mut();
        all.retain(|(s, _)| *s != surface);
        all.push((surface, Box::new(frame)));
    });
}

/// The surface the user just acted on: a secondary window opens over it.
pub fn note_opener(surface: Surface) {
    OPENER.with(|o| o.set(Some(surface)));
}

/// The surface [`note_opener`] was last told about.
#[must_use]
pub fn last_opener() -> Option<Surface> {
    OPENER.with(std::cell::Cell::get)
}

/// The shown surface to open over: the one acted on last, else the Main window, else the Panel.
fn owner() -> Option<(Rect, Option<Monitor>)> {
    let first = OPENER.with(std::cell::Cell::get);
    let order = [first, Some(Surface::Main), Some(Surface::Panel)];
    SURFACES.with(|all| {
        let all = all.borrow();
        order.into_iter().flatten().find_map(|wanted| {
            all.iter()
                .find(|(s, _)| *s == wanted)
                .and_then(|(_, f)| f())
        })
    })
}

/// Positions (and, if need be, shrinks) a secondary window that is about to be shown: beside
/// the window it was opened from (the Main window or the Panel; see [`frame::place_beside`]),
/// else centred on the monitor under the pointer, and always inside that monitor's work area. Call it right before
/// `show()`, after the size is set: a window that is already up is left where it is. Without a
/// native window (tests, other platforms) nothing happens and [`fit_to_screen`] stays the
/// fallback after the show.
pub fn place_over_owner(window: &slint::Window) {
    if window.is_visible() {
        return;
    }
    let (owner, monitor) = match owner() {
        Some((rect, Some(monitor))) => (rect, monitor),
        Some((rect, None)) => {
            let Some(monitor) = monitor_near_cursor() else {
                return;
            };
            (rect, monitor)
        }
        None => {
            let Some(monitor) = monitor_near_cursor() else {
                return;
            };
            (monitor.work_area, monitor)
        }
    };
    let logical = window.size().to_logical(window.scale_factor());
    let (w, h) = frame::open_size((logical.width, logical.height), &monitor);
    let physical = |logical: f32| {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a window size in pixels is positive and far below u32::MAX"
        )]
        let px = (logical * monitor.scale).round() as u32;
        px
    };
    let inner = (physical(w).max(1), physical(h).max(1));
    // The title bar and frame are outside the size the window is given.
    let outer = (
        inner.0,
        inner.1.saturating_add(physical(frame::WINDOW_CHROME)),
    );
    let at = frame::place_beside(
        owner,
        outer,
        monitor.work_area,
        frame::gap_px(monitor.scale),
    );
    crate::trace!(
        "place window {inner:?} over {owner:?} -> {at:?} in {:?}",
        monitor.work_area
    );
    window.set_size(slint::LogicalSize::new(w, h));
    window.set_position(slint::PhysicalPosition::new(at.x, at.y));
}

// ---- Which Snipdeck window has the focus -----------------------------------------------------------

/// The name the Main window's focus is tracked under (its type name, see `create_window`).
pub const MAIN_WINDOW: &str = "MainWindow";

/// The regular windows that have the focus, each with whether it is the Main window. Focus
/// passes from one window to the next as a loss then a gain (or the other way), so the change
/// is reported only once it has settled ([`ActiveWindows::take_change`]).
#[derive(Debug)]
pub struct ActiveWindows<Id> {
    focused: Vec<(Id, bool)>,
    reported: OwnFocus,
}

impl<Id: PartialEq> ActiveWindows<Id> {
    /// No window active.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            focused: Vec::new(),
            reported: OwnFocus::Elsewhere,
        }
    }

    /// `id` (the Main window when `main`) gained (`focused`) or lost the focus.
    pub fn set(&mut self, id: Id, main: bool, focused: bool) {
        self.focused.retain(|(f, _)| *f != id);
        if focused {
            self.focused.push((id, main));
        }
    }

    /// The new answer to "which Snipdeck window has the focus", when it differs from the one
    /// last handed out. The latest gain wins (only one window has the focus once it settled).
    pub fn take_change(&mut self) -> Option<OwnFocus> {
        let now = match self.focused.last() {
            None => OwnFocus::Elsewhere,
            Some((_, true)) => OwnFocus::Main,
            Some((_, false)) => OwnFocus::Other,
        };
        (now != self.reported).then(|| {
            self.reported = now;
            now
        })
    }
}

impl<Id: PartialEq> Default for ActiveWindows<Id> {
    fn default() -> Self {
        Self::new()
    }
}

/// How long a focus change waits for the next window's gain before it is reported.
const FOCUS_SETTLE: std::time::Duration = std::time::Duration::from_millis(60);

type ActiveFn = dyn Fn(OwnFocus);

thread_local! {
    static FOCUSED: std::cell::RefCell<ActiveWindows<winit::window::WindowId>> =
        const { std::cell::RefCell::new(ActiveWindows::new()) };
    static ON_ACTIVE: std::cell::RefCell<Option<std::rc::Rc<ActiveFn>>> =
        const { std::cell::RefCell::new(None) };
}

thread_local! {
    static ON_MAIN_RAISED: std::cell::RefCell<Option<std::rc::Rc<dyn Fn()>>> =
        const { std::cell::RefCell::new(None) };
}

/// Who hears when the Main window was raised without getting the focus (Windows refused it the
/// foreground): the controller, which puts a shown Panel back over it.
pub fn on_main_raised(report: impl Fn() + 'static) {
    ON_MAIN_RAISED.with(|f| *f.borrow_mut() = Some(std::rc::Rc::new(report)));
}

#[cfg(windows)]
fn report_main_raised() {
    if let Some(report) = ON_MAIN_RAISED.with(|f| f.borrow().clone()) {
        report();
    }
}

/// Whether the window type `C` is the Main window (named by its type, as `create_window` does).
#[cfg(any(windows, test))]
fn is_main<C>() -> bool {
    std::any::type_name::<C>().rsplit("::").next() == Some(MAIN_WINDOW)
}

/// Who hears when the focus moves to the Main window, to another regular Snipdeck window, or
/// leaves them all: the controller, which then restacks the Panel.
pub fn on_own_focus(report: impl Fn(OwnFocus) + 'static) {
    ON_ACTIVE.with(|f| *f.borrow_mut() = Some(std::rc::Rc::new(report)));
}

/// Feeds a winit window event of a regular window to the focus tracking. Every regular window
/// does this; the Main window, which handles its own events, calls it from there.
/// `name` says which window it is in the `SNIPDECK_DIAG` log.
pub fn note_window_event(name: &str, window: &slint::Window, event: &winit::event::WindowEvent) {
    crate::diag::window_event(name, window, event);
    if matches!(event, winit::event::WindowEvent::Resized(_)) {
        paint_before_first_frame(window);
    }
    // The title bar follows Snipdeck's theme: when the window first exists (first size) and each
    // time it is activated (a theme change made in another window shows then).
    if matches!(
        event,
        winit::event::WindowEvent::Resized(_) | winit::event::WindowEvent::Focused(true)
    ) {
        apply_title_theme(window);
    }
    let winit::event::WindowEvent::Focused(focused) = event else {
        return;
    };
    let Some(id) = window.with_winit_window(slint::winit_030::winit::window::Window::id) else {
        return;
    };
    FOCUSED.with(|set| set.borrow_mut().set(id, name == MAIN_WINDOW, *focused));
    report_focus_later();
}

/// `window` is about to be dropped: it no longer has the focus, whether or not a focus-lost
/// event came (see [`crate::closed_window`]).
pub fn forget_focus(window: &slint::Window) {
    let Some(id) = window.with_winit_window(slint::winit_030::winit::window::Window::id) else {
        return;
    };
    FOCUSED.with(|set| set.borrow_mut().set(id, false, false));
    report_focus_later();
}

/// Reports a change in "does a Snipdeck window have the focus" once the next window's gain had
/// time to come.
fn report_focus_later() {
    slint::Timer::single_shot(FOCUS_SETTLE, || {
        let change = FOCUSED.with(|set| set.borrow_mut().take_change());
        let report = ON_ACTIVE.with(|f| f.borrow().clone());
        if let (Some(active), Some(report)) = (change, report) {
            report(active);
        }
    });
}

/// Starts following the focus of a regular window; `name` is for the `SNIPDECK_DIAG` log.
pub fn track_focus(window: &slint::Window, name: &'static str) {
    use slint::winit_030::EventResult;
    // Every child window (About, Edit, Tags, Settings) is drawn whole after Windows dropped or
    // erased its pixels, as the Panel and the Main window are (render flicker 2026-11-14).
    let mut watch = crate::repaint::Watch::new();
    window.on_winit_window_event(move |slint_window, event| {
        note_window_event(name, slint_window, event);
        crate::repaint::follow(&mut watch, slint_window, event);
        EventResult::Propagate
    });
}

/// Puts a Main window that was just shown where the user left it: at `place`, cut and moved
/// inside the work area of the monitor it lands on (a monitor that is gone, or a smaller
/// screen, still gives a window on screen), and maximised again if it was.
pub fn restore_place(window: &slint::Window, place: &crate::settings::WindowPlace) {
    let _ = window.with_winit_window(|w| {
        w.set_outer_position(winit::dpi::PhysicalPosition::new(place.x, place.y));
        let Some(monitor) = monitor_of(w) else {
            return;
        };
        let (outer, inner) = (w.outer_size(), w.inner_size());
        let chrome = (
            outer.width.saturating_sub(inner.width),
            outer.height.saturating_sub(inner.height),
        );
        let fitted = frame::fit(
            Rect {
                x: place.x,
                y: place.y,
                w: place.w,
                h: place.h,
            },
            monitor.work_area,
        );
        let _ = w.request_inner_size(winit::dpi::PhysicalSize::new(
            fitted.w.saturating_sub(chrome.0).max(1),
            fitted.h.saturating_sub(chrome.1).max(1),
        ));
        w.set_outer_position(winit::dpi::PhysicalPosition::new(fitted.x, fitted.y));
        if place.maximized {
            w.set_maximized(true);
        }
    });
}

/// Where a shown Main window is now, for [`Controller::remember_main_window`]: `previous` (the
/// restored place) is kept while it is maximised, and `None` when it is minimised or has no
/// size yet.
///
/// [`Controller::remember_main_window`]: crate::controller::Controller::remember_main_window
#[must_use]
pub fn place_of(
    window: &winit::window::Window,
    previous: Option<crate::settings::WindowPlace>,
) -> Option<crate::settings::WindowPlace> {
    if window.is_minimized() == Some(true) {
        return None;
    }
    if window.is_maximized() {
        return previous.map(|p| crate::settings::WindowPlace {
            maximized: true,
            ..p
        });
    }
    let (at, size) = (window.outer_position().ok()?, window.outer_size());
    (size.width > 0 && size.height > 0).then_some(crate::settings::WindowPlace {
        x: at.x,
        y: at.y,
        w: size.width,
        h: size.height,
        maximized: false,
        later: previous.map(|p| p.later).unwrap_or_default(),
    })
}

/// Brings `window` in front without activating it: nothing off Windows.
#[cfg(not(windows))]
pub fn raise_window(_window: &slint::Window) {}

/// How long to wait between looks for a native window that is not created yet, and how many.
const HANDLE_POLL: std::time::Duration = std::time::Duration::from_millis(10);
const HANDLE_POLLS: u32 = 30;
/// One more try after Windows refused to change the foreground.
const FOREGROUND_RETRY: std::time::Duration = std::time::Duration::from_millis(80);

/// What [`ActivationWait::step`] wants next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "only the Windows path waits for a native window")
)]
enum Activation {
    /// The window is in the foreground, or there is nothing more to try.
    Finished,
    /// Look again after this long.
    Again(std::time::Duration),
}

/// Bringing a just-shown window to the foreground. Slint makes the native window on a later
/// event-loop turn than `show()`, so the first look may find no handle: wait for it, a little.
#[derive(Debug)]
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "only the Windows path waits for a native window")
)]
struct ActivationWait {
    handle_polls: u32,
    refusals_left: u32,
}

#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "only the Windows path waits for a native window")
)]
impl ActivationWait {
    const fn new() -> Self {
        Self {
            handle_polls: HANDLE_POLLS,
            refusals_left: 1,
        }
    }

    /// One look: `handle` is the window's native handle if it exists yet; `activate` asks Windows
    /// for the foreground and says whether it was given.
    fn step(&mut self, handle: Option<isize>, activate: impl FnOnce(isize) -> bool) -> Activation {
        let Some(handle) = handle else {
            return if self.handle_polls == 0 {
                Activation::Finished
            } else {
                self.handle_polls -= 1;
                Activation::Again(HANDLE_POLL)
            };
        };
        if activate(handle) || self.refusals_left == 0 {
            Activation::Finished
        } else {
            self.refusals_left -= 1;
            Activation::Again(FOREGROUND_RETRY)
        }
    }
}

/// Brings an ordinary window (Main, the editors, Help) that was just shown to the foreground and
/// focuses it. Call it in the handler of the click that asked for the window, so Windows still
/// counts the request as input; windows other than the Panel are created activatable, but
/// `show()` alone leaves them behind the app in use. Windows only, and not verified there yet.
#[cfg(windows)]
pub fn activate_regular<C: slint::ComponentHandle + 'static>(window: &C) {
    drive_activation(window.as_weak(), ActivationWait::new());
}

#[cfg(windows)]
fn drive_activation<C: slint::ComponentHandle + 'static>(
    weak: slint::Weak<C>,
    mut wait: ActivationWait,
) {
    let Some(window) = weak.upgrade() else {
        return;
    };
    let outcome = wait.step(handle_of(window.window()), |hwnd| {
        let accepted = snipdeck_platform::windows::window_style::bring_to_foreground(hwnd);
        crate::trace!("foreground for window {hwnd:#x}: {accepted}");
        if !accepted && is_main::<C>() {
            // Windows refused the foreground and only raised Main: no focus event comes, so
            // the Panel is put back over Main here.
            report_main_raised();
        }
        accepted
    });
    if let Activation::Again(after) = outcome {
        slint::Timer::single_shot(after, move || drive_activation(weak, wait));
    }
}

/// Un-minimises the window and asks the OS to focus it (off Windows, through winit).
///
/// A window that was only just shown has no native window until the event loop has run once, so the
/// request waits for it, as on Windows: the Welcome tour opened on the first run was never the active
/// window (blind test 2, M2).
#[cfg(not(windows))]
pub fn activate_regular<C: slint::ComponentHandle + 'static>(window: &C) {
    activate_when_made(window.as_weak(), HANDLE_POLLS);
}

#[cfg(not(windows))]
fn activate_when_made<C: slint::ComponentHandle + 'static>(weak: slint::Weak<C>, polls: u32) {
    let Some(window) = weak.upgrade() else {
        return;
    };
    let asked = window
        .window()
        .with_winit_window(|w| {
            w.set_minimized(false);
            w.focus_window();
        })
        .is_some();
    if !asked && polls > 0 {
        slint::Timer::single_shot(HANDLE_POLL, move || activate_when_made(weak, polls - 1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activation_waits_for_the_native_window_then_asks_once() {
        let mut wait = ActivationWait::new();
        let mut asked = Vec::new();
        let mut look = |wait: &mut ActivationWait, handle: Option<isize>| {
            wait.step(handle, |h| {
                asked.push(h);
                true
            })
        };
        assert_eq!(look(&mut wait, None), Activation::Again(HANDLE_POLL));
        assert_eq!(look(&mut wait, None), Activation::Again(HANDLE_POLL));
        assert_eq!(look(&mut wait, Some(7)), Activation::Finished);
        assert_eq!(asked, [7], "asked once, with the handle that appeared");
    }

    #[test]
    fn activation_gives_up_on_a_window_that_never_appears() {
        let mut wait = ActivationWait::new();
        for _ in 0..HANDLE_POLLS {
            assert_eq!(wait.step(None, |_| true), Activation::Again(HANDLE_POLL));
        }
        assert_eq!(
            wait.step(None, |_| panic!("no window")),
            Activation::Finished
        );
    }

    #[test]
    fn a_refused_foreground_is_retried_once() {
        let mut wait = ActivationWait::new();
        assert_eq!(
            wait.step(Some(3), |_| false),
            Activation::Again(FOREGROUND_RETRY)
        );
        assert_eq!(wait.step(Some(3), |_| false), Activation::Finished);
    }

    #[test]
    fn a_window_gaining_the_focus_is_reported_once() {
        let mut tracker = ActiveWindows::new();
        assert_eq!(tracker.take_change(), None);
        tracker.set(1, false, true);
        assert_eq!(tracker.take_change(), Some(OwnFocus::Other));
        assert_eq!(tracker.take_change(), None);
        tracker.set(1, false, false);
        assert_eq!(tracker.take_change(), Some(OwnFocus::Elsewhere));
    }

    #[test]
    fn focus_passing_between_two_windows_is_no_change() {
        let mut tracker = ActiveWindows::new();
        tracker.set(1, false, true);
        assert_eq!(tracker.take_change(), Some(OwnFocus::Other));
        // Lost, then gained, before anyone asked: the loss never shows.
        tracker.set(1, false, false);
        tracker.set(2, false, true);
        assert_eq!(tracker.take_change(), None);
        tracker.set(2, false, false);
        assert_eq!(tracker.take_change(), Some(OwnFocus::Elsewhere));
    }

    #[test]
    fn the_main_window_is_tracked_under_its_type_name() {
        // `create_window` names a window by its type: a renamed Main would read as "Other".
        let name = std::any::type_name::<snipdeck_ui::MainWindow>();
        assert_eq!(name.rsplit("::").next(), Some(MAIN_WINDOW));
        assert!(is_main::<snipdeck_ui::MainWindow>());
        assert!(!is_main::<snipdeck_ui::SettingsPage>());
    }

    #[test]
    fn focus_passing_between_main_and_an_editor_is_reported() {
        let mut tracker = ActiveWindows::new();
        tracker.set(1, true, true);
        assert_eq!(tracker.take_change(), Some(OwnFocus::Main));
        tracker.set(1, true, false);
        tracker.set(2, false, true);
        assert_eq!(tracker.take_change(), Some(OwnFocus::Other));
        // The editor closes and the focus goes back to Main.
        tracker.set(2, false, false);
        tracker.set(1, true, true);
        assert_eq!(tracker.take_change(), Some(OwnFocus::Main));
    }
}

// ---- The colour before the first frame (O52) ---------------------------------------------------

thread_local! {
    /// The theme's window colour, kept for windows whose native window does not exist yet.
    static ERASE: std::cell::Cell<Option<(u8, u8, u8)>> = const { std::cell::Cell::new(None) };
    /// Whether Snipdeck's own theme is dark, for the title bars of the regular windows.
    static DARK: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// The theme is `rgb` now (the window colour, `Theme.bg-app`): Windows paints every Snipdeck
/// window with it between showing it and its first frame, instead of white. Given to the window
/// class through `window` when its native window exists, else by the next window that reports
/// one ([`paint_before_first_frame`]).
pub fn set_erase_colour(window: &slint::Window, rgb: (u8, u8, u8)) {
    ERASE.with(|c| c.set(Some(rgb)));
    paint_before_first_frame(window);
}

/// The theme is dark (`true`) or light now: the title bars of the regular windows follow it
/// (PLATFORM-19), not the Windows app mode. Kept for windows that appear later, and applied to
/// `window` now. Other windows take it when they are next activated ([`note_window_event`]).
pub fn set_title_theme(window: &slint::Window, dark: bool) {
    DARK.with(|c| c.set(Some(dark)));
    apply_title_theme(window);
}

/// The theme [`set_title_theme`] keeps, if any.
#[must_use]
pub fn title_theme() -> Option<bool> {
    DARK.with(std::cell::Cell::get)
}

/// Gives the kept theme to the title bar of `window`, once its native window exists. Off Windows
/// there is no title bar of ours to colour.
pub fn apply_title_theme(window: &slint::Window) {
    #[cfg(windows)]
    if let (Some(dark), Some(hwnd)) = (title_theme(), handle_of(window)) {
        snipdeck_platform::windows::dwm::set_dark_title_bar(hwnd, dark);
    }
    #[cfg(not(windows))]
    let _ = window;
}

/// A double-click on the sizing border of `window` resets its width to `default_width` logical
/// pixels (Windows only, unverified until the owner runs it; none elsewhere).
pub fn reset_width_on_border_double_click(window: &slint::Window, default_width: u32) {
    #[cfg(windows)]
    if let Some(hwnd) = handle_of(window) {
        snipdeck_platform::windows::edge_reset::install_edge_reset(hwnd, default_width);
    }
    #[cfg(not(windows))]
    let _ = (window, default_width);
}

/// The Panel is the collapsed dock strip (`collapsed`, docked to `edge`: 1 left, 2 right, 3 top,
/// 4 bottom) or open. Collapsed, the window is cut to the rounded tab the strip draws
/// (`strip_region`), so nothing of the opaque window shows behind the tab's round corners, and
/// Windows 11 stops rounding and outlining it; open, the window is whole again with the system's
/// corners and border. Windows only, unverified until the owner runs it.
pub fn set_strip_look(window: &PanelWindow, collapsed: bool, edge: u8) {
    #[cfg(windows)]
    if let Some(hwnd) = handle(window) {
        snipdeck_platform::windows::dwm::set_strip_look(hwnd, collapsed);
        snipdeck_platform::windows::strip_region::set_strip_region(hwnd, collapsed.then_some(edge));
    }
    #[cfg(not(windows))]
    let _ = (window, collapsed, edge);
}

/// The colour [`set_erase_colour`] keeps, if any.
#[must_use]
pub fn erase_colour() -> Option<(u8, u8, u8)> {
    ERASE.with(std::cell::Cell::get)
}

/// Gives the kept theme colour to the window class of `window`, once its native window exists.
/// All Snipdeck windows share one class, so this covers the windows made after it too.
pub fn paint_before_first_frame(window: &slint::Window) {
    #[cfg(windows)]
    if let (Some(rgb), Some(hwnd)) = (erase_colour(), handle_of(window)) {
        snipdeck_platform::windows::erase::set_class_background(hwnd, rgb);
    }
    #[cfg(not(windows))]
    let _ = window;
}
