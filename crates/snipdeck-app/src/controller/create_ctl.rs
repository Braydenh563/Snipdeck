//! Items made from outside: Ctrl+V with files, a picture or text on the clipboard, and files
//! dropped on a window. One path for both ([`classify`] says what the pieces are). The items land
//! at the top of the list as one history step, with a toast that offers Undo and Edit. Text that
//! looks like a secret is never saved without the user looking at it: the editor opens on it with
//! Sensitive on instead.

use std::path::PathBuf;

use snipdeck_core::{FileEntry, Format, Formats, Item, ItemId, ItemKind, ListId, Placement};
use snipdeck_platform::{
    handover::{SaveBatch, SaveMode},
    pipeline::{Clipboard, Keyboard, Timing},
    win_formats::{ClipFiles, MAX_DROP_FILES},
};

use snipdeck_store::ItemRepo;

use super::history_ctl::item_targets;
use super::{Controller, Library, Toast, ToastKind, ToastMessage, Undo, failed, neutral};
use crate::{
    capture::{self, Captured},
    drop_read::{ReadDone, ReadFile, ReadJob},
    explorer_save::Loaded,
    history::{Action, Change},
    host::ClipboardText,
    item_editor::{self, Origin},
    off_ui::Job,
    paste_create::{Clip, Piece, classify, looks_secret},
};

/// An item whose bytes are stored and which only needs its row.
struct Made {
    item: Item,
    formats: Formats,
}

/// A drop on its way in: the files still to read, and the items made from those that were read.
/// The controller starts it ([`Controller::drop_begin`]), a [`ReadJob`] reads the next files
/// (off the UI thread), and the controller takes the result ([`Controller::drop_read_done`]);
/// the last result inserts the rows, as one history step.
pub struct DropRun {
    list: ListId,
    now: snipdeck_core::Timestamp,
    /// Not yet read, in drop order.
    todo: Vec<PathBuf>,
    /// Stored, in drop order.
    ready: Vec<Made>,
    skipped: usize,
    /// The history step's name: a drop, or a paste.
    action: Action,
}

impl DropRun {
    /// The job that reads the files not yet read; they leave this drop until its result is
    /// handed back.
    pub fn next_job(&mut self) -> ReadJob {
        ReadJob::new(std::mem::take(&mut self.todo))
    }
}

