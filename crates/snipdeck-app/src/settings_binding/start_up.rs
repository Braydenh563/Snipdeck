//! What a Settings section needs from the machine, and the Windows start-up entry. Neither needs
//! a Settings window: the welcome tour and an Undo in another window use the same.

use std::{cell::RefCell, rc::Rc};

use snipdeck_platform::{
    command_line::AutostartStatus,
    pipeline::{Clipboard, Keyboard, Timing},
};
use snipdeck_store::Store;

use super::{AutostartError, SettingsHost};
use crate::{
    binding::redraw_all,
    controller::Controller,
    host::{ClipboardText, HotkeyProblem},
    settings::Settings,
    toast::{Toast, ToastKind},
};

type Shared<C, K, T> = Rc<RefCell<Controller<Store, C, K, T>>>;

/// Puts section `section` of `values` into force. `Some`: the shortcuts were registered again,
/// with these problems.
pub(super) fn apply_section<C, K, T>(
    controller: &Shared<C, K, T>,
    host: &dyn SettingsHost,
    section: i32,
    values: &Settings,
) -> Option<Vec<HotkeyProblem>>
where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    if section == 1 {
        crate::text_scale::configure(values.text_size);
    }
    if section == 3 {
        host.set_panel_in_taskbar(values.panel_in_taskbar);
        host.set_tray_double_click_opens(values.tray_double_click_opens);
    }
    let paused = controller.borrow().hotkeys_paused();
    (section == 0 && !paused).then(|| host.apply_hotkeys(&values.hotkeys))
}

/// An Undo outside Settings restored section `section` in the stored settings: the machine
/// follows.
pub fn apply_restored_section<C, K, T>(
    controller: &Shared<C, K, T>,
    host: &Rc<dyn SettingsHost>,
    section: i32,
) where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    let values = controller.borrow().settings().clone();
    if let Some(problems) = apply_section(controller, &**host, section, &values) {
        controller.borrow_mut().set_hotkey_problems(&problems);
    }
    let after: Rc<dyn Fn()> = Rc::new(redraw_all);
    write(controller, host, &after);
    redraw_all();
}

/// "Start with Windows" flipped: the wish is stored at once (a quit before Windows answers keeps
/// it) and written; the last flip is the one that stands.
pub(crate) fn toggle<C, K, T>(
    controller: &Shared<C, K, T>,
    host: &Rc<dyn SettingsHost>,
    on: bool,
    quiet: bool,
    after: &Rc<dyn Fn()>,
) where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    let here = host.other_library().unwrap_or_default();
    {
        let mut ctl = controller.borrow_mut();
        let was = (
            ctl.settings().autostart,
            ctl.settings().autostart_here.clone(),
        );
        ctl.start_up.flip_was.get_or_insert(was);
        ctl.start_up.flip = Some(on);
        ctl.start_up.quiet = quiet;
        ctl.update_settings(|s| {
            s.autostart = on;
            s.autostart_here = here;
        });
    }
    redraw_all();
    write(controller, host, after);
}

/// Writes what the start-up entry still lacks. While a write runs this does nothing: it runs
/// again when that one ends.
pub(crate) fn write<C, K, T>(
    controller: &Shared<C, K, T>,
    host: &Rc<dyn SettingsHost>,
    after: &Rc<dyn Fn()>,
) where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    let (flip, quiet, visible, entry) = {
        let mut ctl = controller.borrow_mut();
        if ctl.start_up.writing {
            return;
        }
        let visible = ctl.settings().panel_start_visible;
        (
            ctl.start_up.flip.take(),
            std::mem::take(&mut ctl.start_up.quiet),
            visible,
            ctl.start_up.entry_visible,
        )
    };
    let on = if let Some(on) = flip {
        on
    } else {
        // The entry is rewritten only when it is there: one deleted outside Snipdeck is not
        // brought back.
        let differs = entry.is_some_and(|e| e != visible);
        if differs {
            refresh_status(controller, host);
        }
        let there = controller.borrow().start_up.status == Some(AutostartStatus::On);
        if !(differs && there && keeps_entry(controller, host)) {
            let mut ctl = controller.borrow_mut();
            ctl.start_up.entry_visible = None;
            ctl.start_up.reset = None;
            return;
        }
        true
    };
    controller.borrow_mut().start_up.writing = true;
    let (controller, again, after) = (Rc::clone(controller), Rc::clone(host), Rc::clone(after));
    host.set_autostart(
        on,
        !visible,
        Box::new(move |result| {
            controller.borrow_mut().start_up.writing = false;
            match result {
                Ok(()) => written(&controller, &again, flip, visible),
                Err(error) => refused(&controller, &again, flip.map(|_| quiet), &error),
            }
            after();
            write(&controller, &again, &after);
        }),
    );
}

