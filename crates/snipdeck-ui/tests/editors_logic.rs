//! Behaviour of the editors, the settings page and the form controls through Slint's testing backend: keyboard
//! flows, validation, discard and delete confirmations, hotkey recording and conflicts, accessibility roles and
//! labels, and hit targets. Time is mocked, never the real clock.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use std::{cell::RefCell, rc::Rc};

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery, ElementRoot};
use i_slint_core::{
    accessibility::AccessibleStringProperty,
    item_tree::{ItemRc, ParentItemTraversalMode},
    window::WindowInner,
};
use slint::{
    ComponentHandle, Global, Model, ModelRc, VecModel,
    platform::{Key, WindowEvent},
};
use snipdeck_ui::{
    BackupRow, BoardEditor, BoardManager, Dropdown, FormControlsGallery, HelpRow, HelpWindow,
    HuePick, ItemEditor, ListEditor, ListManager, OnboardingWindow, SegmentedFitGallery,
    SettingsFilter, SettingsPage, TagManager,
};

#[path = "support/mod.rs"]
mod support;
use support::{chord, key, on_ui_thread, press, type_text};

#[path = "support/editor_fixture.rs"]
mod fixture;

const MIN_HIT: f32 = 24.0;

type Log = Rc<RefCell<Vec<String>>>;

fn take(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.borrow_mut())
}

fn settle() {
    slint::platform::update_timers_and_animations();
}

fn all(root: &impl ElementRoot, label: &str, role: AccessibleRole) -> Vec<ElementHandle> {
    ElementHandle::find_by_accessible_label(root, label)
        .filter(|e| e.accessible_role() == Some(role))
        .collect()
}

fn find(root: &impl ElementRoot, label: &str, role: AccessibleRole) -> ElementHandle {
    all(root, label, role)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no {role:?} labelled {label:?}"))
}

fn missing(root: &impl ElementRoot, label: &str, role: AccessibleRole) -> bool {
    all(root, label, role).is_empty()
}

/// Every element with `role`, de-duplicated by geometry and name.
fn by_role(root: &impl ElementRoot, role: AccessibleRole) -> Vec<ElementHandle> {
    let mut seen = Vec::new();
    ElementQuery::from_root(root)
        .match_descendants()
        .match_accessible_role(role)
        .find_all()
        .into_iter()
        .filter(|e| {
            let (p, s) = (e.absolute_position(), e.size());
            let k = (
                p.x.to_bits(),
                p.y.to_bits(),
                s.width.to_bits(),
                s.height.to_bits(),
                e.accessible_label().map(|l| l.to_string()),
            );
            let fresh = !seen.contains(&k);
            seen.push(k);
            fresh
        })
        .collect()
}

fn click(e: &ElementHandle) {
    e.mock_single_click(slint::platform::PointerEventButton::Left);
    settle();
}

/// The name of the control that has the keyboard: the focused item or its nearest accessible ancestor.
fn focused_name(ui: &impl ComponentHandle) -> String {
    let mut at: Option<ItemRc> = WindowInner::from_pub(ui.window())
        .focus_item
        .borrow()
        .upgrade();
    while let Some(item) = at {
        if item.is_accessible() {
            return item
                .accessible_string_property(AccessibleStringProperty::Label)
                .unwrap_or_default()
                .to_string();
        }
        at = item.parent_item(ParentItemTraversalMode::FindAllParents);
    }
    String::new()
}

fn press_key(ui: &impl ComponentHandle, k: Key) {
    press(ui.window(), &key(k));
    settle();
}

