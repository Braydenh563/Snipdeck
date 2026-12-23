//! "Save contents to Snipdeck" from Explorer's right-click menu, as the running instance applies it.

use snipdeck_platform::handover::{SaveBatch, SaveMode};
use snipdeck_store::BlobStore;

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
        ToastMessage::AddedFileText {
            list: "Replies".into()
        },
        "the owner saved an .html file and expected the file: the toast says it is the text"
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
    assert_eq!(
        view.toast.expect("toast").message,
        ToastMessage::AddedTo {
            list: "Replies".into(),
            count: 1
        },
        "a picture is kept whole: nothing to explain"
    );
}

#[test]
fn an_html_file_is_saved_as_its_text_and_the_toast_says_so() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(&dir, &[("page.html", b"<p>Hello</p>")]);
    let mut w = world();
    w.ctl.explorer_save(&batch(SaveMode::Files, &paths, 0));
    let view = w.ctl.view();
    assert_eq!(view.rows[0].kind, ItemKind::Text);
    assert_eq!(texts(&w)[0], "page.html");
    assert_eq!(
        view.toast.expect("toast").message,
        ToastMessage::AddedFileText {
            list: "Replies".into()
        }
    );
}

#[test]
fn a_text_file_and_a_picture_together_do_not_claim_that_all_were_saved_as_text() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(
        &dir,
        &[
            ("notes.txt", &b"remember this"[..]),
            ("shot.png", &tiny_png()),
        ],
    );
    let mut w = world();
    w.ctl.explorer_save(&batch(SaveMode::Files, &paths, 0));
    assert_eq!(w.ctl.view().rows.len(), 6);
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::AddedTo {
            list: "Replies".into(),
            count: 2
        },
        "the picture is kept whole, so \"as text\" would be wrong for it"
    );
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
        ToastMessage::AddedFileText {
            list: "Replies".into()
        }
    );
    w.ctl.undo();
    assert_eq!(w.ctl.view().rows.len(), 4, "one Undo removes all three");
    assert!(w.ctl.history_view().undo.is_none());
}

/// Text saves still say they are text when some files were skipped.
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
        ToastMessage::AddedSomeFilesText {
            list: "Replies".into()
        }
    );
    let mut w = world();
    w.ctl.explorer_save(&batch(SaveMode::Files, &paths[..1], 7));
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::AddedSomeFilesText {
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
    assert_eq!(
        view.toast.expect("toast").message,
        ToastMessage::AddedTo {
            list: "Replies".into(),
            count: 1
        },
        "a path is what was asked for"
    );
    w.ctl.activate_row(0, UseMode::Copy);
    assert_eq!(
        w.ctl.services().clipboard.written[0].data(),
        [Data::Text(paths[0].clone())]
    );
}

/// A world whose machine has key protection but no key ring yet (a fresh install).
fn keyed_world() -> World {
    let mut w = world();
    w.ctl.set_key_provider(Box::new(
        snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
    ));
    w
}

/// Locks `w`'s library behind a master password the test never types.
fn lock_behind_password(w: &mut World) {
    let provider = w.ctl.editor_env.keys.clone().expect("provider");
    let ring = snipdeck_store::crypto::KeyRing::new(provider.as_ref()).with_kdf_params(
        snipdeck_store::crypto::KdfParams::insecure_for_tests(64, 1, 1).expect("cheap params"),
    );
    w.ctl
        .store
        .create_key_ring(&ring, Some("correct horse"))
        .expect("ring");
    w.ctl.store.lock_key_ring();
}

#[test]
fn text_that_looks_like_a_secret_is_sealed_and_makes_the_key_when_there_is_none() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(&dir, &[("key.txt", b"AKIAIOSFODNN7EXAMPLE")]);
    let mut w = keyed_world();
    assert!(!w.ctl.store().key_ring_exists().expect("ring"));
    w.ctl.explorer_save(&batch(SaveMode::Files, &paths, 0));
    let view = w.ctl.view();
    assert_eq!(view.rows.len(), 5);
    assert!(w.ctl.store().item(view.rows[0].id).expect("item").sensitive);
    assert!(w.ctl.store().key_ring_exists().expect("ring"), "key made");
    assert!(
        !w.ctl.store().has_plain_sensitive().expect("scan"),
        "never stored in plain text"
    );
}

