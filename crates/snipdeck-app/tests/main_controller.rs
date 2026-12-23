//! The Main window's controller half, without a window: sections and counts, search,
//! selection, the item actions, the Trash with its Undo, list and board editing and
//! reordering, over the demo library, the platform fakes and a frozen clock.
//! The window itself is covered by `main_window.rs`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::time::Duration;

use snipdeck_app::{
    controller::{
        BoardMenuEntry, ChooseLabel, Confirm, Controller, Effect, ItemMenuEntry, LIST_MENU,
        ListMenuEntry, MainAction, MainScreen, Services, TOAST_ENTER, TOAST_EXIT, TOAST_HOLD,
        TOAST_UNDO_HOLD, TagRenameError,
    },
    demo,
    host::{FakeTargets, FixedClock},
    item_editor::EditorInput,
    main_window::{EditorKind, Key, NameError, Section, SelectMode},
    settings::Settings,
    toast::ToastMessage,
};
use snipdeck_core::{ItemLabel, ListAccent, ListIcon, Name, Sort, Tag, Timestamp};
use snipdeck_platform::testing::{FakeClipboard, FakeKeyboard, FakeTiming};
use snipdeck_store::ListRepo as _;
use snipdeck_store::{BlobStore as _, BoardRepo, ItemRepo, Store, TagRepo, TrashRepo, Trashable};

type Ctl = Controller<Store, FakeClipboard, FakeKeyboard, FakeTiming>;

fn now() -> Timestamp {
    "2026-10-17T10:30:00Z".parse().expect("timestamp")
}

fn rig() -> (Ctl, FixedClock) {
    rig_on(demo::store(now()).expect("demo store"))
}

fn rig_on(store: Store) -> (Ctl, FixedClock) {
    let clock = FixedClock::new(now());
    let ctl = Controller::new(
        store,
        Services {
            clipboard: FakeClipboard::default(),
            keyboard: FakeKeyboard::default(),
            timing: FakeTiming::default(),
        },
        Box::new(FakeTargets::new(Some(demo::target()))),
        Box::new(clock.clone()),
        Settings::default(),
    )
    .expect("controller");
    (ctl, clock)
}

fn seeded() -> Ctl {
    rig().0
}

fn titles(screen: &MainScreen) -> Vec<String> {
    screen.rows.iter().map(|r| r.title.clone()).collect()
}

fn row_of(screen: &MainScreen, title: &str) -> usize {
    screen
        .rows
        .iter()
        .position(|r| r.title == title)
        .unwrap_or_else(|| panic!("no row {title}"))
}

fn list_index(screen: &MainScreen, name: &str) -> usize {
    screen
        .lists
        .iter()
        .position(|l| l.name == name)
        .unwrap_or_else(|| panic!("no list {name}"))
}

fn open_list(ctl: &mut Ctl, name: &str) -> MainScreen {
    let screen = ctl.main_screen();
    let id = screen.lists[list_index(&screen, name)].id;
    ctl.main_open(Section::List(id));
    ctl.main_screen()
}

fn message(screen: &MainScreen) -> ToastMessage {
    screen.toast.as_ref().expect("a toast").message.clone()
}

// ---- Sections, counts, search ---------------------------------------------------------------

#[test]
fn the_demo_library_shows_its_sections_counts_and_lists() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    assert_eq!(screen.board_name, "Work");
    assert_eq!(screen.section, Section::All);
    assert_eq!(
        (
            screen.counts.all,
            screen.counts.pinned,
            screen.counts.recent,
            screen.counts.trash
        ),
        (10, 3, 0, 0)
    );
    assert_eq!(
        screen
            .lists
            .iter()
            .map(|l| (l.name.as_str(), l.count))
            .collect::<Vec<_>>(),
        [("Email replies", 6), ("Addresses", 2), ("Code", 2)]
    );
    assert_eq!(
        screen.rows.len(),
        10,
        "blind-1 H9: All items holds the open board's items"
    );
    assert!(screen.rows.iter().all(|r| r.list.is_some()));
    assert!(!screen.dark);
}

#[test]
fn opening_a_list_a_system_view_or_a_board_changes_the_rows() {
    let mut ctl = seeded();
    let screen = open_list(&mut ctl, "Addresses");
    assert_eq!(titles(&screen), ["Home address", "Office"]);
    assert_eq!(screen.section_index, 1);

    ctl.main_open(Section::Pinned);
    assert_eq!(
        titles(&ctl.main_screen()),
        ["Thanks, received", "Home address", "Retry helper"]
    );

    ctl.main_open(Section::Recent);
    assert!(
        ctl.main_screen().rows.is_empty(),
        "the inbox is not built yet"
    );

    ctl.main_board_menu_open();
    let menu = ctl.main_screen().board_menu.expect("menu open");
    assert_eq!(
        menu.len(),
        2 + 1 + 1 + 3,
        "two boards, All boards, a divider, three actions (New, Clear, Manage)"
    );
    assert_eq!(menu[2], BoardMenuEntry::AllBoards { current: false });
    ctl.main_board_menu_activate(1);
    let screen = ctl.main_screen();
    assert!(screen.board_menu.is_none());
    assert_eq!(screen.board_name, "Personal");
    assert_eq!(
        screen
            .lists
            .iter()
            .map(|l| l.name.as_str())
            .collect::<Vec<_>>(),
        ["Errands"]
    );
}

#[test]
fn search_covers_every_board_and_ends_when_a_section_opens() {
    let mut ctl = seeded();
    open_list(&mut ctl, "Code");
    ctl.main_set_query("milk");
    let screen = ctl.main_screen();
    assert_eq!(
        titles(&screen),
        ["Shopping list"],
        "a hit on the other board"
    );
    assert_eq!(screen.rows[0].list.as_ref().expect("label").name, "Errands");
    ctl.main_open(Section::Pinned);
    let screen = ctl.main_screen();
    assert_eq!(screen.query, "");
    assert_eq!(screen.rows.len(), 3);
}

#[test]
fn selection_modes_build_and_a_hostile_query_is_only_a_search() {
    let mut ctl = seeded();
    ctl.main_select(1, SelectMode::Replace);
    ctl.main_select(3, SelectMode::Extend);
    let screen = ctl.main_screen();
    assert_eq!(screen.selected_count, 3);
    assert_eq!(screen.cursor, 3);
    assert_eq!(screen.rows.iter().filter(|r| r.selected).count(), 3);
    ctl.main_select(0, SelectMode::Toggle);
    assert_eq!(ctl.main_screen().selected_count, 4);
    ctl.main_clear_selection();
    assert_eq!(ctl.main_screen().selected_count, 0);
    ctl.main_select_all();
    assert_eq!(ctl.main_screen().selected_count, 10);
    ctl.main_set_query("\"(*) AND NOT");
    assert!(ctl.main_screen().toast.is_none(), "no error toast");
}

// ---- Item actions ---------------------------------------------------------------------------

#[test]
fn use_pastes_and_counts_through_the_controller_and_copy_only_copies() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let at = row_of(&screen, "Out of office");
    let id = match screen.rows[at].key {
        snipdeck_app::main_window::Key::Item(id) => id,
        other => panic!("{other:?}"),
    };
    ctl.main_action(MainAction::Use, at).expect("a use");
    ctl.drain_paste();
    assert_eq!(ctl.store().item(id).unwrap().use_count, 1);
    ctl.main_action(MainAction::Copy, at).expect("a use");
    assert_eq!(ctl.store().item(id).unwrap().use_count, 2);
}

#[test]
fn the_detail_pane_shows_the_use_right_after_a_paste() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let at = row_of(&screen, "Out of office");
    ctl.main_select(at, SelectMode::Replace);
    let before = ctl.main_screen().detail.expect("detail");
    assert_eq!((before.use_count, before.last_used.as_str()), (0, ""));
    ctl.main_action(MainAction::Use, at).expect("a use");
    ctl.drain_paste();
    let after = ctl.main_screen().detail.expect("detail");
    assert_eq!(after.use_count, 1, "counted");
    assert_ne!(after.last_used, "", "dated");
}

#[test]
fn enter_with_several_rows_selected_uses_the_cursor_row_not_the_first() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let id_at = |i: usize| match screen.rows[i].key {
        snipdeck_app::main_window::Key::Item(id) => id,
        other => panic!("{other:?}"),
    };
    let items: Vec<usize> = (0..screen.rows.len())
        .filter(|&i| matches!(screen.rows[i].key, snipdeck_app::main_window::Key::Item(_)))
        .collect();
    let (first, cursor) = (items[0], items[2]);
    ctl.main_select(first, SelectMode::Replace);
    ctl.main_select(cursor, SelectMode::Toggle);
    assert_eq!(ctl.main_screen().selected_count, 2);
    let uses = |ctl: &Ctl, i: usize| ctl.store().item(id_at(i)).unwrap().use_count;
    let (was_first, was_cursor) = (uses(&ctl, first), uses(&ctl, cursor));
    ctl.main_action(MainAction::Use, cursor).expect("a use");
    ctl.drain_paste();
    assert_eq!(uses(&ctl, cursor), was_cursor + 1, "the cursor row");
    assert_eq!(uses(&ctl, first), was_first);
}

/// Audit 6 row 62: F2 and Ctrl+E with several rows selected edit the cursor row, not the first one.
#[test]
fn edit_with_several_rows_selected_opens_the_cursor_row_not_the_first() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let items: Vec<usize> = (0..screen.rows.len())
        .filter(|&i| matches!(screen.rows[i].key, snipdeck_app::main_window::Key::Item(_)))
        .collect();
    let (first, cursor) = (items[0], items[2]);
    ctl.main_select(first, SelectMode::Replace);
    ctl.main_select(cursor, SelectMode::Toggle);
    ctl.main_action(MainAction::Edit, cursor);
    let editor = ctl.item_editor_view().expect("the editor opened");
    assert_eq!(editor.fields.title, screen.rows[cursor].title);
}

#[test]
fn use_plain_pastes_without_formatting_and_counts() {
    let (mut ctl, _clock) = rig();
    let screen = ctl.main_screen();
    let at = row_of(&screen, "Out of office");
    let id = match screen.rows[at].key {
        snipdeck_app::main_window::Key::Item(id) => id,
        other => panic!("{other:?}"),
    };
    ctl.main_action(MainAction::UsePlain, at).expect("a use");
    ctl.drain_paste();
    assert_eq!(ctl.store().item(id).unwrap().use_count, 1);
    let written = &ctl.services().clipboard.written;
    assert!(
        written.iter().all(|p| p
            .data()
            .iter()
            .all(|d| matches!(d, snipdeck_platform::payload::Data::Text(_)))),
        "only plain text went out"
    );
}

#[test]
fn pin_toggles_one_row_or_the_whole_selection_and_the_panel_follows() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let at = row_of(&screen, "Out of office");
    ctl.main_action(MainAction::Pin, at);
    let screen = ctl.main_screen();
    assert_eq!(screen.counts.pinned, 4);
    assert!(screen.rows[row_of(&screen, "Out of office")].pinned);
    assert_eq!(ctl.view().pinned.len(), 4, "the Panel's strip shows it too");

    // Two selected rows, one pinned and one not: pin both; again: unpin both.
    let a = row_of(&screen, "Out of office");
    let b = row_of(&screen, "Meeting follow-up");
    ctl.main_select(a.min(b), SelectMode::Replace);
    ctl.main_select(a.max(b), SelectMode::Extend);
    ctl.main_action(MainAction::Pin, a);
    assert_eq!(ctl.main_screen().counts.pinned, 5);
    ctl.main_action(MainAction::Pin, a);
    assert_eq!(ctl.main_screen().counts.pinned, 3);
}

#[test]
fn duplicate_copies_each_selected_item_next_to_it_unpinned_and_unused() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let at = row_of(&screen, "Out of office");
    let id = match screen.rows[at].key {
        snipdeck_app::main_window::Key::Item(id) => id,
        other => panic!("{other:?}"),
    };
    ctl.main_action(MainAction::Pin, at);
    ctl.main_action(MainAction::Use, at).expect("a use");
    ctl.drain_paste();
    let original = ctl.store().item(id).unwrap();
    let siblings = ctl.store().items(original.list_id).unwrap();
    let place = siblings.iter().position(|i| i.id == id).unwrap();

    assert!(ctl.main_action(MainAction::Duplicate, at).is_none());

    let after = ctl.store().items(original.list_id).unwrap();
    assert_eq!(after.len(), siblings.len() + 1);
    let copy = &after[place + 1];
    assert_ne!(copy.id, id);
    assert_eq!(after[place].id, id, "the original stays put");
    assert_eq!(
        copy.title,
        format!("{} copy", original.title),
        "titled as a copy"
    );
    assert_eq!(copy.preview, original.preview);
    assert_eq!(copy.tags, original.tags);
    assert_eq!(
        ctl.store().formats(copy.id).unwrap(),
        ctl.store().formats(id).unwrap()
    );
    assert!(original.pinned && original.use_count == 1);
    assert!(!copy.pinned && copy.use_count == 0 && copy.last_used_at.is_none());
    assert_eq!(copy.created_at, now());
}

#[test]
fn export_list_writes_its_text_items_to_a_dated_file_and_skips_secrets() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let code = list_index(&screen, "Code");
    let dir = tempfile::tempdir().expect("dir");

    let file = ctl.main_export_list(code, dir.path()).expect("a file");

    assert_eq!(file.file_name().unwrap(), "Code-20261017.txt");
    let written = std::fs::read_to_string(&file).expect("read");
    let text = written.replace("\r\n", "\n");
    let ends = if cfg!(windows) { "\r\n" } else { "\n" };
    assert_eq!(written, text.replace('\n', ends), "this system's line ends");
    assert!(text.starts_with("Code\n\n"), "{text}");
    let list = ctl.main_screen().lists[code].id;
    for item in ctl.store().items(list).unwrap() {
        let body = snipdeck_app::usecase::item_text(ctl.store(), item.id);
        match (item.sensitive, body) {
            (false, Ok(Some(body))) => assert!(text.contains(body.trim_end()), "{body}"),
            (true, Ok(Some(body))) => assert!(!text.contains(body.trim_end()), "secret in file"),
            _ => {}
        }
    }
    assert!(matches!(
        message(&ctl.main_screen()),
        ToastMessage::Exported { .. }
    ));
    // A second export the same day does not overwrite the first.
    let again = ctl.main_export_list(code, dir.path()).expect("a file");
    assert_eq!(again.file_name().unwrap(), "Code-20261017-2.txt");
}

#[test]
fn export_list_that_cannot_be_written_says_so() {
    let mut ctl = seeded();
    let code = list_index(&ctl.main_screen(), "Code");
    let dir = tempfile::tempdir().expect("dir");
    let blocker = dir.path().join("file");
    std::fs::write(&blocker, "x").expect("write");
    assert!(
        ctl.main_export_list(code, &blocker.join("inside"))
            .is_none()
    );
    assert!(matches!(
        message(&ctl.main_screen()),
        ToastMessage::ExportFailed(_)
    ));
}

#[test]
fn move_sends_the_chosen_rows_to_the_end_of_a_list_on_the_open_board() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let a = row_of(&screen, "Out of office");
    let b = row_of(&screen, "Meeting follow-up");
    ctl.main_select(a.min(b), SelectMode::Replace);
    ctl.main_select(a.max(b), SelectMode::Extend);
    assert!(ctl.main_action(MainAction::Move, a).is_none());
    let target = list_index(&screen, "Code");
    ctl.main_move_to(target);
    let screen = ctl.main_screen();
    assert_eq!(
        message(&screen),
        ToastMessage::ItemsMoved {
            count: 2,
            list: "Code".into()
        }
    );
    assert!(
        screen.toast.as_ref().unwrap().undo,
        "a move offers Undo (blind test 2 M14)"
    );
    let screen = open_list(&mut ctl, "Code");
    assert_eq!(
        titles(&screen),
        [
            "Retry helper",
            "Recent customers",
            "Out of office",
            "Meeting follow-up"
        ]
    );
    assert_eq!(screen.lists[list_index(&screen, "Code")].count, 4);
    assert_eq!(screen.lists[list_index(&screen, "Email replies")].count, 4);
    ctl.toast_action();
    let screen = ctl.main_screen();
    assert_eq!(screen.lists[list_index(&screen, "Code")].count, 2);
    assert_eq!(
        screen.lists[list_index(&screen, "Email replies")].count,
        6,
        "the toast's Undo puts both back"
    );
}

#[test]
fn paste_as_in_the_main_window_pastes_the_chosen_transform_for_the_row() {
    use snipdeck_core::template::transform::Transform;
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let at = row_of(&screen, "Out of office");
    assert!(
        ctl.main_action(MainAction::PasteAs, at).is_none(),
        "the action only opens the chooser"
    );
    assert_eq!(ctl.services().clipboard.written.len(), 0);
    let upper = Transform::ALL
        .iter()
        .position(|t| *t == Transform::Upper)
        .unwrap();
    assert!(ctl.main_paste_as(upper).is_some());
    let written = &ctl.services().clipboard.written;
    assert_eq!(written.len(), 1);
    let snipdeck_platform::payload::Data::Text(text) = &written[0].data()[0] else {
        panic!("plain text")
    };
    assert_eq!(
        text,
        "I'M AWAY UNTIL MONDAY WITH LIMITED EMAIL. FOR ANYTHING URGENT, PLEASE CALL THE OFFICE."
    );
    // The chooser is spent: a second choice without reopening pastes nothing.
    assert!(ctl.main_paste_as(upper).is_none());
    assert_eq!(ctl.services().clipboard.written.len(), 1);
}

