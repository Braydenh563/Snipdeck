//! The item editor's controller half, without a window: opening it, the checks on Save, the
//! write for every kind, the library key made on the first sensitive item, drafts, the read-only
//! viewer for large text. Over the demo library, the platform fakes, a
//! frozen clock and a temporary data folder. The window itself is covered by `editor_window.rs`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::{cell::RefCell, fs, path::Path, rc::Rc};

use snipdeck_app::{
    controller::{Controller, Effect, MainAction, Services},
    demo,
    drafts::{Draft, DraftKey, Drafts},
    host::{FakeTargets, FixedClock},
    item_editor::{
        DRAFT_TEXT_MAX_BYTES, EditorInput, EditorProblem, ItemEditorView, MAX_TEXT_BYTES, Origin,
        PART_BYTES, SaveFailure,
    },
    item_preview::PreviewWords,
    moment_format::MomentFormat,
    settings::Settings,
    toast::{ToastKind, ToastMessage},
};
use snipdeck_core::{
    CaseMode, Content, Format, FormatKind, Formats, Inline, Item, ItemId, ItemKind, ItemLabel,
    Placement, Timestamp, TriggerEnd, TriggerOptions,
};
use snipdeck_platform::{
    file_dialog::{FakeFilePicker, PickKind},
    testing::{FakeClipboard, FakeKeyboard, FakeTiming},
};
use snipdeck_store::{
    BlobStore, BoardRepo, ItemRepo, ListRepo, Store, TagRepo, TrashRepo, TriggerRepo,
};

#[path = "support/mod.rs"]
mod support;
use support::{SharedProvider, assert_no_plaintext};

type Ctl = Controller<Store, FakeClipboard, FakeKeyboard, FakeTiming>;

fn now() -> Timestamp {
    "2026-10-17T10:30:00Z".parse().expect("timestamp")
}

struct Rig {
    ctl: Ctl,
    clock: FixedClock,
    dir: tempfile::TempDir,
}

fn controller(
    store: Store,
    dir: &Path,
    provider: &SharedProvider,
    with_keys: bool,
) -> (Ctl, FixedClock) {
    let clock = FixedClock::new(now());
    let mut ctl = Controller::new(
        store,
        Services {
            clipboard: FakeClipboard::default(),
            keyboard: FakeKeyboard::default(),
            timing: FakeTiming::default(),
        },
        Box::new(FakeTargets::new(Some(demo::target()))),
        Box::new(clock.clone()),
        // One date format on every PC, not this one's regional format.
        Settings {
            date_format: MomentFormat::default()
                .with_custom("%Y-%m-%d")
                .expect("a format"),
            ..Settings::default()
        },
    )
    .expect("controller");
    ctl.set_drafts(Drafts::in_data_dir(dir));
    if with_keys {
        ctl.set_key_provider(Box::new(provider.clone()));
    }
    (ctl, clock)
}

fn rig() -> Rig {
    let dir = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let (ctl, clock) = controller(
        demo::store(now()).expect("demo"),
        dir.path(),
        &provider,
        true,
    );
    Rig { ctl, clock, dir }
}

fn id_of(ctl: &Ctl, title: &str) -> ItemId {
    ctl.store()
        .all_items()
        .expect("items")
        .into_iter()
        .find(|i| i.title == title)
        .unwrap_or_else(|| panic!("no item {title}"))
        .id
}

fn view(ctl: &Ctl) -> ItemEditorView {
    ctl.item_editor_view().expect("an editor is open")
}

fn toast(ctl: &Ctl) -> ToastMessage {
    ctl.view().toast.expect("a toast").message
}

fn text_of(ctl: &Ctl, id: ItemId) -> String {
    snipdeck_app::usecase::item_text(ctl.store(), id)
        .expect("text")
        .expect("some text")
}

/// The input a window would send after the user typed `title` and `content`.
fn typed(view: &ItemEditorView, title: &str, content: &str) -> EditorInput {
    EditorInput {
        title: title.to_owned(),
        content: content.to_owned(),
        ..view.fields.clone()
    }
}

fn save_new(ctl: &mut Ctl, kind: ItemKind, title: &str, content: &str) -> ItemId {
    ctl.open_new_item(Origin::Main);
    let v = view(ctl);
    let input = EditorInput {
        kind,
        ..typed(&v, title, content)
    };
    ctl.item_editor_save(&input);
    assert!(
        !ctl.item_editor_open(),
        "saved: {:?}",
        ctl.item_editor_view()
            .map(|v| (v.title_problem, v.content_problem, v.banner))
    );
    id_of(ctl, title)
}

// ---- Opening -----------------------------------------------------------------------------------

#[test]
fn a_new_item_starts_in_the_list_the_origin_shows_with_that_boards_lists_to_choose_from() {
    let mut r = rig();
    r.ctl.open_new_item(Origin::Panel);
    let v = view(&r.ctl);
    assert!(v.is_new);
    assert_eq!(v.fields.kind, ItemKind::Text);
    assert_eq!(v.list_names, ["Email replies", "Addresses", "Code"]);
    assert_eq!(v.fields.list_index, 0, "the Panel's first tab");
    assert_eq!(
        (v.fields.title.as_str(), v.fields.content.as_str()),
        ("", "")
    );
    assert!(!v.can_browse, "no file dialog was given");
    assert!(!v.restored);

    r.ctl.item_editor_cancel();
    let screen = r.ctl.main_screen();
    let code = screen
        .lists
        .iter()
        .find(|l| l.name == "Code")
        .expect("Code")
        .id;
    r.ctl
        .main_open(snipdeck_app::main_window::Section::List(code));
    r.ctl.open_new_item(Origin::Main);
    assert_eq!(
        view(&r.ctl).fields.list_index,
        2,
        "the Main window's open list"
    );
}

#[test]
fn a_second_request_brings_the_open_editor_forward_and_keeps_it() {
    let mut r = rig();
    r.ctl.open_new_item(Origin::Main);
    let first = view(&r.ctl);
    r.ctl.open_item_editor(id_of(&r.ctl, "Office"));
    let second = view(&r.ctl);
    assert!(second.is_new, "still the new-item editor");
    assert_eq!(second.seq, first.seq);
    assert_eq!(second.raise, first.raise + 1, "asked to come to the front");
    r.ctl.open_new_item(Origin::Panel);
    assert_eq!(view(&r.ctl).raise, first.raise + 2);
}

#[test]
fn asking_for_another_item_says_which_one_is_open() {
    let another = |open: &str, asked: &str| {
        Some(EditorProblem::AnotherOpen {
            open: open.to_owned(),
            asked: asked.to_owned(),
        })
    };
    let mut r = rig();
    let office = id_of(&r.ctl, "Office");
    r.ctl.open_new_item(Origin::Main);
    let other = {
        let v = view(&r.ctl);
        r.ctl.item_editor_save(&typed(&v, "Second", "text"));
        id_of(&r.ctl, "Second")
    };
    r.ctl.open_item_editor(office);
    r.ctl.open_item_editor(office);
    assert_eq!(view(&r.ctl).banner, None, "the same item: nothing to say");
    r.ctl.open_item_editor(other);
    assert_eq!(view(&r.ctl).fields.title, "Office");
    assert_eq!(view(&r.ctl).banner, another("Office", "Second"));
    r.ctl.open_new_item(Origin::Main);
    assert_eq!(view(&r.ctl).banner, another("Office", ""));
    // Asked for the open one again: the line has done its work.
    r.ctl.open_item_editor(office);
    assert_eq!(view(&r.ctl).banner, None);
    r.ctl.item_editor_cancel();

    r.ctl.open_new_item(Origin::Main);
    r.ctl.open_new_item(Origin::Main);
    assert_eq!(view(&r.ctl).banner, None);
    r.ctl
        .open_new_item_with(Origin::Main, "more", "", None, false);
    assert_eq!(
        view(&r.ctl).banner,
        another("", ""),
        "its text was not taken"
    );
    r.ctl.toggle_item_sensitive(other);
    assert_eq!(view(&r.ctl).banner, another("", "Second"));
}

#[test]
fn a_library_with_no_list_says_so_instead_of_opening() {
    let dir = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let (mut ctl, _) = controller(
        Store::open_in_memory().expect("store"),
        dir.path(),
        &provider,
        true,
    );
    ctl.open_new_item(Origin::Panel);
    assert!(!ctl.item_editor_open());
    assert_eq!(toast(&ctl), ToastMessage::NoListToSave);
}

#[test]
fn edit_opens_the_item_with_its_fields_and_the_main_window_and_picker_ask_the_same_way() {
    let mut r = rig();
    let office = id_of(&r.ctl, "Office");
    r.ctl.open_item_editor(office);
    let v = view(&r.ctl);
    assert!(!v.is_new);
    assert_eq!(v.fields.title, "Office");
    assert_eq!(
        v.fields.content,
        "Level 4, 100 St Georges Terrace, Perth WA 6000"
    );
    assert_eq!(v.list_names[v.fields.list_index], "Addresses");
    r.ctl.item_editor_cancel();
    assert!(!r.ctl.item_editor_open());

    // The Main window's Edit.
    let screen = r.ctl.main_screen();
    let row = screen
        .rows
        .iter()
        .position(|r| r.title == "Out of office")
        .expect("row");
    r.ctl.main_action(MainAction::Edit, row);
    assert_eq!(view(&r.ctl).fields.title, "Out of office");
    r.ctl.item_editor_cancel();

    // Ctrl+E in the Picker closes it and edits that result.
    r.ctl.open_picker();
    r.ctl.picker_query("Shopping");
    r.ctl.picker_edit(0);
    assert!(r.ctl.picker().is_none(), "the Picker closed");
    assert_eq!(view(&r.ctl).fields.title, "Shopping list");
    // Nothing happens for a row that is not there.
    r.ctl.item_editor_cancel();
    r.ctl.open_picker();
    r.ctl.picker_edit(99);
    assert!(!r.ctl.item_editor_open());
    assert!(r.ctl.picker().is_some());
}

#[test]
fn an_items_colour_label_is_saved_read_back_and_cleared_by_none() {
    let mut r = rig();
    let office = id_of(&r.ctl, "Office");
    r.ctl.open_item_editor(office);
    assert_eq!(view(&r.ctl).fields.label, None, "unlabelled to start");
    r.ctl.item_editor_save(&EditorInput {
        label: Some(ItemLabel::Violet),
        ..view(&r.ctl).fields
    });
    assert!(!r.ctl.item_editor_open());
    assert_eq!(
        r.ctl.store().item(office).expect("item").label,
        Some(ItemLabel::Violet)
    );
    r.ctl.open_item_editor(office);
    assert_eq!(view(&r.ctl).fields.label, Some(ItemLabel::Violet));
    r.ctl.item_editor_save(&EditorInput {
        label: None,
        ..view(&r.ctl).fields
    });
    assert_eq!(r.ctl.store().item(office).expect("item").label, None);
}

#[test]
fn a_new_items_label_is_kept_in_its_draft() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    {
        let mut ctl = on_disk(&provider, true, data.path());
        ctl.open_new_item(Origin::Main);
        let v = view(&ctl);
        ctl.item_editor_autosave(&EditorInput {
            label: Some(ItemLabel::Amber),
            ..typed(&v, "Unsaved", "text")
        });
    }
    let mut ctl = on_disk(&provider, true, data.path());
    ctl.open_new_item(Origin::Main);
    let v = view(&ctl);
    assert!(v.restored);
    assert_eq!(v.fields.label, Some(ItemLabel::Amber));
}

#[test]
fn an_item_that_is_gone_is_a_toast_not_an_editor() {
    let mut r = rig();
    r.ctl.open_item_editor(ItemId::generate());
    assert!(!r.ctl.item_editor_open());
    assert_eq!(toast(&r.ctl), ToastMessage::ItemGone);
}

// ---- Saving each kind --------------------------------------------------------------------------

#[test]
fn a_new_text_item_is_saved_at_the_top_with_its_preview_and_a_toast() {
    let mut r = rig();
    let id = save_new(
        &mut r.ctl,
        ItemKind::Text,
        "Greeting",
        "  Hello there\nsecond line",
    );
    let item = r.ctl.store().item(id).expect("item");
    assert_eq!(item.kind, ItemKind::Text);
    assert_eq!(item.preview, "Hello there\nsecond line");
    assert!(!item.sensitive);
    assert_eq!(item.created_at, now());
    assert_eq!(text_of(&r.ctl, id), "  Hello there\nsecond line");
    let first = r.ctl.store().items(item.list_id).expect("items")[0].id;
    assert_eq!(first, id, "new items go to the top");
    let t = r.ctl.view().toast.expect("toast");
    assert_eq!(t.kind, ToastKind::Success);
    assert_eq!(
        t.message,
        ToastMessage::Saved {
            list: "Email replies".into()
        }
    );
    // The Panel shows it at once.
    assert_eq!(r.ctl.view().rows[0].title, "Greeting");
}

#[test]
fn code_link_and_template_items_round_trip() {
    let mut r = rig();
    let code = save_new(&mut r.ctl, ItemKind::Code, "Snippet", "fn main() {}\n");
    assert_eq!(r.ctl.store().item(code).expect("item").kind, ItemKind::Code);
    assert_eq!(text_of(&r.ctl, code), "fn main() {}\n");

    let link = save_new(
        &mut r.ctl,
        ItemKind::Link,
        "Site",
        "  https://example.com/a  ",
    );
    assert_eq!(r.ctl.store().item(link).expect("item").kind, ItemKind::Link);
    assert_eq!(text_of(&r.ctl, link), "https://example.com/a", "trimmed");

    let template = save_new(
        &mut r.ctl,
        ItemKind::Template,
        "Reminder",
        "Dear {field:Name}, today is {date}.",
    );
    assert_eq!(
        r.ctl.store().item(template).expect("item").kind,
        ItemKind::Template
    );
    assert_eq!(
        text_of(&r.ctl, template),
        "Dear {field:Name}, today is {date}."
    );
}