fn log_hook(log: &Log, line: &'static str) -> impl Fn() + 'static {
    let log = log.clone();
    move || log.borrow_mut().push(line.to_string())
}

/// Same shape as `panel_logic`: Slint's testing platform is process-wide and bound to one thread.
macro_rules! ui_tests {
    ($(fn $name:ident() $body:block)*) => {
        $(
            #[test]
            fn $name() {
                on_ui_thread(|| $body);
            }
        )*
    };
}

/// "More colours…" pressed in `root`: the small picker stands where the swatches were.
fn open_picker(root: &impl ElementRoot) {
    find(root, "More colours…", AccessibleRole::Button).invoke_accessible_default_action();
    settle();
}

fn item_editor() -> (ItemEditor, Log) {
    let ui = ItemEditor::new().expect("item editor");
    fixture::text_item(&ui);
    // Most tests drive Title, Colour, Tags and Privacy: "More options" is open, as a user who opened it left it.
    ui.set_more_open(true);
    ui.window().set_size(slint::LogicalSize::new(640.0, 2000.0));
    ui.show().expect("show");
    settle();
    ui.invoke_focus_title();
    settle();
    let log: Log = Rc::default();
    {
        let log = log.clone();
        ui.on_more_toggled(move |open| log.borrow_mut().push(format!("more:{open}")));
    }
    ui.on_save_requested(log_hook(&log, "save"));
    ui.on_cancel_requested(log_hook(&log, "cancel"));
    ui.on_delete_requested(log_hook(&log, "delete"));
    ui.on_edited(log_hook(&log, "edited"));
    {
        let log = log.clone();
        ui.on_tag_toggled(move |i| log.borrow_mut().push(format!("tag:{i}")));
    }
    {
        let log = log.clone();
        // A name that is "refused" (the host's validation) stays in the field.
        ui.on_tag_added(move |n| {
            log.borrow_mut().push(format!("tag-added:{n}"));
            n != "refused"
        });
    }
    (ui, log)
}

fn onboarding(step: i32) -> (OnboardingWindow, Log) {
    let ui = OnboardingWindow::new().expect("onboarding");
    fixture::onboarding(&ui, step);
    ui.window().set_size(slint::LogicalSize::new(560.0, 700.0));
    ui.show().expect("show");
    settle();
    let log: Log = Rc::default();
    ui.on_back_requested(log_hook(&log, "back"));
    ui.on_next_requested(log_hook(&log, "next"));
    ui.on_skip_requested(log_hook(&log, "skip"));
    {
        let log = log.clone();
        ui.on_hotkey_recorded(move |i, c| log.borrow_mut().push(format!("hk:{i}:{c}")));
    }
    {
        let log = log.clone();
        ui.on_dock_edge_chosen(move |i| log.borrow_mut().push(format!("dock:{i}")));
    }
    {
        let log = log.clone();
        ui.on_autostart_toggled(move |on| log.borrow_mut().push(format!("autostart:{on}")));
    }
    {
        let log = log.clone();
        ui.on_close_to_tray_toggled(move |on| log.borrow_mut().push(format!("tray:{on}")));
    }
    {
        let log = log.clone();
        ui.on_recent_history_toggled(move |on| log.borrow_mut().push(format!("history:{on}")));
    }
    (ui, log)
}

fn list_editor() -> (ListEditor, Log) {
    let ui = ListEditor::new().expect("list editor");
    fixture::list_editor_existing(&ui);
    ui.show().expect("show");
    settle();
    let log: Log = Rc::default();
    ui.on_save_requested(log_hook(&log, "save"));
    ui.on_cancel_requested(log_hook(&log, "cancel"));
    ui.on_delete_confirmed(log_hook(&log, "delete"));
    (ui, log)
}

fn settings() -> (SettingsPage, Log) {
    let ui = SettingsPage::new().expect("settings");
    fixture::settings(&ui);
    // The host's "contains"; Slint has none.
    SettingsFilter::get(&ui)
        .on_matches(|text, query| text.to_lowercase().contains(&query.to_lowercase()));
    // Tall enough that the whole page is on screen: the testing backend only lists what is visible.
    ui.window().set_size(slint::LogicalSize::new(640.0, 6000.0));
    ui.show().expect("show");
    settle();
    let log: Log = Rc::default();
    macro_rules! hook {
        ($on:ident, |$($arg:ident),*| $line:expr) => {{
            let log = log.clone();
            ui.$on(move |$($arg),*| log.borrow_mut().push($line));
        }};
    }
    hook!(on_hotkey_recorded, |i, c| format!("hk:{i}:{c}"));
    hook!(on_hotkey_cleared, |i| format!("hk-clear:{i}"));
    hook!(on_hotkey_test_requested, |i| format!("hk-test:{i}"));
    hook!(on_theme_chosen, |i| format!("theme:{i}"));
    hook!(on_language_chosen, |i| format!("lang:{i}"));
    hook!(on_autostart_toggled, |on| format!("autostart:{on}"));
    hook!(on_close_to_tray_toggled, |on| format!("tray:{on}"));
    hook!(on_explorer_menu_toggled, |on| format!("explorer:{on}"));
    hook!(on_panel_in_taskbar_toggled, |on| format!("taskbar:{on}"));
    hook!(on_panel_hide_on_blur_toggled, |on| format!("blur:{on}"));
    hook!(on_panel_width_chosen, |w| format!("width:{w}"));
    hook!(on_backups_keep_chosen, |n| format!("keep:{n}"));
    hook!(on_trash_days_chosen, |n| format!("trash:{n}"));
    hook!(on_recent_max_entries_chosen, |n| format!("copies:{n}"));
    hook!(on_recent_max_days_chosen, |n| format!("days:{n}"));
    hook!(on_paste_rule_added, |n| format!("app+:{n}"));
    hook!(on_paste_rule_removed, |i| format!("app-:{i}"));
    hook!(on_paste_rule_chosen, |i, c| format!("paste:{i}:{c}"));
    hook!(on_text_size_chosen, |i| format!("size:{i}"));
    {
        let log = log.clone();
        ui.on_help_requested(move || log.borrow_mut().push("help".to_string()));
    }
    hook!(on_no_history_app_added, |n| format!("hist+:{n}"));
    hook!(on_no_history_app_removed, |i| format!("hist-:{i}"));
    ui.on_support_requested(log_hook(&log, "support"));
    hook!(on_backup_restore_requested, |i| format!("restore:{i}"));
    hook!(on_backup_delete_requested, |i| format!("delete-backup:{i}"));
    hook!(on_erase_confirmed, |t, forget| format!(
        "erase:{t}:{forget}"
    ));
    ui.on_backup_now_requested(log_hook(&log, "backup"));
    ui.on_open_data_folder_requested(log_hook(&log, "folder"));
    ui.on_export_requested(log_hook(&log, "export"));
    ui.on_close_requested(log_hook(&log, "close"));
    (ui, log)
}

/// Rests the pointer on `e` past the tooltip delay.
fn hover_rest(ui: &impl ComponentHandle, e: &ElementHandle) {
    let (at, size) = (e.absolute_position(), e.size());
    let position = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    ui.window()
        .dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
    settle();
}

fn tips(ui: &impl ElementRoot) -> usize {
    ElementQuery::from_root(ui)
        .match_inherits("Tooltip")
        .find_all()
        .len()
}

fn gallery() -> FormControlsGallery {
    let ui = FormControlsGallery::new().expect("gallery");
    ui.show().expect("show");
    settle();
    ui
}

ui_tests! {
    // ---- ItemEditor ----------------------------------------------------------------------------

    fn the_item_editor_starts_in_the_title_and_typing_marks_it_changed() {
        let (ui, log) = item_editor();
        assert!(!ui.get_dirty());
        // The host sets the values, then asks for the focus: the cursor lands after the text.
        ui.invoke_focus_title();
        settle();
        type_text(ui.window(), "!");
        settle();
        assert_eq!(ui.get_item_title(), "Thanks, received!");
        assert!(ui.get_dirty());
        assert_eq!(take(&log), ["edited"]);
        assert_eq!(find(&ui, "Title", AccessibleRole::TextInput).accessible_value().as_deref(), Some("Thanks, received!"));
    }

    fn ctrl_v_asks_the_host_to_paste_whatever_text_the_key_reports() {
        for reported in ["v", "V", "\u{16}"] {
            let (ui, log) = item_editor();
            {
                let log = log.clone();
                ui.on_paste_requested(move || {
                    log.borrow_mut().push("paste".into());
                    true
                });
            }
            chord(ui.window(), &[Key::Control], reported);
            assert_eq!(take(&log), ["paste"], "Ctrl+V reported as {reported:?}");
        }
    }

    fn ctrl_enter_saves_a_valid_item_and_an_empty_one_shows_what_is_missing() {
        let (ui, log) = item_editor();
        chord(ui.window(), &[Key::Control], "\n");
        assert_eq!(take(&log), ["save"]);

        ui.set_content("".into());
        settle();
        chord(ui.window(), &[Key::Control], "\n");
        assert_eq!(take(&log), [""; 0], "no save without content");
        assert_eq!(
            find(&ui, "Content", AccessibleRole::TextInput).accessible_description().as_deref(),
            Some("Add some text, or cancel.")
        );

        ui.set_content("Hello".into());
        settle();
        assert_eq!(
            find(&ui, "Content", AccessibleRole::TextInput).accessible_description().as_deref(),
            Some(""),
            "the message goes away once there is content"
        );
        chord(ui.window(), &[Key::Control], "\n");
        assert_eq!(take(&log), ["save"]);
    }

    fn an_error_from_the_host_blocks_saving_and_is_spoken() {
        let (ui, log) = item_editor();
        ui.set_kind_index(2);
        ui.set_content_error("A link needs a scheme such as https://".into());
        settle();
        chord(ui.window(), &[Key::Control], "\n");
        assert_eq!(take(&log), Vec::<String>::new());
        assert_eq!(
            find(&ui, "Link", AccessibleRole::TextInput).accessible_description().as_deref(),
            Some("A link needs a scheme such as https://")
        );
        ui.set_content_error("".into());
        settle();
        chord(ui.window(), &[Key::Control], "\n");
        assert_eq!(take(&log), ["save"]);
    }

    fn a_refused_save_scrolls_to_the_message_and_puts_the_cursor_in_the_content() {
        let (ui, log) = item_editor();
        // A window too short to show the whole form: the message used to stay out of view above or below.
        ui.window().set_size(slint::LogicalSize::new(640.0, 300.0));
        ui.set_kind_index(3);
        ui.set_content("Dear {name}, thanks.".into());
        settle();
        ui.set_content_error("This template can’t be read: unknown placeholder “{name}”.".into());
        settle();
        let content = find(&ui, "Template text", AccessibleRole::TextInput);
        let (p, s) = (content.absolute_position(), content.size());
        assert!(p.y >= 0.0 && p.y + s.height <= 300.0 + 0.5, "the field and its message are in view: {p:?} {s:?}");
        // The cursor is in the content: a typed character lands there, not in the title.
        ui.window().dispatch_event(slint::platform::WindowEvent::KeyPressed { text: "Z".into() });
        ui.window().dispatch_event(slint::platform::WindowEvent::KeyReleased { text: "Z".into() });
        settle();
        assert!(ui.get_content().contains('Z'), "typed into the content: {:?}", ui.get_content());
        assert!(!take(&log).contains(&"save".to_string()), "a refusal does not save");
    }

    fn the_trigger_field_speaks_its_helper_then_the_warning_and_the_error_wins() {
        const HELPER: &str =
            "Type this in any app to insert the item. Turn it on in Settings, under Typing.";
        const ONE_CHAR: &str = "A one-character trigger fires every time you type it, even inside words. Two or more characters are safer.";
        let (ui, _log) = item_editor();
        ui.set_trigger("".into());
        settle();
        let desc = |ui: &ItemEditor| {
            find(ui, "Trigger", AccessibleRole::TextInput).accessible_description()
        };
        assert_eq!(desc(&ui).as_deref(), Some(HELPER), "the helper is spoken");
        ui.set_trigger(";".into());
        ui.set_trigger_warning(ONE_CHAR.into());
        settle();
        assert_eq!(desc(&ui).as_deref(), Some(ONE_CHAR), "the warning replaces it");
        ui.set_trigger_error("That trigger is taken.".into());
        settle();
        assert_eq!(
            desc(&ui).as_deref(),
            Some("That trigger is taken."),
            "the error wins"
        );
        ui.set_trigger_error("".into());
        ui.set_sensitive(true);
        settle();
        let reason = find(
            &ui,
            "Sensitive items can’t be typed in, so they have no trigger.",
            AccessibleRole::Text,
        );
        assert!(reason.accessible_label().is_some(), "the reason is a text node");
    }

    fn the_trigger_options_show_with_a_trigger_below_its_field() {
        let (ui, _log) = item_editor();
        ui.set_trigger("".into());
        settle();
        let combo = AccessibleRole::Combobox;
        assert!(missing(&ui, "Trigger fires", combo), "no trigger, no options");
        assert!(missing(&ui, "Trigger and letter case", combo));
        ui.set_trigger(";sig".into());
        ui.set_trigger_end_index(1);
        ui.set_trigger_case_index(2);
        settle();
        let field = find(&ui, "Trigger", AccessibleRole::TextInput);
        let fires = find(&ui, "Trigger fires", combo);
        let case = find(&ui, "Trigger and letter case", combo);
        assert!(fires.absolute_position().y > field.absolute_position().y + field.size().height - 1.0);
        assert!(case.absolute_position().y > fires.absolute_position().y);
        assert_eq!(
            fires.accessible_value().as_deref(),
            Some("When a space or punctuation follows"),
            "the chosen option is spoken"
        );
        assert_eq!(
            case.accessible_value().as_deref(),
            Some("Ignore case and follow what I typed")
        );
        ui.set_sensitive(true);
        settle();
        assert!(missing(&ui, "Trigger fires", combo), "a sensitive item has no trigger");
        assert!(missing(&ui, "Trigger and letter case", combo));
    }

    // Item 7: the Content field's focus ring (2 px, outside a box that is 5 px under the text's own bottom) must not touch
    // the "Text tools" row below it.
    fn the_text_tools_row_keeps_clear_of_the_content_fields_focus_ring() {
        let (ui, _log) = item_editor();
        let field = find(&ui, "Content", AccessibleRole::TextInput);
        let header = find(&ui, "Text tools", AccessibleRole::Button);
        // The input sits 4 px (padding) + 1 px (border) inside the box; the ring is 2 px outside the box.
        let ring_bottom = field.absolute_position().y + field.size().height + 5.0 + 2.0;
        let gap = header.absolute_position().y - ring_bottom;
        assert!(gap >= 4.0, "{gap} px between the focus ring and the Text tools row");
    }

    // Item 7 follow-up: the same clearance holds with a multi-line Content, an error under it, and 150% text.
    fn the_text_tools_row_keeps_its_gap_with_long_text_an_error_and_large_text() {
        for (scale, long, error) in [(1.0_f32, true, false), (1.0, false, true), (1.5, false, false), (1.5, true, true)] {
            let (ui, _log) = item_editor();
            ui.global::<snipdeck_ui::SystemLook<'_>>().set_text_scale(scale);
            if long {
                ui.set_content("one\ntwo\nthree\nfour\nfive".into());
            }
            if error {
                ui.set_content_error("This template can’t be read: unknown placeholder “{name}”.".into());
            }
            settle();
            let field = find(&ui, "Content", AccessibleRole::TextInput);
            let header = find(&ui, "Text tools", AccessibleRole::Button);
            let ring_bottom = field.absolute_position().y + field.size().height + 5.0 + 2.0;
            let gap = header.absolute_position().y - ring_bottom;
            assert!(gap >= 4.0, "scale {scale}, long {long}, error {error}: {gap} px between the focus ring and the Text tools row");
        }
    }

    fn the_text_tools_open_from_a_row_below_the_content_and_not_for_a_link_but_for_a_large_text() {
        let (ui, _log) = item_editor();
        let show = "Text tools";
        assert!(!missing(&ui, show, AccessibleRole::Button), "a text item has the tools row");
        assert!(missing(&ui, "Monospace font", AccessibleRole::Switch), "closed: no tools");
        find(&ui, show, AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(ui.get_tools_open());
        find(&ui, "Find and replace", AccessibleRole::Button);
        find(&ui, "Monospace font", AccessibleRole::Switch);
        find(&ui, "Line numbers", AccessibleRole::Switch);
        find(&ui, "Change the text", AccessibleRole::Combobox);
        assert!(missing(&ui, "Find", AccessibleRole::TextInput), "the find bar is not in the tools");
        ui.set_kind_index(2);
        settle();
        assert!(missing(&ui, "Text tools", AccessibleRole::Button), "a link has no text tools");
        ui.set_kind_index(0);
        ui.set_content_large(true);
        ui.set_find_open(true);
        settle();
        find(&ui, "Text tools", AccessibleRole::Button);
        find(&ui, "Next match", AccessibleRole::Button);
        find(&ui, "Previous match", AccessibleRole::Button);
    }

    fn the_find_bar_is_one_slim_row_above_the_content_with_its_toggles_inside_the_field() {
        let (ui, _log) = item_editor();
        assert!(missing(&ui, "Find", AccessibleRole::TextInput), "closed until asked for");
        ui.set_tools_open(true);
        settle();
        click(&find(&ui, "Find and replace", AccessibleRole::Button));
        assert!(ui.get_find_open());
        let field = find(&ui, "Find", AccessibleRole::TextInput);
        let content = find(&ui, "Content", AccessibleRole::TextInput);
        let (fp, fs) = (field.absolute_position(), field.size());
        assert!(
            fp.y + fs.height <= content.absolute_position().y,
            "the bar is above the Content field"
        );
        assert!(fs.height <= 44.0, "one slim row: {} px", fs.height);
        let mid = fp.y + fs.height / 2.0;
        let on_the_row = |label: &str| {
            let b = find(&ui, label, AccessibleRole::Button);
            let (p, s) = (b.absolute_position(), b.size());
            assert!(s.width >= MIN_HIT && s.height >= MIN_HIT, "{label}: {}x{}", s.width, s.height);
            assert!(
                (p.y + s.height / 2.0 - mid).abs() <= 6.0,
                "{label} sits on the row of the field ({} vs {mid})",
                p.y + s.height / 2.0
            );
            (p, s)
        };
        // The three toggles sit inside the field's right end, and do not cover its text.
        let mut left_of_toggles = f32::MAX;
        for label in ["Match case", "Whole word", "Regular expression"] {
            let (p, s) = on_the_row(label);
            assert!(p.x >= fp.x && p.x + s.width <= fp.x + fs.width, "{label} is inside the field");
            left_of_toggles = left_of_toggles.min(p.x);
        }
        // The count, up, down, the chevron and the close button follow it on the same row, left to right.
        let mut at = fp.x + fs.width;
        for label in ["Previous match", "Next match", "Show Replace", "Close find and replace"] {
            let (p, s) = on_the_row(label);
            assert!(p.x >= at - 0.5, "{label} comes after the field and the buttons before it");
            at = p.x + s.width;
        }
        assert!(left_of_toggles > fp.x + 40.0, "the field keeps room for text");
        assert!(missing(&ui, "Replace with", AccessibleRole::TextInput), "the second row is behind the chevron");
        click(&find(&ui, "Close find and replace", AccessibleRole::Button));
        assert!(!ui.get_find_open());
        assert!(missing(&ui, "Find", AccessibleRole::TextInput));
    }

    fn the_chevron_reveals_a_replace_row_below_the_find_row() {
        let (ui, _log) = item_editor();
        ui.set_find_open(true);
        settle();
        let chevron = find(&ui, "Show Replace", AccessibleRole::Button);
        assert_eq!(chevron.accessible_expanded(), Some(false));
        click(&chevron);
        assert!(ui.get_replace_open());
        let field = find(&ui, "Find", AccessibleRole::TextInput);
        let with = find(&ui, "Replace with", AccessibleRole::TextInput);
        assert!(
            with.absolute_position().y >= field.absolute_position().y + field.size().height,
            "the Replace row is under the Find row"
        );
        let (replace, all) = (
            find(&ui, "Replace this match", AccessibleRole::Button),
            find(&ui, "Replace all", AccessibleRole::Button),
        );
        assert!(replace.absolute_position().x > with.absolute_position().x + with.size().width - 1.0);
        assert!(all.absolute_position().x > replace.absolute_position().x);
        assert_eq!(find(&ui, "Show Replace", AccessibleRole::Button).accessible_expanded(), Some(true));
        click(&find(&ui, "Show Replace", AccessibleRole::Button));
        assert!(missing(&ui, "Replace with", AccessibleRole::TextInput), "folded again");
    }

    fn ctrl_f_opens_the_bar_and_takes_the_keyboard_to_find() {
        let (ui, _log) = item_editor();
        let content = find(&ui, "Content", AccessibleRole::TextInput);
        click(&content);
        chord(ui.window(), &[Key::Control], "f");
        settle();
        assert!(ui.get_find_open(), "Ctrl+F opens the bar");
        ui.set_find_open(false);
        settle();
        click(&content);
        chord(ui.window(), &[Key::Control], "F");
        settle();
        assert!(ui.get_find_open(), "also with Caps Lock on");
        assert!(ui.get_find_focus_request() > 0, "and takes the keyboard to the Find field");
        assert!(!missing(&ui, "Find", AccessibleRole::TextInput));
    }

    fn enter_after_a_find_step_goes_to_the_next_match_and_never_edits_the_text() {
        let (ui, log) = item_editor();
        ui.set_content("cat cat cat".into());
        ui.on_match_count(|_, _, _, _, _| 3);
        {
            let log = log.clone();
            let weak = ui.as_weak();
            ui.on_find_step(move |_, _, _, _, to| {
                // The host: the first "cat" that starts at or after the end of the selection.
                let at = [0, 4, 8].into_iter().find(|s| *s >= to).unwrap_or(0);
                log.borrow_mut().push(format!("step:{at}"));
                weak.unwrap().invoke_place_selection(at, at + 3);
            });
        }
        ui.invoke_open_find();
        settle();
        ui.set_find_text("cat".into());
        settle();
        take(&log);
        for want in ["step:0", "step:4", "step:8"] {
            press_key(&ui, Key::Return);
            assert_eq!(take(&log), vec![want.to_owned()], "Enter steps to the next match");
            assert_eq!(ui.get_content().as_str(), "cat cat cat", "and does not edit the text");
        }
    }

    fn the_toggles_pass_their_bits_to_the_host_and_say_whether_they_are_on() {
        let (ui, log) = item_editor();
        ui.set_content("Cat cat\ndog CAT".into());
        ui.set_find_open(true);
        ui.set_find_text("cat".into());
        {
            let log = log.clone();
            ui.on_match_count(move |_, _, flags, _, _| {
                log.borrow_mut().push(format!("count:{flags}"));
                1
            });
        }
        settle();
        take(&log);
        for (label, bit) in [("Match case", 1), ("Whole word", 2), ("Regular expression", 4)] {
            assert_eq!(find(&ui, label, AccessibleRole::Button).accessible_checked(), Some(false));
            click(&find(&ui, label, AccessibleRole::Button));
            assert_eq!(find(&ui, label, AccessibleRole::Button).accessible_checked(), Some(true), "{label} on");
            assert!(take(&log).contains(&format!("count:{bit}")), "{label} is bit {bit}, alone first");
            click(&find(&ui, label, AccessibleRole::Button));
            take(&log);
        }
        click(&find(&ui, "Whole word", AccessibleRole::Button));
        click(&find(&ui, "Regular expression", AccessibleRole::Button));
        assert!(take(&log).contains(&"count:6".to_owned()), "two toggles add their bits");
    }

    fn a_pattern_that_does_not_compile_is_said_instead_of_no_matches() {
        let (ui, _log) = item_editor();
        ui.set_find_open(true);
        ui.on_match_count(|_, _, _, _, _| 0);
        ui.on_invalid_pattern(|find, flags| flags & 4 != 0 && find.as_str() == "(");
        ui.set_find_text("(".into());
        settle();
        assert!(!missing(&ui, "No matches", AccessibleRole::Text), "plain text: just no matches");
        click(&find(&ui, "Regular expression", AccessibleRole::Button));
        assert!(!missing(&ui, "Invalid pattern", AccessibleRole::Text));
        assert!(missing(&ui, "No matches", AccessibleRole::Text));
    }

    fn the_count_reads_position_over_total_while_a_match_is_selected() {
        let (ui, _log) = item_editor();
        ui.set_content("cat dog cat".into());
        ui.set_find_open(true);
        ui.on_match_count(|_, _, _, _, _| 12);
        ui.on_match_position(|_, _, _, _, _, _| 3);
        ui.set_find_text("cat".into());
        settle();
        assert!(!missing(&ui, "3/12", AccessibleRole::Text));
        ui.set_content_large(true);
        settle();
        assert!(!missing(&ui, "12 matches", AccessibleRole::Text), "a large text only says how many");
    }

    fn replace_all_asks_the_host_counts_matches_and_one_undo_brings_the_text_back() {
        let (ui, log) = item_editor();
        ui.set_content("Cat cat\ndog CAT".into());
        ui.set_tools_open(true);
        ui.set_find_open(true);
        ui.set_replace_open(true);
        ui.on_match_count(|text, find, flags, _, _| {
            let (t, f) = if flags & 1 != 0 {
                (text.to_string(), find.to_string())
            } else {
                (text.to_lowercase(), find.to_lowercase())
            };
            i32::try_from(t.matches(f.as_str()).count()).unwrap()
        });
        {
            let log = log.clone();
            let weak = ui.as_weak();
            ui.on_replace_all_requested(move |find, with, flags| {
                log.borrow_mut().push(format!("replace:{find}>{with}:{flags}"));
                let w = weak.upgrade().unwrap();
                w.set_content(w.get_content().to_lowercase().replace(find.as_str(), with.as_str()).into());
                true
            });
        }
        {
            let weak = ui.as_weak();
            ui.on_undo_requested(move || weak.upgrade().unwrap().set_content("Cat cat\ndog CAT".into()));
        }
        settle();
        let replace = find(&ui, "Replace all", AccessibleRole::Button);
        assert_eq!(replace.accessible_enabled(), Some(false), "nothing to find yet");
        ui.set_find_text("cat".into());
        ui.set_replace_text("fox".into());
        settle();
        assert_eq!(replace.accessible_enabled(), Some(true));
        assert!(!missing(&ui, "3 matches", AccessibleRole::Text));
        ui.set_match_case(true);
        settle();
        assert!(!missing(&ui, "1 match", AccessibleRole::Text), "case now counts: one");
        ui.set_match_case(false);
        take(&log);
        let undo = find(&ui, "Undo last change", AccessibleRole::Button);
        assert_eq!(undo.accessible_enabled(), Some(false), "nothing to undo yet");
        click(&find(&ui, "Replace all", AccessibleRole::Button));
        assert_eq!(take(&log), ["replace:cat>fox:0", "edited"]);
        assert_eq!(undo.accessible_enabled(), Some(true), "one change to undo");
        assert_eq!(ui.get_content(), "fox fox\ndog fox");
        assert!(ui.get_has_backup());
        assert!(!missing(&ui, "No matches", AccessibleRole::Text), "the text holds no cat now");
        click(&find(&ui, "Undo last change", AccessibleRole::Button));
        assert_eq!(find(&ui, "Undo last change", AccessibleRole::Button).accessible_enabled(), Some(false), "undone: nothing left");
        assert_eq!(ui.get_content(), "Cat cat\ndog CAT", "the text as it was");
        assert!(!ui.get_has_backup());
        assert_eq!(take(&log), ["edited"]);
    }

    fn replace_changes_one_match_from_the_selection_and_enter_in_the_field_does_the_same() {
        let (ui, log) = item_editor();
        ui.set_content("cat cat".into());
        ui.set_find_open(true);
        ui.set_replace_open(true);
        ui.on_match_count(|_, _, _, _, _| 2);
        {
            let log = log.clone();
            ui.on_replace_one_requested(move |find, with, flags, from| {
                log.borrow_mut().push(format!("one:{find}>{with}:{flags}:{from}"));
                true
            });
        }
        ui.set_find_text("cat".into());
        ui.set_replace_text("fox".into());
        settle();
        take(&log);
        click(&find(&ui, "Replace this match", AccessibleRole::Button));
        let first = take(&log);
        assert_eq!(first.len(), 2, "one request, then the edit: {first:?}");
        assert!(first[0].starts_with("one:cat>fox:0:"), "{first:?}");
        click(&find(&ui, "Replace with", AccessibleRole::TextInput));
        press_key(&ui, Key::Return);
        assert!(take(&log)[0].starts_with("one:cat>fox:0:"), "Enter in the Replace field replaces too");
    }

    fn a_tool_that_changes_nothing_does_not_count_as_an_edit_and_typing_forgets_the_undo() {
        let (ui, log) = item_editor();
        ui.set_content("same".into());
        ui.set_tools_open(true);
        ui.set_find_open(true);
        ui.set_replace_open(true);
        ui.on_match_count(|_, _, _, _, _| 1);
        ui.on_replace_all_requested(|_, _, _| false);
        ui.set_find_text("same".into());
        settle();
        take(&log);
        click(&find(&ui, "Replace all", AccessibleRole::Button));
        assert_eq!(take(&log), Vec::<String>::new(), "no change, no edit");
        assert!(!ui.get_has_backup());
        ui.set_has_backup(true);
        click(&find(&ui, "Content", AccessibleRole::TextInput));
        type_text(ui.window(), "x");
        assert!(!ui.get_has_backup(), "typing forgets the undo");
    }

    fn line_numbers_follow_the_hosts_numbering_and_leave_with_the_switch() {
        let (ui, _log) = item_editor();
        ui.set_content("a\nb\nc".into());
        ui.set_tools_open(true);
        ui.on_numbered(|text, first| {
            (first..=first + i32::try_from(text.matches('\n').count()).unwrap())
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join("\n")
                .into()
        });
        settle();
        let gutter = || {
            ElementQuery::from_root(&ui)
                .match_id("TextField::gutter-text")
                .find_all()
        };
        assert_eq!(gutter().len(), 0, "off: no column");
        let switch = find(&ui, "Line numbers", AccessibleRole::Switch);
        click(&switch);
        assert!(ui.get_line_numbers());
        assert_eq!(gutter().len(), 1);
        assert!(gutter()[0].size().width > 0.0);
        click(&find(&ui, "Line numbers", AccessibleRole::Switch));
        assert!(!ui.get_line_numbers());
        assert_eq!(gutter().len(), 0);
    }

    fn the_monospace_switch_starts_on_for_code_and_off_for_text_and_flips_either() {
        let (ui, _log) = item_editor();
        ui.set_tools_open(true);
        settle();
        let state = |ui: &ItemEditor| find(ui, "Monospace font", AccessibleRole::Switch).accessible_checked();
        assert_eq!(state(&ui), Some(false), "text is in the UI font");
        click(&find(&ui, "Monospace font", AccessibleRole::Switch));
        assert_eq!(state(&ui), Some(true));
        ui.set_mono_flip(false);
        ui.set_kind_index(1);
        settle();
        assert_eq!(state(&ui), Some(true), "code is monospace");
        click(&find(&ui, "Monospace font", AccessibleRole::Switch));
        assert_eq!(state(&ui), Some(false), "and the switch turns that off");
    }

    fn escape_leaves_a_clean_editor_and_asks_before_discarding_changes() {
        let (ui, log) = item_editor();
        press_key(&ui, Key::Escape);
        assert_eq!(take(&log), ["cancel"]);

        type_text(ui.window(), "x");
        take(&log);
        press_key(&ui, Key::Escape);
        assert!(ui.get_discard_open(), "unsaved changes: ask first");
        assert_eq!(take(&log), Vec::<String>::new());
        // The dialog is labelled and its default action is the safe one.
        let dialog = find(&ui, "Discard your changes?", AccessibleRole::Groupbox);
        assert_eq!(dialog.accessible_description().as_deref(), Some("What you changed in this item has not been saved."));

        press_key(&ui, Key::Escape);
        assert!(!ui.get_discard_open(), "Esc closes the dialog only");
        assert_eq!(take(&log), Vec::<String>::new());

        press_key(&ui, Key::Escape);
        assert!(ui.get_discard_open());
        find(&ui, "Discard", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["cancel"]);
    }

    fn keep_editing_returns_to_the_form_and_keeps_the_changes() {
        let (ui, log) = item_editor();
        type_text(ui.window(), "x");
        press_key(&ui, Key::Escape);
        assert!(ui.get_discard_open());
        find(&ui, "Keep editing", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(!ui.get_discard_open());
        assert!(ui.get_dirty());
        assert!(!take(&log).contains(&"cancel".to_string()));
    }

    fn the_discard_question_holds_a_save_that_is_still_waiting_and_a_clean_editor_does_not_ask() {
        let (ui, _log) = item_editor();
        let held = Rc::new(std::cell::Cell::new(0));
        let h = held.clone();
        ui.on_save_held(move || h.set(h.get() + 1));
        press_key(&ui, Key::Escape);
        assert_eq!(held.get(), 0, "nothing to ask about");
        type_text(ui.window(), "x");
        press_key(&ui, Key::Escape);
        assert!(ui.get_discard_open());
        assert_eq!(held.get(), 1);
    }

    // Audit 6 row 65: "Keep editing" puts the keyboard back in a field, not on the bare key scope.
    fn keep_editing_puts_the_keyboard_back_in_a_field() {
        let (ui, _log) = item_editor();
        type_text(ui.window(), "x");
        press_key(&ui, Key::Escape);
        assert!(ui.get_discard_open());
        press_key(&ui, Key::Return);
        settle();
        assert!(!ui.get_discard_open(), "the focused answer is Keep editing");
        assert_eq!(focused_name(&ui), "Title");

        ui.set_duplicate_body("An item with this text is already on the list.".into());
        settle();
        find(&ui, "Keep editing", AccessibleRole::Button).invoke_accessible_default_action();
        ui.set_duplicate_body("".into());
        settle();
        assert_eq!(focused_name(&ui), "Title");
    }

    fn the_kind_group_is_one_tab_stop_with_arrow_keys() {
        let (ui, _log) = item_editor();
        assert_eq!(ui.get_kind_index(), 0);
        let text = find(&ui, "Text", AccessibleRole::RadioButton);
        assert_eq!(text.accessible_checked(), Some(true));
        // Shift+Tab from the content reaches "Ask each time…", which sits above it, and then the group.
        ui.set_more_open(false);
        settle();
        ui.invoke_focus_title();
        settle();
        press_key(&ui, Key::Backtab);
        assert_eq!(focused_name(&ui), "Ask each time…");
        press_key(&ui, Key::Backtab);
        press_key(&ui, Key::RightArrow);
        assert_eq!(ui.get_kind_index(), 1);
        press_key(&ui, Key::End);
        assert_eq!(ui.get_kind_index(), 3);
        press_key(&ui, Key::RightArrow);
        assert_eq!(ui.get_kind_index(), 3, "the end of the group stops");
        press_key(&ui, Key::Home);
        assert_eq!(ui.get_kind_index(), 0);
        // Tab goes the same way down.
        let group = focused_name(&ui);
        press_key(&ui, Key::Tab);
        assert_eq!(focused_name(&ui), "Ask each time…");
        press_key(&ui, Key::Tab);
        assert_eq!(focused_name(&ui), "Content");
        // And with the pointer or assistive technology.
        find(&ui, "Link", AccessibleRole::RadioButton).invoke_accessible_default_action();
        assert_eq!(ui.get_kind_index(), 2);
        assert!(ui.get_dirty());
        // A link has no "Ask each time…": nothing stands between the group and the field.
        settle();
        assert!(missing(&ui, "Ask each time…", AccessibleRole::Button));
        ui.invoke_focus_title();
        settle();
        assert_eq!(focused_name(&ui), "Link");
        press_key(&ui, Key::Backtab);
        assert_eq!(focused_name(&ui), group);
        press_key(&ui, Key::LeftArrow);
        assert_eq!(ui.get_kind_index(), 1, "the group has the keyboard");
    }

    fn template_placeholders_are_listed_and_report_the_caret_for_the_host_to_insert_at() {
        let (ui, log) = item_editor();
        assert!(missing(&ui, "Insert {date}", AccessibleRole::Button), "only templates show the help");
        ui.set_kind_index(3);
        ui.set_content("Due on ".into());
        {
            let log = log.clone();
            ui.on_placeholder_chosen(move |token, _, caret| log.borrow_mut().push(format!("ph:{token}:{caret}")));
        }
        settle();
        take(&log);
        // The window does not edit the text itself: it names the chip and the caret, and the host inserts.
        find(&ui, "Insert {date}", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        let said = take(&log);
        assert!(said.iter().any(|l| l.starts_with("ph:{date}:")), "{said:?}");
        assert_eq!(ui.get_content(), "Due on ", "the host inserts, not the window");
        assert!(ui.get_dirty());
        // The host answers with the new text and the caret after it.
        ui.set_content("Due on {date}".into());
        ui.invoke_place_caret(13);
        settle();
        assert_eq!(
            find(&ui, "Template text", AccessibleRole::TextInput).accessible_value().as_deref(),
            Some("Due on {date}"),
        );
    }

    fn an_example_row_has_an_insert_button_that_names_its_template_and_the_caret() {
        let (ui, log) = item_editor();
        ui.set_kind_index(3);
        ui.set_content("Hi ".into());
        let row = |code: &str, text: &str| HelpRow { code: code.into(), text: text.into() };
        ui.set_examples(ModelRc::new(VecModel::from(vec![
            row("{clipboard|upper}", "HELLO"),
            row("{{", "{"),
        ])));
        {
            let log = log.clone();
            ui.on_placeholder_chosen(move |token, _, caret| log.borrow_mut().push(format!("ph:{token}:{caret}")));
        }
        settle();
        take(&log);
        find(&ui, "Insert {clipboard|upper}", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        let said = take(&log);
        assert!(said.iter().any(|l| l.starts_with("ph:{clipboard|upper}:")), "{said:?}");
        find(&ui, "Insert {{", AccessibleRole::Button);
        assert!(ui.get_dirty());
    }

    fn a_formatted_item_says_changed_text_loses_its_formatting_and_offers_to_remove_it_alone() {
        let (ui, log) = item_editor();
        let notice = "Saving changed text removes the formatting.";
        let shown = |ui: &ItemEditor| ElementHandle::find_by_accessible_label(ui, notice).count() > 0;
        assert!(missing(&ui, "Remove formatting, keep the text", AccessibleRole::Button), "a plain item shows neither");
        assert!(!shown(&ui));
        ui.set_content("bold words".into());
        ui.set_saved_content("bold words".into());
        ui.set_formatted(true);
        ui.on_remove_formatting_requested({
            let log = log.clone();
            move || log.borrow_mut().push("remove-formatting".to_owned())
        });
        settle();
        assert!(!shown(&ui), "no notice while the text is as saved");
        find(&ui, "Remove formatting, keep the text", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(take(&log).iter().any(|l| l == "remove-formatting"));
        ui.set_content("bolder words".into());
        settle();
        assert!(shown(&ui), "the notice appears once the text differs from the saved one");
        ui.set_formatted(false);
        settle();
        assert!(!shown(&ui) && missing(&ui, "Remove formatting, keep the text", AccessibleRole::Button));
    }

    fn the_list_select_opens_in_place_chooses_and_closes_with_escape() {
        let (ui, log) = item_editor();
        let combo = find(&ui, "List", AccessibleRole::Combobox);
        assert_eq!(combo.accessible_value().as_deref(), Some("Everyday"));
        assert_eq!(combo.accessible_expanded(), Some(false));
        combo.invoke_accessible_default_action();
        settle();
        assert_eq!(combo.accessible_expanded(), Some(true));
        for name in ["Everyday", "Auto-replies", "Screenshots"] {
            let item = find(&ui, name, AccessibleRole::ListItem);
            assert!(item.size().height >= MIN_HIT, "{name}");
        }
        assert_eq!(find(&ui, "Everyday", AccessibleRole::ListItem).accessible_checked(), Some(true));

        // Esc closes the list and leaves the editor open.
        press_key(&ui, Key::Escape);
        assert_eq!(combo.accessible_expanded(), Some(false));
        assert!(!ui.get_discard_open());
        assert_eq!(take(&log), Vec::<String>::new());

        combo.invoke_accessible_default_action();
        settle();
        find(&ui, "Screenshots", AccessibleRole::ListItem).invoke_accessible_default_action();
        settle();
        assert_eq!(ui.get_list_index(), 2);
        assert_eq!(combo.accessible_value().as_deref(), Some("Screenshots"));
        assert_eq!(combo.accessible_expanded(), Some(false));
        assert!(ui.get_dirty());
    }

    fn the_item_colour_label_is_one_of_nine_named_swatches_chosen_by_pointer_or_arrows() {
        let (ui, _log) = item_editor();
        assert_eq!(ui.get_label_index(), -1, "an item starts without a label");
        let names = ["Blue", "Teal", "Green", "Amber", "Orange", "Red", "Rose", "Violet", "Slate"];
        for name in names {
            let swatch = all(&ui, name, AccessibleRole::RadioButton)
                .into_iter()
                .next()
                .unwrap_or_else(|| panic!("no swatch named {name}"));
            let s = swatch.size();
            assert!(s.width >= MIN_HIT && s.height >= MIN_HIT, "{name}");
        }
        let _ = find(&ui, "No label", AccessibleRole::RadioButton);
        assert!(!ui.get_dirty());
        find(&ui, "Violet", AccessibleRole::RadioButton).invoke_accessible_default_action();
        assert_eq!(ui.get_label_index(), 7, "Violet is the eighth label");
        assert!(ui.get_dirty());
        find(&ui, "No label", AccessibleRole::RadioButton).invoke_accessible_default_action();
        assert_eq!(ui.get_label_index(), -1);
    }

    fn more_colours_opens_a_picker_that_enter_and_saving_take_and_escape_leaves() {
        let (ui, log) = item_editor();
        let pick = ui.global::<HuePick<'_>>();
        // The host answers the picker: it holds a readable colour, number 9.
        pick.set_hex("#3a7bd5".into());
        pick.set_valid(true);
        pick.on_take(|| 9);
        let open = || {
            find(&ui, "More colours…", AccessibleRole::Button).invoke_accessible_default_action();
            settle();
            assert!(missing(&ui, "No label", AccessibleRole::RadioButton), "the picker stands in for the swatches");
        };

        open();
        press_key(&ui, Key::Escape);
        assert_eq!(ui.get_label_index(), -1);
        assert_eq!(take(&log), [""; 0], "Escape closes the picker, not the editor");
        let _ = find(&ui, "No label", AccessibleRole::RadioButton);

        open();
        press_key(&ui, Key::RightArrow);
        press_key(&ui, Key::Return);
        assert_eq!(ui.get_label_index(), 9);
        assert!(ui.get_dirty());

        ui.set_label_index(-1);
        settle();
        take(&log);
        open();
        press_key(&ui, Key::RightArrow);
        chord(ui.window(), &[Key::Control], "\n");
        settle();
        assert_eq!(ui.get_label_index(), 9, "saving takes the colour still open");
        assert!(take(&log).contains(&"save".to_string()));
    }

    fn an_untouched_colour_picker_changes_nothing_on_ok_or_save() {
        let (ui, log) = item_editor();
        let pick = ui.global::<HuePick<'_>>();
        pick.set_hex("#3a7bd5".into());
        pick.set_valid(true);
        pick.on_take(|| 9);
        for label in [-1, 2] {
            ui.set_label_index(label);
            settle();
            open_picker(&ui);
            press_key(&ui, Key::Return);
            assert_eq!(ui.get_label_index(), label, "Enter on an untouched picker");
            let _ = find(&ui, "More colours…", AccessibleRole::Button);
            open_picker(&ui);
            take(&log);
            chord(ui.window(), &[Key::Control], "\n");
            settle();
            assert_eq!(ui.get_label_index(), label, "saving with an untouched picker");
            assert!(take(&log).contains(&"save".to_string()));
            ui.invoke_reset_tools();
            settle();
        }

        let (ui, _log) = list_editor();
        ui.global::<HuePick<'_>>().on_take(|| 9);
        ui.set_accent(1);
        settle();
        open_picker(&ui);
        chord(ui.window(), &[Key::Control], "s");
        settle();
        assert_eq!(ui.get_accent(), 1, "Teal keeps its name");
    }

    fn a_picker_left_open_does_not_carry_over_to_the_next_item_or_list() {
        let (ui, log) = item_editor();
        let pick = ui.global::<HuePick<'_>>();
        pick.on_take(|| 9);
        // Filled for another item with the same label.
        open_picker(&ui);
        press_key(&ui, Key::RightArrow);
        ui.invoke_reset_tools();
        settle();
        let _ = find(&ui, "No label", AccessibleRole::RadioButton);
        // "More options" collapsed.
        open_picker(&ui);
        press_key(&ui, Key::RightArrow);
        ui.set_more_open(false);
        settle();
        ui.set_more_open(true);
        settle();
        let _ = find(&ui, "No label", AccessibleRole::RadioButton);
        take(&log);
        chord(ui.window(), &[Key::Control], "\n");
        settle();
        assert_eq!(ui.get_label_index(), -1, "nothing is taken from a picker that went away");

        let (ui, _log) = list_editor();
        ui.global::<HuePick<'_>>().on_take(|| 9);
        open_picker(&ui);
        ui.invoke_reset_picker();
        settle();
        let _ = find(&ui, "No colour", AccessibleRole::RadioButton);
    }

    fn a_hex_that_reads_as_no_colour_stops_the_save_and_takes_the_focus() {
        let (ui, log) = item_editor();
        let pick = ui.global::<HuePick<'_>>();
        pick.on_take(|| -1);
        // The host's answer to text that is no colour.
        let weak = ui.as_weak();
        pick.on_typed(move |_| weak.unwrap().global::<HuePick<'_>>().set_valid(false));
        open_picker(&ui);
        find(&ui, "Hex colour", AccessibleRole::TextInput).set_accessible_value("zz");
        settle();
        // The focus is elsewhere when Save is pressed.
        ui.invoke_focus_title();
        settle();
        take(&log);
        chord(ui.window(), &[Key::Control], "\n");
        settle();
        assert!(!take(&log).contains(&"save".to_string()), "not saved with the old colour");
        let _ = find(&ui, "Type a colour like #3a7bd5", AccessibleRole::Text);
        chord(ui.window(), &[Key::Control], "a");
        chord(ui.window(), &[], "q");
        settle();
        assert_eq!(pick.get_hex(), "q", "typing goes into the hex field");
    }

    fn tags_remove_from_the_chips_choose_from_the_list_and_add_by_name() {
        let (ui, log) = item_editor();
        find(&ui, "Remove tag billing", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["tag:0", "edited"]);

        assert!(missing(&ui, "Tags", AccessibleRole::List));
        find(&ui, "Choose tags", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        let _ = find(&ui, "Tags", AccessibleRole::List);
        let billing = find(&ui, "billing", AccessibleRole::ListItem);
        assert_eq!(billing.accessible_checkable(), Some(true));
        assert_eq!(billing.accessible_checked(), Some(true));
        find(&ui, "meeting", AccessibleRole::ListItem).invoke_accessible_default_action();
        assert_eq!(take(&log), ["tag:1", "edited"]);
        press_key(&ui, Key::Escape);
        assert!(!ui.get_tags_open(), "Esc closes the tag list first");
        assert!(!ui.get_discard_open());

        let field = find(&ui, "New tag", AccessibleRole::TextInput);
        click(&field);
        type_text(ui.window(), "urgent");
        press(ui.window(), "\n");
        settle();
        assert_eq!(take(&log), ["tag-added:urgent", "edited"]);
        assert_eq!(field.accessible_value().as_deref(), Some(""), "the field empties for the next tag");
    }

    fn save_with_a_refused_new_tag_does_not_save_and_keeps_the_typed_name() {
        let (ui, log) = item_editor();
        let field = find(&ui, "New tag", AccessibleRole::TextInput);
        click(&field);
        type_text(ui.window(), "refused");
        chord(ui.window(), &[Key::Control], "s");
        settle();
        assert_eq!(take(&log), ["tag-added:refused"], "the name is offered, nothing is saved");
        assert_eq!(field.accessible_value().as_deref(), Some("refused"), "the text is kept");
        // An accepted name is committed and Save goes on.
        for _ in 0..7 {
            press(ui.window(), "\u{8}");
        }
        type_text(ui.window(), "fine");
        chord(ui.window(), &[Key::Control], "s");
        settle();
        assert_eq!(take(&log), ["tag-added:fine", "edited", "save"]);
        assert_eq!(field.accessible_value().as_deref(), Some(""));
    }

    fn sensitive_explains_itself_and_is_off_limits_to_images_and_files() {
        let (ui, _log) = item_editor();
        let toggle = find(&ui, "Sensitive item", AccessibleRole::Switch);
        assert_eq!(toggle.accessible_checked(), Some(false));
        let text = toggle.accessible_description().expect("description").to_string();
        // It says what the app does: kept out of Recent, and (A11, B14) cleared a while after a copy, with the time in Settings.
        assert!(text.contains("kept out of Recent"), "{text}");
        assert!(text.contains("the time is in Settings"), "{text}");
        toggle.invoke_accessible_default_action();
        assert!(ui.get_sensitive());
        assert!(ui.get_dirty());

        ui.set_kind_index(4);
        settle();
        assert_eq!(toggle.accessible_enabled(), Some(false));
        // One that is sensitive all the same (it came from an archive) stays so, and it says that.
        assert_eq!(toggle.accessible_checked(), Some(true));
        assert!(toggle.accessible_description().unwrap().starts_with("This item stays sensitive."));
        ui.set_sensitive(false);
        settle();
        assert!(toggle.accessible_description().unwrap().starts_with("Only text, code, link"));
    }

    fn large_text_is_edited_a_part_at_a_time_with_a_pager() {
        let (ui, _log) = item_editor();
        assert_eq!(find(&ui, "Content", AccessibleRole::TextInput).accessible_read_only(), Some(false));
        assert!(missing(&ui, "Next part", AccessibleRole::Button), "no pager for a short text");
        let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen = asked.clone();
        ui.on_part_requested(move |target| seen.borrow_mut().push(target));
        ui.set_content_large(true);
        ui.set_content_size("2.4 MB".into());
        ui.set_parts(slint::ModelRc::new(slint::VecModel::from(vec![
            slint::SharedString::from("one"),
            slint::SharedString::from("two"),
            slint::SharedString::from("three"),
        ])));
        ui.set_part_index(0);
        settle();
        // Still editable; the notice and the pager say where the reader is.
        assert_eq!(find(&ui, "Content", AccessibleRole::TextInput).accessible_read_only(), Some(false));
        let _ = find(
            &ui,
            "This text is 2.4 MB. It opens a part at a time, so typing stays fast; all the parts are saved together.",
            AccessibleRole::Text,
        );
        let _ = find(&ui, "Part 1 of 3", AccessibleRole::Text);
        assert_eq!(find(&ui, "Previous part", AccessibleRole::Button).accessible_enabled(), Some(false));
        find(&ui, "Next part", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(*asked.borrow(), [1]);
        // On the last part Next is off and Previous asks for the one before.
        ui.set_part_index(2);
        settle();
        let _ = find(&ui, "Part 3 of 3", AccessibleRole::Text);
        assert_eq!(find(&ui, "Next part", AccessibleRole::Button).accessible_enabled(), Some(false));
        find(&ui, "Previous part", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(*asked.borrow(), [1, 1]);
    }

    fn a_new_item_may_be_an_image_or_a_file_and_asks_for_its_path() {
        let (ui, log) = item_editor();
        // An existing text item has four kinds to choose from.
        assert!(missing(&ui, "Image", AccessibleRole::RadioButton));
        ui.set_is_new(true);
        settle();
        for label in ["Text", "Code", "Link", "Template", "Image", "File"] {
            let _ = find(&ui, label, AccessibleRole::RadioButton);
        }
        find(&ui, "File", AccessibleRole::RadioButton).invoke_accessible_default_action();
        settle();
        assert_eq!(ui.get_kind_index(), 5);
        assert!(!ui.get_sensitive());
        // The path field is there; Browse only when the host can open a dialog.
        let field = find(&ui, "File", AccessibleRole::TextInput);
        assert!(missing(&ui, "Browse for a file", AccessibleRole::Button));
        ui.set_can_browse(true);
        settle();
        let _ = take(&log);
        find(&ui, "Browse for a file", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), Vec::<String>::new(), "browse is its own callback");
        // No path: Ctrl+Enter says what is missing and does not save.
        chord(ui.window(), &[Key::Control], "\n");
        assert_eq!(take(&log), [] as [String; 0]);
        assert_eq!(field.accessible_description().as_deref(), Some("Choose a file, or cancel."));
        ui.set_source_path("C:\\a\\b.txt".into());
        settle();
        chord(ui.window(), &[Key::Control], "\n");
        assert_eq!(take(&log), ["save"]);
        // A problem with the path from the host blocks saving and is spoken.
        ui.set_source_error("There is no file at that path.".into());
        settle();
        chord(ui.window(), &[Key::Control], "\n");
        assert_eq!(take(&log), [] as [String; 0]);
        assert_eq!(
            field.accessible_description().as_deref(),
            Some("There is no file at that path.")
        );
    }

    fn a_refused_picture_is_brought_into_view_from_both_places() {
        let (ui, log) = item_editor();
        ui.set_is_new(false);
        ui.set_kind_index(4);
        ui.set_more_open(false);
        ui.window().set_size(slint::LogicalSize::new(560.0, ui.get_min_window_height()));
        settle();
        // Whether the whole path field is on screen above the button bar.
        let in_view = |ui: &ItemEditor| {
            // A field scrolled right out of sight is not in the tree at all.
            let save = find(ui, "Save", AccessibleRole::Button);
            all(ui, "Replace picture", AccessibleRole::TextInput).iter().any(|field| {
                field.absolute_position().y >= 0.0
                    && field.absolute_position().y + field.size().height <= save.absolute_position().y
            })
        };
        assert!(!in_view(&ui), "the field starts below the fold");
        ui.set_source_path("C:\\cut.jpg".into());
        ui.set_source_error("That picture is damaged.".into());
        settle();
        assert!(in_view(&ui), "the host's refusal is brought into view");
        // Scrolled away again, the Save button brings it back: the field may still hold the focus, out of sight.
        let at = slint::LogicalPosition::new(280.0, 100.0);
        ui.window().dispatch_event(slint::platform::WindowEvent::PointerScrolled { position: at, delta_x: 0.0, delta_y: 4000.0 });
        settle();
        assert!(!in_view(&ui), "scrolled back to the top");
        take(&log);
        find(&ui, "Save", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), [] as [String; 0], "a refused path is not saved");
        assert!(in_view(&ui), "Save shows why it did nothing");
        // Ctrl+Enter does the same, from a control on screen. With the path field itself out of sight it cannot:
        // Slint takes the focus from a clipped item before it hands out the key, so no handler gets it.
        ui.window().dispatch_event(slint::platform::WindowEvent::PointerScrolled { position: at, delta_x: 0.0, delta_y: 4000.0 });
        settle();
        press_key(&ui, Key::Tab);
        assert!(!in_view(&ui), "the keyboard is on a control at the top");
        chord(ui.window(), &[Key::Control], "\n");
        settle();
        assert_eq!(take(&log), [] as [String; 0], "a refused path is not saved");
        assert!(in_view(&ui), "Ctrl+Enter shows why it did nothing");
    }

    fn what_follows_the_path_field_makes_room_for_its_wrapped_help() {
        let (ui, _log) = item_editor();
        ui.set_is_new(false);
        ui.set_kind_index(4);
        // From the path field down to the list, which comes after the help under the field.
        let below = |width: f32| {
            ui.window().set_size(slint::LogicalSize::new(width, 2000.0));
            settle();
            let field = find(&ui, "Replace picture", AccessibleRole::TextInput);
            let list = find(&ui, "List", AccessibleRole::Combobox);
            list.absolute_position().y - field.absolute_position().y - field.size().height
        };
        let (wide, narrow) = (below(1600.0), below(560.0));
        assert!(narrow >= wide + 14.0, "one line of help when wide ({wide}), two when narrow ({narrow})");
        // A refusal wraps inside the field (its height includes it): the list still moves down for both.
        ui.set_source_error("That picture is damaged or cut off, so it can't be opened. Choose another copy, or add it as a File item.".into());
        let (wide, narrow) = (below(1600.0), below(560.0));
        assert!(narrow >= wide + 14.0, "with a refusal too: one line of help when wide ({wide}), two when narrow ({narrow})");
    }

    fn the_path_fields_help_is_read_with_it_and_says_what_save_does() {
        let (ui, _log) = item_editor();
        ui.set_is_new(false);
        for (kind, label, empty, chosen) in [
            (4, "Replace picture", "Leave empty to keep this picture.", "Saving replaces the picture with this file."),
            (5, "Replace file", "Leave empty to keep this file.", "Saving replaces the stored file with this one."),
        ] {
            ui.set_kind_index(kind);
            ui.set_source_path("".into());
            settle();
            let said = |ui: &ItemEditor| find(ui, label, AccessibleRole::TextInput).accessible_description().unwrap_or_default().to_string();
            assert!(said(&ui).starts_with(empty), "{}", said(&ui));
            ui.set_source_path("C:\\new.bin".into());
            settle();
            assert!(said(&ui).starts_with(chosen), "{}", said(&ui));
        }
        ui.set_is_new(true);
        ui.set_kind_index(4);
        settle();
        let said = find(&ui, "Picture file", AccessibleRole::TextInput).accessible_description().unwrap_or_default();
        assert!(said.contains("only the first frame"), "{said}");
    }

    fn browse_reaches_the_host_and_the_path_it_fills_marks_the_form_changed() {
        let (ui, _log) = item_editor();
        ui.set_is_new(true);
        ui.set_kind_index(4);
        ui.set_can_browse(true);
        settle();
        let browsed = Rc::new(RefCell::new(0));
        {
            let browsed = browsed.clone();
            ui.on_browse_requested(move || *browsed.borrow_mut() += 1);
        }
        find(&ui, "Browse for a file", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(*browsed.borrow(), 1);
        assert!(!ui.get_dirty());
        ui.set_source_path("C:\\pic.png".into());
        ui.invoke_mark_dirty();
        assert!(ui.get_dirty());
        press_key(&ui, Key::Escape);
        assert!(ui.get_discard_open(), "a restored or browsed form asks before it is thrown away");
    }

    fn the_host_can_say_a_form_was_restored_and_a_save_failed() {
        let (ui, _log) = item_editor();
        assert!(missing(&ui, "Restored the changes you had not saved.", AccessibleRole::Text));
        ui.set_restored(true);
        ui.set_banner("Snipdeck couldn’t save this item. Nothing was changed.".into());
        ui.set_privacy_error("Unlock your library to save this item.".into());
        settle();
        let _ = find(&ui, "Restored the changes you had not saved.", AccessibleRole::Text);
        // Both problems are on screen as text the user can read.
        let _ = find(&ui, "Snipdeck couldn’t save this item. Nothing was changed.", AccessibleRole::Text);
        ui.invoke_mark_dirty();
        assert!(ui.get_dirty());
        ui.invoke_mark_clean();
        assert!(!ui.get_dirty());
    }

    fn the_sensitive_switch_asks_nothing_of_free_and_a_kind_with_no_text_switches_it_off() {
        let (ui, _log) = item_editor();
        let toggle = find(&ui, "Sensitive item", AccessibleRole::Switch);
        let said = toggle.accessible_description().expect("description").to_string();
        assert!(!said.contains("Supporter"), "encryption is free: {said}");
        // Choosing Image with the switch on turns it off.
        ui.set_is_new(true);
        ui.set_sensitive(true);
        settle();
        find(&ui, "Image", AccessibleRole::RadioButton).invoke_accessible_default_action();
        settle();
        assert!(!ui.get_sensitive());
    }

    fn kind_chips_visible_at_rest() {
        let (ui, _log) = item_editor();
        ui.set_more_open(false);
        settle();
        let content = find(&ui, "Content", AccessibleRole::TextInput);
        let group = find(&ui, "Kind", AccessibleRole::RadioGroup);
        assert!(group.absolute_position().y < content.absolute_position().y, "Kind sits above Content");
        for label in ["Text", "Code", "Link", "Template"] {
            let chip = find(&ui, label, AccessibleRole::RadioButton);
            assert!((chip.size().height - 32.0).abs() < 0.5, "{label} chip is 32 tall");
            assert!(chip.size().width >= 56.0, "{label} chip {}", chip.size().width);
        }
        assert_eq!(find(&ui, "Text", AccessibleRole::RadioButton).accessible_checked(), Some(true));
        assert!(missing(&ui, "Image", AccessibleRole::RadioButton), "an existing text item cannot become an image");
    }

    fn kind_chips_arrow_keys() {
        let (ui, _log) = item_editor();
        ui.set_more_open(false);
        settle();
        ui.invoke_focus_title();
        settle();
        // Shift+Tab from the content reaches "Ask each time…" and then the group, which is one tab stop.
        press_key(&ui, Key::Backtab);
        assert_eq!(focused_name(&ui), "Ask each time…");
        press_key(&ui, Key::Backtab);
        press_key(&ui, Key::RightArrow);
        assert_eq!(ui.get_kind_index(), 1);
        press_key(&ui, Key::DownArrow);
        assert_eq!(ui.get_kind_index(), 2);
        press_key(&ui, Key::LeftArrow);
        assert_eq!(ui.get_kind_index(), 1);
        press_key(&ui, Key::End);
        assert_eq!(ui.get_kind_index(), 3);
        press_key(&ui, Key::RightArrow);
        assert_eq!(ui.get_kind_index(), 3, "the end of the group stops");
        press_key(&ui, Key::Home);
        assert_eq!(ui.get_kind_index(), 0);
        press_key(&ui, Key::Tab);
        press_key(&ui, Key::RightArrow);
        assert_eq!(ui.get_kind_index(), 0, "Tab left the group");
    }

    fn more_options_is_disclosure() {
        let (ui, _log) = item_editor();
        ui.set_more_open(false);
        settle();
        let closed = find(&ui, "More options", AccessibleRole::Button);
        assert_eq!(closed.accessible_expanded(), Some(false));
        assert!((closed.size().height - 32.0).abs() < 0.5);
        let field = find(&ui, "Content", AccessibleRole::TextInput);
        assert!(closed.size().width >= field.size().width - 1.0, "the row spans the form");
        ui.set_more_open(true);
        settle();
        // One name either way (blind test 1, L9): only the expanded state changes.
        let open = find(&ui, "More options", AccessibleRole::Button);
        assert_eq!(open.accessible_expanded(), Some(true));
    }

    fn image_kind_chip_read_only() {
        let (ui, _log) = item_editor();
        ui.set_kind_index(4);
        ui.set_more_open(false);
        settle();
        assert!(missing(&ui, "Kind", AccessibleRole::RadioGroup), "no choice for a captured item");
        assert!(missing(&ui, "Image", AccessibleRole::RadioButton));
        let chip = find(&ui, "Image", AccessibleRole::Text);
        assert!((chip.size().height - 32.0).abs() < 0.5);
        let before = ui.get_kind_index();
        click(&chip);
        assert_eq!(ui.get_kind_index(), before);
    }

    fn more_options_start_closed_and_the_toggle_reports_each_change() {
        let (ui, log) = item_editor();
        ui.set_more_open(false);
        settle();
        find(&ui, "More options", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(ui.get_more_open());
        assert_eq!(take(&log), ["more:true"]);
        find(&ui, "More options", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(!ui.get_more_open());
        assert_eq!(take(&log), ["more:false"]);
    }

    fn the_editor_wants_a_shorter_window_with_more_options_closed_and_never_past_700() {
        let (ui, _log) = item_editor();
        ui.set_more_open(false);
        settle();
        let closed = ui.get_fit_height();
        ui.set_more_open(true);
        settle();
        let open = ui.get_fit_height();
        assert!(closed < open, "closed {closed} should be shorter than open {open}");
        assert!(open <= 700.0 && closed >= 380.0, "closed {closed}, open {open}");
    }

    fn the_long_text_note_is_in_view_above_the_button_bar_even_in_a_short_window() {
        let (ui, _log) = item_editor();
        ui.set_content_large(true);
        ui.set_content_size("35 KB".into());
        ui.window().set_size(slint::LogicalSize::new(560.0, ui.get_min_window_height()));
        settle();
        let note = i_slint_backend_testing::ElementQuery::from_root(&ui)
            .match_descendants()
            .find_all()
            .into_iter()
            .find(|e| e.accessible_label().is_some_and(|l| l.starts_with("This text is 35 KB")))
            .expect("the long-text note");
        let save = find(&ui, "Save", AccessibleRole::Button);
        let (note_bottom, save_top) = (
            note.absolute_position().y + note.size().height,
            save.absolute_position().y,
        );
        assert!(note_bottom <= save_top, "the note ends at {note_bottom}, the buttons start at {save_top}");
        assert!(note.absolute_position().y >= 0.0, "and it starts inside the window");
    }

    fn the_editor_never_asks_for_a_window_below_its_minimum_at_large_text() {
        let (ui, _log) = item_editor();
        ui.set_more_open(false);
        ui.global::<snipdeck_ui::SystemLook<'_>>().set_text_scale(2.25);
        settle();
        let (fit, min) = (ui.get_fit_height(), ui.get_min_window_height());
        assert!(fit >= min, "the fit height {fit} is below the minimum {min}");
    }

    fn with_more_options_open_a_new_text_item_still_starts_in_the_content() {
        let (ui, _log) = item_editor();
        ui.set_is_new(true);
        ui.set_more_open(true);
        settle();
        ui.invoke_focus_title();
        settle();
        type_text(ui.window(), "!");
        settle();
        assert_eq!(ui.get_item_title(), "Thanks, received", "the title is not typed into");
        assert!(ui.get_content().contains('!'), "the content took the keys");
    }

    fn with_more_options_closed_the_editor_starts_in_the_content() {
        let (ui, _log) = item_editor();
        ui.set_more_open(false);
        settle();
        ui.invoke_focus_title();
        settle();
        type_text(ui.window(), "!");
        settle();
        assert_eq!(ui.get_item_title(), "Thanks, received", "the title is not typed into");
        assert!(ui.get_content().contains('!'), "the content took the keys");
    }

    fn a_refusal_under_more_options_opens_them() {
        let (ui, _log) = item_editor();
        ui.set_more_open(false);
        settle();
        let more = || find(&ui, "More options", AccessibleRole::Button).accessible_expanded();
        assert_eq!(more(), Some(false));
        ui.set_title_error("Too long.".into());
        settle();
        assert_eq!(more(), Some(true));
    }

    fn escape_in_the_item_editor_closes_a_tooltip_first() {
        let (ui, log) = item_editor();
        hover_rest(&ui, &find(&ui, "Save", AccessibleRole::Button));
        assert_eq!(tips(&ui), 1);
        press_key(&ui, Key::Escape);
        assert_eq!(tips(&ui), 0, "Esc closes the tooltip");
        assert_eq!(take(&log), Vec::<String>::new(), "and does nothing else on that press");
        press_key(&ui, Key::Escape);
        assert_eq!(take(&log), ["cancel"]);
    }

    // PERF-17: the liveness timer wakes ten times a second while a tooltip rests, and the owner answers each
    // ping, so the tooltip stays. (Cost per wake-up, measured once with a wall clock: docs/PERF.md.)
    fn a_resting_tooltip_stays_up_across_many_liveness_wake_ups() {
        let (ui, _log) = item_editor();
        hover_rest(&ui, &find(&ui, "Save", AccessibleRole::Button));
        assert_eq!(tips(&ui), 1);
        for _ in 0..100 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
        }
        assert_eq!(tips(&ui), 1, "the owner answers, so the tooltip stays");
    }

    fn save_names_its_shortcut_in_a_tooltip() {
        let (ui, _log) = item_editor();
        let save = find(&ui, "Save", AccessibleRole::Button);
        let at = slint::LogicalPosition::new(save.absolute_position().x + 4.0, save.absolute_position().y + 4.0);
        ui.window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position: at });
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
        settle();
        let tips = ElementQuery::from_root(&ui).match_inherits("Tooltip").find_all();
        assert_eq!(tips.len(), 1, "one tooltip after the hover rests");
    }

    fn delete_is_offered_for_an_existing_item_only() {
        let (ui, log) = item_editor();
        find(&ui, "Move to Trash", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["delete"]);
        ui.set_is_new(true);
        settle();
        assert!(missing(&ui, "Move to Trash", AccessibleRole::Button));
    }

    fn the_item_editor_has_roles_labels_and_big_enough_targets_in_every_kind() {
        let (ui, _log) = item_editor();
        for kind in 0..=5 {
            ui.set_kind_index(kind);
            ui.set_attachment_name("report.pdf".into());
            settle();
            let _ = find(&ui, "Title", AccessibleRole::TextInput);
            let _ = find(&ui, "Save", AccessibleRole::Button);
            let _ = find(&ui, "Cancel", AccessibleRole::Button);
            let _ = find(&ui, "List", AccessibleRole::Combobox);
            if kind == 0 {
                let _ = find(&ui, "Choose tags", AccessibleRole::Button);
            }
            // The tag field lives in the open tag list, and the button then closes it.
            ui.set_tags_open(true);
            settle();
            let _ = find(&ui, "Close the tag list", AccessibleRole::Button);
            let _ = find(&ui, "New tag", AccessibleRole::TextInput);
            let _ = find(&ui, "Sensitive item", AccessibleRole::Switch);
            let mut checked = 0;
            for role in [
                AccessibleRole::Button,
                AccessibleRole::RadioButton,
                AccessibleRole::Switch,
                AccessibleRole::Combobox,
                AccessibleRole::TextInput,
            ] {
                for e in by_role(&ui, role) {
                    let s = e.size();
                    assert!(
                        e.accessible_label().is_some_and(|l| !l.is_empty()),
                        "kind {kind}: an unlabelled {role:?}"
                    );
                    assert!(
                        s.width >= MIN_HIT && s.height >= MIN_HIT,
                        "kind {kind}: {role:?} {:?} is {}x{}",
                        e.accessible_label(),
                        s.width,
                        s.height
                    );
                    checked += 1;
                }
            }
            assert!(checked >= 9, "kind {kind}: checked {checked} targets");
        }
    }

    // ---- List and board editors --------------------------------------------------------------

    fn a_list_needs_a_name_and_a_taken_name_comes_back_from_the_host() {
        let (ui, log) = list_editor();
        ui.set_name("".into());
        settle();
        chord(ui.window(), &[Key::Control], "\n");
        assert_eq!(take(&log), Vec::<String>::new());
        assert_eq!(
            find(&ui, "List name", AccessibleRole::TextInput).accessible_description().as_deref(),
            Some("Give the list a name.")
        );
        type_text(ui.window(), "Notes");
        settle();
        assert_eq!(ui.get_name(), "Notes");
        chord(ui.window(), &[Key::Control], "\n");
        assert_eq!(take(&log), ["save"]);

        ui.set_name_error("A list named Notes already exists.".into());
        settle();
        chord(ui.window(), &[Key::Control], "\n");
        assert_eq!(take(&log), [""; 0], "a refused name blocks the next save");
        assert_eq!(
            find(&ui, "List name", AccessibleRole::TextInput).accessible_description().as_deref(),
            Some("A list named Notes already exists.")
        );
    }

    // Blind test 3 M16: a name the host refused ("already exists") left Escape doing nothing.
    fn escape_still_works_after_the_host_refuses_the_name() {
        let (ui, log) = list_editor();
        ui.set_is_new(true);
        ui.invoke_focus_name();
        settle();
        type_text(ui.window(), "x");
        settle();
        assert!(ui.get_name().ends_with('x'), "the name took the first letter");
        ui.set_name_error("A list with that name exists".into());
        settle();
        for round in 0..3 {
            press_key(&ui, Key::Escape);
            settle();
            assert!(ui.get_discard_open(), "Escape {round} asks about the changes");
            press_key(&ui, Key::Escape);
            settle();
            assert!(!ui.get_discard_open(), "Escape {round} closes the question");
            type_text(ui.window(), "y");
            settle();
            assert!(ui.get_name().ends_with('y'), "round {round}: the name has the keyboard");
        }
        assert_eq!(take(&log), Vec::<String>::new(), "nothing was saved or cancelled");
        type_text(ui.window(), "y");
        settle();
        assert!(ui.get_name().ends_with('y'), "the name field still has the keyboard");
    }

    fn the_colour_group_chooses_with_the_pointer_and_arrow_keys() {
        let (ui, _log) = list_editor();
        assert_eq!(ui.get_accent(), 1);
        assert_eq!(find(&ui, "Teal", AccessibleRole::RadioButton).accessible_checked(), Some(true));
        assert_eq!(find(&ui, "Blue", AccessibleRole::RadioButton).accessible_checked(), Some(false));
        for e in by_role(&ui, AccessibleRole::RadioButton) {
            let s = e.size();
            assert!(s.width >= MIN_HIT && s.height >= MIN_HIT, "{:?}", e.accessible_label());
        }
        find(&ui, "Violet", AccessibleRole::RadioButton).invoke_accessible_default_action();
        assert_eq!(ui.get_accent(), 7);
        find(&ui, "No colour", AccessibleRole::RadioButton).invoke_accessible_default_action();
        assert_eq!(ui.get_accent(), -1);
        assert!(ui.get_dirty());

        // Tab from the name reaches the group; arrows walk it, No colour first.
        press_key(&ui, Key::Tab);
        press_key(&ui, Key::RightArrow);
        assert_eq!(ui.get_accent(), 0);
        press_key(&ui, Key::End);
        assert_eq!(ui.get_accent(), 8);
        press_key(&ui, Key::Home);
        assert_eq!(ui.get_accent(), -1);
        press_key(&ui, Key::LeftArrow);
        assert_eq!(ui.get_accent(), -1, "No colour is the first stop");
    }

    fn the_icon_group_chooses_with_the_pointer_and_arrow_keys() {
        let (ui, _log) = list_editor();
        let names: Vec<slint::SharedString> = (0..24).map(|i| format!("Icon {i}").into()).collect();
        ui.set_icon_names(slint::ModelRc::new(slint::VecModel::from(names)));
        settle();
        assert_eq!(ui.get_icon_index(), -1, "a list starts without an icon");
        assert_eq!(find(&ui, "No icon", AccessibleRole::RadioButton).accessible_checked(), Some(true));
        for i in 0..24 {
            let cell = find(&ui, &format!("Icon {i}"), AccessibleRole::RadioButton);
            let s = cell.size();
            assert!(s.width >= MIN_HIT && s.height >= MIN_HIT, "icon {i}");
        }
        assert!(!ui.get_dirty());
        find(&ui, "Icon 1", AccessibleRole::RadioButton).invoke_accessible_default_action();
        assert_eq!(ui.get_icon_index(), 1);
        assert!(ui.get_dirty());
        assert_eq!(find(&ui, "Icon 1", AccessibleRole::RadioButton).accessible_checked(), Some(true));
        find(&ui, "No icon", AccessibleRole::RadioButton).invoke_accessible_default_action();
        assert_eq!(ui.get_icon_index(), -1);

        // Tab from the name passes the colour group and "More colours…" and reaches the icon group.
        press_key(&ui, Key::Tab);
        press_key(&ui, Key::Tab);
        press_key(&ui, Key::Tab);
        press_key(&ui, Key::RightArrow);
        assert_eq!(ui.get_icon_index(), 0);
        // The grid wraps to the window's width: a row is the cells that share Icon 0's top edge.
        let top = find(&ui, "Icon 0", AccessibleRole::RadioButton).absolute_position().y;
        let columns = (0..24)
            .filter(|i| {
                (find(&ui, &format!("Icon {i}"), AccessibleRole::RadioButton)
                    .absolute_position()
                    .y
                    - top)
                    .abs()
                    < 1.0
            })
            .count()
            .try_into()
            .unwrap_or(i32::MAX)
            + 1; // the "No icon" cell leads the first row
        press_key(&ui, Key::DownArrow);
        assert_eq!(ui.get_icon_index(), columns, "Down moves a row");
        press_key(&ui, Key::UpArrow);
        assert_eq!(ui.get_icon_index(), 0);
        press_key(&ui, Key::End);
        assert_eq!(ui.get_icon_index(), 23);
        press_key(&ui, Key::RightArrow);
        assert_eq!(ui.get_icon_index(), 23, "End is the last stop");
        press_key(&ui, Key::Home);
        assert_eq!(ui.get_icon_index(), -1);
        press_key(&ui, Key::LeftArrow);
        assert_eq!(ui.get_icon_index(), -1, "No icon is the first stop");
    }

    fn sort_is_a_choice_of_six() {
        let (ui, _log) = list_editor();
        // Tall enough that the open list is on screen (off-screen rows are not in the tree).
        ui.window().set_size(slint::LogicalSize::new(460.0, 900.0));
        settle();
        let combo = find(&ui, "Sort items by", AccessibleRole::Combobox);
        assert_eq!(combo.accessible_value().as_deref(), Some("Manual"));
        combo.invoke_accessible_default_action();
        settle();
        for name in ["Manual", "Name", "Created", "Modified", "Most used", "Recently used"] {
            let item = find(&ui, name, AccessibleRole::ListItem);
            assert!(item.size().height >= MIN_HIT, "{name}");
        }
        find(&ui, "Most used", AccessibleRole::ListItem).invoke_accessible_default_action();
        settle();
        assert_eq!(ui.get_sort_index(), 4);
        combo.invoke_accessible_default_action();
        settle();
        find(&ui, "Recently used", AccessibleRole::ListItem).invoke_accessible_default_action();
        settle();
        assert_eq!(ui.get_sort_index(), 5);
        ui.set_show_sort(false);
        ui.set_show_colour(false);
        settle();
        assert!(missing(&ui, "Sort items by", AccessibleRole::Combobox));
        assert!(missing(&ui, "Teal", AccessibleRole::RadioButton));
    }

    fn deleting_a_list_acts_at_once_without_a_dialog() {
        let (ui, log) = list_editor();
        find(&ui, "Delete list", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), ["delete"], "UX-20: no confirmation, the host trashes it");
        assert!(
            missing(&ui, "Delete this list?", AccessibleRole::Groupbox),
            "no dialog opens"
        );
        assert_eq!(all(&ui, "Delete list", AccessibleRole::Button).len(), 1);
    }

    fn a_board_that_cannot_be_deleted_says_why() {
        let ui = BoardEditor::new().expect("board editor");
        ui.set_name("Personal".into());
        ui.set_can_delete(false);
        ui.set_delete_hint("The last board can't be deleted.".into());
        ui.show().expect("show");
        settle();
        assert!(missing(&ui, "Delete board", AccessibleRole::Button));
        let _ = find(&ui, "The last board can't be deleted.", AccessibleRole::Text);
        ui.set_can_delete(true);
        settle();
        let _ = find(&ui, "Delete board", AccessibleRole::Button);
        let _ = find(&ui, "Board name", AccessibleRole::TextInput);
    }

    fn a_new_list_asks_for_just_the_height_of_its_form() {
        let ui = ListEditor::new().expect("list editor");
        ui.set_is_new(true);
        ui.show().expect("show");
        settle();
        let wanted = ui.get_wanted_height();
        // The form's own height, not a fixed one: the colours have a "More colours…" row under them.
        assert!(wanted > 150.0 && wanted < 480.0, "{wanted}");
    }

    fn the_wanted_height_grows_with_the_last_board_notice() {
        let ui = BoardEditor::new().expect("board editor");
        ui.set_name("Personal".into());
        ui.set_can_delete(true);
        ui.show().expect("show");
        settle();
        let plain = ui.get_wanted_height();
        ui.set_can_delete(false);
        ui.set_delete_hint("The last board can't be deleted.".into());
        settle();
        // A conditional row is only instantiated by a layout pass, which a frame or the accessibility tree
        // runs; finding the notice stands for that pass, so the height below is the one a shown window has.
        let _ = find(&ui, "The last board can't be deleted.", AccessibleRole::Text);
        assert!(ui.get_wanted_height() > plain, "{plain} -> {}", ui.get_wanted_height());
    }

    fn force_layout_makes_a_hidden_window_report_the_height_of_its_rows() {
        // The host sizes a reused, hidden editor from `wanted-height` before showing it: no frame has run, so
        // only a forced layout pass puts the notice row in the height.
        let ui = BoardEditor::new().expect("board editor");
        ui.set_name("Personal".into());
        ui.set_can_delete(true);
        ui.show().expect("show");
        ui.hide().expect("hide");
        snipdeck_ui::layout::force_layout(ui.window());
        let plain = ui.get_wanted_height();
        ui.set_can_delete(false);
        ui.set_delete_hint("The last board can't be deleted.".into());
        snipdeck_ui::layout::force_layout(ui.window());
        assert!(ui.get_wanted_height() > plain, "{plain} -> {}", ui.get_wanted_height());
    }

    fn the_list_editor_preview_follows_the_name_and_falls_back_to_the_placeholder() {
        let ui = ListEditor::new().expect("list editor");
        ui.show().expect("show");
        settle();
        let label = |text: &str| ElementHandle::find_by_accessible_label(&ui, text).count();
        assert_eq!(label("For example, Email replies"), 2, "field and preview");
        ui.set_name("Errands".into());
        settle();
        assert_eq!(label("Errands"), 2, "field and preview follow the name");
    }

    // ---- Board management --------------------------------------------------------------------

    fn ctrl_z_and_ctrl_y_in_the_board_manager_ask_the_host_to_undo_and_redo() {
        let ui = BoardManager::new().expect("board manager");
        fixture::board_manager(&ui);
        ui.show().expect("show");
        settle();
        let log: Log = Rc::default();
        ui.on_undo_requested(log_hook(&log, "undo"));
        ui.on_redo_requested(log_hook(&log, "redo"));
        chord(ui.window(), &[Key::Control], "z");
        chord(ui.window(), &[Key::Control], "y");
        chord(ui.window(), &[Key::Control, Key::Shift], "z");
        settle();
        assert_eq!(take(&log), ["undo", "redo", "redo"]);
    }

    fn the_board_manager_is_sized_to_its_rows_and_never_taller_than_a_screenful() {
        let ui = BoardManager::new().expect("board manager");
        fixture::board_manager(&ui);
        ui.show().expect("show");
        settle();
        let few = ui.get_fit_height();
        assert!((420.0..640.0).contains(&few), "three rows fit: {few}");
        let many: Vec<_> = (0..40)
            .map(|i| {
                let mut row = ui.get_boards().row_data(0).expect("row");
                row.name = format!("Board {i}").into();
                row
            })
            .collect();
        ui.set_boards(ModelRc::new(VecModel::from(many)));
        settle();
        assert!((ui.get_fit_height() - 640.0).abs() < 0.5, "capped; the list scrolls");
    }

    fn the_board_manager_never_asks_for_less_than_its_minimum_height() {
        let ui = BoardManager::new().expect("board manager");
        fixture::board_manager(&ui);
        ui.show().expect("show");
        settle();
        let normal = ui.get_min_window_height();
        ui.global::<snipdeck_ui::SystemLook<'_>>().set_text_scale(3.0);
        settle();
        let (fit, min) = (ui.get_fit_height(), ui.get_min_window_height());
        assert!(min > normal, "large text makes the minimum taller: {normal} -> {min}");
        assert!(fit >= min, "the fit height is not below the minimum: {fit} < {min}");
    }

    fn dragging_a_board_row_moves_it_by_the_rows_it_passed() {
        let ui = BoardManager::new().expect("board manager");
        fixture::board_manager(&ui);
        ui.show().expect("show");
        settle();
        let log: Log = Rc::default();
        {
            let log = log.clone();
            ui.on_move_requested(move |i, d| log.borrow_mut().push(format!("move:{i}:{d}")));
        }
        let rows = all(&ui, "Work", AccessibleRole::ListItem);
        let row = rows.first().expect("the Work row");
        let at = row.absolute_position();
        let size = row.size();
        let (x, y) = (at.x + 40.0, at.y + size.height / 2.0);
        let w = ui.window();
        let button = slint::platform::PointerEventButton::Left;
        let pos = |dy: f32| slint::LogicalPosition::new(x, y + dy);
        w.dispatch_event(slint::platform::WindowEvent::PointerPressed { position: pos(0.0), button });
        w.dispatch_event(slint::platform::WindowEvent::PointerMoved { position: pos(size.height * 0.8) });
        w.dispatch_event(slint::platform::WindowEvent::PointerMoved { position: pos(size.height * 2.1) });
        w.dispatch_event(slint::platform::WindowEvent::PointerReleased { position: pos(size.height * 2.1), button });
        settle();
        assert_eq!(take(&log), ["move:0:2"], "two rows down, one request");

        // A click without a drag moves nothing.
        w.dispatch_event(slint::platform::WindowEvent::PointerPressed { position: pos(0.0), button });
        w.dispatch_event(slint::platform::WindowEvent::PointerReleased { position: pos(0.0), button });
        settle();
        assert_eq!(take(&log), Vec::<String>::new());

        // A drag past the end stops at the last row.
        w.dispatch_event(slint::platform::WindowEvent::PointerPressed { position: pos(0.0), button });
        w.dispatch_event(slint::platform::WindowEvent::PointerMoved { position: pos(size.height * 9.0) });
        w.dispatch_event(slint::platform::WindowEvent::PointerReleased { position: pos(size.height * 9.0), button });
        settle();
        assert_eq!(take(&log), ["move:0:2"]);
    }

    fn the_list_manager_moves_within_a_board_asks_before_deleting_items_and_closes_with_escape() {
        let ui = ListManager::new().expect("list manager");
        fixture::list_manager(&ui);
        ui.show().expect("show");
        settle();
        let log: Log = Rc::default();
        {
            let log = log.clone();
            ui.on_move_requested(move |i, d| log.borrow_mut().push(format!("move:{i}:{d}")));
        }
        {
            let log = log.clone();
            ui.on_delete_requested(move |i, t| log.borrow_mut().push(format!("delete:{i}:{t}")));
        }
        {
            let log = log.clone();
            ui.on_choices_requested(move |i| log.borrow_mut().push(format!("choices:{i}")));
        }
        ui.on_close_requested(log_hook(&log, "close"));
        ui.on_help_requested(log_hook(&log, "help"));

        // Alt+Down moves the row only where the next list is on the same board.
        chord(ui.window(), &[Key::Alt], &key(Key::DownArrow));
        settle();
        assert_eq!(take(&log), ["move:0:1"]);
        assert_eq!(ui.get_cursor(), 1);
        chord(ui.window(), &[Key::Alt], &key(Key::DownArrow));
        settle();
        assert_eq!(take(&log), Vec::<String>::new(), "the next list is another board's");
        assert_eq!(ui.get_cursor(), 1);

        // A list with no items goes at once; one with items asks first.
        press_key(&ui, Key::Delete);
        assert_eq!(take(&log), ["delete:1:-1"]);
        ui.set_cursor(0);
        press_key(&ui, Key::Delete);
        assert_eq!(take(&log), ["choices:0"]);
        assert_eq!(ui.get_delete_index(), 0);
        assert!(!missing(&ui, "Delete list", AccessibleRole::Button));
        ui.set_delete_index(-1);
        settle();

        press_key(&ui, Key::F1);
        press_key(&ui, Key::Escape);
        assert_eq!(take(&log), ["help", "close"]);
        let rows = all(&ui, "Work \u{b7} Links", AccessibleRole::ListItem);
        assert_eq!(rows[0].accessible_description().as_deref(), Some("12 items"));
    }

    fn the_list_delete_dialog_moves_the_items_to_the_list_picked_in_the_field() {
        let ui = ListManager::new().expect("list manager");
        fixture::list_manager(&ui);
        ui.set_choices(ModelRc::new(VecModel::from(vec![
            "Work \u{b7} Emails".into(),
            "Personal \u{b7} Notes".into(),
            "Personal \u{b7} Links".into(),
        ])));
        ui.set_choice_lists(ModelRc::new(VecModel::from(vec![5, 7, 9])));
        ui.show().expect("show");
        settle();
        let log: Log = Rc::default();
        {
            let log = log.clone();
            ui.on_delete_requested(move |i, t| log.borrow_mut().push(format!("delete:{i}:{t}")));
        }
        press_key(&ui, Key::Delete);
        assert_eq!(ui.get_delete_index(), 0);
        find(&ui, "Move its items to", AccessibleRole::Combobox).invoke_accessible_default_action();
        press_key(&ui, Key::DownArrow);
        press_key(&ui, Key::Return);
        assert_eq!(ui.get_move_target(), 1);
        find(&ui, "Delete list", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), ["delete:0:7"], "the picked list, not the first");
    }

    fn the_only_board_cannot_be_deleted_and_says_why() {
        let ui = BoardManager::new().expect("board manager");
        fixture::board_manager(&ui);
        ui.show().expect("show");
        settle();
        assert_eq!(
            find(&ui, "Delete board Work", AccessibleRole::Button).accessible_enabled(),
            Some(true)
        );
        ui.set_boards(ModelRc::new(VecModel::from(vec![
            ui.get_boards().row_data(0).expect("a row"),
        ])));
        settle();
        // The reason is part of the disabled button's name, so a reader hears it with the button.
        let only = find(
            &ui,
            "Delete board Work: The only board can’t be deleted",
            AccessibleRole::Button,
        );
        assert_eq!(only.accessible_enabled(), Some(false));
    }

    fn the_board_delete_dialog_deletes_the_board_with_its_lists_and_the_home_board_is_refused() {
        let ui = BoardManager::new().expect("board manager");
        fixture::board_manager(&ui);
        ui.show().expect("show");
        settle();
        let log: Log = Rc::default();
        {
            let log = log.clone();
            ui.on_delete_requested(move |i| log.borrow_mut().push(format!("delete:{i}")));
        }
        press_key(&ui, Key::Delete);
        assert_eq!(ui.get_delete_index(), 0);
        assert!(missing(&ui, "Move its lists to", AccessibleRole::Combobox), "no chooser");
        find(&ui, "Delete board", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), ["delete:0"]);

        // The home board (the fixture's second row) has its Delete disabled and the key does nothing.
        let home = find(
            &ui,
            "Delete board Personal: Snipdeck always keeps the default board",
            AccessibleRole::Button,
        );
        assert_eq!(home.accessible_enabled(), Some(false));
        ui.set_cursor(1);
        press_key(&ui, Key::Delete);
        assert_eq!(ui.get_delete_index(), -1);
        assert_eq!(take(&log), Vec::<String>::new());
    }

    fn an_empty_board_is_asked_about_too_and_the_keyboard_stays_on_the_list_after_a_delete() {
        let ui = BoardManager::new().expect("board manager");
        fixture::board_manager(&ui);
        let mut empty = ui.get_boards().row_data(0).expect("a row");
        empty.lists = 0;
        empty.items = 0;
        ui.set_boards(ModelRc::new(VecModel::from(vec![
            empty,
            ui.get_boards().row_data(1).expect("a row"),
        ])));
        ui.show().expect("show");
        settle();
        let log: Log = Rc::default();
        {
            let log = log.clone();
            ui.on_delete_requested(move |i| log.borrow_mut().push(format!("delete:{i}")));
        }
        press_key(&ui, Key::Delete);
        assert_eq!(ui.get_delete_index(), 0, "an empty board asks first, like the others");
        assert_eq!(take(&log), [""; 0], "nothing is deleted before the answer");
        find(&ui, "Delete board", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), ["delete:0"]);
        // The dialog's button is gone: the keys go to the list again, not nowhere.
        press_key(&ui, Key::DownArrow);
        assert_eq!(ui.get_cursor(), 1, "the list has the keyboard");
    }

    fn a_row_says_why_its_board_cannot_be_deleted_for_a_reader_that_skips_the_disabled_button() {
        let ui = BoardManager::new().expect("board manager");
        fixture::board_manager(&ui);
        ui.show().expect("show");
        settle();
        let home = find(&ui, "Personal (default)", AccessibleRole::ListItem);
        let said = home.accessible_description().expect("a description");
        assert!(
            said.contains("Snipdeck always keeps the default board"),
            "{said}"
        );
        let other = find(&ui, "Work", AccessibleRole::ListItem);
        let said = other.accessible_description().expect("a description");
        assert!(!said.contains("keeps the default"), "{said}");
    }

    fn the_start_board_shows_a_checked_home_and_the_others_ask_to_become_it() {
        let ui = BoardManager::new().expect("board manager");
        fixture::board_manager(&ui);
        ui.show().expect("show");
        settle();
        let log: Log = Rc::default();
        {
            let log = log.clone();
            ui.on_start_requested(move |i| log.borrow_mut().push(format!("start:{i}")));
        }
        let start = find(&ui, "Start board: Work", AccessibleRole::Button);
        assert_eq!(start.accessible_checked(), Some(true));
        start.invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), [""; 0], "already the start board");
        let other = find(&ui, "Make Personal the start board", AccessibleRole::Button);
        assert_eq!(other.accessible_checked(), Some(false));
        other.invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), ["start:1"]);
    }

    fn clear_board_is_disabled_for_an_empty_board_and_asks_otherwise() {
        let ui = BoardManager::new().expect("board manager");
        fixture::board_manager(&ui);
        ui.show().expect("show");
        settle();
        let log: Log = Rc::default();
        {
            let log = log.clone();
            ui.on_clear_requested(move |i| log.borrow_mut().push(format!("clear:{i}")));
        }
        let empty = all(&ui, "Clear board A rather long board name that has to be elided somewhere", AccessibleRole::Button);
        let empty = empty.first().expect("the empty board's clear button");
        assert_eq!(empty.accessible_enabled(), Some(false));
        assert_eq!(empty.accessible_description().as_deref(), Some("The board has no items"));
        find(&ui, "Clear board Personal", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), ["clear:1"]);
    }

    fn dragging_a_list_row_stops_at_the_edge_of_its_board() {
        let ui = ListManager::new().expect("list manager");
        fixture::list_manager(&ui);
        ui.show().expect("show");
        settle();
        let log: Log = Rc::default();
        {
            let log = log.clone();
            ui.on_move_requested(move |i, d| log.borrow_mut().push(format!("move:{i}:{d}")));
        }
        let rows = all(&ui, "Work \u{b7} Links", AccessibleRole::ListItem);
        let row = rows.first().expect("the first row");
        let at = row.absolute_position();
        let size = row.size();
        let (x, y) = (at.x + 40.0, at.y + size.height / 2.0);
        let w = ui.window();
        let button = slint::platform::PointerEventButton::Left;
        let pos = |dy: f32| slint::LogicalPosition::new(x, y + dy);
        w.dispatch_event(slint::platform::WindowEvent::PointerPressed { position: pos(0.0), button });
        w.dispatch_event(slint::platform::WindowEvent::PointerMoved { position: pos(size.height * 2.1) });
        w.dispatch_event(slint::platform::WindowEvent::PointerReleased { position: pos(size.height * 2.1), button });
        settle();
        assert_eq!(take(&log), ["move:0:1"], "row 2 is another board's: the drop stops at row 1");
    }

    fn the_cursor_stays_on_a_row_when_the_rows_shrink() {
        let ui = ListManager::new().expect("list manager");
        fixture::list_manager(&ui);
        ui.set_cursor(2);
        ui.set_lists(ModelRc::new(VecModel::from(vec![snipdeck_ui::ListEntry::default()])));
        settle();
        assert_eq!(ui.get_cursor(), 0);
        let ui = BoardManager::new().expect("board manager");
        fixture::board_manager(&ui);
        ui.set_cursor(2);
        ui.set_boards(ModelRc::new(VecModel::from(vec![snipdeck_ui::BoardEntry::default()])));
        settle();
        assert_eq!(ui.get_cursor(), 0);
    }

    // Audit 6 rows 22 and 82: both windows say "You can undo it", so Ctrl+Z and Ctrl+Y work there.
    fn manage_lists_and_tags_undo_and_redo_from_their_own_window() {
        let lists = ListManager::new().expect("list manager");
        fixture::list_manager(&lists);
        let tags = TagManager::new().expect("tag manager");
        fixture::tag_manager(&tags);
        let log: Log = Rc::default();
        lists.on_undo_requested(log_hook(&log, "undo"));
        lists.on_redo_requested(log_hook(&log, "redo"));
        tags.on_undo_requested(log_hook(&log, "undo"));
        tags.on_redo_requested(log_hook(&log, "redo"));
        lists.show().expect("show");
        tags.show().expect("show");
        settle();
        for window in [lists.window(), tags.window()] {
            chord(window, &[Key::Control], "z");
            chord(window, &[Key::Control], "y");
            chord(window, &[Key::Control, Key::Shift], "z");
            settle();
            assert_eq!(take(&log), ["undo", "redo", "redo"]);
        }
    }

    // Audit 6 row 22 (B F12): a row button makes the rows again, so the list takes the keyboard before it goes.
    fn a_row_button_in_manage_lists_leaves_the_keyboard_on_the_list() {
        let lists = ListManager::new().expect("list manager");
        fixture::list_manager(&lists);
        lists.show().expect("show");
        settle();
        for _ in 0..12 {
            press(lists.window(), &key(Key::Tab));
            settle();
            if focused_name(&lists) == "Move list Work \u{b7} Links down" {
                break;
            }
        }
        assert_eq!(focused_name(&lists), "Move list Work \u{b7} Links down");
        press(lists.window(), " ");
        settle();
        // The host answers the move with rows of its own.
        fixture::list_manager(&lists);
        settle();
        assert_eq!(lists.get_cursor(), 1);
        press(lists.window(), &key(Key::DownArrow));
        settle();
        assert_eq!(lists.get_cursor(), 2, "the arrows still reach the list");
    }

    // ---- Tag management ----------------------------------------------------------------------

    fn the_tag_manager_asks_for_the_height_of_its_content_up_to_520() {
        let ui = TagManager::new().expect("tag manager");
        ui.set_tags(ModelRc::default());
        settle();
        let none = ui.get_wanted_height();
        fixture::tag_manager(&ui);
        settle();
        let some = ui.get_wanted_height();
        ui.set_tags(ModelRc::new(VecModel::from(vec![snipdeck_ui::ChoiceEntry::default(); 60])));
        settle();
        let many = ui.get_wanted_height();
        // The minimum comes from the content (UX-35): the intro, two rows and the Close row.
        let min = ui.get_min_window_height();
        assert!(min > 100.0, "a minimum is stated: {min}");
        assert!(none >= min, "never below the minimum: {none} < {min}");
        assert!(some > none && some < 520.0, "a few tags fit: {none} {some}");
        assert!((many - 520.0).abs() < 0.01, "a long list is capped: {many}");
    }

    // Audit 6 row 64: after a rename the keys still work (the field that had them is gone).
    fn a_finished_tag_rename_leaves_the_keyboard_in_the_window() {
        let ui = TagManager::new().expect("tag manager");
        fixture::tag_manager(&ui);
        ui.show().expect("show");
        settle();
        let log: Log = Rc::default();
        ui.on_close_requested(log_hook(&log, "close"));
        find(&ui, "Rename tag meeting", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        type_text(ui.window(), "meetings");
        press(ui.window(), "\n");
        settle();
        // The host accepted it.
        ui.invoke_finish_rename();
        settle();
        press_key(&ui, Key::Escape);
        assert_eq!(take(&log), ["close"]);
    }

    fn tags_rename_with_enter_and_cancel_with_escape() {
        let ui = TagManager::new().expect("tag manager");
        fixture::tag_manager(&ui);
        ui.show().expect("show");
        settle();
        let log: Log = Rc::default();
        {
            let log = log.clone();
            ui.on_rename_requested(move |i, n| log.borrow_mut().push(format!("rename:{i}:{n}")));
        }
        ui.on_close_requested(log_hook(&log, "close"));

        let rows = by_role(&ui, AccessibleRole::ListItem);
        assert!(rows.len() >= 3);
        assert_eq!(rows[0].accessible_label().as_deref(), Some("billing"));
        assert_eq!(rows[0].accessible_description().as_deref(), Some("9 items"));

        find(&ui, "Rename tag meeting", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(ui.get_editing(), 1);
        assert_eq!(ui.get_rename_text(), "meeting");
        // The field is focused with the whole name selected, as in a file manager: typing replaces it.
        type_text(ui.window(), "meetings");
        press(ui.window(), "\n");
        settle();
        assert_eq!(take(&log), ["rename:1:meetings"]);

        // The host refuses: the error shows and the field stays open.
        ui.set_rename_error("A tag named meetings already exists.".into());
        settle();
        assert_eq!(ui.get_editing(), 1);
        assert_eq!(
            find(&ui, "New name for meeting", AccessibleRole::TextInput).accessible_description().as_deref(),
            Some("A tag named meetings already exists.")
        );
        press_key(&ui, Key::Escape);
        assert_eq!(ui.get_editing(), -1, "Esc cancels the rename first");
        assert_eq!(take(&log), Vec::<String>::new());
        press_key(&ui, Key::Escape);
        assert_eq!(take(&log), ["close"]);
    }

    fn deleting_a_tag_asks_first_and_says_how_many_items_lose_it() {
        let ui = TagManager::new().expect("tag manager");
        fixture::tag_manager(&ui);
        ui.show().expect("show");
        settle();
        let log: Log = Rc::default();
        {
            let log = log.clone();
            ui.on_delete_confirmed(move |i| log.borrow_mut().push(format!("delete:{i}")));
        }
        find(&ui, "Delete tag billing", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(ui.get_delete_index(), 0);
        assert_eq!(
            find(&ui, "Delete tag “billing”?", AccessibleRole::Groupbox).accessible_description().as_deref(),
            Some("It is removed from 9 items. The items stay.")
        );
        press_key(&ui, Key::Escape);
        assert_eq!(ui.get_delete_index(), -1);
        assert_eq!(take(&log), Vec::<String>::new());

        find(&ui, "Delete tag sql", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        // The same title and body as the Main window asks for the same tag (UX-18).
        assert_eq!(
            find(&ui, "Delete tag “sql”?", AccessibleRole::Groupbox).accessible_description().as_deref(),
            Some("It is removed from 3 items. The items stay.")
        );
        let buttons = all(&ui, "Delete tag", AccessibleRole::Button);
        buttons.last().expect("confirm").invoke_accessible_default_action();
        assert_eq!(take(&log), ["delete:2"]);
    }

    // MAIN-39: an unused tag says so instead of "removed from 0 items".
    fn deleting_an_unused_tag_does_not_say_zero_items() {
        let ui = TagManager::new().expect("tag manager");
        fixture::tag_manager(&ui);
        ui.show().expect("show");
        settle();
        find(&ui, "Delete tag unused", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(
            find(&ui, "Delete tag “unused”?", AccessibleRole::Groupbox).accessible_description().as_deref(),
            Some("No item uses this tag.")
        );
    }

    fn tag_rows_have_big_enough_targets() {
        let ui = TagManager::new().expect("tag manager");
        fixture::tag_manager(&ui);
        ui.show().expect("show");
        settle();
        let mut checked = 0;
        for role in [AccessibleRole::Button, AccessibleRole::ListItem] {
            for e in by_role(&ui, role) {
                let s = e.size();
                assert!(s.width >= MIN_HIT && s.height >= MIN_HIT, "{:?} {}x{}", e.accessible_label(), s.width, s.height);
                checked += 1;
            }
        }
        assert!(checked >= 8, "{checked}");
    }

    // The New tag form takes its colour and its place with its name, and Add makes all three in one request.
    fn a_new_tag_takes_its_colour_and_its_parent_with_its_name() {
        let ui = TagManager::new().expect("tag manager");
        fixture::tag_manager(&ui);
        ui.set_paths(ModelRc::new(VecModel::from(
            ["billing", "meeting", "sql", "long", "unused"].map(slint::SharedString::from).to_vec(),
        )));
        ui.show().expect("show");
        settle();
        let log: Log = Rc::default();
        {
            let log = log.clone();
            ui.on_create_requested(move |n, a, p| log.borrow_mut().push(format!("create:{n}:{a}:{p}")));
        }
        // Just a name: a top-level tag with no colour, as before.
        ui.invoke_focus_new();
        type_text(ui.window(), "plain");
        press(ui.window(), "\n");
        settle();
        assert_eq!(take(&log), ["create:plain:-1:-1"]);
        ui.invoke_finish_create();
        settle();
        assert_eq!((ui.get_new_colour(), ui.get_new_parent()), (-1, -1));

        // A colour and a place: the form shows both, and the request carries them.
        ui.invoke_focus_new();
        type_text(ui.window(), "ledger");
        find(&ui, "Colour and place…", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(ui.get_options_open());
        find(&ui, "Teal", AccessibleRole::RadioButton).invoke_accessible_default_action();
        settle();
        assert_eq!(ui.get_new_colour(), 1);
        assert!(ui.get_options_open(), "a colour keeps the dialog open for the place");
        assert!(ui.get_options_open(), "the dialog is open");
        find(&ui, "sql", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(!ui.get_options_open());
        assert_eq!(ui.get_new_parent(), 2);
        assert_eq!(ui.get_new_summary(), "Teal, under sql");
        find(&ui, "Add tag", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), ["create:ledger:1:2"]);
        // The form says what Add will make, and is empty again once the host accepted it.
        ui.invoke_finish_create();
        settle();
        assert_eq!((ui.get_new_colour(), ui.get_new_parent()), (-1, -1));
        assert_eq!(ui.get_new_text(), "");

        // Esc closes the dialog and keeps what was chosen; the keyboard goes back to the name field.
        find(&ui, "Colour and place…", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        find(&ui, "Teal", AccessibleRole::RadioButton).invoke_accessible_default_action();
        find(&ui, "sql", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        find(&ui, "Colour and place…", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        press_key(&ui, Key::Escape);
        settle();
        assert!(!ui.get_options_open());
        assert_eq!((ui.get_new_colour(), ui.get_new_parent()), (1, 2));
        assert!(ui.get_new_focused(), "the keyboard is back in the New tag field");
        assert_eq!(take(&log), Vec::<String>::new());

        // The list changing under the chosen parent (an undo, a delete) must not nest under another tag.
        ui.set_paths(ModelRc::new(VecModel::from(
            ["meeting", "sql", "billing", "long", "unused"].map(slint::SharedString::from).to_vec(),
        )));
        settle();
        assert_eq!(ui.get_new_parent(), -1);
        assert_eq!(ui.get_new_colour(), 1, "the colour stays");
    }

    // ---- Settings -------------------------------------------------------------------------------

    fn shortcut_rows_record_clear_and_show_a_conflict() {
        let (ui, log) = settings();
        let names = [
            "Show or hide the Panel",
            "Open the Picker",
            "Quick capture",
            "Paste next",
        ];
        for name in names {
            let _ = find(&ui, name, AccessibleRole::Button);
        }
        let first = find(&ui, names[0], AccessibleRole::Button);
        assert_eq!(first.accessible_value().as_deref(), Some("Ctrl+Alt+V"));
        first.invoke_accessible_default_action();
        chord(ui.window(), &[Key::Control, Key::Alt], "k");
        settle();
        assert_eq!(take(&log), ["hk:0:Ctrl+Alt+K"]);

        // The host cannot register it: the message shows in the row and is spoken.
        let mut hotkeys = fixture::hotkeys();
        hotkeys[0].conflict = "Another program already uses Ctrl+Alt+K.".into();
        ui.set_hotkeys(ModelRc::new(VecModel::from(hotkeys)));
        settle();
        assert_eq!(
            find(&ui, names[0], AccessibleRole::Button).accessible_description().as_deref(),
            Some("Another program already uses Ctrl+Alt+K.")
        );

        find(&ui, "Clear the shortcut for Open the Picker", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["hk-clear:1"]);
        // A shortcut that is not set says so (blind test 1 H13: the value is "Not set", not empty).
        assert_eq!(find(&ui, names[3], AccessibleRole::Button).accessible_value().as_deref(), Some("Not set"));
    }

    fn each_set_shortcut_has_a_test_button_and_a_failed_one_offers_its_alternatives() {
        let (ui, log) = settings();
        // Set shortcuts (three of four in the fixture) show "Test"; the empty one shows no health line.
        find(&ui, "Test Open the Picker", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["hk-test:1"]);
        assert!(missing(&ui, "Test Paste next", AccessibleRole::Button));

        // Waiting for the press: the button becomes Cancel and the line says so.
        let mut hotkeys = fixture::hotkeys();
        hotkeys[1].state = 4;
        // A failed chord: no Test button, the alternatives are one click each and go the recording way.
        hotkeys[2].state = 2;
        hotkeys[2].conflict = "Another program already uses Ctrl+Shift+2.".into();
        hotkeys[2].alternatives = ModelRc::new(VecModel::from(vec!["Ctrl+Shift+G".into(), "Ctrl+Shift+H".into()]));
        ui.set_hotkeys(ModelRc::new(VecModel::from(hotkeys)));
        settle();
        find(&ui, "Cancel the test of Open the Picker", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["hk-test:1"]);
        assert!(missing(&ui, "Test Quick capture", AccessibleRole::Button));
        find(&ui, "Use Ctrl+Shift+H for Quick capture", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["hk:2:Ctrl+Shift+H"]);
    }

    fn the_settings_search_hides_rows_and_sections_and_says_when_nothing_matches() {
        let (ui, _log) = settings();
        let filter = SettingsFilter::get(&ui);
        assert!(!missing(&ui, "Theme", AccessibleRole::Groupbox));
        assert!(!missing(&ui, "Appearance", AccessibleRole::Groupbox));
        assert!(missing(&ui, "No settings match", AccessibleRole::Text));

        filter.set_query("tray".into());
        settle();
        assert!(!missing(&ui, "Keep running in the tray when the window closes", AccessibleRole::Groupbox));
        assert!(!missing(&ui, "Privacy", AccessibleRole::Groupbox) || !missing(&ui, "Opening the Panel", AccessibleRole::Groupbox));
        assert!(missing(&ui, "Theme", AccessibleRole::Groupbox), "a row that does not match hides");
        assert!(missing(&ui, "Appearance", AccessibleRole::Groupbox), "a section with no match hides its header");
        assert!(missing(&ui, "Shortcuts", AccessibleRole::Groupbox));

        filter.set_query("zzzz".into());
        settle();
        assert!(!missing(&ui, "No settings match", AccessibleRole::Text));

        filter.set_query(String::new().into());
        settle();
        assert!(!missing(&ui, "Theme", AccessibleRole::Groupbox));
    }

    fn every_settings_row_is_found_by_its_own_title() {
        let (ui, _log) = settings();
        // The Windows Hello row shows only where Hello is offered: show it so it is searched too.
        ui.set_hello_offered(true);
        settle();
        let sections = [
            "Shortcuts", "Appearance", "Panel layout", "Opening the Panel", "Privacy", "Programs", "Typing",
            "Backups and your data", "Support",
        ];
        let titles: Vec<String> = by_role(&ui, AccessibleRole::Groupbox)
            .iter()
            .filter_map(|e| e.accessible_label().map(|l| l.to_string()))
            .filter(|t| !sections.contains(&t.as_str()))
            .collect();
        assert!(titles.len() > 30, "{titles:?}");
        assert!(titles.iter().any(|t| t == "Unlock with Windows Hello"), "{titles:?}");
        let filter = SettingsFilter::get(&ui);
        let mut hidden = Vec::new();
        for title in titles {
            filter.set_query(title.as_str().into());
            settle();
            if missing(&ui, &title, AccessibleRole::Groupbox) {
                hidden.push(title);
            }
        }
        assert!(
            hidden.is_empty(),
            "the search hides {hidden:?} (a section's search text is out of step with its rows)"
        );
    }

    fn searching_hello_without_the_row_lands_on_the_master_password_hint() {
        // Hello is not offered (no password or no Hello): the search still shows the Privacy
        // section, with its Master password row, which says what Hello needs.
        let (ui, _log) = settings();
        ui.set_hello_offered(false);
        settle();
        SettingsFilter::get(&ui).set_query("Hello".into());
        settle();
        assert!(missing(&ui, "Unlock with Windows Hello", AccessibleRole::Groupbox));
        assert!(!missing(&ui, "Master password", AccessibleRole::Groupbox));
        assert!(!missing(&ui, "Privacy", AccessibleRole::Groupbox));
    }

    fn every_settings_section_is_found_by_its_own_title_and_a_few_plain_words() {
        let (ui, _log) = settings();
        ui.set_hello_offered(true);
        settle();
        let filter = SettingsFilter::get(&ui);
        for (query, section) in [
            ("Shortcuts", "Shortcuts"), ("Appearance", "Appearance"), ("Panel layout", "Panel layout"),
            ("Opening the Panel", "Opening the Panel"), ("Privacy", "Privacy"), ("Programs", "Programs"),
            ("Typing", "Typing"), ("Backups and your data", "Backups and your data"), ("Support", "Support"),
            ("trigger", "Typing"), ("triggers", "Typing"), ("text expansion", "Typing"), ("autocomplete", "Typing"),
            ("fingerprint", "Privacy"), ("PIN", "Privacy"), ("face", "Privacy"),
            ("never paste", "Programs"), ("donate", "Support"), ("coffee", "Support"),
        ] {
            filter.set_query(query.into());
            settle();
            assert!(!missing(&ui, section, AccessibleRole::Groupbox), "\"{query}\" does not find {section}");
        }
    }

    fn escape_ends_a_recording_first_and_then_closes_the_page() {
        let (ui, log) = settings();
        find(&ui, "Open the Picker", AccessibleRole::Button).invoke_accessible_default_action();
        press_key(&ui, Key::Escape);
        assert_eq!(take(&log), [""; 0], "Esc only cancelled the recording");
        press_key(&ui, Key::Escape);
        assert_eq!(take(&log), ["close"]);
    }

    fn theme_language_and_switches_report_their_new_value() {
        let (ui, log) = settings();
        assert_eq!(find(&ui, "Windows", AccessibleRole::RadioButton).accessible_checked(), Some(true));
        find(&ui, "Dark", AccessibleRole::RadioButton).invoke_accessible_default_action();
        assert_eq!(take(&log), ["theme:2"]);
        // The page shows what the host says, not what was clicked.
        assert_eq!(find(&ui, "Dark", AccessibleRole::RadioButton).accessible_checked(), Some(false));
        ui.set_theme_index(2);
        settle();
        assert_eq!(find(&ui, "Dark", AccessibleRole::RadioButton).accessible_checked(), Some(true));

        let combo = find(&ui, "Language", AccessibleRole::Combobox);
        assert_eq!(combo.accessible_value().as_deref(), Some("English"));
        combo.invoke_accessible_default_action();
        settle();
        find(&ui, "Deutsch", AccessibleRole::ListItem).invoke_accessible_default_action();
        assert_eq!(take(&log), ["lang:2"]);

        let autostart = find(&ui, "Start with Windows", AccessibleRole::Switch);
        assert_eq!(autostart.accessible_checked(), Some(true));
        autostart.invoke_accessible_default_action();
        assert_eq!(take(&log), ["autostart:false"]);
        assert!(!ui.get_autostart());
        let tray = find(&ui, "Keep running in the tray when the window closes", AccessibleRole::Switch);
        tray.invoke_accessible_default_action();
        assert_eq!(take(&log), ["tray:false"]);
        let taskbar = find(&ui, "Show the Panel in the taskbar and Alt+Tab", AccessibleRole::Switch);
        assert_eq!(taskbar.accessible_checked(), Some(false), "off by default");
        taskbar.invoke_accessible_default_action();
        assert_eq!(take(&log), ["taskbar:true"]);
        let blur = find(&ui, "Hide the Panel when I click away", AccessibleRole::Switch);
        assert_eq!(blur.accessible_checked(), Some(true), "on by default");
        blur.invoke_accessible_default_action();
        assert_eq!(take(&log), ["blur:false"]);
        // The host can put a value back (autostart could not be registered).
        ui.set_autostart(true);
        settle();
        assert_eq!(autostart.accessible_checked(), Some(true));
    }

    fn the_panel_width_steps_by_ten_inside_its_limits() {
        let (ui, log) = settings();
        let spin = find(&ui, "Panel width", AccessibleRole::Spinbox);
        assert_eq!(spin.accessible_value().as_deref(), Some("320"));
        assert_eq!(spin.accessible_value_minimum(), Some(284.0));
        assert_eq!(spin.accessible_value_maximum(), Some(480.0));
        assert_eq!(spin.accessible_value_step(), Some(10.0));
        spin.invoke_accessible_increment_action();
        spin.invoke_accessible_decrement_action();
        assert_eq!(take(&log), ["width:330", "width:310"]);

        find(&ui, "Make the Panel wider", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["width:330"]);

        ui.set_panel_width(480);
        settle();
        spin.invoke_accessible_increment_action();
        assert_eq!(take(&log), [""; 0], "no step past the maximum");
        assert_eq!(find(&ui, "Make the Panel wider", AccessibleRole::Button).accessible_enabled(), Some(false));
        ui.set_panel_width(284);
        settle();
        assert_eq!(find(&ui, "Make the Panel narrower", AccessibleRole::Button).accessible_enabled(), Some(false));
    }

    fn the_dock_delays_are_enabled_only_when_they_are_read() {
        let (ui, _log) = settings();
        // Off, Hover, Click, Hover and click: the hover wait is read on hover, the leave wait whenever the tab opens.
        for (trigger, hover, leave) in [(0, false, false), (1, true, true), (2, false, true), (3, true, true)] {
            ui.set_dock_trigger_index(trigger);
            settle();
            assert_eq!(
                find(&ui, "Hover delay", AccessibleRole::Spinbox).accessible_enabled(),
                Some(hover),
                "hover delay, trigger {trigger}"
            );
            assert_eq!(
                find(&ui, "Leave delay", AccessibleRole::Spinbox).accessible_enabled(),
                Some(leave),
                "leave delay, trigger {trigger}"
            );
            // A disabled delay says why, to the eye (the row's help) and to a screen reader.
            for (row, on) in [("Hover delay", hover), ("Leave delay", leave)] {
                let said = find(&ui, row, AccessibleRole::Groupbox).accessible_description().unwrap_or_default();
                assert_eq!(said.starts_with("Used only when"), !on, "{row}, trigger {trigger}: {said}");
            }
        }
    }

    // Recent can be kept for one day; the row then says "1 day", not "1 days".
    fn the_recent_row_words_one_day_as_one() {
        let (ui, _log) = settings();
        for (days, said) in [(1, "200 copies or 1 day,"), (7, "200 copies or 7 days,")] {
            ui.set_recent_max_days(days);
            settle();
            let row = find(&ui, "Keep what you copy in Recent", AccessibleRole::Groupbox);
            let text = row.accessible_description().unwrap_or_default();
            assert!(text.contains(said), "{days}: {text}");
            // The stepper under it reads the same way: its unit follows the number.
            assert_eq!(ui.get_recent_days_unit(), if days == 1 { "day" } else { "days" });
        }
    }

    fn backups_to_keep_steps_by_one_between_one_and_sixty() {
        let (ui, log) = settings();
        let spin = find(&ui, "Daily backups to keep", AccessibleRole::Spinbox);
        assert_eq!(spin.accessible_value().as_deref(), Some("7"));
        assert_eq!(spin.accessible_value_minimum(), Some(1.0));
        assert_eq!(spin.accessible_value_maximum(), Some(60.0));
        spin.invoke_accessible_increment_action();
        assert_eq!(take(&log), ["keep:8"]);
        ui.set_backups_keep(1);
        settle();
        spin.invoke_accessible_decrement_action();
        assert_eq!(take(&log), [""; 0], "no step below one");
        // The sentence above says the number in force.
        ui.set_backups_keep(12);
        settle();
        let section = find(&ui, "Backups and your data", AccessibleRole::Groupbox);
        let help = section.accessible_description().unwrap_or_default();
        assert!(help.contains(
            "Snipdeck saves a copy of your library once a day and keeps the newest 12, plus the last copy of each of the past four weeks and six months. A backup holds every board, list, item and tag; the Trash is not in it. Restoring adds back what is missing and never removes anything."), "{help}");
    }

    fn typing_99_for_the_backups_to_keep_makes_sixty_not_nine() {
        let (ui, log) = settings();
        find(&ui, "Keep more backups", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["keep:8"]);
        for digit in ["9", "9"] {
            press(ui.window(), digit);
            settle();
        }
        // Lowering the number deletes backups, so nothing is applied until it is finished.
        assert_eq!(take(&log), [""; 0], "a number still being typed is not applied");
        let spin = find(&ui, "Daily backups to keep", AccessibleRole::Spinbox);
        assert_eq!(spin.accessible_description().as_deref(), Some("Highest: 60"));
        press(ui.window(), "\n");
        settle();
        assert_eq!(take(&log), ["keep:60"]);
    }

    fn a_typed_number_of_backups_to_keep_is_applied_once_when_it_is_finished() {
        let (ui, log) = settings();
        let typed = |text: &str| {
            press(ui.window(), text);
            settle();
        };
        let spin = || find(&ui, "Daily backups to keep", AccessibleRole::Spinbox);
        // Clicking a step button leaves the number focused.
        find(&ui, "Keep more backups", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["keep:8"]);

        typed("1");
        assert_eq!(take(&log), [""; 0], "the first digit of 10 is not the number");
        assert_eq!(spin().accessible_value().as_deref(), Some("1"), "what is typed shows");
        typed("0");
        assert_eq!(take(&log), [""; 0]);
        assert_eq!(spin().accessible_value().as_deref(), Some("10"));
        typed("\n");
        assert_eq!(take(&log), ["keep:10"]);
        ui.set_backups_keep(10);
        settle();

        // Esc drops what was typed, and does not close Settings.
        typed("3");
        press_key(&ui, Key::Escape);
        assert_eq!(take(&log), [""; 0], "nothing applied, nothing closed");
        assert_eq!(spin().accessible_value().as_deref(), Some("10"));

        // Backspace takes a digit back.
        typed("2");
        typed("5");
        press_key(&ui, Key::Backspace);
        assert_eq!(spin().accessible_value().as_deref(), Some("2"));
        typed("0");

        // Another window coming to the front is not the end of the number.
        ui.window()
            .dispatch_event(WindowEvent::WindowActiveChanged(false));
        settle();
        ui.window()
            .dispatch_event(WindowEvent::WindowActiveChanged(true));
        settle();
        assert_eq!(take(&log), [""; 0], "switching windows applies nothing");

        // Leaving the field is.
        press_key(&ui, Key::Tab);
        assert_eq!(take(&log), ["keep:20"]);
    }

    fn a_step_after_typed_digits_counts_from_the_number_on_show() {
        let (ui, log) = settings();
        find(&ui, "Keep more backups", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["keep:8"]);
        for (digits, step, said) in [
            (["1", "0"], Key::UpArrow, "keep:11"),
            (["2", "0"], Key::DownArrow, "keep:19"),
        ] {
            for digit in digits {
                press(ui.window(), digit);
                settle();
            }
            press_key(&ui, step);
            assert_eq!(take(&log), [said]);
        }
        for digit in ["3", "0"] {
            press(ui.window(), digit);
            settle();
        }
        find(&ui, "Keep more backups", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["keep:31"]);
        press_key(&ui, Key::Tab);
        assert_eq!(take(&log), [""; 0], "the typed number was used up by the step");
    }

    fn a_number_of_backups_under_the_minimum_is_refused_not_raised_to_it() {
        let (ui, log) = settings();
        let spin = || find(&ui, "Daily backups to keep", AccessibleRole::Spinbox);
        find(&ui, "Keep more backups", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["keep:8"]);
        ui.set_backups_keep(8);
        settle();
        press(ui.window(), "0");
        press_key(&ui, Key::Return);
        assert_eq!(take(&log), [""; 0], "0 is not 1: 1 would delete every daily copy but one");
        assert_eq!(spin().accessible_value().as_deref(), Some("8"));
        assert_eq!(spin().accessible_description().as_deref(), Some("Lowest: 1"));
        // A step from a number that is not one counts from the number in force.
        press(ui.window(), "0");
        press_key(&ui, Key::UpArrow);
        assert_eq!(take(&log), ["keep:9"]);
        // A screen reader setting the number itself is held to the same rule.
        spin().set_accessible_value("0");
        settle();
        assert_eq!(take(&log), [""; 0]);
        assert_eq!(spin().accessible_description().as_deref(), Some("Lowest: 1"));
        spin().set_accessible_value("12");
        settle();
        assert_eq!(take(&log), ["keep:12"]);
    }

    fn a_click_elsewhere_finishes_a_typed_number_of_backups() {
        let (ui, log) = settings();
        find(&ui, "Keep more backups", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["keep:8"]);
        press(ui.window(), "1");
        press(ui.window(), "2");
        settle();
        click(&find(&ui, "Search settings", AccessibleRole::TextInput));
        assert_eq!(take(&log), ["keep:12"]);
    }

    fn the_trash_days_and_the_recent_limits_wait_for_the_whole_number_too() {
        let (ui, log) = settings();
        for (more, digits, said) in [
            ("Keep deleted items for more days", "45", "trash:45"),
            ("Keep more copies", "150", "copies:150"),
            ("Keep copies for more days", "14", "days:14"),
        ] {
            find(&ui, more, AccessibleRole::Button).invoke_accessible_default_action();
            take(&log);
            for digit in digits.chars() {
                press(ui.window(), &digit.to_string());
                settle();
            }
            assert_eq!(take(&log), [""; 0], "{said}: nothing before the number is finished");
            press_key(&ui, Key::Return);
            assert_eq!(take(&log), [said]);
        }
    }

    fn digits_still_waiting_are_dropped_when_the_number_is_changed_from_outside_or_reset() {
        let (ui, log) = settings();
        let spin = || find(&ui, "Days a copy stays in Recent", AccessibleRole::Spinbox);
        let elsewhere = || click(&find(&ui, "Search settings", AccessibleRole::TextInput));
        // A reset of the section, then its Undo: the value changes under the field. And a reset of a
        // value that is already the default, which changes nothing.
        for (before, after, reset) in [(30, 7, true), (7, 30, false), (7, 7, true)] {
            ui.set_recent_max_days(before);
            settle();
            click(&spin());
            press(ui.window(), "1");
            settle();
            assert_eq!(spin().accessible_value().as_deref(), Some("1"));
            if reset {
                click(&find(&ui, "Reset Privacy", AccessibleRole::Button));
                assert_eq!(take(&log), [""; 0], "the digits still wait");
            }
            ui.set_recent_max_days(after);
            settle();
            assert_eq!(spin().accessible_value(), Some(after.to_string().into()));
            elsewhere();
            assert_eq!(take(&log), [""; 0], "{before} to {after}: the 1 is gone");
        }
    }

    fn back_up_now_takes_the_number_still_being_typed_first() {
        let (ui, log) = settings();
        find(&ui, "Keep more backups", AccessibleRole::Button).invoke_accessible_default_action();
        take(&log);
        press(ui.window(), "1");
        press(ui.window(), "2");
        settle();
        click(&find(&ui, "Back up now", AccessibleRole::Button));
        assert_eq!(take(&log), ["keep:12", "backup"]);
        // The palette's command is the same button.
        find(&ui, "Keep more backups", AccessibleRole::Button).invoke_accessible_default_action();
        take(&log);
        press(ui.window(), "9");
        settle();
        ui.invoke_run_action(2);
        settle();
        assert_eq!(take(&log), ["keep:9", "backup"]);
    }

    fn a_refused_number_stays_explained_after_the_field_is_left() {
        let (ui, log) = settings();
        let spin = || find(&ui, "Daily backups to keep", AccessibleRole::Spinbox);
        let more = || {
            find(&ui, "Keep more backups", AccessibleRole::Button)
                .invoke_accessible_default_action();
            settle();
        };
        more();
        take(&log);
        press(ui.window(), "0");
        settle();
        click(&find(&ui, "Search settings", AccessibleRole::TextInput));
        assert_eq!(take(&log), [""; 0]);
        assert_eq!(spin().accessible_description().as_deref(), Some("Lowest: 1"));
        // The next step is an edit: the number is on show again.
        more();
        assert_eq!(spin().accessible_description().as_deref(), Some("From 1 to 60"));
        // So is coming back to the field.
        press(ui.window(), "0");
        settle();
        click(&find(&ui, "Search settings", AccessibleRole::TextInput));
        assert_eq!(spin().accessible_description().as_deref(), Some("Lowest: 1"));
        click(&spin());
        assert_eq!(spin().accessible_description().as_deref(), Some("From 1 to 60"));
    }

    fn home_and_page_keys_do_not_change_the_daily_backups_to_keep() {
        let (ui, log) = settings();
        ui.set_backups_keep(30);
        settle();
        // Clicking a step button leaves the number focused.
        find(&ui, "Keep more backups", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["keep:31"]);
        for key in [Key::Home, Key::PageDown, Key::End, Key::PageUp] {
            press_key(&ui, key);
            assert_eq!(take(&log), [""; 0], "this key leaves the number alone");
        }
        press_key(&ui, Key::DownArrow);
        assert_eq!(take(&log), ["keep:29"], "the arrow keys still step by one from the value the host holds");
    }

    fn a_number_setting_takes_typed_digits_and_arrow_keys_once_it_has_focus() {
        let (ui, log) = settings();
        let typed = |text: &str| {
            press(ui.window(), text);
            settle();
        };
        // Clicking a step button leaves the number focused.
        find(&ui, "Make the Panel wider", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["width:330"]);
        // 3, 5 are under the 284 minimum and wait; the third digit makes 350.
        typed("3");
        typed("5");
        assert_eq!(take(&log), [""; 0], "a number below the minimum is not applied yet");
        typed("0");
        assert_eq!(take(&log), ["width:350"]);
        // Past the maximum the number becomes the maximum (not the last digit), and the field says so.
        typed("9");
        assert_eq!(take(&log), ["width:480"], "3509 is more than the panel can be: it is 480");
        let spin = find(&ui, "Panel width", AccessibleRole::Spinbox);
        assert_eq!(spin.accessible_description().as_deref(), Some("Highest: 480"), "the field says why 3509 became 480");
        typed("\n");
        assert_eq!(take(&log), ["width:480"], "Enter keeps the limit");
        press_key(&ui, Key::UpArrow);
        assert_eq!(take(&log), ["width:330"], "Up steps by ten");
    }

    fn each_program_has_a_paste_key_that_can_be_changed_added_and_removed() {
        let (ui, log) = settings();
        let _ = find(&ui, "keepass.exe: Never paste", AccessibleRole::ListItem);
        let _ = find(&ui, "windowsterminal.exe: Ctrl+Shift+V", AccessibleRole::ListItem);

        let combo = find(&ui, "Paste key for windowsterminal.exe", AccessibleRole::Combobox);
        assert_eq!(combo.accessible_value().as_deref(), Some("Ctrl+Shift+V"));
        combo.invoke_accessible_default_action();
        settle();
        find(&ui, "Shift+Insert", AccessibleRole::ListItem).invoke_accessible_default_action();
        assert_eq!(take(&log), ["paste:2:2"]);

        find(&ui, "Remove 1password.exe from the list", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["app-:1"]);

        let field = find(&ui, "Program to add", AccessibleRole::TextInput);
        click(&field);
        type_text(ui.window(), "notepad.exe");
        press(ui.window(), "\n");
        settle();
        assert_eq!(take(&log), ["app+:notepad.exe"]);
        assert_eq!(field.accessible_value().as_deref(), Some(""));

        // Two lists have an Add button: the Recent one comes first on the page, the Programs table after it.
        let adds = all(&ui, "Add", AccessibleRole::Button);
        assert_eq!(adds.len(), 2, "one per program list");
        type_text(ui.window(), "calc.exe");
        adds[1].invoke_accessible_default_action();
        assert_eq!(take(&log), ["app+:calc.exe"]);
        // An empty field adds nothing.
        adds[1].invoke_accessible_default_action();
        assert_eq!(take(&log), Vec::<String>::new());
    }

    fn the_text_size_row_reports_the_choice_and_shows_what_the_host_says() {
        let (ui, log) = settings();
        let combo = find(&ui, "Text size", AccessibleRole::Combobox);
        assert_eq!(combo.accessible_value().as_deref(), Some("Windows"));
        combo.invoke_accessible_default_action();
        settle();
        find(&ui, "150 %", AccessibleRole::ListItem).invoke_accessible_default_action();
        assert_eq!(take(&log), ["size:3"]);
        ui.set_text_size_index(3);
        settle();
        assert_eq!(
            find(&ui, "Text size", AccessibleRole::Combobox).accessible_value().as_deref(),
            Some("150 %")
        );
    }

    fn the_backups_section_says_when_the_last_backup_was_made() {
        let (ui, _log) = settings();
        let _ = find(&ui, "Last backup: 2026-10-18", AccessibleRole::Text);
        ui.set_last_backup("".into());
        settle();
        let _ = find(&ui, "No backup yet", AccessibleRole::Text);
    }

    fn help_is_one_button_or_f1_away() {
        let (ui, log) = settings();
        find(&ui, "Open the user guide (F1)", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["help"]);
        // A key goes to the control that has the focus: Tab puts it on the first one.
        press(ui.window(), &key(Key::Tab));
        press(ui.window(), &key(Key::F1));
        settle();
        assert_eq!(take(&log), ["help"]);
    }

    fn a_setting_keeps_its_help_behind_a_question_mark_button_that_opens_a_popup() {
        let (ui, log) = settings();
        take(&log);
        let help = find(&ui, "Help: Start with Windows", AccessibleRole::Button);
        assert_eq!(tips(&ui), 0, "nothing on screen until asked");
        help.invoke_accessible_default_action();
        settle();
        assert_eq!(tips(&ui), 1, "a click opens the popup at once");
        press_key(&ui, Key::Escape);
        assert_eq!(tips(&ui), 0, "Esc closes the popup first");
        assert_eq!(take(&log), Vec::<String>::new(), "and does nothing else on that press");
        // The long text is no longer a visible line of the row, but it is still the row's accessible description.
        assert!(
            !ElementQuery::from_root(&ui).match_accessible_role(AccessibleRole::Text).find_all().iter().any(|e| {
                e.accessible_label().is_some_and(|l| l.contains("waits in the tray"))
            }),
            "the explanation is behind the button"
        );
    }

    fn escape_in_settings_closes_a_tooltip_first_and_an_open_list_holds_tooltips_off() {
        let (ui, log) = settings();
        ui.set_no_history_apps(slint::ModelRc::new(slint::VecModel::from(vec![slint::SharedString::from("keepass.exe")])));
        settle();
        // A click on empty space gives the page the keyboard (nothing has it when the page opens in a test).
        let blank = slint::LogicalPosition::new(4.0, 5990.0);
        for event in [
            slint::platform::WindowEvent::PointerPressed { position: blank, button: slint::platform::PointerEventButton::Left },
            slint::platform::WindowEvent::PointerReleased { position: blank, button: slint::platform::PointerEventButton::Left },
        ] {
            ui.window().dispatch_event(event);
        }
        settle();
        let remove = find(&ui, "Remove keepass.exe from the list", AccessibleRole::Button);
        hover_rest(&ui, &remove);
        assert_eq!(tips(&ui), 1, "the button names itself");
        press_key(&ui, Key::Escape);
        assert_eq!(tips(&ui), 0, "Esc closes the tooltip");
        assert_eq!(take(&log), Vec::<String>::new(), "and does nothing else on that press");
        press_key(&ui, Key::Escape);
        assert_eq!(take(&log), ["close"], "the next Esc closes the page");

        // An open drop-down list: no tooltip over it, and Esc closes the list (not the page).
        let combo = find(&ui, "Language", AccessibleRole::Combobox);
        combo.invoke_accessible_default_action();
        settle();
        let _ = find(&ui, "Deutsch", AccessibleRole::ListItem);
        ui.window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position: slint::LogicalPosition::new(1.0, 1.0) });
        hover_rest(&ui, &remove);
        assert_eq!(tips(&ui), 0, "an open list holds tooltips off");
        press_key(&ui, Key::Escape);
        assert!(missing(&ui, "Deutsch", AccessibleRole::ListItem), "Esc closes the list");
        assert_eq!(take(&log), Vec::<String>::new());
    }

    fn a_tooltip_held_off_by_an_open_list_shows_once_the_list_closes() {
        let (ui, log) = settings();
        ui.set_no_history_apps(slint::ModelRc::new(slint::VecModel::from(vec![slint::SharedString::from("keepass.exe")])));
        settle();
        let combo = find(&ui, "Language", AccessibleRole::Combobox);
        combo.invoke_accessible_default_action();
        settle();
        let remove = find(&ui, "Remove keepass.exe from the list", AccessibleRole::Button);
        hover_rest(&ui, &remove);
        assert_eq!(tips(&ui), 0, "held off while the list is open");
        // The list closes with a choice; the pointer has not moved.
        find(&ui, "Deutsch", AccessibleRole::ListItem).invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), ["lang:2"]);
        assert!(missing(&ui, "Deutsch", AccessibleRole::ListItem));
        let moved = find(&ui, "Remove keepass.exe from the list", AccessibleRole::Button).absolute_position();
        assert_eq!(moved, remove.absolute_position(), "the button is still under the pointer");
        // The hold lapses on the layer's next two 500ms checks, then the tip waits its own 500ms rest.
        for _ in 0..16 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
            settle();
        }
        // An open popup takes the pointer, so the page under it hears no movement until the list is gone: the
        // first nudge afterwards puts the pointer back on the button and the tip waits its rest again.
        ui.window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position: slint::LogicalPosition::new(remove.absolute_position().x + 2.0, remove.absolute_position().y + 2.0) });
        for _ in 0..16 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
            settle();
        }
        assert_eq!(tips(&ui), 1, "the resting pointer's tip shows once the hold lapses");
    }

    fn programs_left_out_of_recent_can_be_added_and_removed_with_labelled_buttons() {
        let (ui, log) = settings();
        ui.set_no_history_apps(slint::ModelRc::new(slint::VecModel::from(vec![
            "keepass.exe".into(),
            "bitwarden.exe".into(),
        ])));
        settle();
        let _ = find(&ui, "keepass.exe", AccessibleRole::ListItem);
        let remove = find(&ui, "Remove bitwarden.exe from the list", AccessibleRole::Button);
        assert!(remove.size().width >= 24.0 && remove.size().height >= 24.0, "target size");
        remove.invoke_accessible_default_action();
        assert_eq!(take(&log), ["hist-:1"]);

        let field = find(&ui, "Program to leave out of Recent", AccessibleRole::TextInput);
        click(&field);
        type_text(ui.window(), "putty.exe");
        press(ui.window(), "\n");
        settle();
        assert_eq!(take(&log), ["hist+:putty.exe"]);
        assert_eq!(field.accessible_value().as_deref(), Some(""));
        // An empty field adds nothing, and the refusal the host writes is spoken.
        all(&ui, "Add", AccessibleRole::Button)[0].invoke_accessible_default_action();
        assert_eq!(take(&log), Vec::<String>::new());
        ui.set_no_history_error("putty.exe is already in the list.".into());
        settle();
        let _ = find(&ui, "putty.exe is already in the list.", AccessibleRole::Text);
    }

    // recent 10: a Recent row ignores the Panel click setting (a click uses the copy, a double click saves it), and the
    // setting says so rather than leaving the user to find out.
    fn the_click_setting_says_how_a_recent_row_answers() {
        let (ui, _log) = settings();
        let row = find(&ui, "Clicking an item", AccessibleRole::Groupbox);
        let text = row.accessible_description().unwrap_or_default();
        assert!(
            text.contains("In Recent, a click uses the copy and a double click saves it as an item."),
            "{text}"
        );
    }

    // recent 11: each kind of backup is one whole translated sentence, not an adjective dropped into one.
    fn a_backup_row_names_its_kind_in_one_translated_sentence() {
        struct English;
        impl Drop for English {
            fn drop(&mut self) {
                let _ = slint::select_bundled_translation("");
            }
        }
        let (ui, _log) = settings();
        let row = |kind: i32| BackupRow {
            date: "2026-10-18".into(),
            size: "34 KB".into(),
            kind,
        };
        ui.set_backups(ModelRc::new(VecModel::from((0..5).map(row).collect::<Vec<_>>())));
        settle();
        for label in [
            "Backup of 2026-10-18, 34 KB",
            "Daily backup of 2026-10-18, 34 KB",
            "Weekly backup of 2026-10-18, 34 KB",
            "Monthly backup of 2026-10-18, 34 KB",
            "Manual backup of 2026-10-18, 34 KB",
        ] {
            let _ = find(&ui, label, AccessibleRole::ListItem);
        }
        let _english = English;
        slint::select_bundled_translation("de").expect("de is bundled");
        settle();
        for label in [
            "Sicherung vom 2026-10-18, 34 KB",
            "Tägliche Sicherung vom 2026-10-18, 34 KB",
            "Wöchentliche Sicherung vom 2026-10-18, 34 KB",
            "Monatliche Sicherung vom 2026-10-18, 34 KB",
            "Manuelle Sicherung vom 2026-10-18, 34 KB",
        ] {
            let _ = find(&ui, label, AccessibleRole::ListItem);
        }
    }

    // Blind 4, M10: a person who landed in a language they cannot read types the English word and still finds the row.
    fn the_language_row_is_found_by_its_english_name_in_another_language() {
        struct English;
        impl Drop for English {
            fn drop(&mut self) {
                let _ = slint::select_bundled_translation("");
            }
        }
        let (ui, _log) = settings();
        let _english = English;
        slint::select_bundled_translation("de").expect("de is bundled");
        settle();
        let filter = SettingsFilter::get(&ui);
        filter.set_query("zzzz".into());
        settle();
        assert!(missing(&ui, "Sprache", AccessibleRole::Combobox), "a query that matches nothing hides the row");
        filter.set_query("language".into());
        settle();
        let _ = find(&ui, "Sprache", AccessibleRole::Combobox);
        filter.set_query(String::new().into());
    }

    fn a_backup_row_deletes_on_the_second_press_and_the_first_only_asks() {
        let (ui, log) = settings();
        take(&log);
        find(&ui, "Delete the backup of 2026-10-17", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), Vec::<String>::new(), "one press only asks");
        // The same button now says what the next press does.
        find(&ui, "Press again to delete the backup of 2026-10-17 for good", AccessibleRole::Button)
            .invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), ["delete-backup:1"]);
        assert!(!missing(&ui, "Delete the backup of 2026-10-17", AccessibleRole::Button), "asking again from the start");
    }

    fn an_armed_backup_delete_can_be_cancelled_by_its_button_by_esc_and_by_other_actions() {
        let (ui, log) = settings();
        take(&log);
        let armed = |ui: &SettingsPage| !missing(ui, "Press again to delete the backup of 2026-10-17 for good", AccessibleRole::Button);
        let arm = |ui: &SettingsPage| {
            find(ui, "Delete the backup of 2026-10-17", AccessibleRole::Button).invoke_accessible_default_action();
            settle();
            assert!(armed(ui), "the first press arms the row");
        };
        // Nothing to cancel until a row is armed.
        assert!(missing(&ui, "Cancel deleting the backup of 2026-10-17", AccessibleRole::Button));
        // Its own Cancel button.
        arm(&ui);
        find(&ui, "Cancel deleting the backup of 2026-10-17", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(!armed(&ui));
        let _ = find(&ui, "Delete the backup of 2026-10-17", AccessibleRole::Button);
        assert!(missing(&ui, "Cancel deleting the backup of 2026-10-17", AccessibleRole::Button), "the Cancel goes with the arming");
        // Esc.
        arm(&ui);
        press_key(&ui, Key::Escape);
        settle();
        assert!(!armed(&ui));
        // Another row's Restore.
        arm(&ui);
        find(&ui, "Restore the backup of 2026-10-18", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(!armed(&ui));
        // Another row's Delete moves the arming there.
        arm(&ui);
        find(&ui, "Delete the newest backup, 2026-10-18", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(!armed(&ui));
        let _ = find(&ui, "Press again to delete the newest backup, 2026-10-18, for good", AccessibleRole::Button);
        // Leaving the page (the host calls reset-asks on close).
        ui.invoke_reset_asks();
        settle();
        assert!(missing(&ui, "Press again to delete the newest backup, 2026-10-18, for good", AccessibleRole::Button));
        assert!(!log.borrow().iter().any(|l| l.starts_with("delete-backup")), "nothing was deleted: {:?}", log.borrow());
    }

    fn deleting_the_newest_backup_says_it_is_the_newest() {
        let (ui, log) = settings();
        take(&log);
        find(&ui, "Delete the newest backup, 2026-10-18", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), Vec::<String>::new(), "one press only asks");
        find(&ui, "Press again to delete the newest backup, 2026-10-18, for good", AccessibleRole::Button)
            .invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), ["delete-backup:0"]);
    }

    fn a_first_row_from_another_library_is_not_called_the_newest() {
        let (ui, _log) = settings();
        ui.set_backups(ModelRc::new(VecModel::from(vec![BackupRow {
            date: "2026-10-18".into(),
            size: "34 KB".into(),
            kind: 5,
        }])));
        settle();
        find(&ui, "Delete the backup of 2026-10-18", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        let _ = find(&ui, "Press again to delete the backup of 2026-10-18 for good", AccessibleRole::Button);
        assert!(missing(&ui, "Press again to delete the newest backup, 2026-10-18, for good", AccessibleRole::Button));
    }

    fn the_support_backup_and_data_sections_report_their_gestures() {
        let (ui, log) = settings();
        // The Support row asks the host to open the donation page.
        find(&ui, "Open the Support Snipdeck page in your browser", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["support"]);

        find(&ui, "Restore the backup of 2026-10-17", AccessibleRole::Button).invoke_accessible_default_action();
        find(&ui, "Back up now", AccessibleRole::Button).invoke_accessible_default_action();
        find(&ui, "Open data folder", AccessibleRole::Button).invoke_accessible_default_action();
        find(&ui, "Export library", AccessibleRole::Button).invoke_accessible_default_action();
        assert_eq!(take(&log), ["restore:1", "backup", "folder", "export"]);

        // Without a data folder (the demo) the buttons are off.
        ui.set_has_data_folder(false);
        settle();
        for label in ["Back up now", "Open data folder", "Export library", "Erase library\u{2026}"] {
            assert_eq!(find(&ui, label, AccessibleRole::Button).accessible_enabled(), Some(false), "{label}");
        }
    }

    fn erasing_asks_first_and_sends_the_typed_word_and_the_key_choice() {
        let (ui, log) = settings();
        find(&ui, "Erase library\u{2026}", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert!(ui.get_erase_open());
        assert_eq!(take(&log), [""; 0], "opening the question erases nothing");
        let erase = find(&ui, "Erase everything", AccessibleRole::Button);
        assert_eq!(erase.accessible_enabled(), Some(false));
        find(&ui, "Type DELETE to confirm", AccessibleRole::TextInput).set_accessible_value("DELET");
        assert_eq!(find(&ui, "Erase everything", AccessibleRole::Button).accessible_enabled(), Some(false));
        find(&ui, "Type DELETE to confirm", AccessibleRole::TextInput).set_accessible_value("DELETE");
        find(&ui, "Also forget the encryption key", AccessibleRole::Switch).invoke_accessible_default_action();
        find(&ui, "Erase everything", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(take(&log), ["erase:DELETE:true"]);
        assert!(!ui.get_erase_open(), "closed, and ready to ask again from scratch");
        find(&ui, "Erase library\u{2026}", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        assert_eq!(find(&ui, "Erase everything", AccessibleRole::Button).accessible_enabled(), Some(false));
        assert_eq!(find(&ui, "Also forget the encryption key", AccessibleRole::Switch).accessible_checked(), Some(false));
    }

    fn the_settings_page_has_roles_labels_and_big_enough_targets() {
        let (ui, _log) = settings();
        let mut checked = 0;
        for role in [
            AccessibleRole::Button,
            AccessibleRole::RadioButton,
            AccessibleRole::Switch,
            AccessibleRole::Combobox,
            AccessibleRole::Spinbox,
            AccessibleRole::TextInput,
        ] {
            for e in by_role(&ui, role) {
                let s = e.size();
                assert!(
                    e.accessible_label().is_some_and(|l| !l.is_empty()),
                    "an unlabelled {role:?}"
                );
                assert!(
                    s.width >= MIN_HIT && s.height >= MIN_HIT,
                    "{role:?} {:?} is {}x{}",
                    e.accessible_label(),
                    s.width,
                    s.height
                );
                checked += 1;
            }
        }
        assert!(checked >= 18, "checked {checked} targets");
    }

    // ---- Form controls ------------------------------------------------------------------------

    fn the_segmented_control_is_a_radio_group_with_one_tab_stop() {
        let ui = gallery();
        assert_eq!(find(&ui, "Most used", AccessibleRole::RadioButton).accessible_checked(), Some(true));
        let _ = find(&ui, "Sort items by", AccessibleRole::RadioGroup);
        ui.invoke_focus_seg();
        assert!(ui.get_seg_focused());
        press_key(&ui, Key::RightArrow);
        assert_eq!(ui.get_seg(), 2);
        press_key(&ui, Key::RightArrow);
        assert_eq!(ui.get_seg(), 2);
        press_key(&ui, Key::LeftArrow);
        press_key(&ui, Key::LeftArrow);
        assert_eq!(ui.get_seg(), 0);
        assert_eq!(ui.get_changes(), 3);
        // Tab leaves the group; it does not step through the segments.
        press_key(&ui, Key::Tab);
        assert!(!ui.get_seg_focused());
        assert!(ui.get_sel_focused());
        // A disabled group ignores the pointer.
        let locked = find(&ui, "Most used", AccessibleRole::RadioButton);
        assert_eq!(locked.accessible_enabled(), Some(true));
        let disabled = all(&ui, "Recent", AccessibleRole::RadioButton);
        assert_eq!(disabled[0].accessible_enabled(), Some(false));
        disabled[0].invoke_accessible_default_action();
        assert_eq!(ui.get_changes(), 3);
    }

    fn a_segmented_control_keeps_air_around_every_label() {
        // No width of its own, at the start of a row: the control is as wide as its cells want, which is where
        // a bare label (text edge to cell edge, the divider 1.5px away) shows.
        let ui = SegmentedFitGallery::new().expect("gallery");
        ui.show().expect("show");
        settle();
        let labels: Vec<_> = ElementHandle::find_by_element_id(&ui, "Segmented::label").collect();
        assert_eq!(labels.len(), 3, "one label per option");
        for name in ["Text", "Link", "Template"] {
            let cell = find(&ui, name, AccessibleRole::RadioButton);
            let cell_x = cell.absolute_position().x;
            let cell_w = cell.size().width;
            let label = labels
                .iter()
                .find(|l| {
                    let p = l.absolute_position().x;
                    p >= cell_x - 0.5 && p <= cell_x + cell_w
                })
                .expect("a label inside the cell");
            let gap = cell_w - label.size().width;
            assert!(gap >= 2.0 * 8.0, "{name}: {gap}px of air around the label in a {cell_w}px cell");
        }
    }

    fn the_select_field_opens_with_the_keyboard_and_the_highlight_chooses() {
        let ui = gallery();
        ui.invoke_focus_sel();
        assert!(!ui.get_sel_open());
        press_key(&ui, Key::DownArrow);
        assert!(ui.get_sel_open(), "Down opens");
        press_key(&ui, Key::DownArrow);
        press_key(&ui, Key::DownArrow);
        assert_eq!(ui.get_sel(), 0, "moving the highlight chooses nothing");
        press_key(&ui, Key::Return);
        assert!(!ui.get_sel_open());
        assert_eq!(ui.get_sel(), 2);
        // Esc closes without choosing; Home and End jump.
        press(ui.window(), " ");
        assert!(ui.get_sel_open());
        press_key(&ui, Key::End);
        press_key(&ui, Key::Escape);
        assert!(!ui.get_sel_open());
        assert_eq!(ui.get_sel(), 2);
        press_key(&ui, Key::DownArrow);
        press_key(&ui, Key::Home);
        press(ui.window(), " ");
        assert_eq!(ui.get_sel(), 0);
        // Tab closes it.
        press_key(&ui, Key::DownArrow);
        assert!(ui.get_sel_open());
        press_key(&ui, Key::Tab);
        assert!(!ui.get_sel_open());
        // An open list keeps its rows reachable by the pointer.
        ui.invoke_focus_sel();
        press_key(&ui, Key::DownArrow);
        find(&ui, "Addresses", AccessibleRole::ListItem).invoke_accessible_default_action();
        assert_eq!(ui.get_sel(), 1);
    }

    fn a_dropdown_goes_four_pixels_below_its_trigger_and_flips_up_when_there_is_no_room() {
        let ui = gallery();
        let d = Dropdown::get(&ui);
        // A 32px trigger at y=100 in a 600px window; a 120px list fits below with a 4px gap.
        assert!(!d.invoke_opens_up(100.0, 32.0, 120.0, 600.0));
        assert!((d.invoke_y(100.0, 32.0, 120.0, 600.0) - 136.0).abs() < 0.5);
        // Near the bottom it goes above, 4px over the trigger.
        assert!(d.invoke_opens_up(540.0, 32.0, 120.0, 600.0));
        assert!((d.invoke_y(540.0, 32.0, 120.0, 600.0) - 416.0).abs() < 0.5);
        // Room on neither side: the side with more room wins, and the list is kept 8px inside the window.
        assert!(!d.invoke_opens_up(100.0, 32.0, 900.0, 300.0));
        assert!((d.invoke_y(100.0, 32.0, 900.0, 300.0) - 8.0).abs() < 0.5);
        // A list taller than the room above is pinned to the top margin and may use what is free there.
        assert!(d.invoke_opens_up(100.0, 32.0, 300.0, 200.0));
        assert!((d.invoke_y(100.0, 32.0, 300.0, 200.0) - 8.0).abs() < 0.5);
        assert!((d.invoke_max_h(100.0, 32.0, 300.0, 200.0) - 88.0).abs() < 0.5);
        // An unknown window (0) never flips and never shifts.
        assert!(!d.invoke_opens_up(540.0, 32.0, 120.0, 0.0));
        assert!((d.invoke_y(540.0, 32.0, 120.0, 0.0) - 576.0).abs() < 0.5);
        // Horizontally: the trigger's left edge, shifted left to stay 8px inside.
        assert!((d.invoke_x(20.0, 200.0, 600.0) - 20.0).abs() < 0.5);
        assert!((d.invoke_x(500.0, 200.0, 600.0) - 392.0).abs() < 0.5);
        assert!((d.invoke_x(500.0, 200.0, 0.0) - 500.0).abs() < 0.5);
        assert!((d.get_gap() - 4.0).abs() < 0.5);
    }

    fn an_open_select_list_floats_over_the_form_and_takes_no_layout_space() {
        let ui = gallery();
        let combo = find(&ui, "List", AccessibleRole::Combobox);
        let below_y = find(&ui, "Locked width", AccessibleRole::Spinbox).absolute_position().y;
        let size = combo.size();
        ui.set_sel_open(true);
        settle();
        // What sits below the field has not moved, and the field itself has not grown.
        let moved = find(&ui, "Locked width", AccessibleRole::Spinbox).absolute_position().y;
        assert!((moved - below_y).abs() < 0.5, "the list pushed the form down");
        assert_eq!(combo.size(), size);
        // The list is its own layer: its rows are measured from the popup's corner, so the first row is the list's
        // 4px padding in. Where the layer sits against the field (4px under it, or over it) is `Dropdown`'s, tested above.
        let first = find(&ui, "Email replies", AccessibleRole::ListItem);
        assert!((first.absolute_position().y - 4.0).abs() < 0.5, "the list padding");
    }

    fn the_number_stepper_takes_arrows_pages_and_the_ends() {
        let ui = gallery();
        ui.invoke_focus_num();
        assert!(ui.get_num_focused());
        press_key(&ui, Key::UpArrow);
        assert_eq!(ui.get_num(), 330);
        press_key(&ui, Key::DownArrow);
        press_key(&ui, Key::DownArrow);
        assert_eq!(ui.get_num(), 310);
        press_key(&ui, Key::PageUp);
        assert_eq!(ui.get_num(), 410);
        press_key(&ui, Key::PageUp);
        assert_eq!(ui.get_num(), 480, "clamped to the maximum");
        press_key(&ui, Key::Home);
        assert_eq!(ui.get_num(), 260);
        press_key(&ui, Key::End);
        assert_eq!(ui.get_num(), 480);
        let before = ui.get_changes();
        press_key(&ui, Key::UpArrow);
        assert_eq!(ui.get_changes(), before, "no change event at the limit");
        let spin = find(&ui, "Locked width", AccessibleRole::Spinbox);
        assert_eq!(spin.accessible_enabled(), Some(false));
    }

    fn form_controls_meet_the_hit_target_minimum() {
        let ui = gallery();
        ui.set_sel_open(true);
        settle();
        let mut checked = 0;
        for role in [
            AccessibleRole::RadioButton,
            AccessibleRole::Combobox,
            AccessibleRole::Spinbox,
            AccessibleRole::Button,
            AccessibleRole::Switch,
            AccessibleRole::ListItem,
        ] {
            for e in by_role(&ui, role) {
                let s = e.size();
                assert!(
                    s.width >= MIN_HIT && s.height >= MIN_HIT,
                    "{role:?} {:?} is {}x{}",
                    e.accessible_label(),
                    s.width,
                    s.height
                );
                checked += 1;
            }
        }
        assert!(checked >= 14, "checked {checked}");
    }

    // ---- Welcome tour ------------------------------------------------------------------------

    fn the_tour_offers_skip_on_every_step_and_back_only_after_the_first() {
        for step in 0..5 {
            let (ui, log) = onboarding(step);
            find(&ui, "Skip", AccessibleRole::Button).invoke_accessible_default_action();
            assert_eq!(take(&log), ["skip"], "step {step}");
            assert_eq!(
                missing(&ui, "Back", AccessibleRole::Button),
                step == 0,
                "step {step}"
            );
            if step > 0 {
                find(&ui, "Back", AccessibleRole::Button).invoke_accessible_default_action();
                assert_eq!(take(&log), ["back"]);
            }
            // The last step's button finishes; the others go on.
            let next = if step == 4 { "Get started" } else { "Next" };
            find(&ui, next, AccessibleRole::Button).invoke_accessible_default_action();
            assert_eq!(take(&log), ["next"], "step {step}");
        }
    }

    fn escape_skips_on_the_first_step_and_does_nothing_after() {
        for step in 0..5 {
            let (ui, log) = onboarding(step);
            press_key(&ui, Key::Escape);
            // Blind test 4, L6: Esc on a later step neither goes back nor skips.
            let expected: &[&str] = if step == 0 { &["skip"] } else { &[] };
            assert_eq!(take(&log), expected, "step {step}");
        }
    }

    fn the_panel_step_is_one_visual_choice_between_floating_and_docked_right() {
        let (ui, _) = onboarding(2);
        let floating = find(&ui, "Floating", AccessibleRole::RadioButton);
        let docked = find(&ui, "Docked to the right", AccessibleRole::RadioButton);
        assert_eq!(floating.accessible_checked(), Some(true), "the default stays floating");
        assert_eq!(docked.accessible_checked(), Some(false));
        // The taskbar, hide-on-blur and edge controls are in Settings, not the tour.
        assert!(missing(&ui, "Dock to", AccessibleRole::Combobox));
        assert!(missing(&ui, "Show the Panel in the taskbar and Alt+Tab", AccessibleRole::Switch));
        ui.set_dock_edge_index(2);
        settle();
        assert_eq!(docked.accessible_checked(), Some(true));
        assert_eq!(floating.accessible_checked(), Some(false));
    }

    fn each_step_shows_its_own_content() {
        let (ui, _) = onboarding(0);
        let _ = find(&ui, "The Panel", AccessibleRole::Groupbox);
        let _ = find(&ui, "The Picker", AccessibleRole::Groupbox);
        // MAIN-47: the tour says where to bring other tools' snippets in.
        let import = find(&ui, "Bring your items", AccessibleRole::Groupbox);
        assert!(import.accessible_description().is_some_and(|d| d.contains("TextExpander") && d.contains("CopyQ")));
        let _ = find(&ui, "Also keep what I copy?", AccessibleRole::Groupbox);
        assert!(missing(&ui, "Start with Windows", AccessibleRole::Switch));
        ui.set_step(1);
        settle();
        assert!(missing(&ui, "The Panel", AccessibleRole::Groupbox));
        let _ = find(&ui, "Show or hide the Panel", AccessibleRole::Button);
        ui.set_step(2);
        settle();
        let _ = find(&ui, "Floating", AccessibleRole::RadioButton);
        let _ = find(&ui, "Docked to the right", AccessibleRole::RadioButton);
        ui.set_step(3);
        settle();
        let _ = find(&ui, "Start with Windows", AccessibleRole::Switch);
        let _ = find(&ui, "Keep running in the tray when the window closes", AccessibleRole::Switch);
    }

    fn the_shortcut_step_records_through_the_settings_recorder() {
        let (ui, log) = onboarding(1);
        let first = find(&ui, "Show or hide the Panel", AccessibleRole::Button);
        assert_eq!(first.accessible_value().as_deref(), Some("Ctrl+Alt+V"));
        first.invoke_accessible_default_action();
        chord(ui.window(), &[Key::Control, Key::Alt], "k");
        settle();
        assert_eq!(take(&log), ["hk:0:Ctrl+Alt+K"]);
    }

    fn the_panel_and_start_up_steps_report_their_choices() {
        let (ui, log) = onboarding(2);
        find(&ui, "Docked to the right", AccessibleRole::RadioButton).invoke_accessible_default_action();
        assert_eq!(take(&log), ["dock:2"]);
        find(&ui, "Floating", AccessibleRole::RadioButton).invoke_accessible_default_action();
        assert_eq!(take(&log), ["dock:0"]);

        ui.set_step(3);
        settle();
        find(&ui, "Start with Windows", AccessibleRole::Switch).invoke_accessible_default_action();
        find(&ui, "Keep running in the tray when the window closes", AccessibleRole::Switch)
            .invoke_accessible_default_action();
        assert_eq!(take(&log), ["autostart:true", "tray:false"]);
    }

    fn a_refused_start_up_entry_is_spoken_in_the_window() {
        let (ui, _) = onboarding(3);
        ui.set_notice("Could not change the start-up entry.".into());
        settle();
        let _ = find(&ui, "Could not change the start-up entry.", AccessibleRole::Text);
    }

    fn the_welcome_step_offers_to_keep_what_you_copy_off_until_yes_and_fits_the_window() {
        let (ui, log) = onboarding(0);
        assert!(!ui.get_recent_history(), "history is off until the person says Yes");
        let yes = find(&ui, "Yes", AccessibleRole::RadioButton);
        let no = find(&ui, "No", AccessibleRole::RadioButton);
        assert_eq!(yes.accessible_checked(), Some(false));
        assert_eq!(no.accessible_checked(), Some(true));
        yes.invoke_accessible_default_action();
        assert_eq!(take(&log), ["history:true"]);
        // The host can put the value back.
        ui.set_recent_history(false);
        settle();
        assert_eq!(no.accessible_checked(), Some(true));
        // The choice is inside the window at the size it opens at (560 x 540), and a comfortable target.
        ui.window().set_size(slint::LogicalSize::new(560.0, 540.0));
        settle();
        let bottom = yes.absolute_position().y + yes.size().height;
        let window = ui.window().size().to_logical(ui.window().scale_factor());
        assert!(bottom <= window.height, "below the fold: {bottom} of {}", window.height);
        assert!(yes.size().height >= 24.0 && yes.size().width >= 24.0);
        // The Recent inbox is no longer a step-4 toggle.
        ui.set_step(3);
        settle();
        assert!(missing(&ui, "Keep a Recent inbox of what you copy", AccessibleRole::Switch));
    }

    fn help_rows_are_labelled_with_their_status_and_the_fix_buttons_call_back() {
        let ui = HelpWindow::new().expect("help");
        fixture::help(&ui);
        ui.window().set_size(slint::LogicalSize::new(600.0, 900.0));
        ui.show().expect("show");
        settle();
        let log: Log = Rc::default();
        {
            let log = log.clone();
            ui.on_fix_requested(move |fix| log.borrow_mut().push(format!("fix:{fix}")));
        }
        {
            let log = log.clone();
            ui.on_close_requested(move || log.borrow_mut().push("close".into()));
        }

        let database: Vec<_> =
            ElementHandle::find_by_accessible_label(&ui, "Library: Problem").collect();
        assert_eq!(database.len(), 1);
        assert_eq!(
            database[0].accessible_role(),
            Some(AccessibleRole::Groupbox)
        );
        assert!(
            database[0]
                .accessible_description()
                .is_some_and(|d| d.contains("row 3 missing"))
        );
        assert_eq!(
            ElementHandle::find_by_accessible_label(&ui, "Backups: Warning").count(),
            1
        );

        let back_up: Vec<_> = ElementHandle::find_by_accessible_label(&ui, "Back up now")
            .filter(|e| e.accessible_role() == Some(AccessibleRole::Button))
            .collect();
        assert_eq!(back_up.len(), 1);
        back_up[0].invoke_accessible_default_action();
        assert_eq!(*log.borrow(), ["fix:1"]);

        press_key(&ui, Key::Escape);
        assert_eq!(log.borrow().last().map(String::as_str), Some("close"));
    }

    fn the_about_tab_offers_the_welcome_tour_again() {
        let ui = HelpWindow::new().expect("help");
        fixture::help(&ui);
        ui.set_tab(1);
        ui.window().set_size(slint::LogicalSize::new(600.0, 900.0));
        ui.show().expect("show");
        settle();
        let log: Log = Rc::default();
        {
            let log = log.clone();
            ui.on_tour_requested(move || log.borrow_mut().push("tour".into()));
        }
        let tour: Vec<_> = ElementHandle::find_by_accessible_label(&ui, "Show the welcome tour again")
            .filter(|e| e.accessible_role() == Some(AccessibleRole::Button))
            .collect();
        assert_eq!(tour.len(), 1);
        tour[0].invoke_accessible_default_action();
        assert_eq!(*log.borrow(), ["tour"]);
    }

    fn the_shortcuts_tab_says_where_to_change_the_global_keys_to_a_screen_reader() {
        let ui = HelpWindow::new().expect("help");
        fixture::help(&ui);
        fixture::shortcuts(&ui);
        ui.set_tab(2);
        ui.window().set_size(slint::LogicalSize::new(600.0, 900.0));
        ui.show().expect("show");
        settle();
        let note: Vec<_> = ElementHandle::find_by_accessible_label(&ui, "Change these in Settings.")
            .filter(|e| e.accessible_role() == Some(AccessibleRole::Text))
            .collect();
        assert_eq!(note.len(), 1, "the line under the global keys is exposed as text");
        assert_eq!(
            all(&ui, "New item", AccessibleRole::Groupbox).len(),
            1,
            "a line of a group the host sent is drawn"
        );
    }

    fn the_shortcuts_tab_has_a_search_box_that_reports_each_edit_and_has_the_focus() {
        let ui = HelpWindow::new().expect("help");
        fixture::help(&ui);
        fixture::shortcuts(&ui);
        ui.set_tab(2);
        ui.window().set_size(slint::LogicalSize::new(600.0, 900.0));
        ui.show().expect("show");
        settle();
        let log: Log = Rc::default();
        {
            let log = log.clone();
            ui.on_shortcut_query_changed(move |q| log.borrow_mut().push(format!("query:{q}")));
        }
        // The box has the keyboard when the tab opens: typing goes into it without a click.
        type_text(ui.window(), "ctrl");
        settle();
        assert_eq!(ui.get_shortcut_query(), "ctrl");
        assert_eq!(take(&log).last().map(String::as_str), Some("query:ctrl"));
        // Esc clears the text first (and reports it); a second Esc closes the window.
        let closes: Log = Rc::default();
        {
            let closes = closes.clone();
            ui.on_close_requested(move || closes.borrow_mut().push("close".into()));
        }
        press_key(&ui, Key::Escape);
        assert_eq!(ui.get_shortcut_query(), "");
        assert_eq!(take(&log).last().map(String::as_str), Some("query:"));
        assert!(closes.borrow().is_empty(), "the first Esc only clears");
        press_key(&ui, Key::Escape);
        assert_eq!(*closes.borrow(), ["close"]);
    }

    // Audit 6 row 40: the shortcut list scrolls by keyboard.
    fn the_shortcuts_list_scrolls_with_the_keys() {
        let ui = HelpWindow::new().expect("help");
        fixture::help(&ui);
        fixture::many_shortcuts(&ui);
        ui.set_tab(2);
        ui.window().set_size(slint::LogicalSize::new(600.0, 400.0));
        ui.show().expect("show");
        settle();
        // Rows out of view are not in the element tree, so a note that is gone has scrolled away.
        let y_of = |note: &str| {
            ElementHandle::find_by_accessible_label(&ui, note)
                .next()
                .map(|e| e.absolute_position().y)
        };
        let first = "Change these in Settings.";
        let last = "The end of the list.";
        let start = y_of(first).expect("the note under the first group");
        press_key(&ui, Key::DownArrow);
        let line = y_of(first).expect("one line down it still shows");
        assert!(line < start, "Down scrolls: {start} -> {line}");
        press_key(&ui, Key::UpArrow);
        assert_eq!(y_of(first), Some(start), "Up scrolls back");
        press_key(&ui, Key::PageDown);
        assert_eq!(y_of(first), None, "Page Down goes further than Down");
        press_key(&ui, Key::PageUp);
        assert_eq!(y_of(first), Some(start), "Page Up scrolls back");
        // With the search box empty, End and Home go to the ends.
        assert_eq!(y_of(last), None);
        press_key(&ui, Key::End);
        assert!(y_of(last).is_some(), "End goes to the bottom");
        press_key(&ui, Key::Home);
        assert_eq!(y_of(first), Some(start), "Home goes to the top");
    }

    // Audit 6 row 73: Ctrl+F reaches the search box also when the tab is already open.
    fn ctrl_f_focuses_the_shortcut_search_on_the_open_tab() {
        let ui = HelpWindow::new().expect("help");
        fixture::help(&ui);
        fixture::shortcuts(&ui);
        ui.set_tab(2);
        ui.window().set_size(slint::LogicalSize::new(600.0, 900.0));
        ui.show().expect("show");
        settle();
        chord(ui.window(), &[Key::Shift], &key(Key::Tab));
        settle();
        type_text(ui.window(), "a");
        assert_eq!(ui.get_shortcut_query(), "", "the box does not have the keyboard");
        chord(ui.window(), &[Key::Control], "f");
        settle();
        type_text(ui.window(), "b");
        assert_eq!(ui.get_shortcut_query(), "b");
    }

    fn the_shortcuts_tab_says_when_nothing_matches() {
        let ui = HelpWindow::new().expect("help");
        fixture::help(&ui);
        ui.set_tab(2);
        ui.window().set_size(slint::LogicalSize::new(600.0, 900.0));
        ui.show().expect("show");
        settle();
        assert_eq!(
            all(&ui, "No shortcut matches", AccessibleRole::Text).len(),
            1,
            "an empty list explains itself"
        );
        fixture::shortcuts(&ui);
        settle();
        assert!(missing(&ui, "No shortcut matches", AccessibleRole::Text));
    }

    fn a_refused_path_asks_for_its_field_and_a_refill_clears_the_request() {
        let (ui, _log) = item_editor();
        ui.set_is_new(true);
        ui.set_kind_index(4);
        settle();
        ui.set_preview_on(true);
        ui.set_source_error("There is no file at that path.".into());
        settle();
        assert!(!ui.get_preview_on(), "the refusal leaves Preview");
        assert_eq!(ui.get_source_focus_request(), 1, "the path field is asked for");
        // The host fills the window for another item of the same kind: the request must not outlive the old one.
        ui.invoke_clear_focus_requests();
        ui.set_source_error("".into());
        ui.set_is_new(false);
        ui.set_is_new(true);
        ui.invoke_focus_title();
        settle();
        assert_eq!(ui.get_source_focus_request(), 0);
        type_text(ui.window(), "x");
        assert_eq!(ui.get_source_path(), "", "the path field did not take the focus");
        assert!(ui.get_item_title().ends_with('x'), "the title did");
    }
}

ui_tests! {
    // Audit 7 A: dead keys after the Ask each time bar, and with Caps Lock on.
    fn esc_leaves_a_clean_editor_whose_ask_bar_is_hidden() {
        let (ui, log) = item_editor();
        ui.invoke_open_ask();
        settle();
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
        settle();
        settle();
        assert_eq!(focused_name(&ui), "Name of the question");
        ui.set_kind_index(2);
        settle();
        assert!(missing(&ui, "Add question", AccessibleRole::Button), "a link has no ask bar");
        ui.invoke_focus_title();
        settle();
        take(&log);
        press_key(&ui, Key::Escape);
        assert_eq!(take(&log), ["cancel"], "the Esc went to a bar nobody can see");
    }

    fn the_change_form_says_why_windows_refused_the_key() {
        let (ui, _log) = settings();
        ui.set_master_state(2);
        ui.set_master_locked(false);
        settle();
        find(&ui, "Change…", AccessibleRole::Button).invoke_accessible_default_action();
        settle();
        let spoken = |ui: &SettingsPage| ElementQuery::from_root(ui).match_descendants().find_all().iter()
            .filter_map(ElementHandle::accessible_label).map(|l| l.to_string()).collect::<Vec<_>>();
        let before = spoken(&ui);
        ui.set_master_problem(snipdeck_ui::MasterProblem::Failed);
        settle();
        let failed = spoken(&ui);
        assert!(failed.iter().any(|l| !before.contains(l)), "control: another problem is shown");
        ui.set_master_problem(snipdeck_ui::MasterProblem::KeyRejected);
        settle();
        let rejected = spoken(&ui);
        assert!(rejected.iter().any(|l| !before.contains(l)), "the refused key is shown nowhere in the form");
    }

    fn ctrl_z_with_caps_lock_takes_a_tool_back() {
        for z in ["z", "Z"] {
            let (ui, log) = item_editor();
            ui.on_undo_requested(log_hook(&log, "undo"));
            ui.set_has_backup(true);
            ui.invoke_place_selection(0, 0);
            settle();
            take(&log);
            chord(ui.window(), &[Key::Control], z);
            settle();
            assert!(take(&log).contains(&"undo".to_string()), "Ctrl+{z} did not take the tool back");
        }
    }

    fn esc_cancels_the_editor_once_a_change_of_kind_has_hidden_the_ask_bar() {
        let (ui, log) = item_editor();
        ui.invoke_open_ask();
        settle();
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
        settle();
        settle();
        assert_eq!(focused_name(&ui), "Name of the question");
        ui.set_kind_index(2);
        settle();
        assert!(missing(&ui, "Add question", AccessibleRole::Button), "a link has no ask bar");
        ui.invoke_focus_title();
        settle();
        take(&log);
        press_key(&ui, Key::Escape);
        assert_eq!(take(&log), ["cancel"], "the Esc went to a bar nobody can see");
        ui.set_kind_index(0);
        settle();
        assert!(
            missing(&ui, "Add question", AccessibleRole::Button),
            "the bar does not come back by itself"
        );
    }
}

ui_tests! {
    // Audit 7 B I2: the Ask each time bar is made again when Kind returns to one that has it, and took the keyboard.
    fn the_ask_bar_does_not_come_back_with_the_keyboard_when_kind_returns() {
        let (ui, _log) = item_editor();
        ui.invoke_open_ask();
        settle();
        for _ in 0..60 {
            if focused_name(&ui) == "Kind" {
                break;
            }
            chord(ui.window(), &[Key::Shift], &key(Key::Tab));
            settle();
        }
        assert_eq!(focused_name(&ui), "Kind", "control: the Kind chips have the keyboard");
        press_key(&ui, Key::RightArrow);
        press_key(&ui, Key::RightArrow);
        assert_eq!(ui.get_kind_index(), 2, "control: Link");
        press_key(&ui, Key::LeftArrow);
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(600));
        settle();
        settle();
        assert_eq!(ui.get_kind_index(), 1, "control: Code");
        assert_eq!(focused_name(&ui), "Kind", "the keyboard stays on Kind");
    }
}
