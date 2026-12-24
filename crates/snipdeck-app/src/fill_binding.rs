//! Binds the controller's template fill form ([`View::fill`](crate::controller::View)) to the
//! Slint `TemplateFillWindow`. Like the Picker's window it is made the first time it is needed,
//! shown without being activated, and placed at the Target's caret; a form opened from the
//! Picker opens where the Picker was.

use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

use slint::{ComponentHandle, Model};
use snipdeck_core::UseMode;
use snipdeck_platform::{
    pipeline::{Clipboard, Keyboard, Timing},
    system_look::HighContrast,
};
use snipdeck_ui as ui;

use crate::{
    accent::Accent,
    binding::{index, model, redraw_all, register_redraw},
    controller::{Controller, FillView, HelpTopic, Library, SideView},
    fill::{Field, FieldKind, FillModel, Missing},
    frame::Rect,
    host::ClipboardText,
    panel::Footer,
    picker_binding::AnchorMemory,
    placement::{self, PopupHost},
    popup_window::{Shell, set_look_globals},
    toast::{Toast, ToastKind, ToastMessage},
};

/// The form's width in logical pixels (the window's `preferred-width`).
pub const FILL_WIDTH: f32 = 440.0;

#[derive(Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "a snapshot of independent switches, not a state"
)]
struct Shown {
    dark: bool,
    high_contrast: Option<HighContrast>,
    accent: Option<Accent>,
    reduced_motion: bool,
    /// The form on screen (`seq`) and its preview.
    seq: u64,
    /// The last request to bring it forward that was carried out ([`FillView::raised`]).
    raised: u64,
    preview: String,
    masked: bool,
    copies: bool,
}

struct FillCore<S, C: Clipboard, K, T> {
    controller: Rc<RefCell<Controller<S, C, K, T>>>,
    host: Rc<dyn PopupHost>,
    anchor: AnchorMemory,
    shell: Rc<Shell<ui::TemplateFillWindow>>,
    shown: RefCell<Option<Shown>>,
    size: Cell<(f32, f32)>,
    /// The tallest the open form's content has been with no month grid open.
    floor: Cell<f32>,
    redraw: Rc<dyn Fn()>,
}