fn write(dir: &Path, name: &str, bytes: &[u8]) -> String {
    let path = dir.join(name);
    fs::write(&path, bytes).expect("write");
    path.to_str().expect("utf8").to_owned()
}

fn tiny_png() -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 2, 1);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    writer.write_image_data(&[9, 8, 7, 6, 5, 4]).expect("data");
    writer.finish().expect("finish");
    out
}

#[test]
fn a_new_image_item_keeps_its_own_copy_of_the_picture() {
    let mut r = rig();
    let files = tempfile::tempdir().expect("dir");
    let png = tiny_png();
    let path = write(files.path(), "logo.png", &png);
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&EditorInput {
        kind: ItemKind::Image,
        title: "Logo".into(),
        source_path: path,
        ..v.fields
    });
    assert!(!r.ctl.item_editor_open());
    let id = id_of(&r.ctl, "Logo");
    let item = r.ctl.store().item(id).expect("item");
    assert_eq!((item.kind, item.preview.as_str()), (ItemKind::Image, ""));
    let formats = r.ctl.store().formats(id).expect("formats");
    let Some(Format::Png(content)) = formats.get(FormatKind::Png) else {
        panic!("a png format")
    };
    assert_eq!(
        r.ctl.store().read(content).expect("read").as_ref(),
        png.as_slice()
    );
    // Deleting the original does not matter: Snipdeck holds its own copy.
    fs::remove_file(files.path().join("logo.png")).expect("remove");
    assert_eq!(
        r.ctl.store().read(content).expect("read").as_ref(),
        png.as_slice()
    );

    // Opening it again shows what it holds, and the kind cannot change.
    r.ctl.open_item_editor(id);
    let v = view(&r.ctl);
    let a = v.attachment.expect("attachment");
    assert_eq!(
        (a.kind, a.dimensions, a.bytes),
        (ItemKind::Image, Some((2, 1)), png.len() as u64)
    );
    assert!(a.preview.is_some());
}

#[test]
fn a_new_file_item_keeps_the_file_under_its_name() {
    let mut r = rig();
    let files = tempfile::tempdir().expect("dir");
    let path = write(files.path(), "invoice.pdf", b"%PDF-1.7 data");
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&EditorInput {
        kind: ItemKind::File,
        title: "Invoice".into(),
        source_path: format!("\"{path}\""),
        ..v.fields
    });
    assert!(!r.ctl.item_editor_open());
    let id = id_of(&r.ctl, "Invoice");
    let formats = r.ctl.store().formats(id).expect("formats");
    let Some(Format::Files(files)) = formats.get(FormatKind::Files) else {
        panic!("a files format")
    };
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].name(), "invoice.pdf");
    assert_eq!(
        r.ctl
            .store()
            .read(files[0].content())
            .expect("read")
            .as_ref(),
        b"%PDF-1.7 data"
    );
    r.ctl.open_item_editor(id);
    let a = view(&r.ctl).attachment.expect("attachment");
    assert_eq!((a.name.as_str(), a.files, a.bytes), ("invoice.pdf", 1, 13));
}

#[test]
fn a_bad_file_is_refused_with_the_reason_and_nothing_is_saved() {
    let mut r = rig();
    let files = tempfile::tempdir().expect("dir");
    let before = r.ctl.store().all_items().expect("items").len();
    let sparse = files.path().join("huge.bin");
    let f = fs::File::create(&sparse).expect("file");
    f.set_len(snipdeck_portable::Limits::default().max_entry_bytes + 1)
        .expect("len");
    let not_png = write(files.path(), "pic.png", b"definitely not a png");
    let cases = [
        (ItemKind::File, String::new(), EditorProblem::SourceEmpty),
        (
            ItemKind::File,
            files
                .path()
                .join("nope.txt")
                .to_str()
                .expect("utf8")
                .to_owned(),
            EditorProblem::SourceMissing,
        ),
        (
            ItemKind::File,
            files.path().to_str().expect("utf8").to_owned(),
            EditorProblem::SourceNotAFile,
        ),
        (
            ItemKind::File,
            sparse.to_str().expect("utf8").to_owned(),
            EditorProblem::SourceTooLarge { max_mb: 64 },
        ),
        (ItemKind::Image, not_png, EditorProblem::SourceNotPicture),
    ];
    for (kind, path, problem) in cases {
        r.ctl.open_new_item(Origin::Main);
        let v = view(&r.ctl);
        r.ctl.item_editor_save(&EditorInput {
            kind,
            source_path: path,
            ..v.fields
        });
        assert_eq!(
            view(&r.ctl).source_problem,
            Some(problem.clone()),
            "{problem:?}"
        );
        assert!(r.ctl.item_editor_open(), "the editor stays open");
        r.ctl.item_editor_edited();
        assert_eq!(view(&r.ctl).source_problem, None, "typing clears it");
        r.ctl.item_editor_cancel();
    }
    assert_eq!(r.ctl.store().all_items().expect("items").len(), before);
}

// ---- Pictures of other formats, and replacing what an item holds -------------------------------

/// A PNG of noise: it does not compress, so it is held as a blob file (over 64 KB).
fn noise_png(seed: u32) -> Vec<u8> {
    let mut state = seed;
    let data: Vec<u8> = std::iter::repeat_with(|| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        state.to_be_bytes()[0]
    })
    .take(200 * 200 * 3)
    .collect();
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 200, 200);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    writer.write_image_data(&data).expect("data");
    writer.finish().expect("finish");
    assert!(out.len() > snipdeck_core::INLINE_LIMIT, "a blob");
    out
}

/// A 3 x 2 BMP.
fn bmp() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(3, 2, image::Rgb([200, 100, 50]))
        .write_to(&mut out, image::ImageFormat::Bmp)
        .expect("bmp");
    out.into_inner()
}

/// The bytes of the one picture or file item `id` holds.
fn held(ctl: &Ctl, id: ItemId) -> Vec<u8> {
    let formats = ctl.store().formats(id).expect("formats");
    let content = match formats.iter().next() {
        Some(Format::Png(content)) => content,
        Some(Format::Files(files)) => files[0].content(),
        other => panic!("not a picture or file: {other:?}"),
    };
    ctl.store().read(content).expect("read").into_owned()
}

fn save_attachment(ctl: &mut Ctl, kind: ItemKind, title: &str, path: &str) -> ItemId {
    ctl.open_new_item(Origin::Main);
    let v = view(ctl);
    ctl.item_editor_save(&EditorInput {
        kind,
        title: title.into(),
        source_path: path.to_owned(),
        ..v.fields
    });
    assert!(!ctl.item_editor_open(), "saved");
    id_of(ctl, title)
}

fn replace(ctl: &mut Ctl, id: ItemId, path: &str) {
    ctl.open_item_editor(id);
    let v = view(ctl);
    ctl.item_editor_save(&EditorInput {
        source_path: path.to_owned(),
        ..v.fields
    });
}

#[test]
fn a_bmp_chosen_for_an_image_item_is_kept_as_a_png() {
    let mut r = rig();
    let files = tempfile::tempdir().expect("dir");
    let path = write(files.path(), "scan.bmp", &bmp());
    let id = save_attachment(&mut r.ctl, ItemKind::Image, "Scan", &path);
    assert!(held(&r.ctl, id).starts_with(b"\x89PNG"));
    r.ctl.open_item_editor(id);
    let a = view(&r.ctl).attachment.expect("attachment");
    assert_eq!((a.kind, a.dimensions), (ItemKind::Image, Some((3, 2))));
}

#[test]
fn the_picture_of_an_image_item_is_replaced_and_undo_brings_the_old_one_back() {
    let mut r = rig();
    let files = tempfile::tempdir().expect("dir");
    let (old, new) = (noise_png(1), noise_png(2));
    let id = save_attachment(
        &mut r.ctl,
        ItemKind::Image,
        "Logo",
        &write(files.path(), "old.png", &old),
    );
    let before = r.ctl.store().item(id).expect("item");
    r.clock
        .set("2026-10-17T10:31:00Z".parse().expect("timestamp"));
    replace(&mut r.ctl, id, &write(files.path(), "new.png", &new));
    assert!(!r.ctl.item_editor_open());
    assert_eq!(held(&r.ctl, id), new);
    let after = r.ctl.store().item(id).expect("item");
    assert_eq!(
        (after.kind, after.title.as_str()),
        (ItemKind::Image, "Logo")
    );
    assert!(
        after.updated_at > before.updated_at,
        "the thumbnail is redrawn"
    );
    r.ctl.undo();
    assert_eq!(held(&r.ctl, id), old, "Undo");
    r.ctl.redo();
    assert_eq!(held(&r.ctl, id), new, "Redo");
    r.ctl.undo();
    assert_eq!(held(&r.ctl, id), old, "Undo again");
}

#[test]
fn a_replacement_picture_of_another_format_is_converted() {
    let mut r = rig();
    let files = tempfile::tempdir().expect("dir");
    let id = save_attachment(
        &mut r.ctl,
        ItemKind::Image,
        "Logo",
        &write(files.path(), "old.png", &tiny_png()),
    );
    replace(&mut r.ctl, id, &write(files.path(), "new.bmp", &bmp()));
    r.ctl.open_item_editor(id);
    let a = view(&r.ctl).attachment.expect("attachment");
    assert_eq!(a.dimensions, Some((3, 2)));
    assert!(held(&r.ctl, id).starts_with(b"\x89PNG"));
}

#[test]
fn the_file_of_a_file_item_is_replaced_and_undo_brings_the_old_one_back() {
    let mut r = rig();
    let files = tempfile::tempdir().expect("dir");
    let id = save_attachment(
        &mut r.ctl,
        ItemKind::File,
        "Price list",
        &write(files.path(), "prices-2025.pdf", b"old prices"),
    );
    replace(
        &mut r.ctl,
        id,
        &write(files.path(), "prices-2026.pdf", b"new prices"),
    );
    r.ctl.open_item_editor(id);
    let a = view(&r.ctl).attachment.expect("attachment");
    assert_eq!((a.name.as_str(), a.files), ("prices-2026.pdf", 1));
    assert_eq!(held(&r.ctl, id), b"new prices");
    r.ctl.item_editor_cancel();
    r.ctl.undo();
    assert_eq!(held(&r.ctl, id), b"old prices");
    r.ctl.open_item_editor(id);
    let a = view(&r.ctl).attachment.expect("attachment");
    assert_eq!(a.name, "prices-2025.pdf");
}

#[test]
fn saving_an_attachment_item_with_no_new_path_keeps_what_it_holds() {
    let mut r = rig();
    let files = tempfile::tempdir().expect("dir");
    let id = save_attachment(
        &mut r.ctl,
        ItemKind::File,
        "Notes",
        &write(files.path(), "notes.bin", b"data"),
    );
    r.ctl.open_item_editor(id);
    let v = view(&r.ctl);
    assert_eq!(v.fields.source_path, "");
    r.ctl.item_editor_save(&EditorInput {
        title: "Renamed".into(),
        source_path: "  \"\" ".into(),
        ..v.fields
    });
    assert!(!r.ctl.item_editor_open());
    assert_eq!(r.ctl.store().item(id).expect("item").title, "Renamed");
    assert_eq!(held(&r.ctl, id), b"data");
}

#[test]
fn a_refused_replacement_keeps_the_item_as_it_was() {
    let mut r = rig();
    let files = tempfile::tempdir().expect("dir");
    let id = save_attachment(
        &mut r.ctl,
        ItemKind::Image,
        "Logo",
        &write(files.path(), "old.png", &tiny_png()),
    );
    let whole = noise_png(3);
    let cut = write(files.path(), "cut.png", &whole[..whole.len() / 2]);
    replace(&mut r.ctl, id, &cut);
    assert!(r.ctl.item_editor_open(), "the editor stays open");
    assert_eq!(
        view(&r.ctl).source_problem,
        Some(EditorProblem::SourcePictureDamaged)
    );
    assert_eq!(held(&r.ctl, id), tiny_png());
}

#[test]
fn a_chosen_replacement_is_kept_in_the_draft() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let files = tempfile::tempdir().expect("dir");
    let old = write(files.path(), "old.bin", b"old");
    let new = write(files.path(), "new.bin", b"new");
    let id = {
        let mut ctl = on_disk(&provider, true, data.path());
        let id = save_attachment(&mut ctl, ItemKind::File, "Notes", &old);
        ctl.open_item_editor(id);
        let v = view(&ctl);
        ctl.item_editor_autosave(&EditorInput {
            source_path: new.clone(),
            ..v.fields
        });
        id
    };
    let mut ctl = on_disk(&provider, true, data.path());
    ctl.open_item_editor(id);
    let v = view(&ctl);
    assert!(v.restored);
    assert_eq!(v.fields.source_path, new);
}

#[test]
fn replacing_the_picture_of_a_sensitive_item_keeps_it_sensitive() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let files = tempfile::tempdir().expect("dir");
    // Only an older library or an import holds one: the editor cannot make it.
    let id = {
        let mut store = Store::open(data.path()).expect("store");
        demo::seed(&mut store, now()).expect("seed");
        let list = store.all_items().expect("items")[0].list_id;
        let mut item = Item::new(list, "Card scan".into(), ItemKind::Image, now());
        item.sensitive = true;
        let png = Content::Inline(Inline::new(tiny_png()).expect("inline"));
        let formats = Formats::new(vec![Format::Png(png)]).expect("formats");
        store
            .insert_item(&item, &formats, Placement::Last)
            .expect("item");
        item.id
    };
    let mut ctl = on_disk(&provider, true, data.path());
    ctl.unlock_library();
    let new = noise_png(5);
    replace(&mut ctl, id, &write(files.path(), "new.png", &new));
    assert!(!ctl.item_editor_open(), "saved");
    assert_eq!(held(&ctl, id), new);
    assert!(ctl.store().item(id).expect("item").sensitive);
    assert_no_plaintext(data.path(), &[&new[new.len() - 64..]]);
}

