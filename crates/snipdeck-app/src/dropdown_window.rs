//! Spike (`claude/spike-dropdown`): a `SelectField`'s list in its own borderless top-level
//! window, so it may pass the edge of the window that opened it.
//!
//! Slint 1.18.1 draws every `PopupWindow` inside its parent window: the winit backend never
//! makes a child window adapter (`create_child_window_adapter` is the default `None`), so a
//! `PopupWindow` is always clipped to its window. This module puts the list in a
//! [`ui::DropdownWindow`] instead, through the same [`Shell`] the Picker and the toast use: placed
//! at the trigger's screen rectangle (under it, over it when there is more room above), given the
//! keyboard, and closed on Esc, Tab, a choice, or the window losing the focus (a click outside).
//!
//! The field and the host talk through the per-window `DropdownBridge` global: the field asks
//! with a token, the host answers with that token and the chosen index (-1 for none).

use std::{cell::RefCell, rc::Rc};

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
    /// The window that opened the list (Settings, Main: ordinary windows the user typed in).
    Parent,
    /// The app the user was in (the Panel, which never keeps the keyboard).
    Target,
}

/// Tells the field holding `token` that its list closed, with the chosen index or -1.
type Answer = Rc<dyn Fn(i32, i32)>;

struct Opened {
    token: i32,
    answer: Answer,
    /// Gives the keyboard back as the list closes.
    restore: Rc<dyn Fn()>,
}

/// One window's drop-down host: at most one list is open at a time.
pub struct DetachedDropdown {
    host: Rc<dyn PopupHost>,
    shell: Rc<Shell<ui::DropdownWindow>>,
    opened: RefCell<Option<Opened>>,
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
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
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
    let (top, bottom) = (i64::from(trigger.y), i64::from(trigger.y) + i64::from(trigger.h));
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

impl DetachedDropdown {
    /// A host that shows its lists through `host`.
    #[must_use]
    pub fn new(host: Rc<dyn PopupHost>) -> Rc<Self> {
        let shell = Shell::new(Rc::clone(&host), true);
        Rc::new(Self {
            host,
            shell,
            opened: RefCell::new(None),
        })
    }

    /// Serves the `DropdownBridge` of `parent`: its fields with `may-detach` open their lists here.
    pub fn bind<P>(self: &Rc<Self>, parent: &P, restore: Restore)
    where
        P: ComponentHandle + 'static,
        for<'a> ui::DropdownBridge<'a>: slint::Global<'a, P>,
    {
        let bridge = parent.global::<ui::DropdownBridge<'_>>();
        bridge.set_detached(true);
        let me = Rc::downgrade(self);
        let weak = parent.as_weak();
        bridge.on_open(move |token, label, options, current, x, y, w, h| {
            let (Some(me), Some(parent)) = (me.upgrade(), weak.upgrade()) else {
                return;
            };
            let client = client_origin(parent.window());
            let trigger =
                trigger_screen_rect(client, parent.window().scale_factor(), (x, y, w, h));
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
            let restore: Rc<dyn Fn()> = Rc::new(move || match restore {
                Restore::Target => host.release(),
                Restore::Parent => {
                    if let Some(parent) = back.upgrade() {
                        let _ = host.activate(parent.window());
                    }
                }
            });
            me.open(token, &label, &options, current, trigger, w, answer, restore);
        });
        let me = Rc::downgrade(self);
        bridge.on_close(move |token| {
            if let Some(me) = me.upgrade() {
                me.close_token(token);
            }
        });
    }

    /// Shows the list for the field holding `token` under `trigger` (screen, physical), `width`
    /// logical pixels wide. A list that was open for another field is closed first.
    #[allow(clippy::too_many_arguments, reason = "the bridge's open callback, unpacked")]
    pub fn open(
        self: &Rc<Self>,
        token: i32,
        label: &str,
        options: &ModelRc<SharedString>,
        current: i32,
        trigger: Rect,
        width: f32,
        answer: Answer,
        restore: Rc<dyn Fn()>,
    ) {
        if let Some(old) = self.opened.borrow_mut().take() {
            (old.answer)(old.token, -1);
        }
        let Ok((window, made)) = self.shell.ensure(ui::DropdownWindow::new) else {
            crate::trace!("cannot make the drop-down window");
            answer(token, -1);
            return;
        };
        if made {
            self.wire(&window);
        }
        let count = i32::try_from(options.row_count()).unwrap_or(i32::MAX);
        window.set_label(label.into());
        window.set_options(options.clone());
        window.set_current(current);
        window.set_hl(current.clamp(0, (count - 1).max(0)));
        let logical = (width, window.get_content_height());
        let frame = self
            .host
            .monitor_at(trigger.x, trigger.y)
            .map(|monitor| {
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
        *self.opened.borrow_mut() = Some(Opened {
            token,
            answer,
            restore,
        });
        if let Err(e) = self.shell.show(&window, frame, logical) {
            crate::trace!("cannot show the drop-down: {e}");
            self.finish(-1);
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
            self.finish(-1);
        }
    }

    /// Closes the open list (the parent hid or moved), choosing nothing.
    pub fn dismiss(&self) {
        self.finish(-1);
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

    /// The list's window, once one has been shown.
    #[must_use]
    pub fn window(&self) -> Option<ui::DropdownWindow> {
        self.shell.window()
    }

    /// Hides the list and answers its field with `index` (-1: nothing chosen).
    fn finish(&self, index: i32) {
        let Some(opened) = self.opened.borrow_mut().take() else {
            return;
        };
        self.shell.hide();
        (opened.restore)();
        (opened.answer)(opened.token, index);
    }

    fn wire(self: &Rc<Self>, window: &ui::DropdownWindow) {
        let me = Rc::downgrade(self);
        window.on_chosen(move |i| {
            if let Some(me) = me.upgrade() {
                me.finish(i);
            }
        });
        let me = Rc::downgrade(self);
        window.on_dismissed(move || {
            if let Some(me) = me.upgrade() {
                me.finish(-1);
            }
        });
        // A click outside takes the focus from the list (it was given the keyboard): close it. The
        // window has one hook, so this one also does the repaint work `Shell::ensure` installed.
        use slint::winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent};
        let me = Rc::downgrade(self);
        let mut watch = crate::repaint::Watch::new();
        window
            .window()
            .on_winit_window_event(move |slint_window, event| {
                crate::repaint::follow(&mut watch, slint_window, event);
                if matches!(event, WindowEvent::Focused(false))
                    && let Some(me) = me.upgrade()
                {
                    // Not from inside the event handler: hiding the window there re-enters winit.
                    slint::Timer::single_shot(std::time::Duration::ZERO, move || me.finish(-1));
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
