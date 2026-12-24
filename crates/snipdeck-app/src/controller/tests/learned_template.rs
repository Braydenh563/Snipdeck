//! "Make a template from these…": the selected items' texts become one template, in the editor.

use super::*;
use crate::{
    controller::MainAction,
    item_editor::{EditorInput, Origin},
    main_window::{Section, SelectMode},
    toast::NoTemplate,
};
use snipdeck_core::ItemKind;

const ANA: &str = "Hi Ana,\nyour order 4417 has left our warehouse.\nBest, Sam";
const BEN: &str = "Hi Ben,\nyour order 5120 has left our warehouse.\nBest, Sam";

/// The first list, open in the Main window, with `items` added at its end; and their rows.
fn with(items: &[(ItemKind, &str, bool)]) -> (World, Vec<usize>) {
    with_in(0, items)
}

/// [`with`], in list `at` of the first board.
fn with_in(at: usize, items: &[(ItemKind, &str, bool)]) -> (World, Vec<usize>) {
    let mut w = world();
    w.ctl.set_key_provider(Box::new(
        snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
    ));
    let board = w.ctl.store().boards().expect("boards")[0].id;
    let list = w.ctl.store().lists(board).expect("lists")[at].id;
    w.ctl.main_open(Section::List(list));
    let mut rows = Vec::new();
    for (i, (kind, text, sensitive)) in items.iter().enumerate() {
        let end = w.ctl.main_screen().rows.len();
        if end > 0 {
            w.ctl.main_select(end - 1, SelectMode::Replace);
        }
        w.ctl.open_new_item(Origin::Main);
        let fields = w.ctl.item_editor_view().expect("editor").fields;
        let input = EditorInput {
            kind: *kind,
            title: format!("Mail {i}"),
            content: (*text).to_owned(),
            sensitive: *sensitive,
            ..fields
        };
        w.ctl.item_editor_save(&input);
        if w.ctl.item_editor_open() {
            // The text is in the library already: "Save anyway" keeps both.
            w.ctl.item_editor_save_anyway(&input);
        }
        assert!(!w.ctl.item_editor_open(), "saved");
        rows.push(end);
    }
    w.ctl.toast_dismiss();
    (w, rows)
}

/// Selects `rows` and asks for a template from them.
fn make(w: &mut World, rows: &[usize]) {
    for (i, row) in rows.iter().enumerate() {
        let mode = if i == 0 {
            SelectMode::Replace
        } else {
            SelectMode::Toggle
        };
        w.ctl.main_select(*row, mode);
    }
    w.ctl.main_action(MainAction::MakeTemplate, rows[0]);
}

fn toast(w: &World) -> Option<ToastMessage> {
    w.ctl.view().toast.map(|t| t.message)
}

#[test]
fn two_versions_of_a_mail_open_the_editor_on_their_template_and_stay_as_they_are() {
    let (mut w, rows) = with(&[(ItemKind::Text, ANA, false), (ItemKind::Text, BEN, false)]);
    let before = w.ctl.main_screen().rows.len();
    make(&mut w, &rows);
    let v = w.ctl.item_editor_view().expect("the editor is open");
    assert_eq!(v.fields.kind, ItemKind::Template);
    assert_eq!(
        v.fields.content,
        "Hi {field:Name},\nyour order {field:Order} has left our warehouse.\nBest, Sam"
    );
    assert!(!v.fields.sensitive);
    let questions: Vec<_> = v
        .questions
        .iter()
        .map(|q| (q.name.as_str(), q.examples.join(" ")))
        .collect();
    assert_eq!(
        questions,
        [
            ("Name", "Ana Ben".to_owned()),
            ("Order", "4417 5120".to_owned())
        ]
    );
    assert_eq!(w.ctl.main_screen().rows.len(), before, "nothing saved yet");
    // Saving adds the one template, and the two mails are still there.
    w.ctl.item_editor_save(&v.fields);
    assert!(!w.ctl.item_editor_open(), "it saves as it came");
    assert_eq!(w.ctl.main_screen().rows.len(), before + 1);
}

#[test]
fn the_blanks_are_named_in_the_language_shown() {
    let (mut w, rows) = with(&[(ItemKind::Text, ANA, false), (ItemKind::Text, BEN, false)]);
    let mut words = crate::starter::StarterWords::english();
    words.blank_name = "Nombre".to_owned();
    w.ctl.set_starter_words(&words);
    make(&mut w, &rows);
    let text = w.ctl.item_editor_view().expect("editor").fields.content;
    assert!(text.starts_with("Hi {field:Nombre},"), "{text}");
}