/// Removes every file under `dir` whose content is `bytes`, and says how many there were.
fn remove_files_holding(dir: &Path, bytes: &[u8]) -> usize {
    let mut removed = 0;
    for entry in std::fs::read_dir(dir)
        .expect("dir")
        .map(|e| e.expect("entry"))
    {
        let path = entry.path();
        if path.is_dir() {
            removed += remove_files_holding(&path, bytes);
        } else if std::fs::read(&path).is_ok_and(|b| b == bytes) {
            std::fs::remove_file(&path).expect("removed");
            removed += 1;
        }
    }
    removed
}

#[test]
fn undo_says_so_when_the_replaced_picture_could_not_be_kept() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let files = tempfile::tempdir().expect("dir");
    let mut ctl = on_disk(&provider, true, data.path());
    let (old, new) = (noise_png(6), noise_png(7));
    let id = save_attachment(
        &mut ctl,
        ItemKind::Image,
        "Logo",
        &write(files.path(), "old.png", &old),
    );
    ctl.open_item_editor(id);
    let v = view(&ctl);
    assert_eq!(remove_files_holding(data.path(), &old), 1, "the blob file");
    ctl.item_editor_save(&EditorInput {
        source_path: write(files.path(), "new.png", &new),
        ..v.fields
    });
    assert!(!ctl.item_editor_open(), "saved");
    ctl.undo();
    assert_eq!(toast(&ctl), ToastMessage::UndoStopped);
    assert_eq!(held(&ctl, id), new);
}

// ---- Checks ------------------------------------------------------------------------------------

#[test]
fn fields_that_fail_the_checks_stay_open_with_the_reason() {
    let mut r = rig();
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    let save = |r: &mut Rig, kind, title: &str, content: &str| {
        let v = view(&r.ctl);
        r.ctl.item_editor_save(&EditorInput {
            kind,
            ..typed(&v, title, content)
        });
        view(&r.ctl)
    };
    assert_eq!(
        save(&mut r, ItemKind::Text, "", "  \n").content_problem,
        Some(EditorProblem::ContentEmpty)
    );
    assert_eq!(
        save(&mut r, ItemKind::Link, "", "example").content_problem,
        Some(EditorProblem::LinkNeedsScheme)
    );
    assert_eq!(
        save(&mut r, ItemKind::Link, "", "https://a b").content_problem,
        Some(EditorProblem::LinkHasSpace)
    );
    assert!(matches!(
        save(&mut r, ItemKind::Template, "", "Hello {nope}").content_problem,
        Some(EditorProblem::Template(_))
    ));
    assert_eq!(
        save(&mut r, ItemKind::Text, "", &"a".repeat(MAX_TEXT_BYTES + 1)).content_problem,
        Some(EditorProblem::ContentTooLong { max_kb: 5120 })
    );
    let both = save(&mut r, ItemKind::Text, &"t".repeat(201), "");
    assert_eq!(
        both.title_problem,
        Some(EditorProblem::TitleTooLong { max: 200 })
    );
    assert_eq!(
        both.content_problem,
        Some(EditorProblem::ContentEmpty),
        "every problem is reported at once"
    );
    assert_eq!(v.seq, both.seq, "still the same editor");
    assert_eq!(r.ctl.store().all_items().expect("items").len(), 11);
}

#[test]
fn a_free_user_marking_an_item_sensitive_gets_it_encrypted_like_everyone() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let mut ctl = on_disk(&provider, true, data.path());
    assert!(!ctl.store().key_ring_exists().expect("ring"));
    let id = save_sensitive(&mut ctl, "Pin", SECRET);
    assert!(
        ctl.store().key_ring_exists().expect("ring"),
        "the key is made on first use"
    );
    assert!(ctl.store().is_unlocked());
    let item = ctl.store().item(id).expect("item");
    assert!(item.sensitive);
    assert_eq!(item.preview, "", "a sensitive item has no preview");
    assert_eq!(text_of(&ctl, id), SECRET, "reads back while unlocked");
    // The database, its log and the drafts folder never saw the text.
    assert_no_plaintext(data.path(), &[SECRET.as_bytes()]);
}

// ---- Editing -----------------------------------------------------------------------------------

#[test]
fn editing_changes_the_text_title_list_and_tags_and_leaves_the_use_count() {
    let mut r = rig();
    let id = id_of(&r.ctl, "Office");
    r.ctl.use_item(id, snipdeck_core::UseMode::Copy);
    r.clock.set("2026-10-17T11:00:00Z".parse().expect("time"));
    r.ctl.open_item_editor(id);
    let v = view(&r.ctl);
    assert_eq!(
        v.tags.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(),
        Vec::<&str>::new()
    );
    r.ctl.item_editor_tag_added("Work");
    r.ctl.item_editor_tag_added("work");
    assert_eq!(
        view(&r.ctl).tags,
        [("Work".to_owned(), true)],
        "one tag, any letter case"
    );
    r.ctl.item_editor_tag_added("  ");
    assert!(matches!(view(&r.ctl).banner, Some(EditorProblem::Tag(_))));
    r.ctl.item_editor_save(&EditorInput {
        title: "Perth office".into(),
        content: "Level 5".into(),
        list_index: 0,
        ..v.fields
    });
    assert!(!r.ctl.item_editor_open());
    let item = r.ctl.store().item(id).expect("item");
    assert_eq!(item.title, "Perth office");
    assert_eq!(item.preview, "Level 5");
    assert_eq!(item.use_count, 1, "editing does not touch the count");
    assert_eq!(
        item.updated_at,
        "2026-10-17T11:00:00Z".parse().expect("time")
    );
    assert_eq!(text_of(&r.ctl, id), "Level 5");
    let tag = r.ctl.store().tags().expect("tags");
    assert_eq!(tag.len(), 1);
    assert!(item.tags.contains(&tag[0].id), "the new tag is on the item");
    let replies = r.ctl.store().list(item.list_id).expect("list");
    assert_eq!(
        replies.name.as_str(),
        "Email replies",
        "moved to the chosen list"
    );
}

#[test]
fn a_new_tag_that_is_unticked_before_saving_is_never_made() {
    let mut r = rig();
    r.ctl.open_new_item(Origin::Main);
    r.ctl.item_editor_tag_added("temp");
    r.ctl.item_editor_tag_toggled(0);
    assert!(view(&r.ctl).tags.is_empty(), "forgotten");
    r.ctl.item_editor_tag_added("keep");
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "T", "x"));
    let tags: Vec<String> = r
        .ctl
        .store()
        .tags()
        .expect("tags")
        .iter()
        .map(|t| t.name.as_str().to_owned())
        .collect();
    assert_eq!(tags, ["keep"]);
}

#[test]
fn changing_only_the_title_keeps_the_other_formats_of_a_rich_item() {
    let r = rig();
    let list = r.ctl.store().all_items().expect("items")[0].list_id;
    let mut item = Item::new(list, "Rich".into(), ItemKind::Text, now());
    item.preview = "bold".into();
    let text = Content::Inline(Inline::new(b"bold".to_vec()).expect("inline"));
    let html = Content::Inline(Inline::new(b"<b>bold</b>".to_vec()).expect("inline"));
    let formats = Formats::new(vec![Format::Html(html), Format::Text(text)]).expect("formats");
    let mut store = Store::open_in_memory().expect("store");
    drop(r);
    // A fresh library with just that item.
    let board = snipdeck_core::Board::new(snipdeck_core::Name::new("B").expect("name"), now());
    snipdeck_store::BoardRepo::insert_board(&mut store, &board, Placement::Last).expect("board");
    let l = snipdeck_core::List::new(
        board.id,
        snipdeck_core::Name::new("L").expect("name"),
        now(),
    );
    store.insert_list(&l, Placement::Last).expect("list");
    item.list_id = l.id;
    store
        .insert_item(&item, &formats, Placement::Last)
        .expect("item");
    let dir = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let (mut ctl, _) = controller(store, dir.path(), &provider, true);
    ctl.open_item_editor(item.id);
    let v = view(&ctl);
    ctl.item_editor_save(&EditorInput {
        title: "Rich renamed".into(),
        ..v.fields
    });
    assert!(!ctl.item_editor_open());
    let kinds: Vec<FormatKind> = ctl
        .store()
        .formats(item.id)
        .expect("formats")
        .iter()
        .map(Format::kind)
        .collect();
    assert_eq!(kinds, [FormatKind::Html, FormatKind::Text], "untouched");
}

/// A library with one rich item "Rich" (text, HTML and RTF), opened in the editor.
fn rich_item_open() -> (Ctl, ItemId) {
    rich_item_open_with(b"<b>bold</b>")
}

/// [`rich_item_open`] with this HTML; large enough, it is held as a blob.
fn rich_item_open_with(html: &[u8]) -> (Ctl, ItemId) {
    let mut store = Store::open_in_memory().expect("store");
    let board = snipdeck_core::Board::new(snipdeck_core::Name::new("B").expect("name"), now());
    snipdeck_store::BoardRepo::insert_board(&mut store, &board, Placement::Last).expect("board");
    let l = snipdeck_core::List::new(
        board.id,
        snipdeck_core::Name::new("L").expect("name"),
        now(),
    );
    store.insert_list(&l, Placement::Last).expect("list");
    let mut item = Item::new(l.id, "Rich".into(), ItemKind::Text, now());
    item.preview = "bold".into();
    let inline = |b: &[u8]| Content::Inline(Inline::new(b.to_vec()).expect("inline"));
    let html = snipdeck_store::BlobStore::put(&mut store, html.to_vec()).expect("html");
    let formats = Formats::new(vec![
        Format::Text(inline(b"bold")),
        Format::Html(html),
        Format::Rtf(inline(b"{\\rtf1 bold}")),
    ])
    .expect("formats");
    store
        .insert_item(&item, &formats, Placement::Last)
        .expect("item");
    let dir = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let (mut ctl, _) = controller(store, dir.path(), &provider, true);
    std::mem::forget(dir);
    ctl.open_item_editor(item.id);
    (ctl, item.id)
}

fn kinds_of(ctl: &Ctl, id: ItemId) -> Vec<FormatKind> {
    ctl.store()
        .formats(id)
        .expect("formats")
        .iter()
        .map(Format::kind)
        .collect()
}

#[test]
fn an_undo_that_can_only_bring_back_the_text_says_so() {
    // More formatting than the whole history may hold is not kept for Undo.
    let too_much = snipdeck_app::history::HISTORY_BYTE_BUDGET + 1;
    let (mut ctl, id) = rich_item_open_with(&vec![b'x'; too_much]);
    let v = view(&ctl);
    ctl.item_editor_save(&EditorInput {
        content: "plain".into(),
        ..v.fields
    });
    // No sweep is needed: the save itself deletes the dropped HTML's file once it commits.
    ctl.undo();
    assert_eq!(
        toast(&ctl),
        ToastMessage::UndoneAsText {
            action: snipdeck_app::history::Action::Edit
        }
    );
    assert_eq!(kinds_of(&ctl, id), [FormatKind::Text]);
    assert_eq!(text_of(&ctl, id), "bold");
}

#[test]
fn editing_text_drops_formatting_after_the_notice() {
    let (mut ctl, id) = rich_item_open();
    let v = view(&ctl);
    assert!(v.formatted, "the editor knows to show the notice");
    assert_eq!(v.saved_text, "bold", "what the notice measures against");
    ctl.item_editor_save(&EditorInput {
        content: "bolder".into(),
        ..v.fields
    });
    assert!(!ctl.item_editor_open());
    assert_eq!(kinds_of(&ctl, id), [FormatKind::Text]);
    assert_eq!(text_of(&ctl, id), "bolder");
}

#[test]
fn remove_formatting_waits_for_save_and_is_one_undo_step() {
    let (mut ctl, id) = rich_item_open();
    ctl.item_editor_remove_formatting();
    assert!(ctl.item_editor_open(), "the editor stays open");
    assert!(!view(&ctl).formatted, "the notice and the action go");
    assert_eq!(
        kinds_of(&ctl, id),
        [FormatKind::Text, FormatKind::Html, FormatKind::Rtf],
        "nothing is stored until Save"
    );
    let v = view(&ctl);
    ctl.item_editor_save(&v.fields);
    assert!(!ctl.item_editor_open());
    assert_eq!(kinds_of(&ctl, id), [FormatKind::Text]);
    assert_eq!(text_of(&ctl, id), "bold");
    ctl.undo();
    assert_eq!(
        kinds_of(&ctl, id),
        [FormatKind::Text, FormatKind::Html, FormatKind::Rtf],
        "one Undo brings the formatting back"
    );
    ctl.redo();
    assert_eq!(
        kinds_of(&ctl, id),
        [FormatKind::Text],
        "and Redo drops it again"
    );
}

#[test]
fn cancelling_after_remove_formatting_keeps_the_formatting() {
    let (mut ctl, id) = rich_item_open();
    ctl.item_editor_remove_formatting();
    ctl.item_editor_cancel();
    assert_eq!(
        kinds_of(&ctl, id),
        [FormatKind::Text, FormatKind::Html, FormatKind::Rtf]
    );
    ctl.open_item_editor(id);
    assert!(view(&ctl).formatted, "the notice is back on the next open");
}

#[test]
fn a_sensitive_text_edit_is_a_step_that_undo_explains_instead_of_undoing_something_older() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let mut ctl = on_disk(&provider, true, data.path());
    let id = save_sensitive(&mut ctl, "Vault code", SECRET);
    // An older step the barrier must not hide or undo.
    ctl.open_item_editor(id);
    let v = view(&ctl);
    ctl.item_editor_save(&typed(&v, "Vault code", "another-secret-99"));
    assert_eq!(text_of(&ctl, id), "another-secret-99");
    ctl.undo();
    assert_eq!(toast(&ctl), ToastMessage::UndoStopped);
    assert_eq!(
        text_of(&ctl, id),
        "another-secret-99",
        "the text stays: it was not kept"
    );
    assert!(
        ctl.store().item(id).is_ok(),
        "and nothing older was undone: the item is still there"
    );
    // AUDIT3 H2: a second Undo must not take back an older snapshot of the same item.
    ctl.undo();
    assert_eq!(
        text_of(&ctl, id),
        "another-secret-99",
        "a second Undo leaves the secret alone"
    );
    assert!(ctl.store().item(id).is_ok());
    assert_no_plaintext(data.path(), &[b"another-secret-99"]);
}