impl<S, C, K, T> FillCore<S, C, K, T>
where
    S: Library + 'static,
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    fn act<R>(&self, f: impl FnOnce(&mut Controller<S, C, K, T>) -> R) -> R {
        let result = f(&mut self.controller.borrow_mut());
        redraw_all();
        result
    }

    fn sync(self: &Rc<Self>) {
        let (view, copies) = {
            let ctl = self.controller.borrow();
            let copies = ctl.fill().is_some_and(|f| f.mode() == UseMode::Copy);
            (ctl.side_view(), copies)
        };
        if let Some(fill) = &view.fill {
            self.draw(&view, fill, copies);
        } else {
            // Closed (Esc, a paste, a copy): the window goes, so it leaves the accessibility tree with
            // its last preview; the next form makes a new one.
            self.shell.release();
            *self.shown.borrow_mut() = None;
        }
    }

    fn draw(self: &Rc<Self>, view: &SideView, fill: &FillView, copies: bool) {
        let made = self.shell.ensure(ui::TemplateFillWindow::new);
        let (window, created) = match made {
            Ok(made) => made,
            Err(e) => {
                crate::trace!("cannot make the fill window: {e}");
                self.give_up();
                return;
            }
        };
        if created {
            self.wire(&window);
        }
        // A footer that copies (no paste Target) makes the button say "Copy".
        let copies = copies || view.footer == Footer::Copies;
        let new_form = self
            .shown
            .borrow()
            .as_ref()
            .is_none_or(|s| s.seq != fill.seq);
        let raise = self
            .shown
            .borrow()
            .as_ref()
            .is_some_and(|s| s.raised != fill.raised);
        render(&window, self.shown.borrow().as_ref(), view, fill, copies);
        *self.shown.borrow_mut() = Some(Shown {
            dark: view.dark,
            high_contrast: view.high_contrast,
            accent: view.accent,
            reduced_motion: view.reduced_motion,
            seq: fill.seq,
            raised: fill.raised,
            preview: fill.preview.clone(),
            masked: fill.masked,
            copies,
        });
        if new_form || !self.shell.is_open() {
            self.floor.set(0.0);
        }
        let size = (FILL_WIDTH, self.height(&window));
        let pick = self.controller.borrow().settings().picker_side;
        if self.shell.is_open() {
            self.place(&window, size);
            if new_form {
                window.invoke_focus_field(0);
            } else if raise {
                // Where it is; the field that had the keyboard gets it back with the window.
                if let Err(e) = self.shell.show(&window, self.shell.frame(), size) {
                    crate::trace!("cannot raise the fill form: {e}");
                }
            }
        } else {
            // The caret of the Target if it can still be read, else where the Picker was, else
            // the mouse.
            let caret = self.controller.borrow().target_caret();
            let placed = match (caret, self.anchor.get()) {
                (None, Some(anchor)) => placement::place_at(&*self.host, anchor, size, pick)
                    .map(|frame| (frame, anchor)),
                _ => placement::place_popup(&*self.host, caret, size, pick),
            };
            self.anchor.set(placed.map(|(_, anchor)| anchor));
            if let Err(e) = self.shell.show(&window, placed.map(|(f, _)| f), size) {
                crate::trace!("cannot show the fill form: {e}");
                self.give_up();
                return;
            }
            window.invoke_focus_field(0);
        }
        self.size.set(size);
        // The content wraps to the window's width, so its height is only right once the window has the form's
        // width: a window shown for the first time was measured at the default size, and a form with long rows
        // opened too short. Measure again now that it is placed.
        self.refit();
    }

    /// The height the form's window takes. An open form only grows: a preview line or an error row that comes and
    /// goes while typing made it jump and moved Paste (blind test 2, H4). An open month grid is the exception: its
    /// room is lent, and given back when it closes.
    fn height(&self, window: &ui::TemplateFillWindow) -> f32 {
        let content = window.get_content_height();
        if window.get_calendar_open() {
            return content.max(self.floor.get());
        }
        self.floor.set(content.max(self.floor.get()));
        self.floor.get()
    }

    /// The form's content grew or shrank (a month grid): the open window follows to the new height.
    fn refit(&self) {
        let Some(window) = self.shell.window() else {
            return;
        };
        let size = (FILL_WIDTH, self.height(&window));
        if !self.shell.is_open() || size == self.size.get() {
            return;
        }
        let pick = self.controller.borrow().settings().picker_side;
        let frame = self
            .anchor
            .get()
            .and_then(|anchor| placement::place_at(&*self.host, anchor, size, pick));
        self.shell.place(&window, frame, size);
        self.size.set(size);
    }

    fn give_up(self: &Rc<Self>) {
        self.act(|ctl| {
            ctl.cancel_fill();
            ctl.show_toast(Toast {
                kind: ToastKind::Danger,
                message: ToastMessage::WindowNotShown,
            });
        });
    }

    /// The form was submitted with every required field filled. The window is off the screen
    /// before the paste, so the keys go into the Target and not into the form.
    fn submit(&self, values: &[String]) {
        let submission = self.controller.borrow_mut().take_fill(values);
        if let Some(submission) = submission {
            self.shell.release();
            *self.shown.borrow_mut() = None;
            crate::trace!("fill form submitted");
            self.controller.borrow_mut().run_fill(submission);
        } else if let Some(window) = self.shell.window() {
            self.flag_missing(&window);
        }
        redraw_all();
    }

    /// The window cannot trim, read a date or a number, or tell which fields are switched off,
    /// so the model says what is wrong: every such field gets its message (never colour alone)
    /// and the first takes the focus.
    fn flag_missing(&self, window: &ui::TemplateFillWindow) {
        let (missing, hint, example) = {
            let controller = self.controller.borrow();
            let Some(fill) = controller.fill() else {
                return;
            };
            // A number with no thousands separators, with the user's decimal mark.
            let example = format!("1000{}5", fill.locale().decimal);
            (fill.missing(), fill.date_hint(), example)
        };
        let Some(&(first, _)) = missing.first() else {
            return;
        };
        let fields = window.get_fields();
        let texts = window.global::<ui::FormTexts<'_>>();
        for (at, why) in missing {
            if let Some(mut field) = fields.row_data(at) {
                field.error = match why {
                    Missing::BadDate => texts.invoke_bad_date(hint.as_str().into()),
                    Missing::BadNumber => texts.invoke_bad_number(),
                    Missing::UnclearNumber => texts.invoke_unclear_number(example.as_str().into()),
                    Missing::Empty => texts.invoke_field_required(),
                    Missing::Emptied => texts.invoke_field_emptied(),
                };
                fields.set_row_data(at, field);
            }
        }
        window.invoke_show_required_errors();
        window.invoke_focus_field(crate::binding::to_i32(first));
        // Seen now: an emptied suggestion goes through on the next try.
        self.controller.borrow_mut().fill_marked();
    }

    /// Sizes the open form to `size` (kept on the work area by the placement), when it changed.
    fn place(&self, window: &ui::TemplateFillWindow, size: (f32, f32)) {
        if size == self.size.get() {
            return;
        }
        let pick = self.controller.borrow().settings().picker_side;
        let frame = self
            .anchor
            .get()
            .and_then(|anchor| placement::place_at(&*self.host, anchor, size, pick));
        self.shell.place(window, frame, size);
        self.size.set(size);
    }

    fn wire(self: &Rc<Self>, window: &ui::TemplateFillWindow) {
        macro_rules! wire {
            ($on:ident, |$core:ident $(, $arg:ident)*| $body:expr) => {{
                let weak: Weak<Self> = Rc::downgrade(self);
                window.$on(move |$($arg),*| {
                    let Some($core) = weak.upgrade() else {
                        return;
                    };
                    $body;
                });
            }};
        }
        wire!(on_answer_changed, |core, i, value| core
            .act(|ctl| ctl.fill_changed(index(i), value.as_str())));
        wire!(on_date_picked, |core, i, year, month, day| {
            let picked = core.act(|ctl| ctl.fill_date_picked(index(i), year, month, day));
            if let (Some(text), Some(window)) = (picked, core.shell.window()) {
                let rows = window.get_fields();
                if let Some(mut row) = rows.row_data(index(i)) {
                    row.value = text.into();
                    rows.set_row_data(index(i), row);
                }
            }
        });
        wire!(on_last_answers_requested, |core| {
            let (answers, next) = core.act(|ctl| {
                let answers = ctl.use_last_answers();
                (answers, ctl.fill().and_then(FillModel::next_open))
            });
            if let Some(window) = core.shell.window() {
                let rows = window.get_fields();
                for (i, value) in answers {
                    if let Some(mut row) = rows.row_data(i) {
                        if let Some(at) = row.options.iter().position(|o| o == value.as_str()) {
                            row.choice_index = crate::binding::to_i32(at);
                        }
                        row.value = value.into();
                        row.error = slint::SharedString::new();
                        rows.set_row_data(i, row);
                    }
                }
                if let Some(next) = next {
                    window.invoke_focus_after_answers(crate::binding::to_i32(next));
                }
            }
        });
        wire!(on_resized, |core| core.refit());
        ui::fill_form::wire_enter(window);
        wire!(on_submitted, |core, fields| {
            let values: Vec<String> = fields.iter().map(|f| f.value.to_string()).collect();
            core.submit(&values);
        });
        wire!(on_private_copied, |core, text, start, end| {
            core.act(|ctl| ctl.copy_private_selection(text.as_str(), start, end));
        });
        let weak: Weak<Self> = Rc::downgrade(self);
        window.on_private_cut(move |text, start, end| {
            let rest = weak.upgrade().and_then(|core| {
                core.act(|ctl| ctl.cut_private_selection(text.as_str(), start, end))
            });
            slint::ModelRc::new(slint::VecModel::from(
                rest.into_iter()
                    .map(slint::SharedString::from)
                    .collect::<Vec<_>>(),
            ))
        });
        wire!(on_cancelled, |core| core.act(Controller::cancel_fill));
        wire!(on_help_requested, |core| core
            .act(|ctl| ctl.main_open_help(HelpTopic::Guide)));
        wire!(on_drag_requested, |core| core.shell.drag());
    }
}