#[test]
fn tags_are_ticked_on_the_chosen_rows_and_unticked_again() {
    let tag = Tag::new(Name::new("invoices").unwrap());
    let mut store = demo::store(now()).unwrap();
    store.insert_tag(&tag).unwrap();
    let (mut ctl, _) = rig_on(store);
    let screen = ctl.main_screen();
    let at = row_of(&screen, "Invoice reminder");
    ctl.main_action(MainAction::Tag, at);
    assert!(!ctl.main_screen().tag_choices[0].checked);
    ctl.main_toggle_tag(0, true);
    let screen = ctl.main_screen();
    assert!(screen.tag_choices[0].checked);
    assert_eq!(screen.tags[0].count, 1);
    ctl.main_open(Section::Tag(screen.tags[0].id));
    assert_eq!(titles(&ctl.main_screen()), ["Invoice reminder"]);
    ctl.main_action(MainAction::Tag, 0);
    ctl.main_toggle_tag(0, false);
    assert_eq!(ctl.main_screen().rows.len(), 0);
}

#[test]
fn a_tag_on_some_of_the_selected_rows_is_mixed_and_choosing_it_tags_them_all() {
    let tag = Tag::new(Name::new("invoices").unwrap());
    let mut store = demo::store(now()).unwrap();
    store.insert_tag(&tag).unwrap();
    let (mut ctl, _) = rig_on(store);
    let screen = ctl.main_screen();
    let a = row_of(&screen, "Out of office");
    let b = row_of(&screen, "Meeting follow-up");
    ctl.main_action(MainAction::Tag, a);
    ctl.main_toggle_tag(0, true);
    // Two rows selected, one tagged: neither ticked nor clear, but mixed.
    ctl.main_select(a.min(b), SelectMode::Replace);
    ctl.main_select(a.max(b), SelectMode::Extend);
    ctl.main_action(MainAction::Tag, a);
    let choice = ctl.main_screen().tag_choices[0].clone();
    assert!(!choice.checked && choice.mixed, "{choice:?}");
    // Choosing a mixed tag tags every selected row; then it is ticked, not mixed.
    ctl.main_toggle_tag(0, true);
    let choice = ctl.main_screen().tag_choices[0].clone();
    assert!(choice.checked && !choice.mixed, "{choice:?}");
    assert_eq!(ctl.main_screen().tags[0].count, 2);
}

#[test]
fn a_new_tag_from_the_chooser_is_made_and_put_on_every_chosen_row() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let a = row_of(&screen, "Out of office");
    let b = row_of(&screen, "Meeting follow-up");
    ctl.main_select(a.min(b), SelectMode::Replace);
    ctl.main_select(a.max(b), SelectMode::Extend);
    ctl.main_action(MainAction::Tag, a);
    assert!(ctl.main_new_tag_for_chooser("urgent").is_ok());
    let screen = ctl.main_screen();
    let at = screen
        .tag_choices
        .iter()
        .position(|t| t.name == "urgent")
        .expect("the new tag is listed");
    assert!(screen.tag_choices[at].checked, "on both rows");
    assert_eq!(screen.tags[at].count, 2);
    // A name that is taken or empty is refused and changes nothing.
    assert!(ctl.main_new_tag_for_chooser("urgent").is_err());
    assert!(ctl.main_new_tag_for_chooser("  ").is_err());
    assert_eq!(ctl.main_screen().tags.len(), screen.tags.len());
}

/// A demo library with the tags `invoices` and `billing`.
fn rig_with_tags() -> Ctl {
    let mut store = demo::store(now()).unwrap();
    store
        .insert_tag(&Tag::new(Name::new("invoices").unwrap()))
        .unwrap();
    store
        .insert_tag(&Tag::new(Name::new("billing").unwrap()))
        .unwrap();
    rig_on(store).0
}

fn tag_names(ctl: &mut Ctl) -> Vec<String> {
    ctl.main_screen()
        .tags
        .iter()
        .map(|t| t.name.clone())
        .collect()
}

#[test]
fn renaming_a_tag_changes_it_everywhere() {
    let mut ctl = rig_with_tags();
    let screen = ctl.main_screen();
    let at = row_of(&screen, "Invoice reminder");
    ctl.main_action(MainAction::Tag, at);
    ctl.main_toggle_tag(0, true);
    let before = tag_names(&mut ctl);
    assert_eq!(before.len(), 2);

    assert_eq!(ctl.main_rename_tag(0, "  Invoices 2026 "), Ok(()));
    let after = tag_names(&mut ctl);
    assert!(after.contains(&"Invoices 2026".to_owned()), "{after:?}");
    assert!(
        !after.contains(&before[0]),
        "the old name is gone: {after:?}"
    );
    // The items that carried it still do (the tag keeps its identity).
    let screen = ctl.main_screen();
    let renamed = screen
        .tags
        .iter()
        .find(|t| t.name == "Invoices 2026")
        .unwrap();
    assert_eq!(renamed.count, 1);
    assert!(screen.toast.is_none());
}

#[test]
fn renaming_to_an_existing_name_asks_to_merge_and_changes_nothing() {
    let mut ctl = rig_with_tags();
    let names = tag_names(&mut ctl);
    // Compared ignoring case, like the store does.
    let other = names[1].to_uppercase();
    assert_eq!(ctl.main_rename_tag(0, &other), Err(TagRenameError::Exists));
    assert_eq!(tag_names(&mut ctl), names, "nothing changed");
    assert!(
        ctl.main_screen().toast.is_none(),
        "the manager asks, not a toast"
    );
    // Keeping its own name (only the case differs) is not a clash.
    assert_eq!(ctl.main_rename_tag(0, &names[0].to_uppercase()), Ok(()));
}

#[test]
fn merging_tags_moves_the_items_and_removes_the_first_tag() {
    let mut ctl = rig_with_tags();
    let screen = ctl.main_screen();
    let at = row_of(&screen, "Invoice reminder");
    ctl.main_action(MainAction::Tag, at);
    ctl.main_toggle_tag(0, true);
    let names = tag_names(&mut ctl);
    let before = ctl.main_screen().tags.clone();
    assert_eq!(before[0].count, 1);

    ctl.main_merge_tag(0, &names[1]).expect("merged");
    match toast_message(&mut ctl) {
        Some(ToastMessage::TagMerged { from, into }) => {
            assert_eq!((from, into), (names[0].clone(), names[1].clone()));
        }
        other => panic!("expected a TagMerged toast, got {other:?}"),
    }

    let after = ctl.main_screen();
    assert_eq!(tag_names(&mut ctl), [names[1].clone()]);
    assert_eq!(after.tags[0].count, before[0].count + before[1].count);
    // Into itself (the only tag left), or from a stale index, does nothing.
    assert_eq!(
        ctl.main_merge_tag(0, &names[1]),
        Err(TagRenameError::Failed)
    );
    assert_eq!(ctl.main_merge_tag(7, &names[1]), Ok(()));
    assert_eq!(tag_names(&mut ctl), [names[1].clone()]);
}

#[test]
fn a_new_tag_is_added_unless_the_name_is_bad_or_taken() {
    let mut ctl = rig_with_tags();
    let names = tag_names(&mut ctl);
    assert_eq!(ctl.main_new_tag("  Fresh "), Ok(()));
    let after = tag_names(&mut ctl);
    assert_eq!(after.len(), names.len() + 1);
    assert!(after.contains(&"Fresh".to_owned()), "{after:?}");
    assert_eq!(ctl.main_new_tag("FRESH"), Err(TagRenameError::Exists));
    assert_eq!(
        ctl.main_new_tag("   "),
        Err(TagRenameError::Name(NameError::Empty))
    );
    assert_eq!(tag_names(&mut ctl), after);
}

#[test]
fn renaming_to_blank_says_give_it_a_name() {
    let mut ctl = rig_with_tags();
    let names = tag_names(&mut ctl);
    assert_eq!(
        ctl.main_rename_tag(0, "   "),
        Err(TagRenameError::Name(NameError::Empty))
    );
    assert_eq!(tag_names(&mut ctl), names);
}

#[test]
fn renaming_with_a_stale_index_does_nothing() {
    let mut ctl = rig_with_tags();
    let names = tag_names(&mut ctl);
    assert_eq!(ctl.main_rename_tag(9, "ghost"), Ok(()), "nothing to rename");
    assert_eq!(tag_names(&mut ctl), names);
    assert!(ctl.main_screen().toast.is_none());
}

#[test]
fn a_sensitive_row_shows_its_text_only_while_held_revealed() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let at = row_of(&screen, "Server password");
    assert!(screen.rows[at].sensitive);
    assert_eq!(screen.rows[at].preview, "");
    assert_eq!(screen.revealed, None);
    ctl.main_reveal(at, true);
    let screen = ctl.main_screen();
    assert_eq!(screen.revealed, Some(at));
    assert_eq!(screen.rows[at].preview, "hunter2-correct-horse");
    ctl.main_reveal(at, false);
    let screen = ctl.main_screen();
    assert_eq!(screen.revealed, None);
    assert_eq!(screen.rows[at].preview, "");
    ctl.main_reveal(row_of(&screen, "Office"), true);
    assert_eq!(
        ctl.main_screen().revealed,
        None,
        "only sensitive rows reveal"
    );
}

// ---- Trash and Undo -------------------------------------------------------------------------

#[test]
fn delete_trashes_at_once_and_the_undo_toast_brings_it_back() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let at = row_of(&screen, "Out of office");
    ctl.main_action(MainAction::Delete, at);
    let screen = ctl.main_screen();
    assert!(!titles(&screen).contains(&"Out of office".to_owned()));
    assert_eq!((screen.counts.all, screen.counts.trash), (9, 1));
    assert_eq!(message(&screen), ToastMessage::ItemsTrashed { count: 1 });
    assert!(screen.toast.as_ref().unwrap().undo);
    assert_eq!(ctl.view().rows.len(), 5, "the Panel list follows");

    ctl.main_undo();
    let screen = ctl.main_screen();
    assert!(titles(&screen).contains(&"Out of office".to_owned()));
    assert_eq!((screen.counts.all, screen.counts.trash), (10, 0));
    assert_eq!(message(&screen), ToastMessage::Restored { count: 1 });
    assert!(!screen.toast.unwrap().undo, "the undo is spent");
    let again = ctl.main_screen();
    ctl.main_undo();
    assert_eq!(
        ctl.main_screen().counts,
        again.counts,
        "a second undo does nothing"
    );
}

#[test]
fn a_delete_of_several_rows_is_one_toast_and_one_undo() {
    let mut ctl = seeded();
    ctl.main_select(0, SelectMode::Replace);
    ctl.main_select(2, SelectMode::Extend);
    ctl.main_action(MainAction::Delete, 0);
    let screen = ctl.main_screen();
    assert_eq!(message(&screen), ToastMessage::ItemsTrashed { count: 3 });
    assert_eq!(screen.counts.trash, 3);
    assert_eq!(screen.selected_count, 0, "deleted rows leave the selection");
    ctl.main_undo();
    assert_eq!(ctl.main_screen().counts.trash, 0);
    assert_eq!(ctl.main_screen().counts.all, 10);
}

#[test]
fn the_undo_lasts_five_seconds_and_a_newer_toast_takes_it_away() {
    let mut ctl = seeded();
    ctl.main_action(MainAction::Delete, 0);
    let seq = ctl.main_screen().toast.unwrap().seq;
    // Fade-in, then the hold that makes the toast 5 s long, then the fade-out.
    assert_eq!(TOAST_ENTER + TOAST_UNDO_HOLD, Duration::from_secs(5));
    assert!(TOAST_UNDO_HOLD > TOAST_HOLD);
    assert_eq!(ctl.toast_tick(seq), Some(TOAST_UNDO_HOLD));
    assert_eq!(ctl.toast_tick(seq), Some(TOAST_EXIT));
    assert_eq!(ctl.toast_tick(seq), None);
    assert!(ctl.main_screen().toast.is_none());
    ctl.main_undo();
    assert_eq!(
        ctl.main_screen().counts.trash,
        1,
        "too late: it stays in the Trash"
    );

    // A second delete, then a copy: the copy's toast replaces the Undo.
    let mut ctl = seeded();
    ctl.main_action(MainAction::Delete, 0);
    let at = row_of(&ctl.main_screen(), "Out of office");
    ctl.main_action(MainAction::Copy, at);
    assert!(!ctl.main_screen().toast.unwrap().undo);
    ctl.main_undo();
    assert_eq!(ctl.main_screen().counts.trash, 1);
}

#[test]
fn the_trash_view_restores_deletes_for_good_and_empties() {
    let mut ctl = seeded();
    ctl.main_select(0, SelectMode::Replace);
    ctl.main_select(3, SelectMode::Extend);
    ctl.main_action(MainAction::Delete, 0);
    ctl.main_open(Section::Trash);
    let screen = ctl.main_screen();
    assert_eq!(screen.rows.len(), 4);

    // Restore one.
    ctl.main_action(MainAction::Restore, 0);
    let screen = ctl.main_screen();
    assert_eq!((screen.counts.all, screen.counts.trash), (7, 3));
    assert_eq!(message(&screen), ToastMessage::Restored { count: 1 });

    // Delete one for good.
    ctl.main_action(MainAction::DeleteForever, 0);
    let screen = ctl.main_screen();
    assert_eq!(screen.counts.trash, 2);
    assert_eq!(message(&screen), ToastMessage::DeletedForever { count: 1 });
    assert_eq!(ctl.store().trashed().unwrap().len(), 2);

    // Empty.
    ctl.main_empty_trash();
    let screen = ctl.main_screen();
    assert_eq!(screen.counts.trash, 0);
    assert_eq!(screen.rows.len(), 0);
    assert_eq!(message(&screen), ToastMessage::TrashEmptied);
    assert_eq!(ctl.store().trashed().unwrap().len(), 0);
}

/// Audit A2-8: the clock was set back after a delete, so the entry is stamped later than now.
#[test]
fn empty_trash_takes_entries_stamped_after_the_clock_too() {
    let (mut ctl, clock) = rig();
    ctl.main_screen();
    ctl.main_select(0, SelectMode::Replace);
    ctl.main_action(MainAction::Delete, 0);
    assert_eq!(ctl.store().trashed().unwrap().len(), 1);
    clock.set("2026-10-10T10:30:00Z".parse().unwrap());
    ctl.main_empty_trash();
    assert_eq!(ctl.store().trashed().unwrap().len(), 0);
    assert_eq!(ctl.main_screen().counts.trash, 0);
}

#[test]
fn the_trash_keeps_things_thirty_days_by_the_injected_clock() {
    let (mut ctl, clock) = rig();
    ctl.main_action(MainAction::Delete, 0);
    clock.set("2026-11-15T10:30:00Z".parse().unwrap()); // 29 days later
    assert_eq!(ctl.purge_expired_trash().expect("purge"), 0);
    assert_eq!(ctl.main_screen().counts.trash, 1);
    clock.set("2026-11-17T10:31:00Z".parse().unwrap()); // 31 days later
    assert_eq!(ctl.purge_expired_trash().expect("purge"), 1);
    assert_eq!(ctl.main_screen().counts.trash, 0);
}

#[test]
fn the_trash_keeps_things_for_the_days_the_setting_says() {
    let (mut ctl, clock) = rig();
    ctl.update_settings(|s| s.trash_days = 7);
    ctl.main_action(MainAction::Delete, 0);
    clock.set("2026-10-24T10:29:00Z".parse().unwrap()); // 6 days and a bit later
    assert_eq!(ctl.purge_expired_trash().expect("purge"), 0);
    clock.set("2026-10-24T10:31:00Z".parse().unwrap()); // past 7 days
    assert_eq!(ctl.purge_expired_trash().expect("purge"), 1);
}

// ---- Lists ----------------------------------------------------------------------------------

#[test]
fn the_new_list_and_new_board_names_start_from_the_words_the_window_layer_gave() {
    let mut ctl = seeded();
    ctl.set_starter_words(&snipdeck_app::starter::StarterWords {
        new_list: "Neue Liste".into(),
        new_board: "Neues Board".into(),
        ..snipdeck_app::starter::StarterWords::english()
    });
    ctl.main_new_list();
    assert_eq!(
        ctl.main_screen().editor.expect("editor").name,
        "Neue Liste 1"
    );
    ctl.main_editor_close();
    ctl.main_board_menu_open();
    let new = ctl
        .main_screen()
        .board_menu
        .unwrap()
        .iter()
        .position(|e| *e == snipdeck_app::controller::BoardMenuEntry::New)
        .unwrap();
    ctl.main_board_menu_activate(new);
    assert_eq!(
        ctl.main_screen().editor.expect("editor").name,
        "Neues Board 1"
    );
}

#[test]
fn a_new_list_opens_the_editor_and_saving_adds_and_opens_it() {
    let mut ctl = seeded();
    ctl.main_new_list();
    let editor = ctl.main_screen().editor.expect("editor");
    assert_eq!(editor.kind, EditorKind::List);
    assert!(editor.is_new && !editor.can_delete);
    assert_eq!(
        editor.name, "New list 1",
        "a sample name the editor selects"
    );

    ctl.main_editor_save("   ", None, None, Sort::MANUAL);
    let editor = ctl.main_screen().editor.expect("still open");
    assert_eq!(editor.name_error, Some(NameError::Empty));
    ctl.main_editor_edited();
    assert_eq!(ctl.main_screen().editor.unwrap().name_error, None);
    ctl.main_editor_save(&"x".repeat(101), None, None, Sort::MANUAL);
    assert_eq!(
        ctl.main_screen().editor.unwrap().name_error,
        Some(NameError::TooLong { max: 100 })
    );

    ctl.main_editor_save(
        "  Snippets 2 ",
        Some(ListAccent::Rose),
        None,
        Sort::MOST_USED,
    );
    let screen = ctl.main_screen();
    assert!(screen.editor.is_none());
    assert_eq!(screen.lists.len(), 4);
    let new = &screen.lists[3];
    assert_eq!(
        (new.name.as_str(), new.accent),
        ("Snippets 2", Some(ListAccent::Rose))
    );
    assert_eq!(screen.section, Section::List(new.id));
    assert_eq!(ctl.view().tabs.len(), 4, "the Panel's tab bar shows it");
}