/// Audit 4 M5: Undo of a new secret item does not erase it for good with no word: it goes to the
/// Trash and the toast says so.
#[test]
fn undoing_a_new_secret_item_moves_it_to_the_trash_and_says_so() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let mut ctl = on_disk(&provider, true, data.path());
    let id = save_sensitive(&mut ctl, "Vault code", SECRET);
    ctl.undo();
    assert_eq!(toast(&ctl), ToastMessage::ItemsTrashed { count: 1 });
    assert!(
        ctl.store()
            .trashed()
            .expect("trash")
            .iter()
            .any(|e| matches!(
                e.target,
                snipdeck_store::Trashable::Item(t) if t == id
            )),
        "the item is in the Trash, not gone"
    );
}

#[test]
fn an_edit_applies_only_the_fields_the_person_changed() {
    let dir = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let mut store = demo::store(now()).expect("demo");
    let tag = snipdeck_core::Tag::new(snipdeck_core::Name::new("late").expect("name"));
    store.insert_tag(&tag).expect("tag");
    let (mut ctl, _) = controller(store, dir.path(), &provider, true);
    let id = id_of(&ctl, "Office");
    ctl.open_item_editor(id);
    let v = view(&ctl);
    // Meanwhile the item gets a tag in the Main window.
    let screen = ctl.main_screen();
    let at = screen
        .rows
        .iter()
        .position(|r| r.title == "Office")
        .expect("row");
    ctl.main_action(MainAction::Tag, at);
    let index = ctl
        .main_screen()
        .tags
        .iter()
        .position(|t| t.id == tag.id)
        .expect("tag row");
    ctl.main_toggle_tag(index, true);
    assert!(ctl.store().item(id).expect("item").tags.contains(&tag.id));
    ctl.item_editor_save(&typed(&v, "Office 2", &v.fields.content));
    let item = ctl.store().item(id).expect("item");
    assert_eq!(item.title, "Office 2");
    assert!(
        item.tags.contains(&tag.id),
        "the tag added meanwhile is not taken off"
    );
}

#[test]
fn deleting_from_the_editor_moves_the_item_to_the_trash_with_undo() {
    let mut r = rig();
    let id = id_of(&r.ctl, "Office");
    r.ctl.open_item_editor(id);
    r.ctl.item_editor_delete();
    assert!(!r.ctl.item_editor_open());
    assert!(r.ctl.store().item(id).is_err(), "no longer live");
    let t = r.ctl.view().toast.expect("toast");
    assert!(t.undo);
    assert_eq!(t.message, ToastMessage::ItemsTrashed { count: 1 });
    r.ctl.main_undo();
    assert!(r.ctl.store().item(id).is_ok(), "Undo brought it back");
    // A new item has no Delete.
    r.ctl.open_new_item(Origin::Main);
    r.ctl.item_editor_delete();
    assert!(r.ctl.item_editor_open());
}

#[test]
fn a_write_that_fails_says_what_failed_and_changes_nothing() {
    let mut r = rig();
    let id = id_of(&r.ctl, "Office");
    r.ctl.open_item_editor(id);
    let v = view(&r.ctl);
    // The item is deleted from under the editor (here by the Main window's Delete).
    let screen = r.ctl.main_screen();
    let row = screen
        .rows
        .iter()
        .position(|row| row.title == "Office")
        .expect("row");
    r.ctl.main_action(MainAction::Delete, row);
    assert!(r.ctl.store().item(id).is_err());
    r.ctl.item_editor_save(&EditorInput {
        title: "Late".into(),
        ..v.fields
    });
    assert!(
        r.ctl.item_editor_open(),
        "the editor stays so nothing typed is lost"
    );
    assert_eq!(
        view(&r.ctl).banner,
        Some(EditorProblem::Save(SaveFailure::ItemGone))
    );
    assert_eq!(toast(&r.ctl), ToastMessage::ItemGone);
}

// ---- Sensitive items and the library key -------------------------------------------------------

/// A controller over the demo library kept on disk in `data` (seeded the first time), so a second
/// controller on the same folder is a restart.
fn on_disk(provider: &SharedProvider, with_keys: bool, data: &Path) -> Ctl {
    let mut store = Store::open(data).expect("store");
    if snipdeck_store::BoardRepo::boards(&store)
        .expect("boards")
        .is_empty()
    {
        demo::seed(&mut store, now()).expect("seed");
    }
    controller(store, data, provider, with_keys).0
}

const SECRET: &str = "ZQ9-correct-horse-battery";

fn save_sensitive(ctl: &mut Ctl, title: &str, secret: &str) -> ItemId {
    ctl.open_new_item(Origin::Main);
    let v = view(ctl);
    ctl.item_editor_save(&EditorInput {
        sensitive: true,
        ..typed(&v, title, secret)
    });
    assert!(
        !ctl.item_editor_open(),
        "saved: {:?}",
        ctl.item_editor_view().map(|v| v.banner)
    );
    id_of(ctl, title)
}

#[test]
fn the_first_sensitive_item_makes_the_key_silently_and_is_stored_encrypted() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let mut ctl = on_disk(&provider, true, data.path());
    assert!(!ctl.store().key_ring_exists().expect("ring"));
    let id = save_sensitive(&mut ctl, "Vault code", SECRET);
    assert!(
        ctl.store().key_ring_exists().expect("ring"),
        "made on first use"
    );
    assert!(ctl.store().is_unlocked());
    let item = ctl.store().item(id).expect("item");
    assert!(item.sensitive);
    assert_eq!(item.preview, "");
    assert_eq!(text_of(&ctl, id), SECRET, "reads back while unlocked");
    // The database, its log and the drafts folder never saw the text.
    assert_no_plaintext(data.path(), &[SECRET.as_bytes()]);
    // The toast is the ordinary one: no prompt, no mention of keys.
    assert_eq!(
        toast(&ctl),
        ToastMessage::Saved {
            list: "Email replies".into()
        }
    );
}

/// Runs an archive job and every job that follows it, as a worker would.
fn finish_archive(ctl: &mut Ctl, job: snipdeck_app::archive_job::ArchiveJob) {
    use snipdeck_app::controller::ArchiveEnd;
    if let ArchiveEnd::Again(next) = ctl.finish_archive(job.run()) {
        finish_archive(ctl, next);
    }
}

/// A sensitive Image or File item comes from an archive: the editor offers the switch for text
/// kinds only, so saving another field of one must leave the mark and the encryption alone.
#[test]
fn renaming_an_imported_sensitive_picture_or_file_keeps_it_sensitive_and_encrypted() {
    use snipdeck_app::controller::{Begun, ImportSource};
    let data = tempfile::tempdir().expect("dir");
    let elsewhere = tempfile::tempdir().expect("dir");
    let mut ctl = on_disk(&SharedProvider::new(), true, data.path());
    save_sensitive(&mut ctl, "Vault code", SECRET);

    // The archive: a picture and a file, both sensitive, sealed under this library's key.
    let png = tiny_png();
    let mut source = Store::open(elsewhere.path()).expect("store");
    demo::seed(&mut source, now()).expect("seed");
    let list = source.all_items().expect("items")[0].list_id;
    let picture = Format::Png(source.put(png.clone()).expect("put"));
    let paper = source.put(SECRET.as_bytes().to_vec()).expect("put");
    let paper = snipdeck_core::FileEntry::new("scan.txt", paper).expect("entry");
    for (title, kind, format) in [
        ("Passport photo", ItemKind::Image, picture),
        ("Passport scan", ItemKind::File, Format::Files(vec![paper])),
    ] {
        let mut item = Item::new(list, title.to_owned(), kind, now());
        item.sensitive = true;
        let formats = Formats::new(vec![format]).expect("formats");
        source
            .insert_item(&item, &formats, Placement::Last)
            .expect("insert");
    }
    let archive = elsewhere.path().join("vault.snipdeck");
    let key = ctl.store().duplicate_data_key().expect("key");
    snipdeck_portable::export_to_writer(
        &source,
        now(),
        &snipdeck_portable::ExportOptions {
            sensitive: snipdeck_portable::SensitivePolicy::Encrypt(&key),
            ..Default::default()
        },
        &mut fs::File::create(&archive).expect("archive"),
    )
    .expect("export");
    match ctl.begin_apply_import(&ImportSource::Snipdeck(archive)) {
        Begun::Job(job) => finish_archive(&mut ctl, job),
        other => panic!("an on-disk library hands out a job, got {other:?}"),
    }

    for (title, renamed) in [
        ("Passport photo", "Renamed photo"),
        ("Passport scan", "Renamed scan"),
    ] {
        let id = id_of(&ctl, title);
        assert!(ctl.store().item(id).expect("item").sensitive, "imported so");
        ctl.open_item_editor(id);
        let v = view(&ctl);
        ctl.item_editor_save(&EditorInput {
            title: renamed.into(),
            ..v.fields
        });
        assert!(!ctl.item_editor_open(), "saved");
        let item = ctl.store().item(id).expect("item");
        assert_eq!(item.title, renamed);
        assert!(item.sensitive, "{renamed} is still sensitive");
        assert_eq!(item.preview, "");
        ctl.undo();
        let item = ctl.store().item(id).expect("item");
        assert_eq!(item.title, title);
        assert!(item.sensitive, "and after Undo");
    }
    assert_no_plaintext(data.path(), &[SECRET.as_bytes(), &png]);
}

#[test]
fn a_sensitive_item_survives_a_restart_and_edits_back_to_the_same_text() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let id = {
        let mut ctl = on_disk(&provider, true, data.path());
        save_sensitive(&mut ctl, "Vault code", SECRET)
    };
    // A new run: the key is opened at start-up, then the item opens decrypted in the editor.
    let mut ctl = on_disk(&provider, true, data.path());
    assert!(!ctl.store().is_unlocked());
    ctl.unlock_library();
    assert!(ctl.store().is_unlocked());
    ctl.open_item_editor(id);
    let v = view(&ctl);
    assert!(v.fields.sensitive);
    assert_eq!(v.fields.content, SECRET);
    // Editing only the title keeps the content encrypted; a new text is encrypted too.
    ctl.item_editor_save(&EditorInput {
        title: "Vault".into(),
        ..v.fields.clone()
    });
    ctl.open_item_editor(id);
    let v = view(&ctl);
    ctl.item_editor_save(&EditorInput {
        content: "second-SECRET-9X".into(),
        ..v.fields
    });
    assert_eq!(text_of(&ctl, id), "second-SECRET-9X");
    assert_no_plaintext(data.path(), &[SECRET.as_bytes(), b"second-SECRET-9X"]);
}

#[test]
fn opening_a_sensitive_item_opens_the_key_even_without_the_start_up_unlock() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let id = {
        let mut ctl = on_disk(&provider, true, data.path());
        save_sensitive(&mut ctl, "Vault code", SECRET)
    };
    let mut ctl = on_disk(&provider, true, data.path());
    ctl.open_item_editor(id);
    assert_eq!(view(&ctl).fields.content, SECRET);
}

#[test]
fn marking_an_existing_item_sensitive_encrypts_it_and_clearing_the_mark_decrypts_it() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let mut ctl = on_disk(&provider, true, data.path());
    let id = save_new(&mut ctl, ItemKind::Text, "Later secret", "plain-NEEDLE-77");
    assert_eq!(
        ctl.store().item(id).expect("item").preview,
        "plain-NEEDLE-77"
    );
    ctl.open_item_editor(id);
    let v = view(&ctl);
    ctl.item_editor_save(&EditorInput {
        sensitive: true,
        ..v.fields
    });
    let item = ctl.store().item(id).expect("item");
    assert!(item.sensitive);
    assert_eq!(item.preview, "", "the preview goes with the mark");
    assert_eq!(text_of(&ctl, id), "plain-NEEDLE-77");
    assert_no_plaintext(data.path(), &[b"plain-NEEDLE-77"]);

    ctl.open_item_editor(id);
    let v = view(&ctl);
    ctl.item_editor_save(&EditorInput {
        sensitive: false,
        ..v.fields
    });
    let item = ctl.store().item(id).expect("item");
    assert!(!item.sensitive);
    assert_eq!(item.preview, "plain-NEEDLE-77", "the preview comes back");
    assert_eq!(text_of(&ctl, id), "plain-NEEDLE-77");
}

#[test]
fn without_key_protection_a_sensitive_item_is_refused_not_stored_in_the_clear() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let mut ctl = on_disk(&provider, false, data.path());
    let before = ctl.store().all_items().expect("items").len();
    ctl.open_new_item(Origin::Main);
    let v = view(&ctl);
    ctl.item_editor_save(&EditorInput {
        sensitive: true,
        ..typed(&v, "Nope", SECRET)
    });
    assert!(ctl.item_editor_open());
    assert_eq!(
        view(&ctl).banner,
        Some(EditorProblem::Save(SaveFailure::KeyUnavailable))
    );
    assert_eq!(toast(&ctl), ToastMessage::KeyUnavailable);
    assert_eq!(ctl.store().all_items().expect("items").len(), before);
    assert!(!ctl.store().key_ring_exists().expect("ring"));
    assert_no_plaintext(data.path(), &[SECRET.as_bytes()]);
}