/// The form window, made the first time a form opens. The host keeps one of these.
pub struct FillUi {
    /// Keeps the binding alive.
    _core: Rc<dyn std::any::Any>,
    window: Box<dyn Fn() -> Option<ui::TemplateFillWindow>>,
    placed: Box<dyn Fn() -> Option<Rect>>,
}

impl std::fmt::Debug for FillUi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FillUi").finish_non_exhaustive()
    }
}

impl FillUi {
    /// Follows `controller`: the window appears when a form opens and goes when it closes.
    /// `anchor` is shared with the Picker.
    pub fn new<S, C, K, T>(
        controller: &Rc<RefCell<Controller<S, C, K, T>>>,
        host: Rc<dyn PopupHost>,
        anchor: AnchorMemory,
    ) -> Self
    where
        S: Library + 'static,
        C: Clipboard + ClipboardText + 'static,
        K: Keyboard + 'static,
        T: Timing + 'static,
    {
        let shell = Shell::new(Rc::clone(&host), true);
        let core = Rc::new_cyclic(|weak: &Weak<FillCore<S, C, K, T>>| {
            let weak = weak.clone();
            FillCore {
                controller: Rc::clone(controller),
                host,
                anchor,
                shell: Rc::clone(&shell),
                shown: RefCell::new(None),
                size: Cell::new((0.0, 0.0)),
                floor: Cell::new(0.0),
                redraw: Rc::new(move || {
                    if let Some(core) = weak.upgrade() {
                        core.sync();
                    }
                }),
            }
        });
        register_redraw(&core.redraw);
        Self {
            _core: core,
            window: Box::new({
                let shell = Rc::clone(&shell);
                move || shell.window()
            }),
            placed: Box::new(move || shell.frame()),
        }
    }