#[test]
fn the_panels_plus_tab_asks_for_a_name_and_shows_the_new_list() {
    // Blind-1 L4: "+" made a list called "New list" without asking for a name.
    let mut ctl = seeded();
    assert_eq!(
        ctl.panel_new_list(),
        [Effect::OpenListEditor],
        "the editor's window opens over the Panel"
    );
    let editor = ctl.main_screen().editor.expect("the name editor opens");
    assert!(editor.is_new);
    assert_eq!(editor.name, "New list 1");
    assert_eq!(ctl.view().tabs.len(), 3, "nothing is added before Save");
    ctl.main_editor_save("Phrases", None, None, Sort::MANUAL);
    let view = ctl.view();
    assert_eq!(view.tabs.len(), 4);
    assert_eq!(
        view.tabs[view.current_tab].name, "Phrases",
        "the Panel shows the new list"
    );
    assert_eq!(message(&ctl.main_screen()), ToastMessage::ListSaved);
}

#[test]
fn a_cancelled_editor_changes_nothing() {
    let mut ctl = seeded();
    ctl.main_new_list();
    ctl.main_editor_close();
    assert!(ctl.main_screen().editor.is_none());
    assert_eq!(ctl.main_screen().lists.len(), 3);
}

#[test]
fn a_parked_list_editor_closes_and_comes_back_with_its_typed_fields() {
    let mut ctl = seeded();
    let index = list_index(&ctl.main_screen(), "Addresses");
    ctl.main_edit_list(index);
    ctl.main_editor_park("Places (typed)", None, None, Sort::RECENTLY_USED, 0);
    assert!(ctl.main_screen().editor.is_none());
    ctl.main_edit_list(index);
    let editor = ctl.main_screen().editor.expect("editor");
    assert_eq!(editor.name, "Places (typed)");
    assert!(
        editor.restored,
        "MAIN-42: the editor says the fields came back"
    );
    assert_eq!((editor.accent, editor.sort), (None, Sort::RECENTLY_USED));
    // Cancelling forgets them: the next open shows the saved list, with no notice.
    ctl.main_editor_close();
    ctl.main_edit_list(index);
    let fresh = ctl.main_screen().editor.expect("editor");
    assert_eq!(fresh.name, "Addresses");
    assert!(!fresh.restored);
}

#[test]
fn a_parked_editor_with_nothing_typed_leaves_no_draft() {
    let mut ctl = seeded();
    let index = list_index(&ctl.main_screen(), "Addresses");
    ctl.main_edit_list(index);
    let editor = ctl.main_screen().editor.expect("editor");
    ctl.main_editor_park(
        &editor.name,
        editor.accent,
        editor.icon,
        editor.sort,
        editor.board_index,
    );
    ctl.main_edit_list(index);
    ctl.main_editor_save("Renamed", None, None, Sort::MANUAL);
    ctl.main_edit_list(index);
    assert_eq!(ctl.main_screen().editor.expect("editor").name, "Renamed");
}

#[test]
fn editing_a_list_renames_recolours_and_re_sorts_it() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let index = list_index(&screen, "Addresses");
    ctl.main_edit_list(index);
    let editor = ctl.main_screen().editor.expect("editor");
    assert!(!editor.is_new && editor.can_delete);
    assert_eq!(
        (editor.name.as_str(), editor.accent),
        ("Addresses", Some(ListAccent::Amber))
    );
    ctl.main_editor_save("Places", None, None, Sort::RECENTLY_USED);
    let screen = ctl.main_screen();
    let list = &screen.lists[index];
    assert_eq!((list.name.as_str(), list.accent), ("Places", None));
    assert_eq!(ctl.view().tabs[index].name, "Places");
}

#[test]
fn a_list_saved_with_an_icon_reads_back_with_it_and_none_clears_it() {
    let mut ctl = seeded();
    let index = list_index(&ctl.main_screen(), "Addresses");
    ctl.main_edit_list(index);
    assert_eq!(ctl.main_screen().editor.unwrap().icon, None);
    ctl.main_editor_save("Addresses", None, Some(ListIcon::House), Sort::MANUAL);
    assert_eq!(ctl.main_screen().lists[index].icon, Some(ListIcon::House));
    assert_eq!(ctl.view().tabs[index].icon, Some(ListIcon::House));
    ctl.main_edit_list(index);
    assert_eq!(
        ctl.main_screen().editor.unwrap().icon,
        Some(ListIcon::House),
        "the editor opens with it"
    );
    ctl.main_editor_save("Addresses", None, None, Sort::MANUAL);
    assert_eq!(ctl.main_screen().lists[index].icon, None);
    assert_eq!(ctl.view().tabs[index].icon, None);
}

/// Gives the item in row `row` of the open view the colour label `label`.
fn label_row(ctl: &mut Ctl, row: usize, label: ItemLabel) {
    let Key::Item(id) = ctl.main_screen().rows[row].key else {
        panic!("row {row} is not an item");
    };
    ctl.open_item_editor(id);
    let fields = ctl.item_editor_view().expect("editor").fields;
    ctl.item_editor_save(&EditorInput {
        label: Some(label),
        ..fields
    });
}

#[test]
fn filtering_by_label_shows_only_matching_items_and_clearing_restores_them() {
    let mut ctl = seeded();
    let all = titles(&ctl.main_screen());
    assert!(all.len() >= 4);
    assert_eq!(
        ctl.main_screen().label_chips.len(),
        0,
        "no labels, no chips"
    );
    label_row(&mut ctl, 0, ItemLabel::Amber);
    label_row(&mut ctl, 1, ItemLabel::Teal);
    label_row(&mut ctl, 2, ItemLabel::Teal);
    let screen = ctl.main_screen();
    let chips: Vec<_> = screen
        .label_chips
        .iter()
        .map(|c| (c.label, c.count))
        .collect();
    assert_eq!(
        chips,
        [(ItemLabel::Teal, 2), (ItemLabel::Amber, 1)],
        "one chip per label in use, in the label order"
    );
    assert_eq!(screen.label_filter, None);
    let before = titles(&screen);

    ctl.main_set_label_filter(Some(ItemLabel::Teal));
    let screen = ctl.main_screen();
    assert_eq!(screen.label_filter, Some(ItemLabel::Teal));
    assert_eq!(screen.rows.len(), 2, "the count follows the filter");
    assert!(screen.rows.iter().all(|r| r.label == Some(ItemLabel::Teal)));
    assert_eq!(
        screen.label_chips.len(),
        2,
        "the chips still offer the other labels"
    );

    // One at a time: another label replaces the first.
    ctl.main_set_label_filter(Some(ItemLabel::Amber));
    assert_eq!(ctl.main_screen().rows.len(), 1);
    // A label nothing carries shows no rows, and its chip stays so it can be cleared.
    ctl.main_set_label_filter(Some(ItemLabel::Red));
    let screen = ctl.main_screen();
    assert_eq!(screen.rows.len(), 0);
    assert!(
        screen
            .label_chips
            .iter()
            .any(|c| c.label == ItemLabel::Red && c.count == 0)
    );

    ctl.main_set_label_filter(None);
    let screen = ctl.main_screen();
    assert_eq!(titles(&screen), before, "clearing restores every item");
    assert_eq!(screen.label_filter, None);
}

#[test]
fn the_label_filter_applies_to_a_list_and_to_a_search() {
    let mut ctl = seeded();
    open_list(&mut ctl, "Addresses");
    label_row(&mut ctl, 0, ItemLabel::Blue);
    let in_list = ctl.main_screen().rows.len();
    ctl.main_set_label_filter(Some(ItemLabel::Blue));
    assert_eq!(ctl.main_screen().rows.len(), 1);
    ctl.main_set_query("a");
    assert!(
        ctl.main_screen()
            .rows
            .iter()
            .all(|r| r.label == Some(ItemLabel::Blue))
    );
    ctl.main_set_query("");
    ctl.main_set_label_filter(None);
    assert_eq!(ctl.main_screen().rows.len(), in_list);
}

#[test]
fn deleting_a_list_trashes_it_with_its_items_and_undo_restores_it() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let index = list_index(&screen, "Email replies");
    assert_eq!(
        screen.lists[index].count, 6,
        "the confirmation names this count"
    );
    ctl.main_delete_list_at(index, true);
    let screen = ctl.main_screen();
    assert_eq!(screen.lists.len(), 2);
    assert_eq!(screen.counts.all, 4);
    assert_eq!(screen.counts.trash, 1, "one entry, whatever is inside it");
    assert_eq!(
        message(&screen),
        ToastMessage::ListTrashed {
            name: "Email replies".into()
        }
    );
    ctl.main_undo();
    let screen = ctl.main_screen();
    assert_eq!(screen.lists.len(), 3);
    assert_eq!(screen.counts.all, 10);
    assert_eq!(screen.lists[0].name, "Email replies", "back in its place");
}

/// The ids of the items of the list called `name` on the open board, in order.
fn item_titles_of(ctl: &Ctl, screen: &MainScreen, name: &str) -> Vec<String> {
    let id = screen.lists[list_index(screen, name)].id;
    ctl.store()
        .items(id)
        .expect("items")
        .iter()
        .map(|i| i.title.clone())
        .collect()
}

#[test]
fn restoring_a_deleted_list_brings_its_items_back_from_the_list_that_kept_them() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let index = list_index(&screen, "Email replies");
    let kept_by = screen.lists[index + 1].name.clone();
    let own = item_titles_of(&ctl, &screen, "Email replies");
    let theirs = item_titles_of(&ctl, &screen, &kept_by);
    assert!(own.len() > 1, "the demo list holds items");
    ctl.main_delete_list_at(index, false);
    let screen = ctl.main_screen();
    assert_eq!(
        item_titles_of(&ctl, &screen, &kept_by).len(),
        own.len() + theirs.len(),
        "they moved to the next list"
    );
    ctl.main_open(Section::Trash);
    let at = row_of(&ctl.main_screen(), "Email replies");
    ctl.main_action(MainAction::Restore, at);
    assert_eq!(
        message(&ctl.main_screen()),
        ToastMessage::ListRestoredItems {
            name: "Email replies".into(),
            back: own.len(),
            total: own.len(),
        }
    );
    let screen = ctl.main_screen();
    assert_eq!(item_titles_of(&ctl, &screen, "Email replies"), own);
    assert_eq!(item_titles_of(&ctl, &screen, &kept_by), theirs);
}

#[test]
fn restoring_a_deleted_list_leaves_items_that_moved_on_or_were_deleted_and_says_so() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let index = list_index(&screen, "Email replies");
    let kept_by = screen.lists[index + 1].name.clone();
    let far = screen.lists[index + 2].name.clone();
    let own = item_titles_of(&ctl, &screen, "Email replies");
    ctl.main_delete_list_at(index, false);
    // One of them moves on to a third list, one is deleted.
    open_list(&mut ctl, &kept_by);
    let row = row_of(&ctl.main_screen(), &own[0]);
    ctl.main_select(row, SelectMode::Replace);
    assert!(ctl.main_action(MainAction::Move, row).is_none());
    let screen = ctl.main_screen();
    let target = screen
        .move_targets
        .iter()
        .position(|t| t.label == far)
        .expect("the third list");
    ctl.main_move_to(target);
    let row = row_of(&ctl.main_screen(), &own[1]);
    ctl.main_select(row, SelectMode::Replace);
    ctl.main_action(MainAction::Delete, row);
    ctl.main_open(Section::Trash);
    let at = row_of(&ctl.main_screen(), "Email replies");
    ctl.main_action(MainAction::Restore, at);
    assert_eq!(
        message(&ctl.main_screen()),
        ToastMessage::ListRestoredItems {
            name: "Email replies".into(),
            back: own.len() - 2,
            total: own.len(),
        }
    );
    let screen = ctl.main_screen();
    assert_eq!(
        item_titles_of(&ctl, &screen, "Email replies"),
        own[2..].to_vec(),
        "only the ones still where they were"
    );
    assert!(item_titles_of(&ctl, &screen, &far).contains(&own[0]));
}

#[test]
fn a_restored_lists_old_record_does_not_pull_items_back_after_a_later_delete_with_its_items() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let index = list_index(&screen, "Email replies");
    let kept_by = screen.lists[index + 1].name.clone();
    let own = item_titles_of(&ctl, &screen, "Email replies");
    ctl.main_delete_list_at(index, false);
    ctl.main_open(Section::Trash);
    let at = row_of(&ctl.main_screen(), "Email replies");
    ctl.main_action(MainAction::Restore, at);
    // One item goes to the other list by hand, then the list is deleted with its items.
    open_list(&mut ctl, "Email replies");
    let row = row_of(&ctl.main_screen(), &own[0]);
    ctl.main_select(row, SelectMode::Replace);
    assert!(ctl.main_action(MainAction::Move, row).is_none());
    let target = ctl
        .main_screen()
        .move_targets
        .iter()
        .position(|t| t.label == kept_by)
        .expect("the other list");
    ctl.main_move_to(target);
    let screen = ctl.main_screen();
    let index = list_index(&screen, "Email replies");
    ctl.main_delete_list_at(index, true);
    ctl.main_open(Section::Trash);
    let at = row_of(&ctl.main_screen(), "Email replies");
    ctl.main_action(MainAction::Restore, at);
    let screen = ctl.main_screen();
    assert!(
        item_titles_of(&ctl, &screen, &kept_by).contains(&own[0]),
        "the item moved by hand stays where it is"
    );
    assert_eq!(
        item_titles_of(&ctl, &screen, "Email replies"),
        own[1..].to_vec()
    );
}

#[test]
fn a_list_deleted_with_no_record_in_the_store_restores_with_the_fallback_toast() {
    use snipdeck_core::{Board, Item, List, Placement};
    let dir = tempfile::tempdir().expect("dir");
    let mut store = Store::open(dir.path()).expect("store");
    let board = Board::new(Name::new("B").expect("name"), now());
    store.insert_board(&board, Placement::Last).expect("board");
    let a = List::new(board.id, Name::new("A").expect("name"), now());
    let b = List::new(board.id, Name::new("Z").expect("name"), now());
    store.insert_list(&a, Placement::Last).expect("a");
    store.insert_list(&b, Placement::Last).expect("b");
    let item = Item::new(a.id, "One".to_owned(), snipdeck_core::ItemKind::Text, now());
    let content = store.put(b"body".to_vec()).expect("blob");
    let formats =
        snipdeck_core::Formats::new(vec![snipdeck_core::Format::Text(content)]).expect("formats");
    store
        .insert_item(&item, &formats, Placement::Last)
        .expect("item");
    let (mut ctl, _) = rig_on(store);
    ctl.main_delete_list_at(0, false);
    // A store from before the record existed holds no rows for it.
    let raw = rusqlite::Connection::open(dir.path().join("snipdeck.db")).expect("raw");
    raw.execute("DELETE FROM list_kept_items", [])
        .expect("clear");
    drop(raw);
    ctl.main_open(Section::Trash);
    let at = row_of(&ctl.main_screen(), "A");
    ctl.main_action(MainAction::Restore, at);
    assert_eq!(
        message(&ctl.main_screen()),
        ToastMessage::ListRestored {
            name: "A".into(),
            kept_by: Some("Z".into()),
        }
    );
    assert_eq!(ctl.store().item(item.id).expect("item").list_id, b.id);
}

#[test]
fn undoing_a_restored_list_sends_its_items_back_to_the_list_that_kept_them() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let index = list_index(&screen, "Email replies");
    let kept_by = screen.lists[index + 1].name.clone();
    let kept = item_titles_of(&ctl, &screen, &kept_by);
    let own = item_titles_of(&ctl, &screen, "Email replies");
    ctl.main_delete_list_at(index, false);
    ctl.main_open(Section::Trash);
    let at = row_of(&ctl.main_screen(), "Email replies");
    ctl.main_action(MainAction::Restore, at);
    ctl.undo();
    let screen = ctl.main_screen();
    let mut both = kept;
    both.extend(own);
    assert_eq!(item_titles_of(&ctl, &screen, &kept_by), both);
}

#[test]
fn a_list_deleted_before_the_record_existed_restores_as_it_always_did() {
    // Trashed straight in the store: no record of where its items went, no history step.
    let mut store = demo::store(now()).expect("demo store");
    let board = store.boards().expect("boards")[0].id;
    let list = store.lists(board).expect("lists")[0].clone();
    store
        .trash(snipdeck_store::Trashable::List(list.id), now())
        .expect("trash");
    let (mut ctl, _) = rig_on(store);
    ctl.main_open(Section::Trash);
    let at = row_of(&ctl.main_screen(), list.name.as_str());
    ctl.main_action(MainAction::Restore, at);
    assert_eq!(
        message(&ctl.main_screen()),
        ToastMessage::ListRestored {
            name: list.name.as_str().to_owned(),
            kept_by: None,
        }
    );
}