/// Windows took the write of `flip` (none: of the choice alone) with `visible`.
fn written<C, K, T>(
    controller: &Shared<C, K, T>,
    host: &Rc<dyn SettingsHost>,
    flip: Option<bool>,
    visible: bool,
) where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    {
        let mut ctl = controller.borrow_mut();
        ctl.start_up.entry_visible = Some(visible);
        ctl.start_up.reset = None;
    }
    if let Some(on) = flip {
        refresh_status(controller, host);
        let here = host.other_library().unwrap_or_default();
        let mut ctl = controller.borrow_mut();
        ctl.start_up.failed = None;
        ctl.start_up.flip_was = ctl.start_up.flip.is_some().then_some((on, here));
    }
}

/// Windows refused it: the settings go back to what the entry has, unless a newer flip is
/// waiting to be written.
fn refused<C, K, T>(
    controller: &Shared<C, K, T>,
    host: &Rc<dyn SettingsHost>,
    flip_quiet: Option<bool>,
    error: &AutostartError,
) where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    crate::trace!("autostart write: {error}");
    if flip_quiet.is_some() {
        refresh_status(controller, host);
        let mut ctl = controller.borrow_mut();
        ctl.start_up.failed = Some(error.toast());
        if ctl.start_up.flip.is_none()
            && let Some((on, here)) = ctl.start_up.flip_was.take()
        {
            ctl.update_settings(|s| {
                s.autostart = on;
                s.autostart_here = here;
            });
        }
    } else {
        let (reset, entry) = {
            let mut ctl = controller.borrow_mut();
            let reset = ctl.start_up.reset.take();
            let untouched = reset.is_some_and(|after| *ctl.settings() == after);
            (untouched, ctl.start_up.entry_visible.take())
        };
        // A refused reset changes nothing.
        let undone = if reset {
            controller.borrow_mut().undo_settings_reset()
        } else {
            None
        };
        if let Some((section, before)) = undone {
            apply_section(controller, &**host, section, &before);
            // The entry still has what is restored: nothing is left to write.
            controller.borrow_mut().start_up.entry_visible = None;
        } else if let Some(entry) = entry {
            controller
                .borrow_mut()
                .update_settings(|s| s.panel_start_visible = entry);
        }
    }
    if flip_quiet != Some(true) {
        controller.borrow_mut().show_toast_keeping_reset(Toast {
            kind: ToastKind::Danger,
            message: error.toast(),
        });
    }
}

fn refresh_status<C, K, T>(controller: &Shared<C, K, T>, host: &Rc<dyn SettingsHost>)
where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    let status = host.autostart_status();
    controller.borrow_mut().start_up.status = Some(status);
}

/// Whether "Start with Windows" is this copy's to rewrite.
fn keeps_entry<C, K, T>(controller: &Shared<C, K, T>, host: &Rc<dyn SettingsHost>) -> bool
where
    C: Clipboard + ClipboardText + 'static,
    K: Keyboard + 'static,
    T: Timing + 'static,
{
    let other = host.other_library();
    let controller = controller.borrow();
    let settings = controller.settings();
    crate::paths::windows_entry(
        settings.autostart,
        other.as_deref(),
        &settings.autostart_here,
    ) == Some(true)
}