#[test]
fn a_secret_is_skipped_and_counted_when_the_machine_has_no_key_protection() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(
        &dir,
        &[
            ("ok.txt", &b"fine"[..]),
            ("key.txt", &b"AKIAIOSFODNN7EXAMPLE"[..]),
        ],
    );
    let mut w = world();
    w.ctl.explorer_save(&batch(SaveMode::Files, &paths, 0));
    assert_eq!(w.ctl.view().rows.len(), 5, "only the plain file");
    assert_eq!(
        w.ctl.view().toast.expect("toast").message,
        ToastMessage::AddedSomeFilesText {
            list: "Replies".into()
        }
    );
    assert!(!w.ctl.store().has_plain_sensitive().expect("scan"));
}

#[test]
fn only_secrets_with_no_key_protection_save_nothing_and_say_so() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(&dir, &[("key.txt", b"AKIAIOSFODNN7EXAMPLE")]);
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
fn a_locked_library_saves_the_plain_files_with_undo_and_counts_the_secrets() {
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(
        &dir,
        &[
            ("a.txt", &b"one"[..]),
            ("key.txt", &b"AKIAIOSFODNN7EXAMPLE"[..]),
            ("b.txt", &b"two"[..]),
        ],
    );
    let mut w = keyed_world();
    lock_behind_password(&mut w);
    w.ctl.explorer_save(&batch(SaveMode::Files, &paths, 0));
    assert_eq!(&texts(&w)[..2], ["a.txt", "b.txt"]);
    let toast = w.ctl.view().toast.expect("toast");
    assert_eq!(
        toast.message,
        ToastMessage::AddedSomeFilesText {
            list: "Replies".into()
        }
    );
    assert!(toast.undo, "the batch has its Undo step");
    w.ctl.undo();
    assert_eq!(w.ctl.view().rows.len(), 4, "one Undo removes both");
}

/// Owner, 2026-12-20: a file's path saved from Explorer "saved to the top of My Snippets ...
/// while the Panel was on the Colours picker tab". With a palette shown, the save goes to an
/// ordinary list of the same board and the toast names it; a palette never gets text.
#[test]
fn a_save_while_the_panel_shows_a_palette_goes_to_an_ordinary_list_and_names_it() {
    use crate::controller::colour_ctl::SaveTarget;
    let dir = tempfile::tempdir().expect("dir");
    let paths = files_in(&dir, &[("notes.txt", b"remember this")]);
    let mut w = world();
    assert!(w.ctl.save_colour(
        snipdeck_colour::Rgba8::rgb(58, 123, 213),
        SaveTarget::NewPalette
    ));
    let palette = w.ctl.colour_save_targets().last().expect("palette").id;
    let tab = w
        .ctl
        .view()
        .tabs
        .iter()
        .position(|t| t.palette)
        .expect("the palette's tab");
    w.ctl.select_tab(tab);
    let before = w.ctl.store().items(palette).expect("items").len();
    w.ctl.explorer_save(&batch(SaveMode::Paths, &paths, 0));
    assert_eq!(
        w.ctl.store().items(palette).expect("items").len(),
        before,
        "nothing lands in the palette"
    );
    let toast = w.ctl.view().toast.expect("toast");
    let ToastMessage::AddedTo { list, count: 1 } = toast.message else {
        panic!("{:?}", toast.message);
    };
    let store = w.ctl.store();
    let home = store
        .boards()
        .expect("boards")
        .iter()
        .flat_map(|b| store.lists(b.id).expect("lists"))
        .find(|l| l.name.as_str() == list)
        .expect("the named list exists");
    assert_ne!(home.view, snipdeck_core::ListView::Palette);
    assert!(toast.undo, "{list}");
}

#[test]
fn an_animated_picture_is_saved_as_a_file_item_with_its_bytes() {
    let dir = tempfile::tempdir().expect("dir");
    let gif = crate::picture::samples::two_frame_gif([255, 0, 0, 255], [0, 0, 255, 255]);
    let paths = files_in(&dir, &[("spin.gif", gif.as_slice())]);
    let mut w = world();
    w.ctl.explorer_save(&batch(SaveMode::Files, &paths, 0));
    let view = w.ctl.view();
    assert_eq!(view.rows[0].kind, ItemKind::File);
    assert_eq!(view.rows[0].title, "spin.gif");
    let formats = w.ctl.store().formats(view.rows[0].id).expect("formats");
    let Some(Format::Files(files)) = formats.iter().next() else {
        panic!("{formats:?}");
    };
    let held = w.ctl.store().read(files[0].content()).expect("read");
    assert_eq!(held.as_ref(), gif.as_slice(), "every frame");
    assert_eq!(
        view.toast.expect("toast").message,
        ToastMessage::AddedTo {
            list: "Replies".into(),
            count: 1
        },
        "the file is kept whole: nothing was saved as text"
    );
}