#[test]
fn a_key_that_will_not_open_is_a_toast_at_start_and_when_opening() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let id = {
        let mut ctl = on_disk(&provider, true, data.path());
        save_sensitive(&mut ctl, "Vault code", SECRET)
    };
    // Another Windows user's protection cannot open the key.
    let stranger = SharedProvider::new();
    let mut ctl = on_disk(&stranger, true, data.path());
    ctl.unlock_library();
    assert_eq!(toast(&ctl), ToastMessage::LibraryKeyNotOpened);
    ctl.open_item_editor(id);
    assert!(
        !ctl.item_editor_open(),
        "no editor over text that cannot be read"
    );
    assert_eq!(toast(&ctl), ToastMessage::LibraryKeyNotOpened);
}

/// A library as an earlier version left it: a sensitive item stored as plain text, no key ring.
fn seed_plain_sensitive(data: &Path, title: &str, secret: &str) -> ItemId {
    let mut store = Store::open(data).expect("store");
    demo::seed(&mut store, now()).expect("seed");
    let list = store.all_items().expect("items")[0].list_id;
    let mut item = Item::new(list, title.into(), ItemKind::Text, now());
    item.sensitive = true;
    let text = Content::Inline(Inline::new(secret.as_bytes().to_vec()).expect("inline"));
    let formats = Formats::new(vec![Format::Text(text)]).expect("formats");
    store
        .insert_item(&item, &formats, Placement::Last)
        .expect("item");
    assert!(!store.key_ring_exists().expect("ring"));
    item.id
}

#[test]
fn start_up_encrypts_sensitive_items_an_earlier_version_left_in_plain_text() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let id = seed_plain_sensitive(data.path(), "Old secret", SECRET);
    // Encryption is always on, so the first start fixes the old item.
    let mut ctl = on_disk(&provider, true, data.path());
    ctl.unlock_library();
    assert!(ctl.store().key_ring_exists().expect("ring"));
    assert!(ctl.store().is_unlocked());
    // So a backup now carries the item (encrypted with the key) instead of leaving it out.
    assert!(ctl.store().data_key().is_some());
    assert_eq!(text_of(&ctl, id), SECRET);
    drop(ctl);
    assert_no_plaintext(data.path(), &[SECRET.as_bytes()]);
}

#[test]
fn start_up_leaves_a_library_without_sensitive_items_without_a_key() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    {
        let mut store = Store::open(data.path()).expect("store");
        let board = snipdeck_core::Board::new(snipdeck_core::Name::new("B").expect("name"), now());
        snipdeck_store::BoardRepo::insert_board(&mut store, &board, Placement::Last)
            .expect("board");
        let list = snipdeck_core::List::new(
            board.id,
            snipdeck_core::Name::new("L").expect("name"),
            now(),
        );
        store.insert_list(&list, Placement::Last).expect("list");
        let item = Item::new(list.id, "Plain".into(), ItemKind::Text, now());
        let text = Content::Inline(Inline::new(b"visible".to_vec()).expect("inline"));
        let formats = Formats::new(vec![Format::Text(text)]).expect("formats");
        store
            .insert_item(&item, &formats, Placement::Last)
            .expect("item");
    }
    let mut ctl = on_disk(&provider, true, data.path());
    ctl.unlock_library();
    assert!(!ctl.store().key_ring_exists().expect("ring"));
    assert!(ctl.view().toast.is_none());
}

#[test]
fn start_up_without_key_protection_keeps_plain_sensitive_items_and_stays_quiet() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let id = seed_plain_sensitive(data.path(), "Old secret", SECRET);
    let mut ctl = on_disk(&provider, false, data.path());
    ctl.unlock_library();
    assert!(!ctl.store().key_ring_exists().expect("ring"));
    assert_eq!(text_of(&ctl, id), SECRET, "still readable");
    assert!(ctl.view().toast.is_none());
}

// ---- Large text --------------------------------------------------------------------------------

#[test]
fn text_over_16_kb_opens_whole_and_a_title_only_save_keeps_it_as_it_is() {
    let r = rig();
    let big = format!("{}{}", "line of text\n".repeat(2000), "THE-END");
    assert!(big.len() > PART_BYTES);
    let list = r.ctl.store().all_items().expect("items")[0].list_id;
    let mut item = Item::new(list, "Big".into(), ItemKind::Text, now());
    item.preview = Item::preview_of(&big, false);
    // Written through the store, as capture does: the editor cannot make this itself.
    let (mut store, _) = {
        let mut s = Store::open_in_memory().expect("store");
        let board = snipdeck_core::Board::new(snipdeck_core::Name::new("B").expect("name"), now());
        snipdeck_store::BoardRepo::insert_board(&mut s, &board, Placement::Last).expect("board");
        let l = snipdeck_core::List::new(
            board.id,
            snipdeck_core::Name::new("L").expect("name"),
            now(),
        );
        s.insert_list(&l, Placement::Last).expect("list");
        item.list_id = l.id;
        (s, l)
    };
    let content = store.put(big.clone().into_bytes()).expect("put");
    store
        .insert_item(
            &item,
            &Formats::new(vec![Format::Text(content)]).expect("formats"),
            Placement::Last,
        )
        .expect("insert");
    let dir = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let (mut ctl, _) = controller(store, dir.path(), &provider, true);
    ctl.open_item_editor(item.id);
    let v = view(&ctl);
    assert_eq!(v.fields.content, big, "the whole text, not its start");
    // Only the title changes; the text on disk stays whole.
    ctl.item_editor_save(&EditorInput {
        title: "Big, renamed".into(),
        ..v.fields
    });
    assert!(!ctl.item_editor_open());
    assert_eq!(
        ctl.store().item(item.id).expect("item").title,
        "Big, renamed"
    );
    assert_eq!(text_of(&ctl, item.id), big);
    drop(r);
}

#[test]
fn a_large_text_is_edited_and_saved_whole() {
    let r = rig();
    let big = "line of text\n".repeat(20_000);
    assert!(big.len() > 200 * 1024);
    let list = r.ctl.store().all_items().expect("items")[0].list_id;
    let mut item = Item::new(list, "Big".into(), ItemKind::Text, now());
    item.preview = Item::preview_of(&big, false);
    let mut store = Store::open_in_memory().expect("store");
    let board = snipdeck_core::Board::new(snipdeck_core::Name::new("B").expect("name"), now());
    snipdeck_store::BoardRepo::insert_board(&mut store, &board, Placement::Last).expect("board");
    let l = snipdeck_core::List::new(
        board.id,
        snipdeck_core::Name::new("L").expect("name"),
        now(),
    );
    store.insert_list(&l, Placement::Last).expect("list");
    item.list_id = l.id;
    let content = store.put(big.clone().into_bytes()).expect("put");
    store
        .insert_item(
            &item,
            &Formats::new(vec![Format::Text(content)]).expect("formats"),
            Placement::Last,
        )
        .expect("insert");
    let dir = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let (mut ctl, _) = controller(store, dir.path(), &provider, true);
    ctl.open_item_editor(item.id);
    let v = view(&ctl);
    let edited = format!("START\n{}END", v.fields.content);
    ctl.item_editor_save(&EditorInput {
        content: edited.clone(),
        ..v.fields
    });
    assert!(
        !ctl.item_editor_open(),
        "saved: {:?}",
        ctl.item_editor_view().map(|v| v.content_problem)
    );
    assert_eq!(text_of(&ctl, item.id), edited);
    drop(r);
}

#[test]
fn a_text_too_big_for_a_draft_gets_no_draft() {
    let mut store = Store::open_in_memory().expect("store");
    let board = snipdeck_core::Board::new(snipdeck_core::Name::new("B").expect("name"), now());
    snipdeck_store::BoardRepo::insert_board(&mut store, &board, Placement::Last).expect("board");
    let l = snipdeck_core::List::new(
        board.id,
        snipdeck_core::Name::new("L").expect("name"),
        now(),
    );
    store.insert_list(&l, Placement::Last).expect("list");
    let big = "x".repeat(DRAFT_TEXT_MAX_BYTES + 5);
    let item = Item::new(l.id, "Big".into(), ItemKind::Text, now());
    let content = store.put(big.into_bytes()).expect("put");
    store
        .insert_item(
            &item,
            &Formats::new(vec![Format::Text(content)]).expect("formats"),
            Placement::Last,
        )
        .expect("insert");
    let dir = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let (mut ctl, _) = controller(store, dir.path(), &provider, true);
    ctl.open_item_editor(item.id);
    let v = view(&ctl);
    assert!(!ctl.item_editor_autosave(&EditorInput {
        title: "typed".into(),
        ..v.fields
    }));
    assert!(!dir.path().join("drafts").exists());
}

#[test]
fn a_control_heavy_text_under_the_draft_limit_still_gets_its_draft() {
    // Control characters are written as `\u0001` (six bytes each) in the draft file. The file cap
    // follows the editor's text limit, so even a worst-case text under DRAFT_TEXT_MAX_BYTES fits:
    // it is saved and read back, with no banner.
    let mut store = Store::open_in_memory().expect("store");
    let board = snipdeck_core::Board::new(snipdeck_core::Name::new("B").expect("name"), now());
    snipdeck_store::BoardRepo::insert_board(&mut store, &board, Placement::Last).expect("board");
    let l = snipdeck_core::List::new(
        board.id,
        snipdeck_core::Name::new("L").expect("name"),
        now(),
    );
    store.insert_list(&l, Placement::Last).expect("list");
    let control = "\u{1}".repeat(DRAFT_TEXT_MAX_BYTES - 16);
    let item = Item::new(l.id, "Control".into(), ItemKind::Text, now());
    let content = store.put(control.into_bytes()).expect("put");
    store
        .insert_item(
            &item,
            &Formats::new(vec![Format::Text(content)]).expect("formats"),
            Placement::Last,
        )
        .expect("insert");
    let dir = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let (mut ctl, _) = controller(store, dir.path(), &provider, true);
    ctl.open_item_editor(item.id);
    let v = view(&ctl);
    assert!(!ctl.item_editor_autosave(&EditorInput {
        title: "typed".into(),
        ..v.fields
    }));
    assert!(view(&ctl).banner.is_none(), "no draft-not-saved banner");
    assert!(dir.path().join("drafts").exists());
}

// ---- Drafts ------------------------------------------------------------------------------------

fn draft_files(dir: &Path) -> Vec<String> {
    let folder = dir.join("drafts");
    let Ok(read) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names: Vec<String> = read
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_draft_is_written_when_something_changed_and_not_before() {
    let mut r = rig();
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    r.ctl.item_editor_autosave(&v.fields);
    assert_eq!(
        draft_files(r.dir.path()),
        Vec::<String>::new(),
        "nothing typed, no draft"
    );
    let input = typed(&v, "Half", "half a thought");
    assert!(!r.ctl.item_editor_autosave(&input));
    assert_eq!(draft_files(r.dir.path()), ["new.json"]);
    // Typing it back to the start removes the draft again.
    r.ctl.item_editor_autosave(&v.fields);
    assert_eq!(draft_files(r.dir.path()), Vec::<String>::new());
}

#[test]
fn a_draft_comes_back_when_the_editor_is_opened_again() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    {
        // The app is killed with the editor open: nothing but the draft survives.
        let mut ctl = on_disk(&provider, true, data.path());
        ctl.open_new_item(Origin::Main);
        ctl.item_editor_tag_added("later");
        let v = view(&ctl);
        ctl.item_editor_autosave(&EditorInput {
            kind: ItemKind::Code,
            list_index: 2,
            ..typed(&v, "Unsaved", "let x = 1;")
        });
    }
    let mut ctl = on_disk(&provider, true, data.path());
    ctl.open_new_item(Origin::Main);
    let v = view(&ctl);
    assert!(v.restored);
    assert_eq!(v.fields.kind, ItemKind::Code);
    assert_eq!(
        (v.fields.title.as_str(), v.fields.content.as_str()),
        ("Unsaved", "let x = 1;")
    );
    assert_eq!(v.list_names[v.fields.list_index], "Code");
    assert_eq!(v.tags, [("later".to_owned(), true)]);
    // Saving uses it and removes the draft; a later editor starts clean.
    ctl.item_editor_save(&v.fields);
    assert!(!ctl.item_editor_open());
    assert_eq!(draft_files(data.path()), Vec::<String>::new());
    ctl.open_new_item(Origin::Main);
    assert!(!view(&ctl).restored);
}

#[test]
fn a_blur_hide_leaves_the_editor_it_opened_and_is_told_apart_from_a_close() {
    let mut r = rig();
    let _ = r
        .ctl
        .on_tray(snipdeck_platform::tray::TrayEvent::IconPresent(true));
    r.ctl.set_on_top(false);
    r.clock
        .set("2026-10-17T10:30:02Z".parse().expect("timestamp"));
    r.ctl.open_new_item(Origin::Panel);
    assert!(r.ctl.item_editor_open());
    // Focus moved to the editor: the Panel hides itself, the editor stays.
    assert_eq!(r.ctl.on_foreground_changed(), [Effect::HidePanel]);
    assert!(!r.ctl.visible());
    assert!(r.ctl.item_editor_open());
    assert!(
        r.ctl.take_blur_hide(),
        "the host must not close the Panel's windows"
    );
    assert!(!r.ctl.take_blur_hide(), "read once");
    // Esc, the hotkey, the tray and the close button hide without the mark.
    r.ctl.show();
    r.ctl.hide();
    assert!(!r.ctl.take_blur_hide());
}

#[test]
fn parking_an_editor_closes_it_and_keeps_its_draft_for_the_next_open() {
    let mut r = rig();
    let id = id_of(&r.ctl, "Office");
    r.ctl.open_item_editor(id);
    let v = view(&r.ctl);
    let edited = EditorInput {
        content: "Level 9 (unsaved)".into(),
        ..v.fields.clone()
    };
    // The owner window closed: the typed text is kept and no question is asked.
    r.ctl.item_editor_park(&edited);
    assert!(!r.ctl.item_editor_open());
    assert_eq!(draft_files(r.dir.path()), [format!("{id}.json")]);
    r.ctl.open_item_editor(id);
    let back = view(&r.ctl);
    assert!(back.restored);
    assert_eq!(back.fields.content, "Level 9 (unsaved)");
    assert_eq!(
        text_of(&r.ctl, id),
        "Level 4, 100 St Georges Terrace, Perth WA 6000",
        "nothing was saved"
    );
}