#[test]
fn a_template_from_a_sensitive_item_is_sensitive() {
    let (mut w, rows) = with(&[(ItemKind::Text, ANA, false), (ItemKind::Text, BEN, true)]);
    make(&mut w, &rows);
    let editor = w.ctl.item_editor_view().expect("editor");
    assert!(editor.fields.sensitive);
    // Saved, it is stored as a sensitive item is: nothing of the text outside what the key opens.
    let board = w.ctl.store().boards().expect("boards")[0].id;
    let list = w.ctl.store().lists(board).expect("lists")[0].id;
    let items = w.ctl.store().items(list).expect("items");
    let known: Vec<_> = items.iter().map(|i| i.id).collect();
    w.ctl.item_editor_save(&editor.fields);
    assert!(!w.ctl.item_editor_open(), "saved");
    let items = w.ctl.store().items(list).expect("items");
    let made = items
        .iter()
        .find(|i| !known.contains(&i.id))
        .expect("the new template");
    assert_eq!(made.kind, ItemKind::Template);
    assert!(made.sensitive);
    assert_eq!((made.title.as_str(), made.preview.as_str()), ("", ""));
    let text = crate::usecase::item_text(w.ctl.store(), made.id).expect("text");
    assert!(text.is_some_and(|t| t.contains("has left our warehouse")));
    assert!(!w.ctl.store().has_plain_sensitive().expect("scan"));
    w.ctl.store.lock_key_ring();
    assert!(crate::usecase::item_text(w.ctl.store(), made.id).is_err());
}

#[test]
fn from_all_items_the_template_goes_to_the_list_of_the_first_one() {
    let (mut w, rows) = with_in(
        1,
        &[(ItemKind::Text, ANA, false), (ItemKind::Text, BEN, false)],
    );
    let second = w.ctl.main_screen().section;
    let before = w.ctl.main_screen().rows.len();
    assert_eq!(rows.len(), 2);
    // The same two items in the All view, where no list is open.
    w.ctl.main_open(Section::All);
    let at: Vec<usize> = w
        .ctl
        .main_screen()
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.title.starts_with("Mail "))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(at.len(), 2);
    make(&mut w, &at);
    let fields = w.ctl.item_editor_view().expect("editor").fields;
    w.ctl.item_editor_save(&fields);
    w.ctl.main_open(second);
    assert_eq!(w.ctl.main_screen().rows.len(), before + 1);
}

#[test]
fn items_that_make_no_template_say_why_and_open_nothing() {
    let refused = |items: &[(ItemKind, &str, bool)]| {
        let (mut w, rows) = with(items);
        make(&mut w, &rows);
        assert!(!w.ctl.item_editor_open());
        toast(&w)
    };
    let text = ItemKind::Text;
    assert_eq!(
        refused(&[(text, ANA, false), (text, ANA, false)]),
        Some(ToastMessage::NoTemplate(NoTemplate::Same))
    );
    assert_eq!(
        refused(&[(text, ANA, false), (text, "Buy milk and eggs", false)]),
        Some(ToastMessage::NoTemplate(NoTemplate::TooDifferent))
    );
    assert_eq!(
        refused(&[
            (text, ANA, false),
            (ItemKind::Template, "Hi {field:Name}", false)
        ]),
        Some(ToastMessage::NoTemplate(NoTemplate::NotText))
    );
    let long = |c: char| {
        (0..3000)
            .map(|i| format!("{c}{i} "))
            .collect::<Vec<_>>()
            .concat()
    };
    assert_eq!(
        refused(&[(text, &long('a'), false), (text, &long('b'), false)]),
        Some(ToastMessage::NoTemplate(NoTemplate::TooLong))
    );
}

#[test]
fn with_an_item_open_in_the_editor_it_says_so_and_leaves_that_item_alone() {
    let (mut w, rows) = with(&[(ItemKind::Text, ANA, false), (ItemKind::Text, BEN, false)]);
    w.ctl.open_new_item(Origin::Main);
    let before = w.ctl.item_editor_view().expect("editor").fields;
    make(&mut w, &rows);
    assert_eq!(w.ctl.item_editor_view().expect("editor").fields, before);
    assert_eq!(
        toast(&w),
        Some(ToastMessage::NoTemplate(NoTemplate::EditorOpen))
    );
}

#[test]
fn when_the_key_cannot_be_had_it_says_so_and_opens_nothing() {
    let (mut w, rows) = with(&[(ItemKind::Text, ANA, false), (ItemKind::Text, BEN, true)]);
    // Another machine's key cannot open this library, and no password is typed.
    w.ctl.set_key_provider(Box::new(
        snipdeck_store::crypto::MemoryKeyProvider::new().expect("provider"),
    ));
    w.ctl.store.lock_key_ring();
    make(&mut w, &rows);
    assert!(!w.ctl.item_editor_open());
    assert_eq!(toast(&w), Some(ToastMessage::LibraryKeyNotOpened));
}

/// A master password is never asked for here: the library stays locked and nothing is read.
#[test]
fn behind_a_master_password_it_says_the_library_is_locked_and_opens_nothing() {
    let (mut w, rows) = with(&[(ItemKind::Text, ANA, true), (ItemKind::Text, BEN, false)]);
    let provider = w.ctl.editor_env.keys.clone().expect("provider");
    let ring = snipdeck_store::crypto::KeyRing::new(provider.as_ref()).with_kdf_params(
        snipdeck_store::crypto::KdfParams::insecure_for_tests(64, 1, 1).expect("cheap params"),
    );
    w.ctl
        .store
        .change_master_password(&ring, None, Some("correct horse"))
        .expect("password");
    w.ctl.store.lock_key_ring();
    make(&mut w, &rows);
    assert!(!w.ctl.item_editor_open());
    assert_eq!(toast(&w), Some(ToastMessage::Locked));
    assert!(!w.ctl.store().is_unlocked());
}

