//! A file made to be slow to decode must not freeze a window: every way in that reads or decodes a
//! picture hands the work to a worker. Here the worker is held back, so what happens before and
//! after it can be looked at without a clock.

use std::cell::RefCell;
use std::rc::Rc;

use image::ImageFormat;
use snipdeck_platform::handover::{SaveBatch, SaveMode};

use super::panel_select::files_in;
use super::recent::recent_world;
use super::*;
use crate::item_editor::{EditorInput, EditorProblem, Origin};
use crate::off_ui::Job;
use crate::picture::samples::{huge, picture};
use crate::recent::ClipboardObservation;

/// The jobs handed over and not yet run. Dropping it gives the thread back to inline running.
struct Held(Rc<RefCell<Vec<Job>>>);

impl Held {
    fn of(w: &mut World) -> Self {
        let jobs: Rc<RefCell<Vec<Job>>> = Rc::default();
        let into = Rc::clone(&jobs);
        w.ctl
            .set_runner(Rc::new(move |job| into.borrow_mut().push(job)));
        crate::drop_read::use_threads();
        Self(jobs)
    }

    /// Runs what was handed over, as the worker would, and takes up what it found.
    fn finish(&self, w: &mut World) -> usize {
        let jobs: Vec<Job> = self.0.borrow_mut().drain(..).collect();
        let count = jobs.len();
        for job in jobs {
            let done = job.run();
            w.ctl.off_ui_done(done);
        }
        count
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        crate::drop_read::run_inline();
    }
}

fn kinds(w: &World) -> Vec<ItemKind> {
    w.ctl.view().rows.iter().map(|r| r.kind).collect()
}

/// The open editor, filled in as a new Image item made from `path`.
fn image_from(w: &mut World, path: &str) -> EditorInput {
    w.ctl.open_new_item(Origin::Panel);
    let mut input = w.ctl.item_editor_view().expect("editor").fields;
    input.kind = ItemKind::Image;
    input.title = "A picture".into();
    input.source_path = path.into();
    input
}

#[test]
fn an_explorer_save_waits_for_the_worker() {
    let dir = tempfile::tempdir().expect("dir");
    let jpeg = picture(ImageFormat::Jpeg, 6, 4);
    let paths = files_in(&dir, &[("p.jpg", &jpeg)]);
    let mut w = world();
    let held = Held::of(&mut w);
    w.ctl.explorer_save(&SaveBatch {
        mode: SaveMode::Files,
        paths: paths.iter().map(Into::into).collect(),
        left_out: 0,
    });
    assert_eq!(kinds(&w).len(), 4, "nothing yet");
    assert!(w.ctl.view().toast.is_none());
    assert_eq!(held.finish(&mut w), 1);
    assert_eq!(kinds(&w).len(), 5);
    assert_eq!(kinds(&w)[0], ItemKind::Image);
    assert!(w.ctl.view().toast.is_some());
}

#[test]
fn a_save_naming_a_picture_waits_for_the_worker() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(&dir, &[("p.jpg", &picture(ImageFormat::Jpeg, 6, 4))]);
    let mut w = world();
    let input = image_from(&mut w, &paths[0]);
    let held = Held::of(&mut w);
    w.ctl.item_editor_save(&input);
    assert!(w.ctl.item_editor_open(), "nothing yet");
    assert_eq!(kinds(&w).len(), 4);
    assert_eq!(held.finish(&mut w), 1);
    assert!(!w.ctl.item_editor_open());
    assert_eq!(kinds(&w).len(), 5);
    assert!(kinds(&w).contains(&ItemKind::Image));
}

#[test]
fn cancel_while_a_picture_is_read_saves_nothing() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(&dir, &[("p.jpg", &picture(ImageFormat::Jpeg, 6, 4))]);
    let mut w = world();
    let input = image_from(&mut w, &paths[0]);
    let held = Held::of(&mut w);
    w.ctl.item_editor_save(&input);
    w.ctl.item_editor_cancel();
    // A later editor is not the one that asked.
    w.ctl.open_new_item(Origin::Panel);
    held.finish(&mut w);
    assert!(w.ctl.item_editor_open(), "the later editor stays");
    assert_eq!(kinds(&w).len(), 4);
}

#[test]
fn save_pressed_twice_while_a_picture_is_read_makes_one_item() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(&dir, &[("p.jpg", &picture(ImageFormat::Jpeg, 6, 4))]);
    let mut w = world();
    let input = image_from(&mut w, &paths[0]);
    let held = Held::of(&mut w);
    w.ctl.item_editor_save(&input);
    w.ctl.item_editor_save(&input);
    held.finish(&mut w);
    assert_eq!(kinds(&w).len(), 5);
}

#[test]
fn a_crafted_picture_is_refused_by_the_worker_and_the_editor_says_why() {
    let dir = tempfile::tempdir().expect("dir");
    // A header that claims more pixels than are accepted, with none of them in the file.
    let paths = files_in(&dir, &[("big.bmp", &huge(ImageFormat::Bmp))]);
    let mut w = world();
    let input = image_from(&mut w, &paths[0]);
    let held = Held::of(&mut w);
    w.ctl.item_editor_save(&input);
    held.finish(&mut w);
    let view = w.ctl.item_editor_view().expect("stays open");
    assert_eq!(
        view.source_problem,
        Some(EditorProblem::SourcePictureTooManyPixels { max_mp: 50 })
    );
    assert_eq!(kinds(&w).len(), 4);
}