#[test]
fn restoring_a_list_whose_items_were_deleted_with_it_says_plainly_it_is_back() {
    let mut ctl = seeded();
    let index = list_index(&ctl.main_screen(), "Email replies");
    ctl.main_delete_list_at(index, true);
    ctl.main_open(Section::Trash);
    let at = row_of(&ctl.main_screen(), "Email replies");
    ctl.main_action(MainAction::Restore, at);
    assert_eq!(
        message(&ctl.main_screen()),
        ToastMessage::ListRestored {
            name: "Email replies".into(),
            kept_by: None,
        }
    );
}

#[test]
fn the_editor_can_delete_a_list_after_its_confirmation() {
    let mut ctl = seeded();
    let index = list_index(&ctl.main_screen(), "Code");
    ctl.main_edit_list(index);
    ctl.main_editor_delete();
    let screen = ctl.main_screen();
    assert!(screen.editor.is_none());
    assert_eq!(screen.lists.len(), 2);
    assert!(screen.toast.unwrap().undo);
}

// ---- The Panel's list tab menu --------------------------------------------------------------

fn tab_index(ctl: &Ctl, name: &str) -> usize {
    ctl.view()
        .tabs
        .iter()
        .position(|t| t.name == name)
        .expect("tab")
}

#[test]
fn the_list_menu_opens_on_a_tab_and_closes_without_a_choice() {
    let mut ctl = seeded();
    assert_eq!(ctl.view().list_menu, None);
    ctl.open_list_menu(tab_index(&ctl, "Code"));
    assert_eq!(ctl.view().list_menu, Some(LIST_MENU.to_vec()));
    ctl.close_list_menu();
    assert_eq!(ctl.view().list_menu, None);
    ctl.open_list_menu(99);
    assert_eq!(ctl.view().list_menu, None, "no such tab");
    assert!(ctl.main_screen().editor.is_none());
}

#[test]
fn the_list_menu_edits_the_list_it_was_opened_on() {
    let mut ctl = seeded();
    ctl.open_list_menu(tab_index(&ctl, "Code"));
    assert_eq!(ctl.choose_list_menu(0), vec![Effect::OpenListEditor]);
    assert_eq!(ctl.view().list_menu, None, "a choice closes the menu");
    let editor = ctl.main_screen().editor.expect("editor");
    assert_eq!(editor.name, "Code");
    assert!(!editor.is_new && editor.can_delete);
    ctl.main_editor_save("Items", None, None, Sort::MANUAL);
    assert_eq!(ctl.view().tabs[tab_index(&ctl, "Items")].name, "Items");
}

#[test]
fn the_list_menu_delete_trashes_at_once_with_undo_and_opens_nothing() {
    // UX-20: a list goes to the Trash, so Delete acts at once and offers Undo: no dialog, and
    // never the list editor (O52).
    let mut ctl = seeded();
    let tabs = ctl.view().tabs.len();
    let code = tab_index(&ctl, "Code");
    ctl.open_list_menu(code);
    assert_eq!(ctl.choose_list_menu(1), vec![], "no window opens");
    assert!(
        ctl.main_screen().editor.is_none(),
        "the list editor stays shut"
    );
    assert_eq!(ctl.view().list_menu, None, "the menu closed");
    assert_eq!(ctl.view().tabs.len(), tabs - 1, "gone at once");
    assert!(ctl.view().toast.expect("toast").undo);
    ctl.main_undo();
    assert_eq!(ctl.view().tabs.len(), tabs);
}

#[test]
fn a_double_click_on_a_tab_opens_the_list_editor() {
    let mut ctl = seeded();
    let code = tab_index(&ctl, "Code");
    assert_eq!(ctl.edit_list_tab(code), vec![Effect::OpenListEditor]);
    let editor = ctl.main_screen().editor.expect("editor");
    assert_eq!(editor.name, "Code");
}

// ---- Boards ---------------------------------------------------------------------------------

#[test]
fn a_new_board_is_made_through_the_menu_and_opened() {
    let mut ctl = seeded();
    ctl.main_board_menu_open();
    let new = ctl
        .main_screen()
        .board_menu
        .unwrap()
        .iter()
        .position(|e| *e == snipdeck_app::controller::BoardMenuEntry::New)
        .unwrap();
    ctl.main_board_menu_activate(new);
    let editor = ctl.main_screen().editor.expect("board editor");
    assert_eq!(editor.kind, EditorKind::Board);
    assert!(editor.is_new);
    assert_eq!(editor.name, "New board 1");
    ctl.main_editor_save("Side projects", None, None, Sort::MANUAL);
    let screen = ctl.main_screen();
    assert_eq!(screen.board_name, "Side projects");
    assert_eq!(screen.lists.len(), 0);
    assert_eq!(ctl.store().boards().unwrap().len(), 3);
    assert_eq!(
        ctl.view().board_name,
        "Work",
        "the Panel keeps its own board"
    );
}

fn menu_index(ctl: &mut Ctl, entry: &snipdeck_app::controller::BoardMenuEntry) -> usize {
    ctl.main_board_menu_open();
    let menu = ctl.main_screen().board_menu.unwrap();
    ctl.main_board_menu_close();
    menu.iter().position(|e| e == entry).expect("entry")
}

fn board_id(ctl: &Ctl, name: &str) -> snipdeck_core::BoardId {
    ctl.store()
        .boards()
        .unwrap()
        .iter()
        .find(|b| b.name.as_str() == name)
        .expect("board")
        .id
}

#[test]
fn renaming_the_open_board_uses_the_board_editor() {
    let mut ctl = seeded();
    let work = board_id(&ctl, "Work");
    ctl.main_edit_board_by_id(work);
    let editor = ctl.main_screen().editor.unwrap();
    assert_eq!(editor.name, "Work");
    assert!(!editor.can_delete, "Work is the home board");
    ctl.main_editor_save("Office", None, None, Sort::MANUAL);
    assert_eq!(ctl.main_screen().board_name, "Office");
    assert_eq!(ctl.view().board_name, "Office");
}

#[test]
fn deleting_a_board_trashes_it_at_once_and_undo_restores_it() {
    let mut ctl = seeded();
    let personal = board_id(&ctl, "Personal");
    let all = ctl.main_screen().counts.all;
    ctl.main_delete_board(personal);
    let screen = ctl.main_screen();
    assert!(
        screen.editor.is_none(),
        "O52: Delete never opens the board editor"
    );
    assert_eq!(screen.board_name, "Work", "the open board stays open");
    assert_eq!(screen.counts.all, all);
    assert_eq!(
        message(&screen),
        ToastMessage::BoardTrashed {
            name: "Personal".into()
        }
    );
    ctl.main_undo();
    assert_eq!(ctl.store().boards().unwrap().len(), 2);
    assert_eq!(ctl.main_screen().board_name, "Work");
    assert_eq!(
        message(&ctl.main_screen()),
        ToastMessage::BoardRestored {
            name: "Personal".into()
        },
        "the undo names the board, not \"Restored 1 item\""
    );
}

#[test]
fn restoring_a_board_from_the_trash_names_the_board() {
    let mut ctl = seeded();
    let personal = board_id(&ctl, "Personal");
    ctl.main_delete_board(personal);
    ctl.main_open(Section::Trash);
    ctl.main_action(MainAction::Restore, 0);
    assert_eq!(
        message(&ctl.main_screen()),
        ToastMessage::BoardRestored {
            name: "Personal".into()
        }
    );
}

#[test]
fn the_home_board_and_the_last_board_cannot_be_deleted() {
    let mut ctl = seeded();
    let work = board_id(&ctl, "Work");
    ctl.main_delete_board(work);
    assert_eq!(
        ctl.store().boards().unwrap().len(),
        2,
        "Work is the home board"
    );
    let personal = board_id(&ctl, "Personal");
    ctl.main_delete_board(personal);
    ctl.main_delete_board(work);
    let screen = ctl.main_screen();
    assert!(screen.editor.is_none());
    assert_eq!(ctl.store().boards().unwrap().len(), 1);
}

#[test]
fn a_deleted_board_comes_back_from_the_trash_however_many_boards_there_are() {
    use snipdeck_app::controller::BoardMenuEntry;
    let mut ctl = seeded();
    for n in 0..8 {
        let new = menu_index(&mut ctl, &BoardMenuEntry::New);
        ctl.main_board_menu_activate(new);
        ctl.main_editor_save(&format!("Extra {n}"), None, None, Sort::MANUAL);
    }
    let many = ctl.store().boards().unwrap().len();
    assert_eq!(many, 10);
    // Delete the open board, add another, then restore the first from the Trash.
    let open = board_id(&ctl, "Extra 7");
    ctl.main_delete_board(open);
    let gone = ctl.store().trashed().unwrap()[0].target;
    let new = menu_index(&mut ctl, &BoardMenuEntry::New);
    ctl.main_board_menu_activate(new);
    ctl.main_editor_save("Replacement", None, None, Sort::MANUAL);
    assert_eq!(ctl.store().boards().unwrap().len(), many);
    ctl.main_open(Section::Trash);
    let at = ctl
        .main_screen()
        .rows
        .iter()
        .position(|r| r.key.trashable() == Some(gone))
        .unwrap();
    ctl.main_action(MainAction::Restore, at);
    assert_eq!(ctl.store().boards().unwrap().len(), many + 1);
    assert_eq!(
        ctl.main_screen().counts.trash,
        0,
        "nothing waits in the Trash"
    );
}

// ---- Reordering -----------------------------------------------------------------------------

#[test]
fn alt_arrows_move_an_item_within_its_list_and_the_cursor_follows() {
    let mut ctl = seeded();
    open_list(&mut ctl, "Email replies");
    ctl.main_select(1, SelectMode::Replace);
    ctl.main_reorder_items(1);
    let screen = ctl.main_screen();
    assert_eq!(
        titles(&screen)[..3],
        ["Thanks, received", "Out of office", "Invoice reminder"]
    );
    assert_eq!(screen.cursor, 2);
    ctl.main_reorder_items(-1);
    ctl.main_reorder_items(-1);
    let screen = ctl.main_screen();
    assert_eq!(titles(&screen)[0], "Invoice reminder");
    assert_eq!(screen.cursor, 0);
    ctl.main_reorder_items(-1);
    assert_eq!(ctl.main_screen().cursor, 0, "off the top does nothing");
    assert_eq!(
        ctl.view().rows[0].title,
        "Invoice reminder",
        "the Panel agrees"
    );
}

#[test]
fn alt_arrows_move_a_multi_selection_as_a_block() {
    // MAIN-11: a drag moves the whole selection, so the keys must too (WCAG 2.5.7).
    let mut ctl = seeded();
    open_list(&mut ctl, "Email replies");
    let before = titles(&ctl.main_screen());
    ctl.main_select(1, SelectMode::Replace);
    ctl.main_select(2, SelectMode::Extend);
    ctl.main_reorder_items(-1);
    let after = titles(&ctl.main_screen());
    assert_eq!(
        after[..3],
        [before[1].clone(), before[2].clone(), before[0].clone()],
        "the two selected items moved up past the first"
    );
    assert_eq!(ctl.main_screen().selected_count, 2, "the selection stays");
}

#[test]
fn moving_an_item_by_the_keyboard_says_where_it_went_and_the_ends_say_nothing() {
    let mut ctl = seeded();
    open_list(&mut ctl, "Email replies");
    let total = ctl.main_screen().rows.len();
    ctl.main_select(0, SelectMode::Replace);
    ctl.main_reorder_items(-1);
    assert!(
        ctl.main_screen().toast.is_none(),
        "off the top does nothing, silently"
    );
    ctl.main_reorder_items(1);
    assert_eq!(
        message(&ctl.main_screen()),
        ToastMessage::ItemPlaced { position: 2, total }
    );
}

#[test]
fn keyboard_moves_under_a_label_filter_swap_with_the_next_shown_row() {
    let mut ctl = seeded();
    open_list(&mut ctl, "Email replies");
    let all = titles(&ctl.main_screen());
    label_row(&mut ctl, 1, ItemLabel::Teal);
    label_row(&mut ctl, 3, ItemLabel::Teal);
    ctl.main_set_label_filter(Some(ItemLabel::Teal));
    ctl.main_select(0, SelectMode::Replace);
    ctl.main_reorder_items(1);
    let screen = ctl.main_screen();
    assert_eq!(titles(&screen), [all[3].clone(), all[1].clone()]);
    assert_eq!(
        message(&screen),
        ToastMessage::ItemPlaced {
            position: 2,
            total: 2
        },
        "counted among the rows shown"
    );
    ctl.main_reorder_items(1);
    assert_eq!(titles(&ctl.main_screen()), titles(&screen), "the end");
}

#[test]
fn a_keyboard_move_of_a_block_does_not_replace_an_undo_toast() {
    let mut ctl = seeded();
    open_list(&mut ctl, "Email replies");
    ctl.main_select(2, SelectMode::Replace);
    ctl.main_action(MainAction::Delete, 2);
    assert!(ctl.main_screen().toast.as_ref().is_some_and(|t| t.undo));
    ctl.main_select(0, SelectMode::Replace);
    ctl.main_reorder_items(1);
    assert!(
        ctl.main_screen().toast.as_ref().is_some_and(|t| t.undo),
        "the Undo button stays"
    );
}

#[test]
fn repeated_keyboard_moves_update_one_toast() {
    let mut ctl = seeded();
    open_list(&mut ctl, "Email replies");
    ctl.main_select(0, SelectMode::Replace);
    ctl.main_reorder_items(1);
    let seq = ctl.main_screen().toast.expect("a toast");
    ctl.main_reorder_items(1);
    let again = ctl.main_screen().toast.expect("a toast");
    assert_eq!(seq.seq, again.seq, "the same toast, not restarted");
    assert_eq!(
        again.message,
        ToastMessage::ItemPlaced {
            position: 3,
            total: ctl.main_screen().rows.len()
        }
    );
}

fn panel_selected_title(ctl: &Ctl) -> String {
    let view = ctl.view();
    view.rows[view.selected].title.clone()
}

#[test]
fn alt_arrows_in_the_panel_move_the_selected_row_and_say_where_it_went() {
    let mut ctl = seeded();
    let before = panel_titles(&ctl);
    let total = before.len();
    ctl.panel_move_selected(-1);
    assert_eq!(panel_titles(&ctl), before, "off the top does nothing");
    assert!(ctl.main_screen().toast.is_none());
    ctl.panel_move_selected(1);
    let mut want = before.clone();
    let first = want.remove(0);
    want.insert(1, first.clone());
    assert_eq!(panel_titles(&ctl), want);
    assert_eq!(panel_selected_title(&ctl), first, "the selection follows");
    assert_eq!(
        message(&ctl.main_screen()),
        ToastMessage::ItemPlaced { position: 2, total }
    );
    for _ in 0..total {
        ctl.panel_move_selected(1);
    }
    let end = panel_titles(&ctl);
    ctl.panel_move_selected(1);
    assert_eq!(panel_titles(&ctl), end, "off the bottom does nothing");
    assert_eq!(end.last(), Some(&first));
}

/// The labels of the open "Move to…" choice.
fn move_choice(ctl: &Ctl) -> Vec<ChooseLabel> {
    ctl.view()
        .choose_menu
        .expect("the Move to choice")
        .entries
        .into_iter()
        .map(|e| e.label)
        .collect()
}

/// Opens row `index`'s item menu and its "Move to…" choice.
fn open_move(ctl: &mut Ctl, index: usize) -> Vec<ChooseLabel> {
    ctl.open_item_menu(index, false);
    let menu = ctl.view().item_menu.expect("the item menu");
    let at = menu
        .iter()
        .position(|e| *e == ItemMenuEntry::MoveTo)
        .expect("Move to");
    ctl.choose_item_menu(at);
    move_choice(ctl)
}

const UP: usize = 0;
const DOWN: usize = 1;

/// Blind 4 M1: Left or Esc in a second level goes back to the item menu; a second one closes it.
#[test]
fn back_from_a_second_level_returns_to_the_item_menu() {
    let mut ctl = seeded();
    let _ = open_move(&mut ctl, 0);
    assert!(ctl.view().choose_menu.is_some());
    ctl.back_item_menu();
    assert!(ctl.view().choose_menu.is_none(), "the level closes");
    assert!(ctl.view().item_menu.is_some(), "the item menu is back");
    ctl.back_item_menu();
    assert!(
        ctl.view().item_menu.is_none(),
        "a menu with no parent closes"
    );
}