#[test]
fn discarding_removes_the_draft_and_an_edit_draft_belongs_to_its_item() {
    let mut r = rig();
    let id = id_of(&r.ctl, "Office");
    r.ctl.open_item_editor(id);
    let v = view(&r.ctl);
    r.ctl.item_editor_autosave(&EditorInput {
        content: "Level 9 (unsaved)".into(),
        ..v.fields.clone()
    });
    assert_eq!(draft_files(r.dir.path()), [format!("{id}.json")]);
    r.ctl.item_editor_cancel();
    assert_eq!(
        draft_files(r.dir.path()),
        Vec::<String>::new(),
        "Discard drops it"
    );
    assert_eq!(
        text_of(&r.ctl, id),
        "Level 4, 100 St Georges Terrace, Perth WA 6000"
    );

    // Autosaved, then the app dies: reopening that item restores it.
    r.ctl.open_item_editor(id);
    r.ctl.item_editor_autosave(&EditorInput {
        content: "Level 9 (unsaved)".into(),
        ..v.fields
    });
    let data = r.dir.path().to_owned();
    r.ctl.item_editor_cancel();
    // (Cancel removed it; write it back the way a crash would have left it.)
    let drafts = Drafts::in_data_dir(&data);
    let stamp = r.ctl.store().item(id).expect("item").updated_at.to_string();
    let draft = Draft::new(
        Some(stamp),
        ItemKind::Text,
        "Office".into(),
        "Level 9 (unsaved)".into(),
        r.ctl.store().item(id).expect("item").list_id.to_string(),
        Vec::new(),
        Vec::new(),
        String::new(),
    );
    drafts.save(DraftKey::Item(id), &draft).expect("save");
    r.ctl.open_item_editor(id);
    let v = view(&r.ctl);
    assert!(v.restored);
    assert_eq!(v.fields.content, "Level 9 (unsaved)");
}

#[test]
fn a_draft_of_an_item_that_changed_since_is_stale_and_dropped() {
    let mut r = rig();
    let id = id_of(&r.ctl, "Office");
    let drafts = Drafts::in_data_dir(r.dir.path());
    let list = r.ctl.store().item(id).expect("item").list_id;
    let old = Draft::new(
        Some("2020-01-01T00:00:00Z".into()),
        ItemKind::Text,
        "Old".into(),
        "old".into(),
        list.to_string(),
        Vec::new(),
        Vec::new(),
        String::new(),
    );
    drafts.save(DraftKey::Item(id), &old).expect("save");
    r.ctl.open_item_editor(id);
    let v = view(&r.ctl);
    assert!(!v.restored);
    assert_eq!(v.fields.title, "Office");
    assert_eq!(draft_files(r.dir.path()), Vec::<String>::new());
}

#[test]
fn a_sensitive_item_never_has_a_draft_and_the_mark_removes_one_already_written() {
    let mut r = rig();
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    r.ctl
        .item_editor_autosave(&typed(&v, "Maybe", "ordinary text"));
    assert_eq!(draft_files(r.dir.path()), ["new.json"]);
    // The user turns "Sensitive item" on: the draft goes, and none is written while it is on.
    let secret = EditorInput {
        sensitive: true,
        ..typed(&v, "Maybe", "NEEDLE-in-a-draft")
    };
    r.ctl.item_editor_autosave(&secret);
    assert_eq!(draft_files(r.dir.path()), Vec::<String>::new());
    r.ctl.item_editor_autosave(&secret);
    assert_eq!(
        draft_files(r.dir.path()),
        Vec::<String>::new(),
        "and still none"
    );
    // An existing sensitive item is never drafted, even with the mark turned off.
    r.ctl.item_editor_cancel();
    let server = id_of(&r.ctl, "Server password");
    r.ctl.open_item_editor(server);
    let v = view(&r.ctl);
    r.ctl.item_editor_autosave(&EditorInput {
        content: "changed-secret".into(),
        sensitive: false,
        ..v.fields
    });
    assert_eq!(draft_files(r.dir.path()), Vec::<String>::new());
}

#[test]
fn a_draft_that_cannot_be_written_is_reported_once() {
    let mut r = rig();
    // `drafts` is a file, so the folder cannot be made.
    fs::write(r.dir.path().join("drafts"), b"in the way").expect("write");
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    assert!(r.ctl.item_editor_autosave(&typed(&v, "A", "a")), "reported");
    assert_eq!(toast(&r.ctl), ToastMessage::DraftNotSaved);
    assert_eq!(view(&r.ctl).banner, Some(EditorProblem::DraftNotSaved));
    assert!(
        !r.ctl.item_editor_autosave(&typed(&v, "AB", "ab")),
        "not again"
    );
}

// ---- The file dialog and the crash toast -------------------------------------------------------

#[test]
fn browse_hands_the_chosen_path_to_the_field_and_reports_a_dialog_that_failed() {
    let mut r = rig();
    assert!(r.ctl.file_picker().is_none());
    let picker = FakeFilePicker::answering(Ok(Some(r"C:\files\a.png".into())));
    picker.push(Ok(None));
    picker.push(Err(snipdeck_platform::error::Error::Os {
        op: "GetOpenFileNameW",
        code: 7,
    }));
    r.ctl.set_file_picker(Box::new(picker.clone()));
    r.ctl.open_new_item(Origin::Main);
    assert!(view(&r.ctl).can_browse);
    let ask = |r: &mut Rig| {
        let p = r.ctl.file_picker().expect("picker");
        let (tx, rx) = std::sync::mpsc::channel();
        p.pick(
            PickKind::Image,
            Some(42),
            Box::new(move |answer| {
                let _ = tx.send(answer);
            }),
        );
        let answer = rx.recv().expect("the fake answers at once");
        r.ctl.item_editor_picked(answer)
    };
    assert_eq!(ask(&mut r).as_deref(), Some(r"C:\files\a.png"));
    assert_eq!(ask(&mut r), None, "cancelled");
    assert_eq!(view(&r.ctl).banner, None);
    assert_eq!(ask(&mut r), None);
    assert_eq!(view(&r.ctl).banner, Some(EditorProblem::BrowseFailed));
    assert_eq!(picker.asked().len(), 3);
}

#[test]
fn the_crash_toast_opens_the_log_folder_and_says_when_it_cannot() {
    let mut r = rig();
    let opened = Rc::new(RefCell::new(0));
    let count = Rc::clone(&opened);
    r.ctl.set_log_opener(Box::new(move || {
        *count.borrow_mut() += 1;
        Ok(())
    }));
    r.ctl.show_toast(snipdeck_app::toast::Toast {
        kind: ToastKind::Neutral,
        message: ToastMessage::CrashedLastTime,
    });
    let t = r.ctl.view().toast.expect("toast");
    assert!(t.open_log && !t.undo);
    r.ctl.toast_action();
    assert_eq!(*opened.borrow(), 1);
    assert!(r.ctl.view().toast.is_none(), "the toast closes");

    // A folder that cannot be opened is said so.
    r.ctl
        .set_log_opener(Box::new(|| Err(std::io::Error::other("no explorer"))));
    r.ctl.show_toast(snipdeck_app::toast::Toast {
        kind: ToastKind::Neutral,
        message: ToastMessage::CrashedLastTime,
    });
    r.ctl.toast_action();
    assert_eq!(toast(&r.ctl), ToastMessage::CannotOpenLog);

    // Any other toast's button is still Undo.
    let id = id_of(&r.ctl, "Office");
    r.ctl.open_item_editor(id);
    r.ctl.item_editor_delete();
    r.ctl.toast_action();
    assert!(
        r.ctl.store().item(id).is_ok(),
        "restored by the same button"
    );
}

const WORDS: PreviewWords<'static> = PreviewWords { new_id: "(new ID)" };

#[test]
fn the_preview_shows_the_unsaved_fields_without_saving_or_needing_a_save() {
    let mut r = rig();
    assert!(
        r.ctl.item_editor_preview(&typed_default(), WORDS).is_none(),
        "no editor open"
    );
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    let before = r.ctl.store().all_items().expect("items").len();
    let mut input = typed(&v, "", "Dear {field:Who}, today is {date}");
    input.kind = ItemKind::Template;
    input.label = Some(ItemLabel::Teal);
    let card = r.ctl.item_editor_preview(&input, WORDS).expect("a card");
    assert_eq!(card.kind, ItemKind::Template);
    assert_eq!(
        card.title, "Dear …, today is …",
        "the first line, without the placeholder syntax"
    );
    assert_eq!(card.label, Some(ItemLabel::Teal));
    // The clock is the controller's fixed one (2026-10-17 10:30Z): any time zone puts the day
    // between the 16th and the 18th.
    let text = card.expanded.expect("expanded");
    assert!(text.starts_with("Dear ‹Who›, today is 2026-10-1"), "{text}");
    // Editing again shows at once, and nothing was written.
    input.content = "https://example.com/a".to_owned();
    input.kind = ItemKind::Link;
    let card = r.ctl.item_editor_preview(&input, WORDS).expect("a card");
    assert_eq!(card.link.map(|l| l.host).as_deref(), Some("example.com"));
    assert_eq!(r.ctl.store().all_items().expect("items").len(), before);
    assert!(
        view(&r.ctl).fields.content.is_empty(),
        "the controller's fields are untouched"
    );
}

fn typed_default() -> EditorInput {
    EditorInput {
        kind: ItemKind::Text,
        title: String::new(),
        content: "x".to_owned(),
        sensitive: false,
        always_plain: false,
        list_index: 0,
        source_path: String::new(),
        label: None,
    }
}

#[test]
fn the_preview_look_follows_the_panel_layout_and_the_real_main_view() {
    use snipdeck_app::{main_window::ViewMode, settings::PanelLayout};
    let mut r = rig();
    let look = r.ctl.item_editor_preview_look();
    assert_eq!(look.panel_layout, PanelLayout::List);
    assert_eq!(look.main_view, ViewMode::Comfortable);
    assert!(look.show_numbers);
    // The Main window's Tile view is not a setting: the preview reads the view in force.
    r.ctl.main_set_view(ViewMode::Tile);
    assert_eq!(r.ctl.item_editor_preview_look().main_view, ViewMode::Tile);
}

// ---- Triggers -----------------------------------------------------------------------------------

#[test]
fn a_trigger_is_saved_read_back_and_cleared_by_blank() {
    let mut r = rig();
    let id = save_new(&mut r.ctl, ItemKind::Text, "Signature", "Best, A");
    r.ctl.open_item_editor(id);
    assert_eq!(view(&r.ctl).trigger, "");
    r.ctl.item_editor_set_trigger(" ;sig ");
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "Signature", "Best, A"));
    assert!(!r.ctl.item_editor_open());
    let trigger = r.ctl.store().trigger_of(id).expect("read").expect("set");
    assert_eq!(trigger.as_str(), ";sig");
    r.ctl.open_item_editor(id);
    assert_eq!(view(&r.ctl).trigger, ";sig", "read back");
    r.ctl.item_editor_set_trigger("");
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "Signature", "Best, A"));
    assert_eq!(r.ctl.store().trigger_of(id).expect("read"), None);
}

#[test]
fn a_trigger_that_hides_another_is_saved_with_a_warning() {
    let mut r = rig();
    let first = save_new(&mut r.ctl, ItemKind::Text, "One", "1");
    r.ctl.open_item_editor(first);
    r.ctl.item_editor_set_trigger(";sig");
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "One", "1"));
    assert_eq!(
        toast(&r.ctl),
        ToastMessage::Saved {
            list: "Email replies".into()
        }
    );
    r.ctl.open_new_item(Origin::Main);
    r.ctl.item_editor_set_trigger(";sig2");
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "Two", "2"));
    assert!(!r.ctl.item_editor_open(), "still saved");
    assert_eq!(
        toast(&r.ctl),
        ToastMessage::TriggerOverlaps {
            other: "One".into()
        }
    );
    assert_eq!(r.ctl.store().triggers().expect("all").len(), 2);
    let t = r.ctl.view().toast.expect("a toast");
    assert_eq!(
        t.kind,
        snipdeck_app::toast::ToastKind::Danger,
        "a warning, with the icon"
    );
    // The hold is the guard and the rest: 10 s together, longer than a neutral toast.
    assert_eq!(
        r.ctl.toast_tick(t.seq),
        Some(snipdeck_app::controller::TOAST_ERROR_GUARD)
    );
    assert_eq!(
        r.ctl.toast_tick(t.seq),
        snipdeck_app::controller::TOAST_ERROR_HOLD
            .checked_sub(snipdeck_app::controller::TOAST_ERROR_GUARD),
        "held longer than a neutral toast"
    );
}

#[test]
fn undoing_an_edit_restores_the_trigger_and_redo_sets_it_again() {
    let mut r = rig();
    let id = save_new(&mut r.ctl, ItemKind::Text, "One", "1");
    r.ctl.open_item_editor(id);
    r.ctl.item_editor_set_trigger(";old");
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "One", "1"));
    r.ctl.open_item_editor(id);
    r.ctl.item_editor_set_trigger(";new");
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "One", "1"));
    let code = |r: &Rig| {
        r.ctl
            .store()
            .trigger_of(id)
            .expect("read")
            .map(|t| t.as_str().to_owned())
    };
    assert_eq!(code(&r).as_deref(), Some(";new"));
    r.ctl.undo();
    assert_eq!(code(&r).as_deref(), Some(";old"), "undo");
    r.ctl.redo();
    assert_eq!(code(&r).as_deref(), Some(";new"), "redo");
}