#[test]
fn a_recent_picture_file_saved_to_a_list_waits_for_the_worker() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(&dir, &[("p.jpg", &picture(ImageFormat::Jpeg, 6, 4))]);
    let mut w = recent_world();
    w.ctl.on_clipboard_change(&ClipboardObservation {
        files: paths,
        source_app: Some("explorer.exe".to_owned()),
        ..ClipboardObservation::default()
    });
    let id = w.ctl.recent_entries()[0].id;
    let before = w.ctl.store().items(w.links_list).expect("items").len();
    let held = Held::of(&mut w);
    w.ctl.recent_promote(id, w.links_list);
    let items = |w: &World| w.ctl.store().items(w.links_list).expect("items");
    assert_eq!(items(&w).len(), before, "nothing yet");
    assert_eq!(held.finish(&mut w), 1);
    assert_eq!(items(&w).len(), before + 1);
    assert_eq!(items(&w)[0].kind, ItemKind::Image);
}

#[test]
fn a_pasted_picture_waits_for_the_worker() {
    let mut w = world();
    w.ctl.services.clipboard.written.clear();
    w.ctl.services.clipboard.held_png = Some(picture(ImageFormat::Png, 6, 4));
    let held = Held::of(&mut w);
    w.ctl.paste_create(Origin::Panel);
    assert_eq!(kinds(&w).len(), 4, "nothing yet");
    assert_eq!(held.finish(&mut w), 1);
    assert_eq!(kinds(&w).len(), 5);
    assert_eq!(kinds(&w)[0], ItemKind::Image);
}

#[test]
fn a_cut_off_pasted_picture_is_refused_and_says_so() {
    let mut w = world();
    w.ctl.services.clipboard.written.clear();
    let mut png = picture(ImageFormat::Png, 64, 64);
    png.truncate(png.len() / 2);
    w.ctl.services.clipboard.held_png = Some(png);
    let held = Held::of(&mut w);
    w.ctl.paste_create(Origin::Panel);
    held.finish(&mut w);
    assert_eq!(kinds(&w).len(), 4);
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::FilesNotAdded
    );
}

fn titles(w: &World) -> Vec<String> {
    w.ctl.view().rows.iter().map(|r| r.title.clone()).collect()
}

#[test]
fn what_is_typed_while_a_picture_is_read_is_not_lost() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(&dir, &[("p.jpg", &picture(ImageFormat::Jpeg, 6, 4))]);
    let mut w = world();
    let mut input = image_from(&mut w, &paths[0]);
    let held = Held::of(&mut w);
    w.ctl.item_editor_save(&input);
    // The window says a field was edited.
    w.ctl.item_editor_edited();
    held.finish(&mut w);
    assert!(w.ctl.item_editor_open(), "the edit is still on screen");
    assert_eq!(kinds(&w).len(), 4, "the old fields were not saved");
    input.title = "Retitled".into();
    w.ctl.item_editor_save(&input);
    held.finish(&mut w);
    assert!(!w.ctl.item_editor_open());
    assert!(titles(&w).contains(&"Retitled".to_owned()));
}

#[test]
fn the_latest_save_wins_when_an_earlier_picture_is_read_first() {
    let dir = tempfile::tempdir().expect("dir");
    let jpeg = picture(ImageFormat::Jpeg, 6, 4);
    let paths = files_in(&dir, &[("a.jpg", &jpeg), ("b.jpg", &jpeg)]);
    let mut w = world();
    let mut input = image_from(&mut w, &paths[0]);
    let held = Held::of(&mut w);
    w.ctl.item_editor_save(&input);
    input.source_path.clone_from(&paths[1]);
    input.title = "The second".into();
    w.ctl.item_editor_save(&input);
    // In the order asked, so the first one is back first.
    assert_eq!(held.finish(&mut w), 2);
    assert_eq!(kinds(&w).len(), 5, "one item");
    assert!(titles(&w).contains(&"The second".to_owned()));
}

#[test]
fn a_file_browsed_to_while_a_picture_is_read_is_not_lost() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(&dir, &[("p.jpg", &picture(ImageFormat::Jpeg, 6, 4))]);
    let mut w = world();
    let input = image_from(&mut w, &paths[0]);
    let held = Held::of(&mut w);
    w.ctl.item_editor_save(&input);
    // Browse fills the field without the window reporting an edit.
    let path = w
        .ctl
        .item_editor_picked(Ok(Some(dir.path().join("other.jpg"))));
    assert!(path.is_some());
    held.finish(&mut w);
    assert!(w.ctl.item_editor_open());
    assert_eq!(kinds(&w).len(), 4);
}

/// Cancel asks first when something changed; the answer must not come after the save.
#[test]
fn a_question_asked_while_a_picture_is_read_stops_that_save() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(&dir, &[("p.jpg", &picture(ImageFormat::Jpeg, 6, 4))]);
    let mut w = world();
    let input = image_from(&mut w, &paths[0]);
    let held = Held::of(&mut w);
    w.ctl.item_editor_save(&input);
    w.ctl.item_editor_hold_save();
    held.finish(&mut w);
    assert!(w.ctl.item_editor_open(), "the question is still open");
    assert_eq!(kinds(&w).len(), 4, "nothing was saved behind it");
    // "Keep editing", then Save again.
    w.ctl.item_editor_save(&input);
    held.finish(&mut w);
    assert!(!w.ctl.item_editor_open());
    assert_eq!(kinds(&w).len(), 5);
}