#[test]
fn the_panels_move_to_choice_moves_the_row_and_disables_the_ends() {
    let mut ctl = seeded();
    let before = panel_titles(&ctl);
    let choice = open_move(&mut ctl, 0);
    assert_eq!(
        choice[UP],
        ChooseLabel::Order {
            down: false,
            enabled: false
        },
        "top row"
    );
    assert_eq!(
        choice[DOWN],
        ChooseLabel::Order {
            down: true,
            enabled: true
        }
    );
    assert!(
        matches!(choice[2], ChooseLabel::List(_)),
        "the lists follow"
    );
    ctl.choose_item_menu(DOWN);
    let mut want = before.clone();
    let first = want.remove(0);
    want.insert(1, first);
    assert_eq!(panel_titles(&ctl), want);
    assert!(ctl.view().item_menu.is_none(), "the menu closes");
    assert!(ctl.view().choose_menu.is_none(), "the choice closes");

    let last = before.len() - 1;
    let choice = open_move(&mut ctl, last);
    assert_eq!(
        choice[DOWN],
        ChooseLabel::Order {
            down: true,
            enabled: false
        },
        "bottom row"
    );
    assert_eq!(
        choice[UP],
        ChooseLabel::Order {
            down: false,
            enabled: true
        }
    );
    // A list row still moves the item to that list: the order rows shift the lists by two.
    let lists: Vec<String> = choice
        .iter()
        .filter_map(|l| match l {
            ChooseLabel::List(name) => Some(name.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(lists.len(), choice.len() - 2);
}

#[test]
fn the_panels_item_menu_has_no_move_up_or_down_rows_of_its_own() {
    // Blind test 2 H13: with them the last row, Move to Trash, fell below the menu's fold.
    let mut ctl = seeded();
    ctl.open_item_menu(0, false);
    let menu = ctl.view().item_menu.expect("the item menu");
    assert_eq!(menu.last(), Some(&ItemMenuEntry::Trash));
    let rows = menu
        .iter()
        .filter(|e| **e != ItemMenuEntry::Separator)
        .count();
    // 14 with "Rename" (blind 3 H7); the Panel test `a_fourteen_row_item_menu_shows_every_row_in_a_normal_panel`
    // measures that they all fit.
    assert!(rows <= 14, "{menu:?}");
}

#[test]
fn the_panels_move_entries_are_disabled_in_a_search_and_in_a_list_sorted_by_use() {
    let off = [
        ChooseLabel::Order {
            down: false,
            enabled: false,
        },
        ChooseLabel::Order {
            down: true,
            enabled: false,
        },
    ];
    let mut ctl = seeded();
    ctl.set_query("a");
    assert_eq!(open_move(&mut ctl, 0)[..2], off);
    ctl.set_query("");
    ctl.close_item_menu();

    let tab = ctl
        .view()
        .tabs
        .iter()
        .position(|t| t.name == "Code")
        .unwrap();
    let index = list_index(&ctl.main_screen(), "Code");
    ctl.main_edit_list(index);
    ctl.main_editor_save("Code", Some(ListAccent::Violet), None, Sort::MOST_USED);
    ctl.select_tab(tab);
    assert_eq!(open_move(&mut ctl, 0)[..2], off);
}

#[test]
fn dragging_a_row_onto_another_row_puts_it_in_that_place() {
    let mut ctl = seeded();
    open_list(&mut ctl, "Email replies");
    let before = titles(&ctl.main_screen());
    ctl.main_drop_row(0, 2);
    let after = titles(&ctl.main_screen());
    assert_eq!(
        after[..3],
        [before[1].clone(), before[2].clone(), before[0].clone()]
    );
    ctl.main_drop_row(2, 0);
    assert_eq!(titles(&ctl.main_screen()), before, "and back");
    ctl.main_drop_row(1, 1);
    assert_eq!(
        titles(&ctl.main_screen()),
        before,
        "onto itself does nothing"
    );
}

#[test]
fn the_cursor_follows_a_dragged_row_when_a_label_filter_hides_others() {
    let mut ctl = seeded();
    open_list(&mut ctl, "Email replies");
    let titles_now = titles(&ctl.main_screen());
    label_row(&mut ctl, 1, ItemLabel::Teal);
    label_row(&mut ctl, 3, ItemLabel::Teal);
    ctl.main_set_label_filter(Some(ItemLabel::Teal));
    let shown = titles(&ctl.main_screen());
    assert_eq!(shown, [titles_now[1].clone(), titles_now[3].clone()]);
    ctl.main_drop_row(0, 1);
    let screen = ctl.main_screen();
    assert_eq!(
        titles(&screen),
        [titles_now[3].clone(), titles_now[1].clone()]
    );
    assert_eq!(
        screen.rows[screen.cursor].title, titles_now[1],
        "on the dragged row"
    );
}

#[test]
fn a_row_can_be_dropped_on_a_list_from_a_view_that_cannot_reorder() {
    let mut ctl = seeded();
    assert!(!ctl.main_screen().reorderable, "All items");
    let first = ctl.main_screen().rows[0].title.clone();
    let code = list_index(&ctl.main_screen(), "Code");
    ctl.main_drop_on_list(0, code);
    open_list(&mut ctl, "Code");
    assert!(titles(&ctl.main_screen()).contains(&first));
}

#[test]
fn dragging_rows_does_nothing_in_a_system_view() {
    let mut ctl = seeded();
    let before = titles(&ctl.main_screen());
    ctl.main_drop_row(0, 1);
    assert_eq!(titles(&ctl.main_screen()), before, "All items");
}

#[test]
fn dropping_a_row_on_a_list_moves_the_item_to_its_end() {
    let mut ctl = seeded();
    open_list(&mut ctl, "Email replies");
    let first = titles(&ctl.main_screen())[0].clone();
    let code = list_index(&ctl.main_screen(), "Code");
    ctl.main_drop_on_list(0, code);
    assert!(
        !titles(&ctl.main_screen()).contains(&first),
        "gone from the open list"
    );
    open_list(&mut ctl, "Code");
    assert_eq!(titles(&ctl.main_screen()).last(), Some(&first));
}

#[test]
fn dropping_a_row_on_its_own_list_does_nothing() {
    let mut ctl = seeded();
    open_list(&mut ctl, "Email replies");
    let before = titles(&ctl.main_screen());
    let own = list_index(&ctl.main_screen(), "Email replies");
    ctl.main_drop_on_list(0, own);
    assert_eq!(titles(&ctl.main_screen()), before);
}

#[test]
fn dragging_a_list_onto_another_puts_it_in_that_place() {
    let mut ctl = seeded();
    ctl.main_drop_list(2, 0);
    let names: Vec<_> = ctl
        .main_screen()
        .lists
        .iter()
        .map(|l| l.name.clone())
        .collect();
    assert_eq!(names, ["Code", "Email replies", "Addresses"]);
    ctl.main_drop_list(0, 9);
    let again: Vec<_> = ctl
        .main_screen()
        .lists
        .iter()
        .map(|l| l.name.clone())
        .collect();
    assert_eq!(again, names, "a target out of range does nothing");
}

#[test]
fn text_dropped_on_the_panel_becomes_an_item_at_the_top_of_the_shown_list() {
    let mut ctl = seeded();
    let before = ctl.view().rows.len();
    ctl.panel_drop_text("A dropped sentence.");
    let view = ctl.view();
    assert_eq!(view.rows.len(), before + 1);
    assert_eq!(view.rows[0].title, "A dropped sentence.");
    assert!(matches!(
        ctl.main_screen().toast.map(|t| t.message),
        Some(ToastMessage::Saved { .. })
    ));
}

#[test]
fn a_dropped_address_becomes_a_link_and_blank_text_saves_nothing() {
    let mut ctl = seeded();
    ctl.panel_drop_text("https://example.com/page");
    assert_eq!(ctl.view().rows[0].kind, snipdeck_core::ItemKind::Link);
    let count = ctl.view().rows.len();
    ctl.panel_drop_text("   \n ");
    assert_eq!(ctl.view().rows.len(), count);
}

#[test]
fn dropping_a_panel_row_on_a_tab_moves_the_item_to_that_lists_end() {
    let mut ctl = seeded();
    let first = ctl.view().rows[0].title.clone();
    let tabs = ctl.view().tabs.clone();
    let other = tabs.iter().position(|t| !t.active).unwrap();
    ctl.panel_drop_on_tab(0, other);
    assert!(
        !ctl.view().rows.iter().any(|r| r.title == first),
        "gone from the shown list"
    );
    ctl.select_tab(other);
    assert_eq!(ctl.view().rows.last().unwrap().title, first);
    assert!(matches!(
        ctl.main_screen().toast.map(|t| t.message),
        Some(ToastMessage::ItemsMoved { count: 1, .. })
    ));
}

#[test]
fn dropping_a_panel_row_on_its_own_tab_does_nothing() {
    let mut ctl = seeded();
    let before: Vec<_> = ctl.view().rows.iter().map(|r| r.title.clone()).collect();
    let own = ctl.view().tabs.iter().position(|t| t.active).unwrap();
    ctl.panel_drop_on_tab(0, own);
    let after: Vec<_> = ctl.view().rows.iter().map(|r| r.title.clone()).collect();
    assert_eq!(before, after);
}

fn panel_titles(ctl: &Ctl) -> Vec<String> {
    ctl.view().rows.iter().map(|r| r.title.clone()).collect()
}

#[test]
fn main_quick_add_saves_to_the_open_list() {
    let mut ctl = seeded();
    open_list(&mut ctl, "Code");
    let before = titles(&ctl.main_screen());
    assert!(ctl.quick_add(
        "a quick note",
        "",
        None,
        false,
        snipdeck_app::item_editor::Origin::Main
    ));
    let after = titles(&ctl.main_screen());
    assert_eq!(
        after.len(),
        before.len() + 1,
        "one more row in the open list"
    );
    assert_eq!(after.last().map(String::as_str), Some("a quick note"));
    assert!(
        !ctl.quick_add(
            "  \n",
            "",
            None,
            false,
            snipdeck_app::item_editor::Origin::Main
        ),
        "blank text adds nothing"
    );
}

#[test]
fn dragging_a_marked_panel_row_moves_every_marked_row_in_one_step() {
    let mut ctl = seeded();
    let before = panel_titles(&ctl);
    assert!(before.len() >= 4);
    ctl.panel_mark(0, SelectMode::Toggle);
    ctl.panel_mark(1, SelectMode::Toggle);
    let last = before.len() - 1;
    ctl.panel_drop_row(0, last);
    let mut want: Vec<String> = before[2..].to_vec();
    want.extend_from_slice(&before[..2]);
    assert_eq!(panel_titles(&ctl), want);
    ctl.undo();
    assert_eq!(panel_titles(&ctl), before, "one Undo");
}

#[test]
fn main_quick_add_selects_the_new_row_in_main_and_leaves_the_panel_alone() {
    let mut ctl = seeded();
    open_list(&mut ctl, "Code");
    let code_tab = ctl
        .view()
        .tabs
        .iter()
        .position(|t| t.name == "Code")
        .unwrap();
    ctl.select_tab(code_tab);
    let panel_before = ctl.view().selected;
    assert!(ctl.quick_add(
        "fresh quick note",
        "",
        None,
        false,
        snipdeck_app::item_editor::Origin::Main
    ));
    let screen = ctl.main_screen();
    assert_eq!(screen.rows[screen.cursor].title, "fresh quick note");
    assert_eq!(ctl.view().selected, panel_before);
}

#[test]
fn dragging_marked_rows_onto_a_list_moves_them_all_in_one_undoable_step() {
    let mut ctl = seeded();
    open_list(&mut ctl, "Email replies");
    let before = titles(&ctl.main_screen());
    ctl.main_select(0, SelectMode::Replace);
    ctl.main_select(1, SelectMode::Toggle);
    let code = list_index(&ctl.main_screen(), "Code");
    ctl.main_drop_on_list(1, code);
    let screen = ctl.main_screen();
    assert_eq!(titles(&screen), before[2..], "both left the open list");
    assert!(matches!(
        message(&screen),
        ToastMessage::ItemsMoved { count: 2, .. }
    ));
    assert_eq!(
        ctl.history_view().undo,
        Some(snipdeck_app::history::Action::Move)
    );
    ctl.undo();
    assert_eq!(
        titles(&ctl.main_screen()),
        before,
        "one Undo brings both back"
    );
}

#[test]
fn dragging_marked_panel_rows_onto_a_tab_moves_them_all_in_one_undoable_step() {
    let mut ctl = seeded();
    let before = panel_titles(&ctl);
    ctl.panel_mark(0, SelectMode::Toggle);
    ctl.panel_mark(1, SelectMode::Toggle);
    let other = ctl
        .view()
        .tabs
        .iter()
        .position(|t| !t.active)
        .expect("another tab");
    ctl.panel_drop_on_tab(0, other);
    assert_eq!(panel_titles(&ctl), before[2..], "both left the shown list");
    assert!(matches!(
        ctl.main_screen().toast.map(|t| t.message),
        Some(ToastMessage::ItemsMoved { count: 2, .. })
    ));
    assert_eq!(
        ctl.history_view().undo,
        Some(snipdeck_app::history::Action::Move)
    );
    ctl.undo();
    assert_eq!(panel_titles(&ctl), before);
}

#[test]
fn dropping_a_panel_row_on_a_marked_row_changes_nothing() {
    let mut ctl = seeded();
    let before = panel_titles(&ctl);
    ctl.panel_mark(0, SelectMode::Toggle);
    ctl.panel_mark(2, SelectMode::Toggle);
    ctl.panel_drop_row(0, 2);
    assert_eq!(panel_titles(&ctl), before);
    assert_eq!(ctl.history_view().undo, None);
}

#[test]
fn a_panel_drag_leaves_a_row_that_is_collapsed_to_deleted_behind() {
    let mut ctl = seeded();
    let before = panel_titles(&ctl);
    ctl.panel_delete_mode(true);
    ctl.panel_delete_row(1);
    ctl.panel_mark(0, SelectMode::Toggle);
    ctl.panel_mark(1, SelectMode::Toggle);
    let last = before.len() - 1;
    ctl.panel_drop_row(0, last);
    let live: Vec<String> = ctl
        .view()
        .rows
        .iter()
        .filter(|r| !r.deleted_pending)
        .map(|r| r.title.clone())
        .collect();
    let mut want: Vec<String> = before[2..].to_vec();
    want.push(before[0].clone());
    assert_eq!(
        live, want,
        "only the live marked row moved; the collapsed one stayed out"
    );
}

#[test]
fn dragging_a_panel_row_onto_another_takes_its_place() {
    let mut ctl = seeded();
    let before = panel_titles(&ctl);
    assert!(before.len() >= 3, "the demo list has rows to arrange");
    ctl.panel_drop_row(0, 2);
    let mut want = before.clone();
    let moved = want.remove(0);
    want.insert(2, moved);
    assert_eq!(panel_titles(&ctl), want, "down");
    ctl.panel_drop_row(2, 0);
    assert_eq!(panel_titles(&ctl), before, "and back up");
}

#[test]
fn dragging_a_panel_row_onto_itself_or_out_of_range_does_nothing() {
    let mut ctl = seeded();
    let before = panel_titles(&ctl);
    ctl.panel_drop_row(1, 1);
    ctl.panel_drop_row(0, 99);
    ctl.panel_drop_row(99, 0);
    assert_eq!(panel_titles(&ctl), before);
}

#[test]
fn the_moved_panel_row_stays_selected() {
    let mut ctl = seeded();
    let moved = ctl.view().rows[0].title.clone();
    ctl.panel_drop_row(0, 2);
    let view = ctl.view();
    assert_eq!(view.rows[view.selected].title, moved);
}

#[test]
fn panel_rows_do_not_move_during_a_search_or_in_a_sorted_list() {
    let mut ctl = seeded();
    let before = panel_titles(&ctl);
    ctl.set_query("a");
    assert!(!ctl.view().rows_reorderable);
    ctl.panel_drop_row(0, 1);
    ctl.set_query("");
    assert!(ctl.view().rows_reorderable);
    assert_eq!(panel_titles(&ctl), before, "the manual order is untouched");
}

#[test]
fn panel_rows_do_not_move_in_a_list_sorted_by_use() {
    let mut ctl = seeded();
    let tab = ctl
        .view()
        .tabs
        .iter()
        .position(|t| t.name == "Code")
        .unwrap();
    let index = list_index(&ctl.main_screen(), "Code");
    ctl.main_edit_list(index);
    ctl.main_editor_save("Code", Some(ListAccent::Violet), None, Sort::MOST_USED);
    ctl.select_tab(tab);
    assert!(!ctl.view().rows_reorderable);
    let before = panel_titles(&ctl);
    ctl.panel_drop_row(0, 1);
    assert_eq!(panel_titles(&ctl), before);
}

#[test]
fn items_do_not_move_in_a_sorted_list_a_search_or_a_system_view() {
    let mut ctl = seeded();
    let before = titles(&ctl.main_screen());
    ctl.main_reorder_items(1);
    assert_eq!(titles(&ctl.main_screen()), before, "All items");

    open_list(&mut ctl, "Code");
    let index = list_index(&ctl.main_screen(), "Code");
    ctl.main_edit_list(index);
    ctl.main_editor_save("Code", Some(ListAccent::Violet), None, Sort::MOST_USED);
    let before = titles(&ctl.main_screen());
    ctl.main_reorder_items(1);
    assert_eq!(titles(&ctl.main_screen()), before, "sorted by use");
}

#[test]
fn lists_and_boards_reorder_with_the_same_steps() {
    let mut ctl = seeded();
    ctl.main_reorder_list(2, -1);
    let names: Vec<_> = ctl
        .main_screen()
        .lists
        .iter()
        .map(|l| l.name.clone())
        .collect();
    assert_eq!(names, ["Email replies", "Code", "Addresses"]);
    assert_eq!(
        ctl.view()
            .tabs
            .iter()
            .map(|t| t.name.clone())
            .collect::<Vec<_>>(),
        names,
        "the Panel's tabs follow"
    );
    ctl.main_reorder_list(0, -1);
    assert_eq!(
        ctl.main_screen().lists[0].name,
        "Email replies",
        "off the top"
    );

    let work = board_id(&ctl, "Work");
    ctl.main_move_board(work, 1);
    let boards: Vec<_> = ctl
        .store()
        .boards()
        .unwrap()
        .iter()
        .map(|b| b.name.as_str().to_owned())
        .collect();
    assert_eq!(boards, ["Personal", "Work"]);
    assert_eq!(ctl.main_screen().board_name, "Work");
}

#[test]
fn moving_a_list_says_where_it_went() {
    // MAIN-12: the same announcement as an item move.
    let mut ctl = seeded();
    let total = ctl.main_screen().lists.len();
    ctl.main_reorder_list(2, -1);
    assert_eq!(
        message(&ctl.main_screen()),
        ToastMessage::ItemPlaced { position: 2, total }
    );
}

#[test]
fn an_empty_view_has_nothing_to_act_on() {
    let mut ctl = seeded();
    ctl.main_open(Section::Recent);
    assert!(ctl.main_action(MainAction::Delete, 0).is_none());
    assert_eq!(ctl.main_screen().counts.trash, 0);
}

// ---- Maintenance ----------------------------------------------------------------------------

#[test]
fn maintenance_reports_a_damaged_library_and_a_crash_as_toasts() {
    use snipdeck_app::{maintenance::MaintenanceOutcome, toast::ToastKind};
    let mut ctl = seeded();
    ctl.report_maintenance(MaintenanceOutcome::IntegrityOk);
    assert!(ctl.main_screen().toast.is_none(), "a clean check is silent");

    ctl.report_maintenance(MaintenanceOutcome::IntegrityProblems(vec!["x".into()]));
    let screen = ctl.main_screen();
    assert_eq!(
        screen.toast.as_ref().expect("a toast").kind,
        ToastKind::Danger
    );
    assert_eq!(message(&screen), ToastMessage::LibraryProblem);

    // The plain crash notice waits behind the fresh error and takes over when its guard ends.
    ctl.report_maintenance(MaintenanceOutcome::CrashedLastTime);
    assert_eq!(message(&ctl.main_screen()), ToastMessage::LibraryProblem);
    let error = ctl.main_screen().toast.expect("the error").seq;
    ctl.toast_tick(error);
    ctl.toast_tick(error);
    assert_eq!(message(&ctl.main_screen()), ToastMessage::CrashedLastTime);
}

#[test]
fn the_main_windows_help_entries_queue_the_same_effect_as_the_panels_kebab() {
    use snipdeck_app::controller::{Effect, HelpTopic};
    let (mut ctl, _) = rig();
    for topic in [
        HelpTopic::Troubleshoot,
        HelpTopic::Guide,
        HelpTopic::About,
        HelpTopic::Shortcuts,
    ] {
        ctl.main_open_help(topic);
        assert_eq!(ctl.take_pending(), [Effect::OpenHelp(topic)]);
    }
    assert_eq!(
        ctl.open_help(HelpTopic::Guide),
        [Effect::OpenHelp(HelpTopic::Guide)]
    );
}

#[test]
fn the_real_jobs_back_up_purge_and_check_the_library_on_the_injected_clock() {
    use snipdeck_app::maintenance::{self, Maintenance};
    let dir = tempfile::tempdir().unwrap();
    let (mut ctl, clock) = rig();
    ctl.main_action(MainAction::Delete, 0);
    assert_eq!(ctl.main_screen().counts.trash, 1);

    // 31 days later, on the first run after a start: the entry is purged, a backup exists and
    // the blobs are swept (four outcomes: backup, purge, sweep, check).
    clock.set("2026-11-17T10:31:00Z".parse().unwrap());
    let mut m = Maintenance::new(dir.path(), Box::new(clock.clone()));
    assert_eq!(maintenance::run(&mut m, &mut ctl).outcomes, 4);
    assert_eq!(ctl.main_screen().counts.trash, 0);
    let backups = snipdeck_portable::backup::list_backups(&snipdeck_portable::backup::backups_dir(
        dir.path(),
    ))
    .unwrap();
    assert_eq!(backups.len(), 1);
    assert!(dir.path().join("maintenance.json").exists());

    // An hour later nothing is due; a restart does not change that.
    clock.set("2026-11-17T11:31:00Z".parse().unwrap());
    assert_eq!(maintenance::run(&mut m, &mut ctl).outcomes, 0);
    let mut restarted = Maintenance::new(dir.path(), Box::new(clock.clone()));
    assert_eq!(maintenance::run(&mut restarted, &mut ctl).outcomes, 0);
}

#[test]
fn the_main_window_can_show_the_panel_again_and_names_its_hotkey() {
    use snipdeck_app::controller::Effect;
    let (mut ctl, _) = rig();
    // The rig's settings stand for an existing install, which keeps the older chord.
    assert_eq!(ctl.main_screen().panel_hotkey, "Ctrl+Alt+Space");
    // The Panel was closed: "Show Panel" asks the host to show it, as the tray does.
    drop(ctl.hide());
    assert!(!ctl.visible());
    ctl.main_toggle_panel();
    assert!(ctl.visible());
    assert_eq!(ctl.take_pending(), [Effect::ShowPanel]);
}

#[test]
fn the_panel_button_and_palette_hide_a_panel_that_is_showing() {
    use snipdeck_app::{commands::Command, controller::Effect};
    let (mut ctl, _) = rig();
    assert!(ctl.main_screen().panel_visible, "the Panel is up");
    ctl.main_toggle_panel();
    assert_eq!(ctl.take_pending(), [Effect::HidePanel]);
    assert!(!ctl.visible());
    assert!(
        !ctl.main_screen().panel_visible,
        "the button now offers Show"
    );
    ctl.main_toggle_panel();
    assert_eq!(ctl.take_pending(), [Effect::ShowPanel]);
    assert!(ctl.main_screen().panel_visible);
    ctl.run_command(Command::ShowPanel, 0);
    assert_eq!(
        ctl.take_pending(),
        [Effect::HidePanel],
        "the palette toggles too"
    );
}

// ---- The command palette's routes ----------------------------------------------------------------

#[test]
fn palette_commands_that_belong_to_other_windows_queue_the_menus_effects() {
    use snipdeck_app::{
        commands::Command,
        controller::{Effect, HelpTopic, SettingsAction},
    };
    let mut ctl = seeded();
    for (command, effects) in [
        (Command::Settings, vec![Effect::OpenSettings]),
        (
            Command::ImportLibrary,
            vec![Effect::SettingsAction(SettingsAction::Import)],
        ),
        (
            Command::ExportLibrary,
            vec![Effect::SettingsAction(SettingsAction::Export)],
        ),
        (
            Command::BackUpNow,
            vec![Effect::SettingsAction(SettingsAction::BackUp)],
        ),
        (
            Command::Symbols,
            vec![Effect::ShowPanel, Effect::ShowSymbols],
        ),
        // The Panel is up in this rig, so the toggle hides it.
        (Command::ShowPanel, vec![Effect::HidePanel]),
        (Command::Tour, vec![]),
        (
            Command::Shortcuts,
            vec![Effect::OpenHelp(HelpTopic::Shortcuts)],
        ),
        (Command::UserGuide, vec![Effect::OpenHelp(HelpTopic::Guide)]),
        (
            Command::Troubleshoot,
            vec![Effect::OpenHelp(HelpTopic::Troubleshoot)],
        ),
        (Command::About, vec![Effect::OpenHelp(HelpTopic::About)]),
        // The optional support page: the shell opens it, nothing else changes.
        (Command::Support, vec![Effect::OpenSupport]),
    ] {
        ctl.run_command(command, 0);
        assert_eq!(ctl.take_pending(), effects, "{command:?}");
    }
}

#[test]
fn palette_navigation_and_view_commands_change_the_main_screen() {
    use snipdeck_app::{commands::Command, main_window::ViewMode};
    let mut ctl = seeded();
    ctl.run_command(Command::GoTrash, 0);
    assert_eq!(ctl.main_screen().section, Section::Trash);
    ctl.run_command(Command::GoPinned, 0);
    assert_eq!(ctl.main_screen().section, Section::Pinned);
    ctl.run_command(Command::GoAll, 0);
    assert_eq!(ctl.main_screen().section, Section::All);
    ctl.run_command(Command::ViewTile, 0);
    assert_eq!(ctl.main_screen().view_mode, ViewMode::Tile);
    ctl.run_command(Command::DensityCompact, 0);
    assert_eq!(ctl.main_screen().view_mode, ViewMode::Compact);
    ctl.main_clear_selection();
    ctl.run_command(Command::SelectAll, 0);
    let screen = ctl.main_screen();
    assert_eq!(screen.selected_count, screen.rows.len(), "Select all items");
}

#[test]
fn palette_item_commands_act_on_the_row_under_the_cursor() {
    use snipdeck_app::commands::Command;
    let mut ctl = seeded();
    let before = ctl.main_screen();
    let target = before.rows[1].title.clone();
    let pinned = before.rows[1].pinned;

    ctl.run_command(Command::PinItem, 1);
    let after = ctl.main_screen();
    assert_eq!(after.rows[row_of(&after, &target)].pinned, !pinned);

    ctl.run_command(Command::TrashItem, row_of(&after, &target));
    let after = ctl.main_screen();
    assert!(!titles(&after).contains(&target), "moved to the Trash");
    assert_eq!(after.counts.trash, before.counts.trash + 1);
}

#[test]
fn the_palette_duplicate_command_puts_a_copy_after_the_row_under_the_cursor() {
    use snipdeck_app::commands::Command;
    let mut ctl = seeded();
    let before = ctl.main_screen();
    let target = before.rows[1].title.clone();

    ctl.run_command(Command::DuplicateItem, 1);
    let after = ctl.main_screen();
    assert_eq!(
        after.rows.len(),
        before.rows.len() + 1,
        "one copy was added"
    );
    assert_eq!(
        titles(&after).iter().filter(|t| **t == target).count(),
        1,
        "the original keeps its title"
    );
    assert_eq!(after.rows[2].title, format!("{target} copy"));
    assert_eq!(after.cursor, 2, "the cursor is on the copy");
    assert_eq!(
        after.rows[1].key, before.rows[1].key,
        "the original stays where it was, the copy goes after it"
    );
    assert_ne!(after.rows[2].key, before.rows[2].key);
}

#[test]
fn the_palette_new_list_command_opens_the_list_editor() {
    use snipdeck_app::{commands::Command, main_window::EditorKind};
    let mut ctl = seeded();
    ctl.run_command(Command::NewList, 0);
    let editor = ctl.main_screen().editor.expect("the list editor");
    assert_eq!(editor.kind, EditorKind::List);
    assert!(editor.is_new);
}

#[test]
fn opening_another_section_clears_the_label_filter() {
    let mut ctl = seeded();
    label_row(&mut ctl, 0, ItemLabel::Teal);
    ctl.main_set_label_filter(Some(ItemLabel::Teal));
    open_list(&mut ctl, "Addresses");
    let screen = ctl.main_screen();
    assert_eq!(screen.label_filter, None);
    assert!(
        !screen.rows.is_empty(),
        "the other list shows all its items"
    );
    ctl.main_set_label_filter(Some(ItemLabel::Teal));
    ctl.main_open(snipdeck_app::main_window::Section::Trash);
    assert_eq!(ctl.main_screen().label_filter, None);
}

#[test]
fn duplicating_a_labelled_item_keeps_its_label() {
    let mut ctl = seeded();
    label_row(&mut ctl, 0, ItemLabel::Teal);
    let screen = ctl.main_screen();
    let id = match screen.rows[0].key {
        snipdeck_app::main_window::Key::Item(id) => id,
        other => panic!("{other:?}"),
    };
    let list = ctl.store().item(id).unwrap().list_id;
    assert!(ctl.main_action(MainAction::Duplicate, 0).is_none());
    let labelled = ctl
        .store()
        .items(list)
        .unwrap()
        .iter()
        .filter(|i| i.label == Some(ItemLabel::Teal))
        .count();
    assert_eq!(labelled, 2, "the copy carries the label");
}

// ---- The Panel's board menu --------------------------------------------------------------------

#[test]
fn the_panel_board_menu_ends_with_new_and_manage() {
    use snipdeck_app::controller::BoardMenuEntry;
    let mut ctl = seeded();
    ctl.open_board_menu();
    let menu = ctl.view().board_menu.expect("menu open");
    let boards = ctl.store().boards().unwrap().len();
    assert_eq!(menu.len(), boards + 1 + 2, "boards, a divider, two actions");
    assert_eq!(
        menu[boards..],
        [
            BoardMenuEntry::Separator,
            BoardMenuEntry::New,
            BoardMenuEntry::Manage,
        ]
    );
}

#[test]
fn the_panel_new_board_entry_opens_the_board_editor() {
    let mut ctl = seeded();
    ctl.open_board_menu();
    let new = ctl.view().board_menu.unwrap().len() - 2;
    let effects = ctl.choose_board(new);
    assert!(effects.contains(&Effect::OpenListEditor));
    assert!(ctl.view().board_menu.is_none(), "the menu closes");
    let editor = ctl.main_screen().editor.expect("board editor");
    assert_eq!(editor.kind, EditorKind::Board);
    assert!(editor.is_new);
}

#[test]
fn the_panel_manage_entry_opens_the_board_manager() {
    let mut ctl = seeded();
    ctl.open_board_menu();
    let manage = ctl.view().board_menu.unwrap().len() - 1;
    let effects = ctl.choose_board(manage);
    assert!(effects.contains(&Effect::OpenListEditor));
    assert!(ctl.view().board_menu.is_none(), "the menu closes");
    let rows = ctl.main_screen().board_rows.expect("manager open");
    assert_eq!(rows.len(), 2);
}

fn toast_message(ctl: &mut Ctl) -> Option<ToastMessage> {
    ctl.main_screen().toast.map(|t| t.message)
}

#[test]
fn pin_duplicate_and_drag_reorder_confirm_in_the_main_window() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let at = row_of(&screen, "Out of office");
    ctl.main_action(MainAction::Pin, at);
    let screen = ctl.main_screen();
    let at = row_of(&screen, "Out of office");
    assert!(screen.rows[at].pinned);
    assert_eq!(
        toast_message(&mut ctl),
        Some(ToastMessage::Pinned { on: true, count: 1 })
    );
    ctl.main_action(MainAction::Pin, at);
    assert_eq!(
        toast_message(&mut ctl),
        Some(ToastMessage::Pinned {
            on: false,
            count: 1
        })
    );
    ctl.main_action(MainAction::Duplicate, at);
    assert_eq!(toast_message(&mut ctl), Some(ToastMessage::Duplicated));
}

#[test]
fn dragging_a_row_in_manual_order_announces_where_it_went() {
    let mut ctl = seeded();
    open_list(&mut ctl, "Email replies");
    ctl.main_drop_row(0, 1);
    assert!(
        matches!(
            toast_message(&mut ctl),
            Some(ToastMessage::ItemPlaced { position: 2, .. })
        ),
        "{:?}",
        toast_message(&mut ctl)
    );
}

#[test]
fn saving_a_new_list_or_board_from_the_editor_says_so() {
    let mut ctl = seeded();
    ctl.main_new_list();
    ctl.main_editor_save("Fresh list", None, None, Sort::MANUAL);
    assert_eq!(toast_message(&mut ctl), Some(ToastMessage::ListSaved));
    ctl.main_board_menu_open();
    let new = ctl
        .main_screen()
        .board_menu
        .unwrap()
        .iter()
        .position(|e| *e == snipdeck_app::controller::BoardMenuEntry::New)
        .unwrap();
    ctl.main_board_menu_activate(new);
    ctl.main_editor_save("Fresh board", None, None, Sort::MANUAL);
    assert_eq!(toast_message(&mut ctl), Some(ToastMessage::BoardSaved));
}

// ---- The list sort (O30) --------------------------------------------------------------------

#[test]
fn sorting_from_the_header_matches_the_editor() {
    let mut ctl = seeded();
    open_list(&mut ctl, "Code");
    assert_eq!(ctl.main_screen().sort, Sort::MANUAL);
    ctl.main_set_sort(Sort::RECENTLY_USED);
    let screen = ctl.main_screen();
    assert_eq!(screen.sort, Sort::RECENTLY_USED);
    assert!(!screen.reorderable);
    // The List editor opens on the same value, and saving it unchanged keeps it.
    let index = list_index(&screen, "Code");
    ctl.main_edit_list(index);
    let editor = ctl.main_screen().editor.expect("the editor");
    assert_eq!(editor.sort, Sort::RECENTLY_USED);
    ctl.main_editor_close();
    // A list the header did not touch is as it was.
    open_list(&mut ctl, "Addresses");
    assert_eq!(ctl.main_screen().sort, Sort::MANUAL);
    // And the rows follow the choice, exactly as when the editor makes it.
    let mut other = seeded();
    open_list(&mut other, "Code");
    let index = list_index(&other.main_screen(), "Code");
    other.main_edit_list(index);
    other.main_editor_save("Code", None, None, Sort::RECENTLY_USED);
    open_list(&mut ctl, "Code");
    assert_eq!(titles(&ctl.main_screen()), titles(&other.main_screen()));
}

#[test]
fn dragging_in_a_sorted_list_offers_manual() {
    let mut ctl = seeded();
    let code = open_list(&mut ctl, "Code");
    let id = match code.section {
        Section::List(id) => id,
        other => panic!("{other:?}"),
    };
    ctl.main_set_sort(Sort::MOST_USED);
    let before = titles(&ctl.main_screen());
    ctl.main_drop_row(0, 1);
    let screen = ctl.main_screen();
    assert_eq!(titles(&screen), before, "nothing moved");
    assert_eq!(message(&screen), ToastMessage::SwitchToManual { list: id });
    ctl.toast_action();
    let screen = ctl.main_screen();
    assert_eq!(screen.sort, Sort::MANUAL, "the toast's button switched it");
    assert!(screen.reorderable);
    assert_eq!(message(&screen), ToastMessage::ListSaved);
    // Alt+Down offers it the same way.
    ctl.main_set_sort(Sort::MOST_USED);
    ctl.main_reorder_items(1);
    assert_eq!(
        message(&ctl.main_screen()),
        ToastMessage::SwitchToManual { list: id }
    );
    // Alt+Up on the first row and Alt+Down on the last offer it alike.
    for delta in [-1, 1] {
        ctl.toast_action();
        ctl.main_set_sort(Sort::MOST_USED);
        let last = ctl.main_screen().rows.len() - 1;
        ctl.main_select(if delta < 0 { 0 } else { last }, SelectMode::Replace);
        ctl.main_reorder_items(delta);
        assert_eq!(
            message(&ctl.main_screen()),
            ToastMessage::SwitchToManual { list: id },
            "delta {delta}"
        );
    }
}

#[test]
fn a_drag_in_all_items_or_during_a_search_offers_nothing() {
    let mut ctl = seeded();
    ctl.main_drop_row(0, 1);
    assert!(ctl.main_screen().toast.is_none(), "All items");
    open_list(&mut ctl, "Email replies");
    ctl.main_set_query("a");
    ctl.main_drop_row(0, 1);
    assert!(ctl.main_screen().toast.is_none(), "a search");
}

#[test]
fn the_panel_list_menu_sorts_and_a_panel_drag_in_a_sorted_list_offers_manual() {
    let mut ctl = seeded();
    let tab = tab_index(&ctl, "Code");
    ctl.select_tab(tab);
    ctl.open_list_menu(tab);
    assert_eq!(ctl.view().list_menu_sort, Sort::MANUAL);
    let at = LIST_MENU
        .iter()
        .position(|e| *e == ListMenuEntry::SortBy(Sort::MOST_USED))
        .expect("a Sort by row");
    assert_eq!(ctl.choose_list_menu(at), vec![]);
    assert_eq!(ctl.view().list_menu, None, "the menu closes");
    assert!(!ctl.view().rows_reorderable);
    let before = panel_titles(&ctl);
    ctl.panel_drop_row(0, 1);
    assert_eq!(panel_titles(&ctl), before);
    let list = match ctl.view().toast.expect("a toast").message {
        ToastMessage::SwitchToManual { list } => list,
        other => panic!("{other:?}"),
    };
    ctl.toast_action();
    assert!(ctl.view().rows_reorderable);
    assert_eq!(ctl.store().list(list).unwrap().sort, Sort::MANUAL);
}

/// MAIN-25: a text export that leaves items out says how many were written.
#[test]
fn an_export_that_leaves_sensitive_items_out_says_how_many_were_written() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let with_secret = (0..screen.lists.len())
        .find(|&i| {
            ctl.store()
                .items(screen.lists[i].id)
                .unwrap()
                .iter()
                .any(|item| item.sensitive)
        })
        .expect("the demo library has a list with a sensitive item");
    let dir = tempfile::tempdir().expect("dir");
    ctl.main_export_list(with_secret, dir.path())
        .expect("a file");
    match message(&ctl.main_screen()) {
        ToastMessage::ExportedSome { written, total, .. } => assert!(written < total),
        other => panic!("expected a partial export toast, got {other:?}"),
    }
}

/// MAIN-24: ticking a tag on several selected rows says how many changed; a tag delete says which.
#[test]
fn a_tag_on_several_rows_and_a_tag_delete_are_announced() {
    let mut ctl = rig_with_tags();
    ctl.main_select(0, SelectMode::Replace);
    ctl.main_select(2, SelectMode::Extend);
    ctl.main_action(MainAction::Tag, 0);
    ctl.main_toggle_tag(0, true);
    match toast_message(&mut ctl) {
        Some(ToastMessage::ItemsTagged { count, added: true }) => assert_eq!(count, 3),
        other => panic!("expected an ItemsTagged toast, got {other:?}"),
    }
    ctl.main_toggle_tag(0, false);
    assert!(matches!(
        toast_message(&mut ctl),
        Some(ToastMessage::ItemsTagged { added: false, .. })
    ));
    let name = tag_names(&mut ctl)[0].clone();
    ctl.main_delete_tag(0);
    match toast_message(&mut ctl) {
        Some(ToastMessage::TagDeleted { name: said }) => assert_eq!(said, name),
        other => panic!("expected a TagDeleted toast, got {other:?}"),
    }
}

// ---- Dropping rows on the sidebar's Trash and tags (MAIN-15) --------------------------------

#[test]
fn dropping_a_row_on_the_trash_trashes_it_with_an_undo() {
    let mut ctl = seeded();
    let at = row_of(&ctl.main_screen(), "Out of office");
    ctl.main_drop_on_trash(at);
    let screen = ctl.main_screen();
    assert!(!titles(&screen).contains(&"Out of office".to_owned()));
    assert_eq!(screen.counts.trash, 1);
    assert_eq!(message(&screen), ToastMessage::ItemsTrashed { count: 1 });
    assert!(screen.toast.as_ref().unwrap().undo);
}

#[test]
fn dropping_a_selection_on_the_trash_takes_every_selected_row() {
    let mut ctl = seeded();
    ctl.main_select_all();
    ctl.main_drop_on_trash(0);
    let screen = ctl.main_screen();
    assert_eq!(screen.counts.all, 0);
    assert_eq!(screen.counts.trash, 10);
    // Blind-1 H9: the other board's item was never in reach.
    assert_eq!(ctl.store().all_items().unwrap().len(), 1);
}

#[test]
fn dropping_in_the_trash_itself_does_nothing() {
    let mut ctl = seeded();
    ctl.main_action(MainAction::Delete, 0);
    ctl.main_open(Section::Trash);
    ctl.main_drop_on_trash(0);
    assert_eq!(ctl.main_screen().counts.trash, 1);
    assert_eq!(ctl.main_screen().rows.len(), 1);
}

#[test]
fn dropping_a_row_on_a_tag_tags_it_and_says_so() {
    let tag = Tag::new(Name::new("invoices").unwrap());
    let mut store = demo::store(now()).unwrap();
    store.insert_tag(&tag).unwrap();
    let (mut ctl, _) = rig_on(store);
    let at = row_of(&ctl.main_screen(), "Invoice reminder");
    ctl.main_drop_on_tag(at, 0);
    let screen = ctl.main_screen();
    assert_eq!(screen.tags[0].count, 1);
    assert_eq!(
        message(&screen),
        ToastMessage::ItemsTagged {
            count: 1,
            added: true
        }
    );
    // A second drop changes nothing and says nothing new.
    ctl.main_drop_on_tag(at, 0);
    assert_eq!(ctl.main_screen().tags[0].count, 1);
    // Out of range targets are ignored.
    ctl.main_drop_on_tag(at, 9);
    ctl.main_drop_on_tag(99, 0);
    assert_eq!(ctl.main_screen().tags[0].count, 1);
}

#[test]
fn a_tag_drop_is_one_undo_step() {
    let tag = Tag::new(Name::new("invoices").unwrap());
    let mut store = demo::store(now()).unwrap();
    store.insert_tag(&tag).unwrap();
    let (mut ctl, _) = rig_on(store);
    ctl.main_select_all();
    ctl.main_drop_on_tag(0, 0);
    assert_eq!(ctl.main_screen().tags[0].count, 10);
    ctl.undo();
    assert_eq!(ctl.main_screen().tags[0].count, 0);
}

// ---- Moving a list to another board (MAIN-23) -------------------------------------------------

/// Whether the board `board` holds a list called `list`.
fn board_has_list(ctl: &Ctl, board: &str, list: &str) -> bool {
    let boards = ctl.store().boards().expect("boards");
    let board = boards
        .iter()
        .find(|b| b.name.as_str() == board)
        .unwrap_or_else(|| panic!("no board {board}"));
    ctl.store()
        .lists(board.id)
        .expect("lists")
        .iter()
        .any(|l| l.name.as_str() == list)
}

#[test]
fn the_list_editor_moves_a_list_to_another_board_and_opens_it_there() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let index = list_index(&screen, "Addresses");
    let list = screen.lists[index].id;
    ctl.main_edit_list(index);
    let editor = ctl.main_screen().editor.expect("editor");
    assert_eq!(editor.boards.len(), 2);
    assert_eq!(editor.boards[editor.board_index].1, "Work");
    let other = 1 - editor.board_index;
    let other_name = editor.boards[other].1.clone();
    ctl.main_editor_set_board(other);
    ctl.main_editor_save("Addresses", None, None, Sort::MANUAL);
    let screen = ctl.main_screen();
    assert_eq!(screen.board_name, other_name, "the other board is open");
    assert_eq!(screen.section, Section::List(list), "and the list with it");
    assert_eq!(screen.rows.len(), 2, "its items went along");
    assert!(screen.editor.is_none());
    assert!(!board_has_list(&ctl, "Work", "Addresses"));
    assert!(board_has_list(&ctl, &other_name, "Addresses"));
}