#[test]
fn trigger_clash_shows_an_error() {
    let mut r = rig();
    let first = save_new(&mut r.ctl, ItemKind::Text, "One", "1");
    r.ctl.open_item_editor(first);
    r.ctl.item_editor_set_trigger(";x");
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "One", "1"));
    r.ctl.open_new_item(Origin::Main);
    r.ctl.item_editor_set_trigger(";x");
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "Two", "2"));
    assert!(r.ctl.item_editor_open(), "the editor stays open");
    assert_eq!(
        view(&r.ctl).trigger_problem,
        Some(EditorProblem::TriggerTaken)
    );
    // Nothing was written, and a bad code is refused too.
    r.ctl.item_editor_set_trigger("has space");
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "Two", "2"));
    assert_eq!(
        view(&r.ctl).trigger_problem,
        Some(EditorProblem::TriggerInvalid)
    );
    assert_eq!(r.ctl.store().triggers().expect("all").len(), 1);
    // The item keeps its own code when it is saved again.
    r.ctl.item_editor_cancel();
    r.ctl.open_item_editor(first);
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "One", "1"));
    assert!(!r.ctl.item_editor_open());
}

#[test]
fn a_sensitive_item_keeps_no_trigger() {
    let mut r = rig();
    let id = save_new(&mut r.ctl, ItemKind::Text, "Plain", "x");
    r.ctl.open_item_editor(id);
    r.ctl.item_editor_set_trigger(";p");
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "Plain", "x"));
    r.ctl.open_item_editor(id);
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&EditorInput {
        sensitive: true,
        ..typed(&v, "Plain", "x")
    });
    assert!(
        !r.ctl.item_editor_open(),
        "saved: the code was dropped, not refused"
    );
    assert_eq!(r.ctl.store().triggers().expect("all").len(), 0);
}

#[test]
fn the_always_paste_as_plain_text_switch_is_saved_and_reopens_as_it_was() {
    let mut r = rig();
    let ctl = &mut r.ctl;
    ctl.open_new_item(Origin::Main);
    let v = view(ctl);
    assert!(!v.fields.always_plain, "off by default");
    ctl.item_editor_save(&EditorInput {
        always_plain: true,
        ..typed(&v, "Letter", "Dear all")
    });
    let id = id_of(ctl, "Letter");
    assert!(ctl.store().item(id).expect("item").always_plain);
    ctl.open_item_editor(id);
    let v = view(ctl);
    assert!(v.fields.always_plain, "the editor shows it on");
    ctl.item_editor_save(&EditorInput {
        always_plain: false,
        ..v.fields
    });
    assert!(!ctl.store().item(id).expect("item").always_plain);
}

// ---- Links (LIBRARY-31, LIBRARY-56) ---------------------------------------------------------

#[test]
fn a_link_without_a_scheme_is_saved_with_https() {
    let mut r = rig();
    for (typed_text, saved) in [
        ("www.example.com", "https://www.example.com"),
        ("example.com/path", "https://example.com/path"),
        ("mailto:me@example.com", "mailto:me@example.com"),
    ] {
        let id = save_new(&mut r.ctl, ItemKind::Link, typed_text, typed_text);
        assert_eq!(text_of(&r.ctl, id), saved, "{typed_text}");
    }
}

#[test]
fn open_in_browser_opens_only_web_mail_and_phone_links() {
    let mut r = rig();
    let opened: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = Rc::clone(&opened);
    r.ctl.set_link_opener(Rc::new(move |target: &str| {
        log.borrow_mut().push(target.to_owned());
        Ok(())
    }));
    let cases = [
        ("web", "https://example.com/a", true),
        ("mail", "mailto:me@example.com", true),
        ("file", "file:///C:/Windows/System32/calc.exe", false),
        ("script", "javascript://x%0Aalert(1)", false),
        ("ftp", "ftp://host/file", false),
    ];
    for (title, text, _) in cases {
        save_new(&mut r.ctl, ItemKind::Link, title, text);
    }
    r.ctl.main_open(snipdeck_app::main_window::Section::All);
    for (title, text, allowed) in cases {
        let screen = r.ctl.main_screen();
        let row = screen
            .rows
            .iter()
            .position(|row| row.title == title)
            .expect("row");
        opened.borrow_mut().clear();
        r.ctl.main_action(MainAction::OpenLink, row);
        if allowed {
            assert_eq!(*opened.borrow(), [text.to_owned()], "{title} opens");
        } else {
            assert_eq!(opened.borrow().len(), 0, "{title} is not opened");
            assert_eq!(toast(&r.ctl), ToastMessage::LinkNotOpened, "{title}");
        }
    }
}

#[test]
fn open_in_browser_does_nothing_for_other_kinds() {
    let mut r = rig();
    let opened: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = Rc::clone(&opened);
    r.ctl.set_link_opener(Rc::new(move |target: &str| {
        log.borrow_mut().push(target.to_owned());
        Ok(())
    }));
    save_new(&mut r.ctl, ItemKind::Text, "plain", "https://example.com");
    r.ctl.main_open(snipdeck_app::main_window::Section::All);
    let screen = r.ctl.main_screen();
    let row = screen
        .rows
        .iter()
        .position(|row| row.title == "plain")
        .expect("row");
    r.ctl.main_action(MainAction::OpenLink, row);
    assert_eq!(opened.borrow().len(), 0);
}

/// Saves a new text item with `code` and `options` as its trigger.
fn save_with_trigger(
    ctl: &mut Ctl,
    title: &str,
    code: &str,
    end: TriggerEnd,
    case: CaseMode,
) -> ItemId {
    ctl.open_new_item(Origin::Main);
    ctl.item_editor_set_trigger(code);
    ctl.item_editor_set_trigger_end(end);
    ctl.item_editor_set_trigger_case(case);
    let v = view(ctl);
    ctl.item_editor_save(&typed(&v, title, "body"));
    assert!(
        !ctl.item_editor_open(),
        "saved {title}: {:?}",
        ctl.item_editor_view().map(|v| v.trigger_problem)
    );
    item_titled(ctl, title)
}

fn item_titled(ctl: &Ctl, title: &str) -> ItemId {
    let list = ctl.store().boards().expect("boards").remove(0);
    let list = ctl.store().lists(list.id).expect("lists").remove(0);
    ctl.store()
        .items(list.id)
        .expect("items")
        .into_iter()
        .find(|i| i.title == title)
        .unwrap_or_else(|| panic!("no item {title}"))
        .id
}

#[test]
fn a_short_letters_only_trigger_is_refused_before_save_unless_it_waits_for_a_delimiter() {
    let mut r = rig();
    r.ctl.open_new_item(Origin::Main);
    r.ctl.item_editor_set_trigger("ab");
    assert_eq!(
        r.ctl.item_editor_trigger_notes(),
        (Some(EditorProblem::TriggerTooShort), None),
        "told while typing, before Save"
    );
    assert_eq!(
        view(&r.ctl).trigger_problem,
        Some(EditorProblem::TriggerTooShort)
    );
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "Two", "2"));
    assert!(r.ctl.item_editor_open(), "Save refuses it");
    assert_eq!(r.ctl.store().triggers().expect("all").len(), 0);
    // Three letters, a symbol in front, or a delimiter each make it safe.
    for safe in ["abc", ";a", ",,", "a1b"] {
        r.ctl.item_editor_set_trigger(safe);
        assert_eq!(r.ctl.item_editor_trigger_notes(), (None, None), "{safe}");
    }
    r.ctl.item_editor_set_trigger("ab");
    r.ctl.item_editor_set_trigger_end(TriggerEnd::Delimiter);
    assert_eq!(r.ctl.item_editor_trigger_notes(), (None, None));
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "Two", "2"));
    assert!(!r.ctl.item_editor_open(), "saved");
    let stored = r.ctl.store().triggers().expect("all");
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].0.options().end, TriggerEnd::Delimiter);
}

#[test]
fn a_prefix_clash_names_the_other_snippet_before_save() {
    let mut r = rig();
    save_with_trigger(
        &mut r.ctl,
        "Signature",
        ";sig",
        TriggerEnd::Immediate,
        CaseMode::Exact,
    );
    r.ctl.open_new_item(Origin::Main);
    r.ctl.item_editor_set_trigger(";signature");
    assert_eq!(
        r.ctl.item_editor_trigger_notes(),
        (
            None,
            Some(EditorProblem::TriggerHidden {
                title: "Signature".to_owned()
            })
        ),
        "the shorter code of Signature fires first"
    );
    assert_eq!(
        view(&r.ctl).trigger_note,
        Some(EditorProblem::TriggerHidden {
            title: "Signature".to_owned()
        })
    );
    // The other code fires the moment it is typed, so waiting for a delimiter does not help.
    r.ctl.item_editor_set_trigger_end(TriggerEnd::Delimiter);
    assert!(r.ctl.item_editor_trigger_notes().1.is_some());
    r.ctl.item_editor_set_trigger_end(TriggerEnd::Immediate);
    r.ctl.item_editor_set_trigger(";si");
    assert_eq!(
        r.ctl.item_editor_trigger_notes().1,
        Some(EditorProblem::TriggerHides {
            title: "Signature".to_owned()
        }),
        "this one would hide Signature's"
    );
    // A warning does not stop Save.
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "Small", "x"));
    assert!(!r.ctl.item_editor_open());
}

#[test]
fn a_triggers_options_are_saved_and_come_back_in_the_editor() {
    let mut r = rig();
    let id = save_with_trigger(
        &mut r.ctl,
        "Regards",
        "brb",
        TriggerEnd::Delimiter,
        CaseMode::Adapt,
    );
    r.ctl.open_item_editor(id);
    assert_eq!(
        view(&r.ctl).trigger_options,
        TriggerOptions {
            end: TriggerEnd::Delimiter,
            case: CaseMode::Adapt
        }
    );
    // Changing only the options is a change of the trigger.
    r.ctl.item_editor_set_trigger_case(CaseMode::Ignore);
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "Regards", "body"));
    let held = r
        .ctl
        .store()
        .trigger_of(id)
        .expect("trigger")
        .expect("some");
    assert_eq!(held.options().case, CaseMode::Ignore);
}

#[test]
fn a_code_that_differs_only_by_case_is_taken_when_one_ignores_case() {
    let mut r = rig();
    save_with_trigger(
        &mut r.ctl,
        "First",
        ";sig",
        TriggerEnd::Immediate,
        CaseMode::Ignore,
    );
    r.ctl.open_new_item(Origin::Main);
    r.ctl.item_editor_set_trigger(";SIG");
    let v = view(&r.ctl);
    r.ctl.item_editor_save(&typed(&v, "Second", "2"));
    assert!(r.ctl.item_editor_open());
    assert_eq!(
        view(&r.ctl).trigger_problem,
        Some(EditorProblem::TriggerTaken)
    );
}

#[test]
fn a_new_item_with_text_that_is_already_saved_asks_before_saving_a_copy() {
    let mut r = rig();
    let first = save_new(
        &mut r.ctl,
        ItemKind::Text,
        "Address",
        "12 Elm Street\nTownsville",
    );
    let count = |r: &Rig| r.ctl.store().all_items().expect("items").len();
    let before = count(&r);

    // The same text, differing by blanks at the ends: not saved, and the editor says where it is.
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    r.ctl
        .item_editor_save(&typed(&v, "Copy", "  12 Elm Street\nTownsville \n"));
    assert!(r.ctl.item_editor_open(), "waits for the answer");
    let found = view(&r.ctl).duplicate.expect("the notice");
    assert_eq!(found.item, first);
    assert_eq!(found.title, "Address");
    assert_ne!(found.list_name.len(), 0);
    assert_eq!(count(&r), before, "nothing was written");

    // An edit takes the notice away; different text saves without asking.
    r.ctl.item_editor_edited();
    assert_eq!(view(&r.ctl).duplicate, None);
    let v = view(&r.ctl);
    r.ctl
        .item_editor_save(&typed(&v, "Other", "somewhere else"));
    assert!(!r.ctl.item_editor_open());
    assert_eq!(count(&r), before + 1);

    // "Save anyway" makes the copy.
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    let input = typed(&v, "Copy", "12 Elm Street\nTownsville");
    r.ctl.item_editor_save(&input);
    assert!(view(&r.ctl).duplicate.is_some());
    r.ctl.item_editor_save_anyway(&input);
    assert!(!r.ctl.item_editor_open());
    assert_eq!(count(&r), before + 2);

    // "Open it" drops the new item and opens the saved one.
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    r.ctl
        .item_editor_save(&typed(&v, "Copy", "12 Elm Street\nTownsville"));
    assert!(r.ctl.item_editor_open_duplicate());
    // Two saved items now hold that text; the editor shows one of them, not the new item.
    assert!(["Address", "Copy"].contains(&view(&r.ctl).fields.title.as_str()));
    assert_eq!(count(&r), before + 2);
}

#[test]
fn a_sensitive_text_is_never_compared_with_the_others() {
    let mut r = rig();
    save_new(&mut r.ctl, ItemKind::Text, "Plain", "hunter2");
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    let input = EditorInput {
        sensitive: true,
        ..typed(&v, "Secret", "hunter2")
    };
    let before = r.ctl.store().all_items().expect("items").len();
    r.ctl.item_editor_save(&input);
    assert_eq!(
        r.ctl.item_editor_view().and_then(|v| v.duplicate),
        None,
        "a match would tell that a secret equals a plain item"
    );
    assert_eq!(
        r.ctl.store().all_items().expect("items").len(),
        before + 1,
        "saved without asking"
    );
}

/// The ids of `list`'s items top to bottom, and its groups with their members.
fn layout(ctl: &Ctl, list: snipdeck_core::ListId) -> (Vec<ItemId>, Vec<(String, Vec<ItemId>)>) {
    let items = ctl.store().items(list).expect("items");
    let groups = snipdeck_store::GroupRepo::groups_of(ctl.store(), list).expect("groups");
    (
        items.iter().map(|i| i.id).collect(),
        groups
            .into_iter()
            .map(|r| (r.group.name.as_str().to_owned(), r.items))
            .collect(),
    )
}

