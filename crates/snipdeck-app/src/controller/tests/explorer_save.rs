//! "Save to Snipdeck" from Explorer's right-click menu, as the running instance applies it.

use snipdeck_platform::handover::{SaveBatch, SaveMode};

use super::panel_select::{files_in, tiny_png};
use super::*;

fn batch(mode: SaveMode, paths: &[String], left_out: usize) -> SaveBatch {
    SaveBatch {
        mode,
        paths: paths.iter().map(Into::into).collect(),
        left_out,
    }
}

fn texts(w: &World) -> Vec<String> {
    w.ctl.view().rows.iter().map(|r| r.title.clone()).collect()
}

#[test]
fn a_text_file_is_saved_to_the_shown_list_with_undo_and_edit() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(&dir, &[("notes.txt", b"remember this")]);
    let mut w = world();
    w.ctl.explorer_save(&batch(SaveMode::Files, &paths, 0));
    let view = w.ctl.view();
    assert_eq!(view.rows.len(), 5);
    assert_eq!(view.rows[0].title, "notes.txt");
    assert_eq!(view.rows[0].kind, ItemKind::Text);
    let toast = view.toast.expect("toast");
    assert_eq!(
        toast.message,
        ToastMessage::AddedTo {
            list: "Replies".into(),
            count: 1
        }
    );
    assert!(toast.undo && toast.edit);
    assert_eq!(
        w.ctl.store().item(view.rows[0].id).expect("item").kind,
        ItemKind::Text
    );
    w.ctl.toast_action();
    assert_eq!(w.ctl.view().rows.len(), 4, "Undo removes it");
}

#[test]
fn a_png_is_saved_as_an_image_item() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(&dir, &[("shot.png", &tiny_png())]);
    let mut w = world();
    w.ctl.explorer_save(&batch(SaveMode::Files, &paths, 0));
    let view = w.ctl.view();
    assert_eq!(view.rows[0].kind, ItemKind::Image);
    assert_eq!(view.rows[0].title, "shot.png");
}

#[test]
fn a_binary_file_is_refused_with_a_toast_and_no_step() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(&dir, &[("tool.exe", b"MZ\x90\x00\x03")]);
    let mut w = world();
    w.ctl.explorer_save(&batch(SaveMode::Files, &paths, 0));
    assert_eq!(w.ctl.view().rows.len(), 4);
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::FilesNotAdded
    );
    assert!(w.ctl.history_view().undo.is_none());
}

#[test]
fn a_file_over_the_size_cap_is_refused() {
    let dir = tempfile::tempdir().expect("dir");
    let big = dir.path().join("big.txt");
    let file = std::fs::File::create(&big).expect("big");
    file.set_len(crate::explorer_save::MAX_FILE_BYTES + 1)
        .expect("sparse");
    let mut w = world();
    w.ctl.explorer_save(&batch(
        SaveMode::Files,
        &[big.to_string_lossy().into_owned()],
        0,
    ));
    assert_eq!(w.ctl.view().rows.len(), 4);
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::FilesNotAdded
    );
}

#[test]
fn several_files_make_one_item_each_in_one_step_in_selection_order() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(
        &dir,
        &[
            ("a.txt", &b"one"[..]),
            ("b.txt", &b"two"[..]),
            ("c.txt", &b"three"[..]),
        ],
    );
    let mut w = world();
    w.ctl.explorer_save(&batch(SaveMode::Files, &paths, 0));
    assert_eq!(&texts(&w)[..3], ["a.txt", "b.txt", "c.txt"]);
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::AddedTo {
            list: "Replies".into(),
            count: 3
        }
    );
    w.ctl.undo();
    assert_eq!(w.ctl.view().rows.len(), 4, "one Undo removes all three");
    assert!(w.ctl.history_view().undo.is_none());
}

#[test]
fn a_selection_with_unusable_files_or_files_left_out_says_some_were_skipped() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(
        &dir,
        &[("ok.txt", &b"fine"[..]), ("tool.exe", &b"MZ\x00"[..])],
    );
    let mut w = world();
    w.ctl.explorer_save(&batch(SaveMode::Files, &paths, 0));
    assert_eq!(w.ctl.view().rows.len(), 5);
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::AddedSomeFiles {
            list: "Replies".into()
        }
    );
    let mut w = world();
    w.ctl.explorer_save(&batch(SaveMode::Files, &paths[..1], 7));
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::AddedSomeFiles {
            list: "Replies".into()
        }
    );
}

#[test]
fn save_path_saves_the_full_path_of_any_file() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(&dir, &[("tool.exe", b"MZ\x90\x00")]);
    let mut w = world();
    w.ctl.explorer_save(&batch(SaveMode::Paths, &paths, 0));
    let view = w.ctl.view();
    assert_eq!(view.rows.len(), 5);
    assert_eq!(view.rows[0].title, "tool.exe");
    assert_eq!(view.rows[0].kind, ItemKind::Text);
    w.ctl.activate_row(0, UseMode::Copy);
    assert_eq!(
        w.ctl.services().clipboard.written[0].data(),
        [Data::Text(paths[0].clone())]
    );
}

#[test]
fn text_that_looks_like_a_secret_is_saved_as_sensitive_without_opening_anything() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(&dir, &[("key.txt", b"AKIAIOSFODNN7EXAMPLE")]);
    let mut w = world();
    w.ctl.explorer_save(&batch(SaveMode::Files, &paths, 0));
    let view = w.ctl.view();
    assert_eq!(view.rows.len(), 5);
    assert!(w.ctl.store().item(view.rows[0].id).expect("item").sensitive);
}