#[test]
fn move_to_board_offers_the_other_boards_and_moves_the_list_there_with_one_undo() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let index = list_index(&screen, "Addresses");
    let list = screen.lists[index].id;
    assert_eq!(
        screen.list_board_choices.len(),
        0,
        "closed: nothing offered"
    );
    ctl.main_list_board_start(index);
    let screen = ctl.main_screen();
    assert_eq!(
        screen.list_board_choices.len(),
        1,
        "every board but its own"
    );
    let other_name = screen.list_board_choices[0].clone();
    assert_ne!(other_name, "Work");
    ctl.main_list_board_chosen(0);
    let screen = ctl.main_screen();
    assert_eq!(screen.list_board_choices.len(), 0, "answered: closed");
    assert_eq!(screen.board_name, other_name, "the other board is open");
    assert_eq!(screen.section, Section::List(list), "and the list with it");
    assert_eq!(message(&screen), ToastMessage::ListSaved);
    assert!(!board_has_list(&ctl, "Work", "Addresses"));
    assert!(board_has_list(&ctl, &other_name, "Addresses"));
    ctl.undo();
    assert!(board_has_list(&ctl, "Work", "Addresses"));
    assert!(!board_has_list(&ctl, &other_name, "Addresses"));
}

#[test]
fn move_to_board_closed_without_a_pick_moves_nothing() {
    let mut ctl = seeded();
    let index = list_index(&ctl.main_screen(), "Addresses");
    ctl.main_list_board_start(index);
    ctl.main_list_board_cancel();
    assert_eq!(ctl.main_screen().list_board_choices.len(), 0);
    ctl.main_list_board_chosen(0);
    assert!(board_has_list(&ctl, "Work", "Addresses"));
}