/// Audit A1-7: undoing an edit that moved the item to another list puts it back in its exact
/// place and group, not at the end of the old list outside the group.
#[test]
fn undoing_an_edit_that_changed_the_list_restores_the_exact_place_and_group() {
    use snipdeck_store::GroupRepo;
    let dir = tempfile::tempdir().expect("dir");
    let mut store = demo::store(now()).expect("demo");
    let office = store
        .all_items()
        .expect("items")
        .into_iter()
        .find(|i| i.title == "Office")
        .expect("Office");
    let list = office.list_id;
    // Three more items, so that the list reads: top, Office, below, tail, ..., and the first
    // three are one group with Office in its middle.
    let others: Vec<ItemId> = ["top", "below", "tail"]
        .into_iter()
        .map(|title| {
            let item = Item::new(list, title.into(), ItemKind::Text, now());
            let text = Content::Inline(Inline::new(title.as_bytes().to_vec()).expect("inline"));
            let formats = Formats::new(vec![Format::Text(text)]).expect("formats");
            store
                .insert_item(&item, &formats, Placement::Last)
                .expect("item");
            item.id
        })
        .collect();
    let (top, below) = (others[0], others[1]);
    store
        .move_item(top, list, Placement::First)
        .expect("move top");
    store
        .move_item(office.id, list, Placement::After(top))
        .expect("move Office");
    store
        .move_item(below, list, Placement::After(office.id))
        .expect("move below");
    let group = snipdeck_core::Group::new(list, snipdeck_core::Name::new("Places").expect("name"));
    store
        .create_group(&group, &[top, office.id, below])
        .expect("group");
    let (mut ctl, _clock) = controller(store, dir.path(), &SharedProvider::new(), true);
    let before = layout(&ctl, list);
    assert_eq!(before.0[..3], [top, office.id, below]);
    assert_eq!(
        before.1,
        [("Places".to_owned(), vec![top, office.id, below])]
    );

    ctl.open_item_editor(office.id);
    let v = view(&ctl);
    let other = (0..v.list_names.len())
        .find(|n| *n != v.fields.list_index)
        .expect("another list");
    ctl.item_editor_save(&EditorInput {
        list_index: other,
        ..v.fields
    });
    let moved = ctl.store().item(office.id).expect("item").list_id;
    assert_ne!(moved, list, "the edit moved it");
    let there = layout(&ctl, moved);

    ctl.undo();
    assert_eq!(ctl.store().item(office.id).expect("item").list_id, list);
    assert_eq!(layout(&ctl, list), before, "back in its place and group");

    ctl.redo();
    assert_eq!(layout(&ctl, moved), there, "redo moves it again");
    ctl.undo();
    assert_eq!(layout(&ctl, list), before, "and undo repairs it again");
}

/// The same when the item was the only member of its group: the edit prunes the emptied group and
/// Undo makes it again around the item.
#[test]
fn undoing_a_list_change_makes_the_items_emptied_group_again() {
    use snipdeck_store::GroupRepo;
    let dir = tempfile::tempdir().expect("dir");
    let mut store = demo::store(now()).expect("demo");
    let office = store
        .all_items()
        .expect("items")
        .into_iter()
        .find(|i| i.title == "Office")
        .expect("Office");
    let list = office.list_id;
    let group = snipdeck_core::Group::new(list, snipdeck_core::Name::new("Alone").expect("name"));
    store.create_group(&group, &[office.id]).expect("group");
    let (mut ctl, _clock) = controller(store, dir.path(), &SharedProvider::new(), true);
    let before = layout(&ctl, list);
    assert_eq!(before.1, [("Alone".to_owned(), vec![office.id])]);

    ctl.open_item_editor(office.id);
    let v = view(&ctl);
    let other = (0..v.list_names.len())
        .find(|n| *n != v.fields.list_index)
        .expect("another list");
    ctl.item_editor_save(&EditorInput {
        list_index: other,
        ..v.fields
    });
    assert!(layout(&ctl, list).1.is_empty(), "the emptied group went");
    ctl.undo();
    assert_eq!(layout(&ctl, list), before);
}

#[test]
fn a_parked_new_item_keeps_its_trigger_and_plain_paste_choice() {
    let mut r = rig();
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    r.ctl.item_editor_set_trigger(";sig");
    r.ctl.item_editor_set_trigger_end(TriggerEnd::Delimiter);
    r.ctl.item_editor_set_trigger_case(CaseMode::Adapt);
    r.ctl.item_editor_park(&EditorInput {
        always_plain: true,
        ..typed(&v, "Unsaved", "text")
    });
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    assert!(v.restored);
    assert_eq!(v.trigger, ";sig");
    assert_eq!(v.trigger_options.end, TriggerEnd::Delimiter);
    assert_eq!(v.trigger_options.case, CaseMode::Adapt);
    assert!(v.fields.always_plain);
}

#[test]
fn a_changed_trigger_alone_is_drafted() {
    let mut r = rig();
    let id = id_of(&r.ctl, "Office");
    r.ctl.open_item_editor(id);
    let v = view(&r.ctl);
    r.ctl.item_editor_set_trigger(";office");
    r.ctl.item_editor_park(&v.fields);
    assert_eq!(draft_files(r.dir.path()).len(), 1);
    r.ctl.open_item_editor(id);
    assert_eq!(view(&r.ctl).trigger, ";office");
}

#[test]
fn a_trigger_and_plain_paste_left_alone_in_a_draft_follow_the_item() {
    let data = tempfile::tempdir().expect("dir");
    let provider = SharedProvider::new();
    let mut ctl = on_disk(&provider, true, data.path());
    let id = id_of(&ctl, "Office");
    ctl.open_item_editor(id);
    let v = view(&ctl);
    let text = v.fields.content.clone();
    ctl.item_editor_park(&typed(&v, "Office 2", &text));
    drop(ctl);
    // Changed elsewhere meanwhile.
    let mut store = Store::open(data.path()).expect("store");
    let mut item = store.item(id).expect("item");
    item.always_plain = true;
    store.update_item(&item, None).expect("update");
    let code = snipdeck_core::Trigger::new(";off").expect("trigger");
    store.set_trigger(id, Some(&code)).expect("set");
    drop(store);

    let mut ctl = on_disk(&provider, true, data.path());
    ctl.open_item_editor(id);
    let v = view(&ctl);
    assert_eq!(v.fields.title, "Office 2", "typed, so it comes back");
    assert!(v.fields.always_plain);
    assert_eq!(v.trigger, ";off");
}

#[test]
fn a_draft_from_before_triggers_were_kept_still_loads() {
    let mut r = rig();
    let folder = r.dir.path().join("drafts");
    fs::create_dir_all(&folder).expect("folder");
    fs::write(
        folder.join("new.json"),
        r#"{"version":1,"base":null,"kind":"text","title":"Old","content":"words","list":"",
            "tags":[],"new_tags":[],"source_path":""}"#,
    )
    .expect("write");
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    assert!(v.restored);
    assert_eq!(v.fields.content, "words");
    assert_eq!(v.trigger, "");
    assert!(!v.fields.always_plain);
}

#[test]
fn text_typed_in_a_prefilled_new_item_survives_its_window_closing() {
    let mut r = rig();
    // Quick add > More options: the editor on a new item that holds what was typed so far.
    r.ctl
        .open_new_item_with(Origin::Main, "Dear", "", None, false);
    let v = view(&r.ctl);
    r.ctl
        .item_editor_park(&typed(&v, "Letter", "Dear Ada, a long letter"));
    r.ctl.open_new_item(Origin::Main);
    assert_eq!(view(&r.ctl).fields.content, "Dear Ada, a long letter");
    r.ctl.item_editor_cancel();
    assert_eq!(draft_files(r.dir.path()), Vec::<String>::new());
}

#[test]
fn a_prefilled_new_item_and_an_older_half_typed_one_are_both_kept() {
    let mut r = rig();
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    r.ctl.item_editor_park(&typed(&v, "", "half a thought"));
    r.ctl
        .open_new_item_with(Origin::Main, "Dear", "", None, false);
    let v = view(&r.ctl);
    assert_eq!(v.fields.content, "Dear", "the older draft is not mixed in");
    r.ctl.item_editor_park(&typed(&v, "", "Dear Ada"));
    // Each New item brings one back; discarding it leaves the other.
    for text in ["half a thought", "Dear Ada"] {
        r.ctl.open_new_item(Origin::Main);
        assert_eq!(view(&r.ctl).fields.content, text);
        r.ctl.item_editor_cancel();
    }
    r.ctl.open_new_item(Origin::Main);
    assert_eq!(view(&r.ctl).fields.content, "");
}

/// A draft this version cannot read (a newer one wrote it) is somebody's text too.
#[test]
fn a_prefilled_new_item_does_not_take_the_place_of_an_unreadable_draft() {
    let mut r = rig();
    let folder = r.dir.path().join(snipdeck_app::drafts::FOLDER);
    fs::create_dir_all(&folder).expect("folder");
    let newer = r#"{"version":99,"content":"from a newer version"}"#;
    fs::write(folder.join("new.json"), newer).expect("draft");
    for sensitive in [false, true] {
        r.ctl
            .open_new_item_with(Origin::Main, "Dear", "", None, sensitive);
        let v = view(&r.ctl);
        r.ctl.item_editor_autosave(&v.fields);
        r.ctl.item_editor_cancel();
        assert_eq!(
            fs::read_to_string(folder.join("new.json")).expect("still there"),
            newer
        );
    }
}

#[test]
fn an_empty_new_item_leaves_an_unreadable_draft_alone() {
    let mut r = rig();
    let folder = r.dir.path().join(snipdeck_app::drafts::FOLDER);
    fs::create_dir_all(&folder).expect("folder");
    let newer = r#"{"version":99,"content":"from a newer version"}"#;
    fs::write(folder.join("new.json"), newer).expect("draft");
    r.ctl.open_new_item(Origin::Main);
    r.ctl.item_editor_cancel();
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    r.ctl.item_editor_park(&typed(&v, "", "half a thought"));
    assert_eq!(
        fs::read_to_string(folder.join("new.json")).expect("still there"),
        newer
    );
    r.ctl.open_new_item(Origin::Main);
    assert_eq!(view(&r.ctl).fields.content, "half a thought");
}

/// Where no draft can be written, the person is told, also in an editor opened with text.
#[test]
fn a_prefilled_new_item_says_when_no_draft_can_be_kept() {
    let mut r = rig();
    // A file where the folder should be.
    fs::write(r.dir.path().join(snipdeck_app::drafts::FOLDER), "x").expect("file");
    r.ctl
        .open_new_item_with(Origin::Main, "Dear", "", None, false);
    let v = view(&r.ctl);
    r.ctl.item_editor_autosave(&typed(&v, "", "Dear Ada"));
    assert_eq!(view(&r.ctl).banner, Some(EditorProblem::DraftNotSaved));
}

#[test]
fn a_prefilled_sensitive_item_leaves_no_draft() {
    let mut r = rig();
    r.ctl
        .open_new_item_with(Origin::Main, SECRET, "", None, true);
    let v = view(&r.ctl);
    r.ctl.item_editor_set_trigger(";secret");
    r.ctl.item_editor_autosave(&v.fields);
    r.ctl.item_editor_park(&v.fields);
    assert_eq!(draft_files(r.dir.path()), Vec::<String>::new());
}

#[test]
fn several_prefilled_new_items_each_keep_a_draft_from_the_moment_they_open() {
    let mut r = rig();
    for text in ["one", "two", "three"] {
        r.ctl
            .open_new_item_with(Origin::Main, text, "", None, false);
        // Nothing typed yet, and the app may end here.
        let v = view(&r.ctl);
        r.ctl.item_editor_park(&v.fields);
    }
    assert_eq!(
        draft_files(r.dir.path()),
        ["new-2.json", "new-3.json", "new.json"]
    );
    for text in ["one", "two", "three"] {
        r.ctl.open_new_item(Origin::Main);
        assert_eq!(view(&r.ctl).fields.content, text);
        r.ctl.item_editor_cancel();
    }
    assert_eq!(draft_files(r.dir.path()), Vec::<String>::new());

    r.ctl
        .open_new_item_with(Origin::Main, "four", "", None, false);
    assert_eq!(draft_files(r.dir.path()), ["new.json"], "before any typing");
}

#[test]
fn a_title_or_the_sensitive_switch_alone_does_not_pull_in_an_older_draft() {
    let mut r = rig();
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    r.ctl
        .item_editor_park(&typed(&v, "Older", "half a thought"));
    for (title, sensitive) in [("Named", false), ("", true)] {
        r.ctl
            .open_new_item_with(Origin::Main, "", title, None, sensitive);
        let v = view(&r.ctl);
        assert_eq!(v.fields.title, title);
        assert_eq!(v.fields.content, "");
        r.ctl.item_editor_autosave(&v.fields);
        r.ctl.item_editor_cancel();
        assert_eq!(draft_files(r.dir.path()), ["new.json"]);
    }
    r.ctl.open_new_item(Origin::Main);
    assert_eq!(view(&r.ctl).fields.content, "half a thought");
}

#[test]
fn turning_sensitive_on_removes_the_draft_of_a_text_too_long_for_one() {
    let mut r = rig();
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    r.ctl.item_editor_autosave(&typed(&v, "", SECRET));
    assert_eq!(draft_files(r.dir.path()), ["new.json"]);
    let long = format!("{SECRET}{}", "x".repeat(DRAFT_TEXT_MAX_BYTES));
    r.ctl.item_editor_autosave(&EditorInput {
        sensitive: true,
        ..typed(&v, "", &long)
    });
    assert_eq!(draft_files(r.dir.path()), Vec::<String>::new());
}

#[test]
fn a_restored_draft_that_is_emptied_does_not_come_back() {
    let mut r = rig();
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    r.ctl.item_editor_park(&typed(&v, "", "half a thought"));
    r.ctl.open_new_item(Origin::Main);
    let v = view(&r.ctl);
    r.ctl.item_editor_park(&typed(&v, "", ""));
    assert_eq!(draft_files(r.dir.path()), Vec::<String>::new());
}