    /// The window, once a form has been opened.
    #[must_use]
    pub fn window(&self) -> Option<ui::TemplateFillWindow> {
        (self.window)()
    }

    /// Where the window was last put, in physical pixels (none until it has been shown, or if
    /// the machine could not say where).
    #[must_use]
    pub fn placed(&self) -> Option<Rect> {
        (self.placed)()
    }
}

/// One prompt as the window's field.
#[must_use]
pub fn form_field(field: &Field, date_hint: &str) -> ui::FormField {
    ui::FormField {
        label: field.label.as_str().into(),
        kind: match field.kind {
            FieldKind::Text => ui::TemplateFieldKind::Text,
            FieldKind::Choice => ui::TemplateFieldKind::Choice,
            FieldKind::Multiline => ui::TemplateFieldKind::Multiline,
            FieldKind::Number => ui::TemplateFieldKind::Number,
            FieldKind::Date => ui::TemplateFieldKind::Date,
            FieldKind::Toggle => ui::TemplateFieldKind::Toggle,
        },
        value: field.value.as_str().into(),
        options: model(field.options.iter().map(|o| o.as_str().into())),
        choice_index: field.choice_index.map_or(-1, crate::binding::to_i32),
        required: field.required,
        enabled: field.enabled,
        placeholder: if field.kind == FieldKind::Date {
            date_hint.into()
        } else {
            slint::SharedString::new()
        },
        error: slint::SharedString::new(),
        date_year: 0,
        date_month: 0,
        date_day: 0,
    }
}