#[test]
fn a_list_saved_on_its_own_board_stays_and_a_new_list_lands_on_the_chosen_board() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let index = list_index(&screen, "Code");
    ctl.main_edit_list(index);
    ctl.main_editor_save("Code", None, None, Sort::MANUAL);
    assert_eq!(ctl.main_screen().board_name, "Work");
    assert!(board_has_list(&ctl, "Work", "Code"));
    ctl.main_new_list();
    let editor = ctl.main_screen().editor.expect("new list editor");
    assert!(editor.is_new);
    let other = 1 - editor.board_index;
    let other_name = editor.boards[other].1.clone();
    ctl.main_editor_set_board(other);
    ctl.main_editor_save("Fresh", None, None, Sort::MANUAL);
    assert!(board_has_list(&ctl, &other_name, "Fresh"));
    assert!(!board_has_list(&ctl, "Work", "Fresh"));
}

#[test]
fn a_parked_list_editor_keeps_the_board_that_was_picked() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let index = list_index(&screen, "Code");
    ctl.main_edit_list(index);
    let editor = ctl.main_screen().editor.expect("editor");
    let other = 1 - editor.board_index;
    ctl.main_editor_park("Code", None, None, Sort::MANUAL, other);
    ctl.main_edit_list(index);
    let back = ctl.main_screen().editor.expect("editor again");
    assert_eq!(back.board_index, other, "the typed board comes back");
}

/// Audit 6 row 61: a parked list editor keeps the board itself, not its place in the list of boards.
#[test]
fn a_parked_list_editor_keeps_its_board_when_the_boards_are_reordered() {
    for pick_other in [false, true] {
        let mut ctl = seeded();
        let index = list_index(&ctl.main_screen(), "Code");
        ctl.main_edit_list(index);
        let editor = ctl.main_screen().editor.expect("editor");
        let at = if pick_other {
            1 - editor.board_index
        } else {
            editor.board_index
        };
        let wanted = editor.boards[at].0;
        ctl.main_editor_park("Code (typed)", None, None, Sort::MANUAL, at);
        let first = editor.boards[0].0;
        ctl.main_move_board(first, 1);
        ctl.main_edit_list(index);
        let back = ctl.main_screen().editor.expect("editor again");
        assert_eq!(back.boards[1].0, first, "the boards swapped");
        assert_eq!(
            back.boards[back.board_index].0, wanted,
            "picked: {pick_other}"
        );
    }
}

#[test]
fn the_move_chooser_lists_the_open_board_first_then_the_others_with_their_board() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let labels: Vec<&str> = screen
        .move_targets
        .iter()
        .map(|t| t.label.as_str())
        .collect();
    assert_eq!(labels[..3], ["Email replies", "Addresses", "Code"]);
    assert!(
        labels.len() > 3,
        "the other board's lists follow: {labels:?}"
    );
    assert_ne!(screen.move_targets[3].board, screen.move_targets[0].board);
    assert_ne!(
        labels[3], "",
        "a list of another board is named with its board"
    );
    let far = screen.move_targets[3].list;
    let row = row_of(&screen, "Out of office");
    ctl.main_select(row, SelectMode::Replace);
    assert!(ctl.main_action(MainAction::Move, row).is_none());
    ctl.main_move_to(3);
    let moved = ctl.main_screen();
    assert!(matches!(
        message(&moved),
        ToastMessage::ItemsMoved { count: 1, .. }
    ));
    let items = ctl.store().items(far).expect("items");
    assert!(items.iter().any(|i| i.title == "Out of office"));
}

// ---- Picture thumbnails of image rows (MAIN-21) and the Detail pane (MAIN-22) -------------------

fn png_of(width: u32, height: u32) -> Vec<u8> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let pixels = vec![200_u8; (width * height * 4) as usize];
    encoder
        .write_header()
        .and_then(|mut w| w.write_image_data(&pixels))
        .expect("png");
    png
}

fn store_with_pictures(count: usize) -> Store {
    let mut store = demo::store(now()).expect("demo store");
    let board = store.boards().expect("boards")[0].id;
    let list = store.lists(board).expect("lists")[0].clone();
    let to = snipdeck_app::capture::Destination {
        id: list.id,
        name: list.name.as_str().to_owned(),
    };
    for n in 0..count {
        snipdeck_app::capture::capture_image(
            &mut store,
            &to,
            png_of(4, 2),
            &format!("Shot {n}"),
            now(),
        )
        .expect("captured");
    }
    store
}

#[test]
fn an_image_row_gets_its_thumbnail_once_and_only_when_asked() {
    let (mut ctl, _) = rig_on(store_with_pictures(2));
    let screen = ctl.main_screen();
    let row = row_of(&screen, "Shot 0");
    assert!(screen.rows[row].image_stamp.is_some());
    assert!(
        screen.rows[row].thumb.is_none(),
        "nothing is decoded unasked"
    );
    assert_eq!(ctl.main_thumbnails_kept(), 0);
    assert!(ctl.main_thumbnail(row));
    assert!(!ctl.main_thumbnail(row), "a second ask finds it kept");
    assert_eq!(ctl.main_thumbnails_kept(), 1);
    let screen = ctl.main_screen();
    let thumb = screen.rows[row].thumb.as_ref().expect("thumbnail");
    assert_eq!(
        (thumb.pixels().width, thumb.pixels().height),
        (4, 2),
        "a small picture is not enlarged"
    );
    assert!(screen.rows[row_of(&screen, "Shot 1")].thumb.is_none());
}

/// Polish 2 (blind test 4, L8 follow-up): a trashed picture shows its thumbnail in the Trash, not a bare stamp.
#[test]
fn a_trashed_image_row_gets_its_thumbnail() {
    let mut store = store_with_pictures(2);
    let shot = store
        .all_items()
        .expect("items")
        .into_iter()
        .find(|i| i.title == "Shot 0")
        .expect("item");
    store
        .trash(snipdeck_store::Trashable::Item(shot.id), now())
        .expect("trash");
    let (mut ctl, _) = rig_on(store);
    ctl.main_open(Section::Trash);
    let screen = ctl.main_screen();
    let row = row_of(&screen, "Shot 0");
    assert_eq!(screen.rows[row].kind, snipdeck_core::ItemKind::Image);
    assert!(screen.rows[row].image_stamp.is_some(), "the row can ask");
    assert!(ctl.main_thumbnail(row));
    let screen = ctl.main_screen();
    let thumb = screen.rows[row].thumb.as_ref().expect("thumbnail");
    assert_eq!((thumb.pixels().width, thumb.pixels().height), (4, 2));
}

#[test]
fn the_thumbnail_cache_never_grows_past_its_bound() {
    let bound = snipdeck_app::thumb_cache::ROW_CAPACITY;
    let (mut ctl, _) = rig_on(store_with_pictures(bound + 5));
    let screen = ctl.main_screen();
    let rows: Vec<usize> = (0..bound + 5)
        .map(|n| row_of(&screen, &format!("Shot {n}")))
        .collect();
    for row in rows {
        ctl.main_thumbnail(row);
        assert!(ctl.main_thumbnails_kept() <= bound);
    }
    assert_eq!(ctl.main_thumbnails_kept(), bound);
}

#[test]
fn the_detail_pane_shows_the_item_under_the_cursor_with_its_metadata() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let row = row_of(&screen, "Out of office");
    ctl.main_select(row, SelectMode::Replace);
    let screen = ctl.main_screen();
    assert!(screen.detail_open);
    let detail = screen.detail.expect("detail");
    assert_eq!(detail.title, "Out of office");
    assert_ne!(detail.text.len(), 0);
    assert!(!detail.text_cut);
    assert!(detail.formats.contains(&snipdeck_core::FormatKind::Text));
    assert_eq!(detail.created.len(), 16, "{}", detail.created);
    assert!(
        detail.created.starts_with("2026-10-1"),
        "{}",
        detail.created
    );
    assert_ne!(detail.list_name, "");
}