/// What the toast for new items says besides the list's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Said<'a> {
    /// "Added to {list}".
    Added,
    /// The same text is already in this list: "Saved to {list}. The same text was already in …".
    Again(&'a str),
    /// Every item is the text inside a file: "Added to {list} as text. The file itself is not
    /// kept."
    FileText,
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    /// Ctrl+V in the Panel or the Main window with no text field focused: makes items from what
    /// is on the clipboard in the list `origin` shows. Files (copied in Explorer) win over text,
    /// and text over a picture. Nothing is written to the clipboard. The windows call
    /// [`paste_begin`](Self::paste_begin); this reads the files on the calling thread, for tests.
    #[cfg(test)]
    pub fn paste_create(&mut self, origin: Origin) {
        let Some(run) = self.paste_begin(origin) else {
            return;
        };
        self.read_inline(run);
    }

    /// `paste_create` for the windows: text and pictures are saved at once
    /// (`None`), but files copied in Explorer are not read here. They come back as a drop to read
    /// off the UI thread with [`DropRun::next_job`] and finish with
    /// [`drop_read_done`](Self::drop_read_done), like files dropped on the window, so pasting ten
    /// large files does not freeze it.
    pub fn paste_begin(&mut self, origin: Origin) -> Option<DropRun> {
        self.main_fresh();
        let mut clip = Clip::default();
        match self.services.clipboard.read_files() {
            ClipFiles::TooMany => {
                self.show_toast(neutral(ToastMessage::TooManyFiles));
                return None;
            }
            ClipFiles::Files(paths) => {
                if !paths.is_empty() {
                    let mut run = self.drop_begin(&paths, origin, None)?;
                    run.action = Action::Paste;
                    return Some(run);
                }
            }
        }
        let rich = self.services.clipboard.read_rich();
        (clip.text, clip.html, clip.rtf) = (rich.text, rich.html, rich.rtf);
        if clip.text.as_deref().is_none_or(|t| t.trim().is_empty()) {
            clip.png = self.services.clipboard.read_png();
        }
        let list = self.new_item_list(origin);
        if clip.png.is_some() {
            // A picture is checked by decoding it, which is not done where windows are drawn.
            self.off_ui(Job::Paste { clip, list, origin });
        } else {
            self.create_from(&clip, list, Action::Paste);
        }
        None
    }

    /// The clipboard's picture has been checked ([`Job::Paste`]): make the item.
    pub(super) fn paste_checked(&mut self, clip: &Clip, list: Option<ListId>, origin: Origin) {
        // The list may have been deleted while the worker ran.
        let list = list
            .filter(|l| self.store.list(*l).is_ok())
            .or_else(|| self.new_item_list(origin));
        self.create_from(clip, list, Action::Paste);
    }

    /// Reads the rest of `run` on the calling thread, a job at a time.
    #[cfg(test)]
    fn read_inline(&mut self, mut run: DropRun) {
        loop {
            let done = run.next_job().run();
            match self.drop_read_done(run, done) {
                Some(next) => run = next,
                None => break,
            }
        }
    }

    /// Files were dropped on a window: checks them and names the list they go to. `None` when
    /// there is nothing to do (a toast says why); otherwise the drop, to be read with
    /// [`DropRun::next_job`] and finished with [`drop_read_done`](Self::drop_read_done).
    pub fn drop_begin(
        &mut self,
        paths: &[String],
        origin: Origin,
        list: Option<ListId>,
    ) -> Option<DropRun> {
        self.main_fresh();
        self.drop_end();
        if paths.len() > MAX_DROP_FILES {
            self.show_toast(neutral(ToastMessage::TooManyFiles));
            return None;
        }
        if paths.is_empty() {
            self.show_toast(neutral(ToastMessage::NothingToSave));
            return None;
        }
        let Some(list) = list
            .filter(|l| self.store.list(*l).is_ok())
            .or_else(|| self.new_item_list(origin))
        else {
            self.show_toast(neutral(ToastMessage::NoListToSave));
            return None;
        };
        Some(DropRun {
            list,
            now: self.clock.now(),
            todo: paths.iter().map(PathBuf::from).collect(),
            ready: Vec::new(),
            skipped: 0,
            action: Action::Drop,
        })
    }

    /// The files `done` were read for `run`: their bytes are stored. Returns the drop again when
    /// files are left to read; otherwise the rows go in, as one history step, and it is over.
    pub fn drop_read_done(&mut self, mut run: DropRun, done: ReadDone) -> Option<DropRun> {
        for source in done.read {
            let Some(source) = source else {
                run.skipped += 1;
                continue;
            };
            let Ok(made) = self.made_from_file(source, run.list, run.now) else {
                self.show_toast(failed());
                return None;
            };
            run.ready.push(made);
        }
        run.todo.extend(done.rest);
        if !run.todo.is_empty() {
            return Some(run);
        }
        self.insert_made(&run.ready, run.skipped, run.list, run.action);
        None
    }

    /// Files are being dragged over a window: the list the window shows (or `list`, when given
    /// and it exists) is named in "Drop to add to {list}" until the drag ends.
    pub fn drop_hover(&mut self, origin: Origin, list: Option<ListId>) {
        let target = list
            .filter(|l| self.store.list(*l).is_ok())
            .or_else(|| self.new_item_list(origin));
        let Some(name) = target
            .and_then(|l| self.store.list(l).ok())
            .map(|l| l.name.as_str().to_owned())
        else {
            return;
        };
        if self.drop_hint == target {
            return;
        }
        self.drop_hint = target;
        self.show_toast(neutral(ToastMessage::DropTo { list: name }));
    }

    /// The list a drag over a window would add to, while one is over it.
    #[must_use]
    pub fn drop_hint(&self) -> Option<ListId> {
        self.drop_hint
    }

    /// The drag left the window or ended in a drop: the hint goes (another toast stays).
    pub fn drop_end(&mut self) {
        if self.drop_hint.take().is_some()
            && self
                .toast
                .as_ref()
                .is_some_and(|t| matches!(t.toast.message, ToastMessage::DropTo { .. }))
        {
            self.clear_toast();
        }
    }

    fn create_from(&mut self, clip: &Clip, list: Option<ListId>, action: Action) {
        let pieces = classify(clip);
        if pieces.is_empty() {
            self.show_toast(neutral(ToastMessage::NothingToSave));
            return;
        }
        let Some(list) = list else {
            self.show_toast(neutral(ToastMessage::NoListToSave));
            return;
        };
        if let [
            Piece::Text {
                kind,
                text,
                html,
                rtf,
            },
        ] = pieces.as_slice()
        {
            // A secret never goes in unseen, and its formatting is not kept.
            if looks_secret(text).is_some() {
                self.open_new_item_secret(list, text);
                return;
            }
            self.create_text(list, (text, html.as_deref(), rtf.as_deref()), *kind, action);
            return;
        }
        // Files and a picture: the bytes are read and stored one at a time (a drop of many large
        // files never holds them all in memory), then the rows go in together in one short
        // transaction. The first piece must end up on top: insert last to first.
        let now = self.clock.now();
        let mut skipped = 0_usize;
        let mut ready: Vec<Made> = Vec::new();
        for piece in &pieces {
            match self.prepare(piece, list, now) {
                Ok(Some(made)) => ready.push(made),
                Ok(None) => skipped += 1,
                Err(_) => {
                    self.show_toast(failed());
                    return;
                }
            }
        }
        self.insert_made(&ready, skipped, list, action);
    }

    /// Inserts the items made from files or a picture (`ready`, in order) at the top of `list`,
    /// in one short transaction with the first on top, and says so.
    fn insert_made(&mut self, ready: &[Made], skipped: usize, list: ListId, action: Action) {
        if ready.is_empty() {
            self.show_toast(neutral(ToastMessage::FilesNotAdded));
            return;
        }
        let done = self.store.atomically(|batch| {
            for made in ready.iter().rev() {
                batch.insert_item(&made.item, &made.formats, Placement::First)?;
            }
            Ok(())
        });
        if done.is_err() {
            self.show_toast(failed());
            return;
        }
        let made: Vec<ItemId> = ready.iter().map(|m| m.item.id).collect();
        self.finish_create(list, &made, skipped, action, Said::Added);
    }

    /// One text (or a link) as a new item, through the same save as quick capture.
    fn create_text(
        &mut self,
        list: ListId,
        (text, html, rtf): (&str, Option<&str>, Option<&[u8]>),
        kind: ItemKind,
        action: Action,
    ) {
        let Ok(Some(destination)) = capture::default_list(&self.store, Some(list)) else {
            self.show_toast(failed());
            return;
        };
        // Looked up before the save, so the new copy does not find itself.
        let twin = crate::duplicate::find_text(&self.store, text).map(|d| d.list_name);
        let saved = capture::capture_with(
            &mut self.store,
            &destination,
            Some(text),
            (html, rtf),
            capture::Shape::plain(kind),
            Placement::First,
            self.clock.now(),
        );
        match saved {
            Ok(Captured::Saved { item, .. }) => {
                let says = twin.as_deref().map_or(Said::Added, Said::Again);
                self.finish_create(list, &[item], 0, action, says);
            }
            Ok(Captured::Empty) => self.show_toast(neutral(ToastMessage::NothingToSave)),
            Ok(Captured::TooLarge) => self.show_toast(neutral(ToastMessage::TooLargeToSave)),
            Err(_) => self.show_toast(failed()),
        }
    }

    /// "Save contents to Snipdeck" / "Save path to Snipdeck" from Explorer's menu: one item per selected
    /// file, at the top of the list the Panel last showed ([`capture::outside_list`]: never a
    /// palette), as one history step with the usual toast, which names that list.
    /// Text that looks like a secret is saved Sensitive and sealed: the library key is opened (or
    /// made) first, without a window, because the request can arrive while Snipdeck is hidden.
    /// When it cannot be (a master password and a locked library, or no key protection on the
    /// machine) those files are left out and counted, never stored plain. The files are read and
    /// decoded by a worker ([`Job::Explorer`]).
    ///
    /// Explorer is in front then, so the toast is shown on screen whatever Snipdeck shows.
    pub fn explorer_save(&mut self, batch: &SaveBatch) {
        self.off_ui(Job::Explorer(batch.clone()));
    }

    /// Says that a later launch's file or save was refused because this copy runs elevated.
    pub fn refuse_elevated(&mut self) {
        self.with_outside(true, |ctl| {
            ctl.show_toast(neutral(ToastMessage::RefusedElevated));
        });
    }

    /// The files of an Explorer request have been read: save them.
    pub(super) fn explorer_loaded(&mut self, mode: SaveMode, loaded: &[Loaded], skipped: usize) {
        self.with_outside(true, |ctl| ctl.explorer_save_now(mode, loaded, skipped));
    }

    fn explorer_save_now(&mut self, mode: SaveMode, loaded: &[Loaded], skipped: usize) {
        self.main_fresh();
        if loaded.is_empty() {
            self.show_toast(neutral(ToastMessage::FilesNotAdded));
            return;
        }
        let shown = self.model.list().map(|l| l.id);
        let destination = match capture::outside_list(&self.store, shown) {
            Ok(Some(destination)) => destination,
            Ok(None) => {
                self.show_toast(neutral(ToastMessage::NoListToSave));
                return;
            }
            Err(_) => {
                self.show_toast(failed());
                return;
            }
        };
        let list = destination.id;
        let sealed = !loaded.iter().any(Loaded::is_secret) || self.ensure_key(true).is_ok();
        let now = self.clock.now();
        let mut kept = Vec::new();
        // Whether every item made is the text inside a file ("Save contents", not "Save path").
        let mut file_text = mode == SaveMode::Files;
        let mut broke = false;
        // Last first, so the first file ends on top, as the selection reads.
        for one in loaded.iter().rev() {
            if !sealed && one.is_secret() {
                continue;
            }
            let saved = match one {
                Loaded::Text { title, text } => capture::capture_as(
                    &mut self.store,
                    &destination,
                    Some(text),
                    title,
                    ItemKind::Text,
                    one.is_secret(),
                    Placement::First,
                    now,
                ),
                Loaded::Image { title, png } => {
                    file_text = false;
                    capture::capture_image(&mut self.store, &destination, png.clone(), title, now)
                }
                Loaded::File { title, bytes } => {
                    file_text = false;
                    let file = ReadFile {
                        name: title.clone(),
                        bytes: bytes.clone(),
                        kind: ItemKind::File,
                    };
                    capture::capture_files(&mut self.store, &destination, vec![file], now).map(
                        |made| {
                            made.first()
                                .map_or(Captured::Empty, |item| Captured::Saved {
                                    item: *item,
                                    list: destination.name.clone(),
                                })
                        },
                    )
                }
            };
            match saved {
                Ok(Captured::Saved { item, .. }) => kept.push(item),
                Ok(Captured::Empty | Captured::TooLarge) => {}
                Err(_) => {
                    // Keep what is already stored: it gets its history step, toast and refresh.
                    broke = true;
                    break;
                }
            }
        }
        kept.reverse();
        if kept.is_empty() {
            let message = if broke {
                failed()
            } else {
                neutral(ToastMessage::FilesNotAdded)
            };
            self.show_toast(message);
            return;
        }
        let skipped = skipped + loaded.len() - kept.len();
        let says = if file_text {
            Said::FileText
        } else {
            Said::Added
        };
        self.finish_create(list, &kept, skipped, Action::Drop, says);
    }

    /// The history step and the toast for the items just made (`made` is top first).
    fn finish_create(
        &mut self,
        list: ListId,
        made: &[ItemId],
        skipped: usize,
        action: Action,
        says: Said<'_>,
    ) {
        let Some(first) = made.first().copied() else {
            return;
        };
        let name = self
            .store
            .list(list)
            .map(|l| l.name.as_str().to_owned())
            .unwrap_or_default();
        let step = self.record_step(action, vec![Change::Create(item_targets(made))]);
        let message = if let Said::Again(was_in) = says {
            ToastMessage::SavedAgain {
                list: name,
                was_in: was_in.to_owned(),
            }
        } else if says == Said::FileText && skipped > 0 {
            ToastMessage::AddedSomeFilesText { list: name }
        } else if skipped > 0 {
            ToastMessage::AddedSomeFiles { list: name }
        } else if says == Said::FileText {
            ToastMessage::AddedFileText { list: name }
        } else {
            ToastMessage::AddedTo {
                list: name,
                count: made.len(),
            }
        };
        self.show_added_toast(message, step, first);
        self.library_changed();
    }

    /// "Added to Code" with Undo (the history step) and Edit (`first`, the top new item).
    fn show_added_toast(&mut self, message: ToastMessage, step: Option<u64>, first: ItemId) {
        // At once, not behind an error's guard: a parked toast would drop the Undo it offers.
        self.show_toast_now(Toast {
            kind: ToastKind::Success,
            message,
        });
        self.undo = step.map(|step| Undo {
            seq: self.toast_seq,
            step,
            adds: Some(first),
        });
    }

    /// Reads and stores the bytes of `piece`: the item and its content, ready to insert.
    /// `Ok(None)` when it cannot be used: a file that is missing, a folder, empty, too large or
    /// unreadable, or a pasted picture that is over the attachment limit or does not decode.
    fn prepare(
        &mut self,
        piece: &Piece,
        list: ListId,
        now: snipdeck_core::Timestamp,
    ) -> snipdeck_store::Result<Option<Made>> {
        let (item, format) = match piece {
            // Text goes through `create_text`; `classify` never mixes it with attachments.
            Piece::Text { .. } => return Ok(None),
            // Decoded and checked by the worker ([`Job::Paste`]), which empties one it cannot use.
            Piece::Image(png) => {
                if !item_editor::is_png(png) {
                    return Ok(None);
                }
                let item = Item::new(list, self.pasted_image_title.clone(), ItemKind::Image, now);
                (item, Format::Png(self.store.put(png.clone())?))
            }
            Piece::File(path) => {
                let Ok(source) = item_editor::read_source(ItemKind::File, &path.to_string_lossy())
                else {
                    return Ok(None);
                };
                return self.made_from_file(source.into(), list, now).map(Some);
            }
        };
        Ok(Some(Made {
            item,
            formats: Formats::new(vec![format])?,
        }))
    }

    /// Stores the bytes of a file that was read and makes its item: an Image item holding the PNG
    /// of a picture, else a File item. Nothing is decoded here: the reader did that.
    fn made_from_file(
        &mut self,
        source: ReadFile,
        list: ListId,
        now: snipdeck_core::Timestamp,
    ) -> snipdeck_store::Result<Made> {
        let ReadFile { name, bytes, kind } = source;
        let item = Item::new(list, name.clone(), kind, now);
        let content = self.store.put(bytes)?;
        let format = if kind == ItemKind::Image {
            Format::Png(content)
        } else {
            Format::Files(vec![FileEntry::new(&name, content)?])
        };
        Ok(Made {
            item,
            formats: Formats::new(vec![format])?,
        })
    }
}