/// What "Use last answers" would fill in: each question with at most `chars` characters of its answer, a tick
/// box by its name.
fn last_answers_text(
    fields: &[Field],
    answers: &[(usize, String)],
    chars: usize,
    between: &str,
) -> String {
    answers
        .iter()
        .filter_map(|(i, value)| {
            let field = fields.get(*i)?;
            if field.kind == FieldKind::Toggle {
                return Some(field.label.clone());
            }
            let mut line = value.split_whitespace().collect::<Vec<_>>().join(" ");
            if line.chars().count() > chars {
                line = line.chars().take(chars - 1).collect();
                line = format!("{}…", line.trim_end());
            }
            Some(format!("{}: {line}", field.label))
        })
        .collect::<Vec<_>>()
        .join(between)
}

/// The month grid's words and today, set when a form opens.
fn set_calendar(words: &ui::CalendarWords<'_>, calendar: &crate::controller::CalendarView) {
    let strings = |list: &[String]| model(list.iter().map(|s| s.as_str().into()));
    words.set_month_names(strings(&calendar.months));
    words.set_weekday_names(strings(&calendar.weekdays));
    words.set_week_starts_sunday(calendar.week_starts_sunday);
    let (year, month, day) = calendar.today;
    words.set_today_year(year);
    words.set_today_month(month);
    words.set_today_day(day);
}

fn render(
    window: &ui::TemplateFillWindow,
    previous: Option<&Shown>,
    view: &SideView,
    fill: &FillView,
    copies: bool,
) {
    let differs = |same: &dyn Fn(&Shown) -> bool| previous.is_none_or(|p| !same(p));
    if differs(&|p| p.dark == view.dark) {
        window.set_dark(view.dark);
    }
    // Not behind `differs`: the text size is not part of the view.
    crate::text_scale::apply(&window.global::<ui::SystemLook<'_>>());
    if differs(&|p| {
        (p.high_contrast, p.accent, p.reduced_motion)
            == (view.high_contrast, view.accent, view.reduced_motion)
    }) {
        set_look_globals(
            &window.global::<ui::SystemLook<'_>>(),
            view.high_contrast.as_ref(),
            view.accent.as_ref(),
            view.reduced_motion,
        );
    }
    // The fields are set once per form: afterwards the window holds what is typed.
    if differs(&|p| p.seq == fill.seq) {
        window.invoke_start_form();
        window.set_template_title(fill.title.as_str().into());
        let hint = window
            .global::<ui::FormTexts<'_>>()
            .invoke_date_hint(fill.date_hint.as_str().into());
        window.set_fields(model(fill.fields.iter().map(|f| form_field(f, &hint))));
        set_calendar(&window.global::<ui::CalendarWords<'_>>(), &fill.calendar);
    }
    // Once there was something to offer the row stays for as long as the form is open, so the fields never
    // move under the pointer.
    let last = &fill.last_answers;
    if !last.is_empty() || differs(&|p| p.seq == fill.seq) {
        window.set_offers_last(!last.is_empty());
    }
    window.set_can_fill_last(!last.is_empty());
    window.set_last_answers(last_answers_text(&fill.fields, last, 24, " · ").into());
    window.set_last_answers_lines(last_answers_text(&fill.fields, last, 100, "\n").into());
    // Ticking a box switches the fields of its section on or off: the window keeps the answers, the
    // host says which fields count.
    let rows = window.get_fields();
    for (i, field) in fill.fields.iter().enumerate() {
        let (year, month, day) = fill.dates.get(i).copied().flatten().unwrap_or_default();
        if let Some(mut row) = rows.row_data(i)
            && (row.enabled, row.date_year, row.date_month, row.date_day)
                != (field.enabled, year, month, day)
        {
            row.enabled = field.enabled;
            (row.date_year, row.date_month, row.date_day) = (year, month, day);
            rows.set_row_data(i, row);
        }
    }
    if differs(&|p| p.preview == fill.preview && p.masked == fill.masked) {
        window.set_private(fill.masked);
        window.set_preview(if fill.masked {
            crate::binding::MASKED_PREVIEW.into()
        } else {
            let new_id = window.global::<ui::FormTexts<'_>>().invoke_new_id();
            fill.preview
                .replace(&crate::fill::preview_uuid(), new_id.as_str())
                .into()
        });
    }
    if differs(&|p| p.copies == copies) {
        window.set_copies(copies);
    }
}