#[test]
fn the_detail_pane_masks_a_secret_until_it_is_held_revealed_and_follows_a_picture() {
    let (mut ctl, _) = rig_on(store_with_pictures(1));
    let screen = ctl.main_screen();
    let secret = screen
        .rows
        .iter()
        .position(|r| r.sensitive)
        .expect("the demo has a secret");
    ctl.main_select(secret, SelectMode::Replace);
    let shown = ctl.main_screen().detail.expect("detail").text;
    assert_eq!(shown, "••••••••••••");
    ctl.main_reveal(secret, true);
    let real = ctl.main_screen().detail.expect("detail").text;
    assert_ne!(real, shown, "held revealed it shows the text");
    ctl.main_reveal(secret, false);
    let screen = ctl.main_screen();
    let shot = row_of(&screen, "Shot 0");
    ctl.main_select(shot, SelectMode::Replace);
    let detail = ctl.main_screen().detail.expect("detail");
    assert!(detail.thumb.is_some(), "a picture item shows its picture");
    assert_eq!(detail.formats, [snipdeck_core::FormatKind::Png]);
}

fn store_with_long_text(chars: usize) -> Store {
    let mut store = demo::store(now()).expect("demo store");
    let board = store.boards().expect("boards")[0].id;
    let list = store.lists(board).expect("lists")[0].clone();
    let to = snipdeck_app::capture::Destination {
        id: list.id,
        name: list.name.as_str().to_owned(),
    };
    let text: String = (0..chars)
        .map(|n| if n % 80 == 79 { '\n' } else { 'x' })
        .collect();
    snipdeck_app::capture::capture_text(&mut store, &to, Some(&text), now()).expect("captured");
    store
}

#[test]
fn the_viewer_reads_the_whole_text_the_detail_pane_cuts() {
    let chars = 9_000;
    let (mut ctl, _) = rig_on(store_with_long_text(chars));
    let screen = ctl.main_screen();
    assert!(screen.viewer.is_none(), "closed until asked");
    let row = screen
        .rows
        .iter()
        .position(|r| r.preview.starts_with("xxxx"))
        .expect("the long item");
    ctl.main_select(row, SelectMode::Replace);
    let detail = ctl.main_screen().detail.expect("detail");
    assert!(detail.text_cut, "the pane keeps only the start");
    ctl.main_open_viewer(row);
    let viewer = ctl.main_screen().viewer.expect("viewer");
    assert_eq!(
        viewer.text.chars().count(),
        chars,
        "the viewer holds it all"
    );
    assert!(!viewer.text_cut && !viewer.masked);
    ctl.main_close_viewer();
    assert!(ctl.main_screen().viewer.is_none());
}

#[test]
fn the_viewer_keeps_a_secret_masked_until_it_is_held_revealed() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let secret = screen
        .rows
        .iter()
        .position(|r| r.sensitive)
        .expect("secret");
    ctl.main_open_viewer(secret);
    let viewer = ctl.main_screen().viewer.expect("viewer");
    assert!(viewer.masked);
    assert_eq!(viewer.text, "••••••••••••");
    ctl.main_reveal(secret, true);
    let viewer = ctl.main_screen().viewer.expect("viewer");
    assert!(!viewer.masked);
    assert_ne!(viewer.text, "••••••••••••");
    ctl.main_reveal(secret, false);
    assert!(ctl.main_screen().viewer.expect("viewer").masked);
}

#[test]
fn the_viewer_shows_a_picture_whole_and_a_header_row_opens_nothing() {
    let (mut ctl, _) = rig_on(store_with_pictures(1));
    let screen = ctl.main_screen();
    let shot = row_of(&screen, "Shot 0");
    ctl.main_open_viewer(shot);
    let viewer = ctl.main_screen().viewer.expect("viewer");
    let image = viewer.image.expect("picture");
    assert_eq!((image.pixels().width, image.pixels().height), (4, 2));
    ctl.main_close_viewer();
    let header = screen.rows.iter().position(|r| r.header.is_some());
    if let Some(header) = header {
        ctl.main_open_viewer(header);
        assert!(ctl.main_screen().viewer.is_none());
    }
}

#[test]
fn the_open_viewer_decodes_its_picture_once_not_at_every_sync() {
    let (mut ctl, _) = rig_on(store_with_pictures(1));
    let shot = row_of(&ctl.main_screen(), "Shot 0");
    ctl.main_open_viewer(shot);
    let first = ctl.main_screen().viewer.expect("viewer").image;
    let again = ctl.main_screen().viewer.expect("viewer").image;
    assert!(first.is_some());
    assert_eq!(
        first, again,
        "the same decoded picture, not a second decode"
    );
}

#[test]
fn the_detail_pane_reads_nothing_while_it_is_switched_off() {
    let mut ctl = seeded();
    let screen = ctl.main_screen();
    let row = row_of(&screen, "Out of office");
    ctl.main_select(row, SelectMode::Replace);
    ctl.set_main_detail_open(false);
    let screen = ctl.main_screen();
    assert!(!screen.detail_open);
    assert!(screen.detail.is_none());
    ctl.set_main_detail_open(true);
    assert!(ctl.main_screen().detail.is_some());
}

#[test]
fn the_palettes_empty_trash_opens_the_trash_section() {
    let mut ctl = seeded();
    ctl.run_command(snipdeck_app::commands::Command::EmptyTrash, 0);
    assert_eq!(ctl.main_screen().section, Section::Trash);
}

#[test]
fn a_list_save_whose_move_fails_keeps_the_rename_undoable() {
    use snipdeck_core::{Board, List, Placement};
    let dir = tempfile::tempdir().expect("dir");
    let mut store = Store::open(dir.path()).expect("store");
    let a = Board::new(Name::new("A").expect("name"), now());
    let b = Board::new(Name::new("B").expect("name"), now());
    store.insert_board(&a, Placement::Last).expect("a");
    store.insert_board(&b, Placement::Last).expect("b");
    let list = List::new(a.id, Name::new("Old").expect("name"), now());
    store.insert_list(&list, Placement::Last).expect("list");
    let (mut ctl, _) = rig_on(store);
    ctl.main_edit_list(0);
    let editor = ctl.main_screen().editor.expect("editor");
    let other = editor
        .boards
        .iter()
        .position(|(_, name)| name == "B")
        .expect("board B");
    ctl.main_editor_set_board(other);
    // Board B vanishes (another surface) between picking it and saving.
    let raw = rusqlite::Connection::open(dir.path().join("snipdeck.db")).expect("raw");
    raw.pragma_update(None, "foreign_keys", false).expect("fk");
    raw.execute("DELETE FROM boards WHERE name = 'B'", [])
        .expect("delete");
    drop(raw);
    ctl.main_editor_save("New", None, None, Sort::MANUAL);
    assert_eq!(
        ctl.store().list(list.id).expect("list").name.as_str(),
        "New"
    );
    ctl.undo();
    assert_eq!(
        ctl.store().list(list.id).expect("list").name.as_str(),
        "Old"
    );
}

/// Blind-1 H9 and the boards worker's item 1b: "All boards" in the board menu shows every
/// board's lists and items; choosing a board ends it.
#[test]
fn all_boards_shows_every_boards_lists_and_items() {
    let mut ctl = seeded();
    ctl.main_board_menu_open();
    ctl.main_board_menu_activate(2);
    let screen = ctl.main_screen();
    assert!(screen.all_boards);
    assert_eq!(screen.counts.all, 11);
    assert_eq!(screen.rows.len(), 11);
    assert_eq!(screen.lists.len(), 4);
    ctl.main_board_menu_open();
    let menu = ctl.main_screen().board_menu.expect("menu");
    assert_eq!(menu[2], BoardMenuEntry::AllBoards { current: true });
    assert!(
        menu.iter()
            .all(|e| !matches!(e, BoardMenuEntry::Board { current: true, .. })),
        "no board is ticked while all are shown"
    );
    ctl.main_board_menu_activate(0);
    let screen = ctl.main_screen();
    assert!(!screen.all_boards);
    assert_eq!(screen.board_name, "Work");
    assert_eq!(screen.counts.all, 10);
}

/// Blind-1 M18: deleting a list keeps the items already in the Trash visible there.
#[test]
fn deleting_a_list_keeps_its_already_trashed_items_in_the_trash() {
    let (mut ctl, clock) = rig();
    let first = ctl.main_screen().rows[0].key;
    let Key::Item(id) = first else {
        panic!("an item row first");
    };
    let list = ctl.store().item(id).expect("item").list_id;
    ctl.main_action(MainAction::Delete, 0);
    assert_eq!(ctl.main_screen().counts.trash, 1);
    clock.set("2026-10-17T10:31:00Z".parse().unwrap());
    ctl.main_delete_list(list, snipdeck_app::controller::ListContents::Delete);
    assert_eq!(ctl.main_screen().counts.trash, 2, "the list and the item");
    ctl.main_open(Section::Trash);
    let keys: Vec<Key> = ctl.main_screen().rows.iter().map(|r| r.key).collect();
    assert_eq!(keys, [Key::List(list), Key::Item(id)]);
}

// ---- Save from clipboard -----------------------------------------------------------------------

/// The demo library plus an empty board "Fresh", opened in the Main window.
fn rig_on_an_empty_board() -> (Ctl, snipdeck_core::BoardId) {
    use snipdeck_core::{Board, Placement};
    let mut store = demo::store(now()).expect("demo store");
    let board = Board::new(Name::new("Fresh").expect("name"), now());
    store.insert_board(&board, Placement::Last).expect("board");
    let at = store.boards().expect("boards").len() - 1;
    let (mut ctl, _) = rig_on(store);
    ctl.main_screen();
    ctl.open_board_menu();
    ctl.main_board_menu_activate(at);
    (ctl, board.id)
}

#[test]
fn save_from_clipboard_on_an_empty_board_makes_its_first_list_and_shows_the_item() {
    let (mut ctl, board) = rig_on_an_empty_board();
    ctl.services_mut().clipboard.copy_arrives = Some((0, "fresh words".into()));
    ctl.quick_capture_main();
    let lists = ctl.store().lists(board).expect("lists");
    assert_eq!(lists.len(), 1, "the board got a list");
    assert_eq!(lists[0].name.as_str(), "Snippets");
    let screen = ctl.main_screen();
    let at = row_of(&screen, "fresh words");
    assert_eq!(screen.cursor, at, "the new item is the one selected");
    assert_eq!(screen.selected_count, 1);
    assert_eq!(
        message(&screen),
        ToastMessage::SavedFromClipboard {
            list: "Snippets".into()
        }
    );
    let view = screen.toast.expect("toast");
    assert!(view.undo && view.edit, "Undo and Show are offered");
}

#[test]
fn the_toasts_show_reveals_the_item_after_the_window_moved_on() {
    let (mut ctl, _) = rig_on_an_empty_board();
    ctl.services_mut().clipboard.copy_arrives = Some((0, "fresh words".into()));
    ctl.quick_capture_main();
    ctl.main_open(Section::Pinned);
    let effects = ctl.toast_edit();
    assert_eq!(effects, vec![Effect::OpenMainWindow]);
    let screen = ctl.main_screen();
    assert_eq!(screen.rows[screen.cursor].title, "fresh words");
}

#[test]
fn undoing_a_save_that_made_the_list_takes_the_list_away_too() {
    let (mut ctl, board) = rig_on_an_empty_board();
    ctl.services_mut().clipboard.copy_arrives = Some((0, "fresh words".into()));
    ctl.quick_capture_main();
    ctl.toast_action();
    assert_eq!(
        ctl.store().lists(board).expect("lists").len(),
        0,
        "undo took the list the save made away"
    );
}

#[test]
fn the_panels_capture_still_goes_to_the_panels_list() {
    let (mut ctl, board) = rig_on_an_empty_board();
    ctl.services_mut().clipboard.copy_arrives = Some((0, "panel words".into()));
    ctl.quick_capture();
    assert_eq!(
        ctl.store().lists(board).expect("lists").len(),
        0,
        "the hotkey does not follow the Main window's board"
    );
}

// ---- A board in the Trash with an item that was trashed before it (M2, M3) -------------------

/// Personal holds "Errands"; one of its items is deleted, then the whole board. The Trash shows
/// the board and, as its own row, the item that went first. Returns the item's title.
fn trashed_item_then_board(ctl: &mut Ctl, clock: &FixedClock) -> String {
    ctl.main_board_menu_open();
    ctl.main_board_menu_activate(1);
    let screen = ctl.main_screen();
    assert_eq!(screen.board_name, "Personal");
    let title = screen.rows[0].title.clone();
    ctl.main_select(0, SelectMode::Replace);
    ctl.main_action(MainAction::Delete, 0);
    clock.set("2026-10-17T10:31:00Z".parse().unwrap()); // a minute later
    let personal = board_id(ctl, "Personal");
    ctl.main_delete_board(personal);
    title
}

#[test]
fn deleting_a_board_and_an_item_of_it_for_good_removes_both() {
    let (mut ctl, clock) = rig();
    let title = trashed_item_then_board(&mut ctl, &clock);
    ctl.main_open(Section::Trash);
    let screen = ctl.main_screen();
    assert_eq!(screen.rows.len(), 2, "the board and the item trashed first");
    assert!(screen.rows.iter().any(|r| r.title == title));
    ctl.main_select(0, SelectMode::Replace);
    ctl.main_select(1, SelectMode::Extend);
    ctl.main_action(MainAction::DeleteForever, 0);
    let screen = ctl.main_screen();
    assert_eq!(message(&screen), ToastMessage::DeletedForever { count: 2 });
    assert_eq!(screen.counts.trash, 0);
    assert_eq!(ctl.store().trashed().unwrap().len(), 0);
}

#[test]
fn restoring_an_item_of_a_trashed_board_names_the_board_and_undo_puts_it_back() {
    let (mut ctl, clock) = rig();
    let title = trashed_item_then_board(&mut ctl, &clock);
    ctl.main_open(Section::Trash);
    let at = row_of(&ctl.main_screen(), &title);
    ctl.main_action(MainAction::Restore, at);
    assert_eq!(
        message(&ctl.main_screen()),
        ToastMessage::RestoredWith {
            count: 1,
            name: "Personal".into(),
            board: true,
        },
        "the board came back with the item, and the toast says so"
    );
    assert_eq!(ctl.store().boards().unwrap().len(), 2);
    ctl.main_undo();
    assert_eq!(
        ctl.store().boards().unwrap().len(),
        1,
        "the board the person deleted is deleted again"
    );
    let trashed = ctl.store().trashed().unwrap();
    assert_eq!(
        trashed.len(),
        1,
        "one Trash entry: the board, with the item inside"
    );
    assert!(matches!(trashed[0].target, Trashable::Board(_)));
}

#[test]
fn delete_for_good_takes_the_entry_the_question_named_when_the_trash_changes_under_it() {
    let mut ctl = seeded();
    ctl.main_select(0, SelectMode::Replace);
    ctl.main_select(2, SelectMode::Extend);
    ctl.main_action(MainAction::Delete, 0);
    ctl.main_open(Section::Trash);
    let rows = titles(&ctl.main_screen());
    assert_eq!(rows.len(), 3);
    ctl.main_confirm_asked(Confirm::DeleteForever, 1);
    // The Trash changes while the question is open: row 1 is now another entry.
    ctl.main_action(MainAction::Restore, 0);
    assert_eq!(titles(&ctl.main_screen()), rows[1..]);
    ctl.main_confirmed(Confirm::DeleteForever, 1, false);
    assert_eq!(
        titles(&ctl.main_screen()),
        rows[2..],
        "the entry asked about is the one gone"
    );
}

#[test]
fn a_list_question_deletes_the_list_it_named_when_the_sidebar_changes_under_it() {
    let mut ctl = seeded();
    let asked = ctl.main_screen().lists[0].name.clone();
    ctl.main_confirm_asked(Confirm::DeleteList, 0);
    // Row 0 is another list by the time the question is answered.
    ctl.main_reorder_list(0, 1);
    assert_ne!(ctl.main_screen().lists[0].name, asked);
    ctl.main_confirmed(Confirm::DeleteList, 0, false);
    let left: Vec<String> = ctl
        .main_screen()
        .lists
        .iter()
        .map(|l| l.name.clone())
        .collect();
    assert_eq!(left.len(), 2);
    assert!(!left.contains(&asked), "{left:?}");
}

#[test]
fn a_tag_question_deletes_the_tag_it_named_when_the_tags_change_under_it() {
    let mut ctl = seeded();
    ctl.main_new_tag("billing").expect("a tag");
    ctl.main_new_tag("meeting").expect("a tag");
    let asked = ctl.main_screen().tags[0].name.clone();
    let before = ctl.main_screen().tags.len();
    ctl.main_confirm_asked(Confirm::DeleteTag, 0);
    ctl.main_new_tag("aaa").expect("a new tag");
    assert_eq!(
        ctl.main_screen().tags[0].name,
        "aaa",
        "row 0 is the new one"
    );
    ctl.main_confirmed(Confirm::DeleteTag, 0, false);
    let left: Vec<String> = ctl
        .main_screen()
        .tags
        .iter()
        .map(|t| t.name.clone())
        .collect();
    assert_eq!(left.len(), before);
    assert!(
        left.contains(&"aaa".to_owned()) && !left.contains(&asked),
        "{left:?}"
    );
}
