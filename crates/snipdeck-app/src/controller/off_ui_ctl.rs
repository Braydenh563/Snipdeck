//! Handing a slow read or decode to a worker and taking up what it found ([`crate::off_ui`]).

use std::rc::Rc;

use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};

use super::{Controller, Library, ToastMessage, neutral};
use crate::{
    drop_read,
    host::ClipboardText,
    off_ui::{Done, Job},
};

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    /// Sets what runs a [`Job`] on a worker and hands what it found to
    /// [`off_ui_done`](Self::off_ui_done). The binding does; it must not borrow the controller
    /// before the call returns.
    pub fn set_runner(&mut self, runner: Rc<dyn Fn(Job)>) {
        self.runner = Some(runner);
    }

    /// Runs `job` where it cannot hold up a window. Without a runner, or with
    /// [`drop_read::use_threads`] not called, it runs and finishes at once.
    pub(super) fn off_ui(&mut self, job: Job) {
        match self.runner.clone().filter(|_| drop_read::threaded()) {
            Some(run) => run(job),
            None => self.off_ui_done(job.run()),
        }
    }

    /// Takes up what a [`Job`] found.
    pub fn off_ui_done(&mut self, done: Done) {
        match done {
            Done::Explorer {
                mode,
                loaded,
                skipped,
            } => self.explorer_loaded(mode, &loaded, skipped),
            Done::Picture {
                editor,
                input,
                read,
            } => self.picture_read(editor, &input, read),
            Done::RecentFiles {
                list,
                files,
                missing,
                capped,
            } => self.recent_files_read(list, files, missing, capped),
            Done::Paste {
                clip,
                list,
                origin,
                unusable: false,
            } => self.paste_checked(&clip, list, origin),
            Done::Paste { unusable: true, .. } => {
                self.show_toast(neutral(ToastMessage::FilesNotAdded));
            }
        }
    }
}