#[test]
fn the_palette_offers_it_for_several_items_and_undo_has_nothing_to_take_back() {
    let (mut w, rows) = with(&[(ItemKind::Text, ANA, false), (ItemKind::Text, BEN, false)]);
    w.ctl.main_select(rows[0], SelectMode::Replace);
    w.ctl.main_select(rows[1], SelectMode::Toggle);
    let before = w.ctl.history_view();
    w.ctl
        .run_command(crate::commands::Command::MakeTemplate, rows[1]);
    let fields = w.ctl.item_editor_view().expect("the editor is open").fields;
    assert_eq!(fields.kind, ItemKind::Template);
    assert_eq!(w.ctl.history_view(), before);
}

#[test]
fn the_editor_has_a_title_and_says_where_the_text_came_from_and_saving_selects_the_template() {
    let (mut w, rows) = with(&[(ItemKind::Text, ANA, false), (ItemKind::Text, BEN, false)]);
    make(&mut w, &rows);
    let editor = w.ctl.item_editor_view().expect("editor");
    assert!(editor.learned);
    assert_eq!(editor.fields.title, "your order");
    w.ctl.item_editor_save(&editor.fields);
    assert!(!w.ctl.item_editor_open());
    let screen = w.ctl.main_screen();
    let selected: Vec<_> = screen.rows.iter().filter(|r| r.selected).collect();
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].title, editor.fields.title);
}

#[test]
fn a_sensitive_template_gets_no_title_for_a_title_is_not_encrypted() {
    let (mut w, rows) = with(&[(ItemKind::Text, ANA, true), (ItemKind::Text, BEN, false)]);
    make(&mut w, &rows);
    let editor = w.ctl.item_editor_view().expect("editor");
    assert!(editor.fields.sensitive);
    assert_eq!(editor.fields.title, "");
}

#[test]
fn the_examples_of_sensitive_items_are_dropped_when_the_library_locks() {
    let (mut w, rows) = with(&[(ItemKind::Text, ANA, true), (ItemKind::Text, BEN, true)]);
    make(&mut w, &rows);
    assert_eq!(w.ctl.item_editor_view().expect("editor").questions.len(), 2);
    w.ctl.park_sensitive_texts().expect("parked");
    assert!(w.ctl.item_editor_view().is_none(), "the window goes");
    // Back after the unlock: the text as it was, without the words of the other items.
    assert_eq!(
        w.ctl.restore_parked_editor(),
        crate::controller::editor_ctl::Unparked {
            back: true,
            ..Default::default()
        }
    );
    let editor = w.ctl.item_editor_view().expect("the editor is back");
    assert!(editor.fields.content.contains("{field:Order}"));
    assert_eq!(editor.questions.len(), 0);
}

/// Main closes (to the tray) while the editor of a learned template is open.
#[test]
fn a_learned_template_survives_the_window_it_was_made_from_closing() {
    let (mut w, rows) = with(&[(ItemKind::Text, ANA, false), (ItemKind::Text, BEN, false)]);
    let dir = tempfile::tempdir().expect("a folder");
    w.ctl
        .set_drafts(crate::drafts::Drafts::in_data_dir(dir.path()));
    make(&mut w, &rows);
    let mut typed = w.ctl.item_editor_view().expect("editor").fields;
    typed.content = typed.content.replace("{field:Name}", "{field:Customer}");
    w.ctl.item_editor_park(&typed);
    assert!(!w.ctl.item_editor_open());
    w.ctl.open_new_item(Origin::Main);
    let back = w.ctl.item_editor_view().expect("editor").fields.content;
    assert_eq!(back, typed.content, "the template is kept as a draft");
}

/// An open template form does not outlive its item's delete with its text in the clear.
#[test]
fn deleting_a_sensitive_template_under_its_open_form_shows_nothing() {
    let (mut w, rows) = with(&[(ItemKind::Template, "secret {field:Name}", true)]);
    let crate::main_window::Key::Item(id) = w.ctl.main_screen().rows[rows[0]].key else {
        panic!("an item");
    };
    w.ctl.use_item(id, snipdeck_core::UseMode::Copy);
    let form = w.ctl.side_view().fill.expect("a form");
    assert!(form.masked);
    w.ctl.main_select(rows[0], SelectMode::Replace);
    w.ctl.main_action(MainAction::Delete, rows[0]);
    assert!(w.ctl.store().item(id).is_err(), "in the Trash");
    let shown = w.ctl.side_view().fill.map(|f| f.preview);
    assert!(
        shown.as_deref().unwrap_or("").is_empty(),
        "shown: {shown:?}"
    );
}
