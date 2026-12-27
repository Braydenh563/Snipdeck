//! Sample data for the editors and the settings page, shared by `tests/editors.rs` (goldens) and
//! `tests/editors_logic.rs` (behaviour); `#[path]`-included, so each test binary compiles its own copy.
#![allow(dead_code, reason = "each test binary uses a subset of the fixtures")]

use slint::{
    Color, ComponentHandle, Global, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer,
    SharedString, VecModel,
};
use snipdeck_ui::{
    BackupRow, BoardEntry, BoardManager, ChoiceEntry, HelpCheck, HelpWindow, HotkeySetting,
    ItemEditor, ListEditor, ListEntry, ListManager, OnboardingWindow, PasteRuleRow, SettingsPage,
    ShortcutGroup, ShortcutLineData, TagManager, TipCard, TipTexts,
};

pub fn strings(items: &[&str]) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        items
            .iter()
            .map(|s| SharedString::from(*s))
            .collect::<Vec<_>>(),
    ))
}

pub fn list_names() -> ModelRc<SharedString> {
    strings(&["Everyday", "Auto-replies", "Screenshots"])
}

/// Tags with `billing` ticked.
pub fn tag_entries() -> Vec<ChoiceEntry> {
    [
        ("billing", 2, true),
        ("meeting", 1, false),
        ("sql", 1, false),
    ]
    .map(|(label, count, checked)| ChoiceEntry {
        mixed: false,
        label: label.into(),
        count,
        color: Color::default(),
        icon: slint::Image::default(),
        checked,
    })
    .to_vec()
}

pub fn tag_model(entries: Vec<ChoiceEntry>) -> ModelRc<ChoiceEntry> {
    ModelRc::new(VecModel::from(entries))
}

/// A 160 x 90 gradient standing in for a captured image (no glyphs, nothing system dependent).
pub fn gradient() -> Image {
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(160, 90);
    let width = buffer.width() as usize;
    for (i, px) in buffer.make_mut_slice().iter_mut().enumerate() {
        let x = u8::try_from(i % width).unwrap_or(u8::MAX); // i % 160 < 160
        let y = u8::try_from(i / width).unwrap_or(u8::MAX); // i / 160 < 90
        *px = Rgba8Pixel {
            r: x.saturating_mul(2),
            g: y.saturating_mul(2),
            b: 160,
            a: 255,
        };
    }
    Image::from_rgba8(buffer)
}

/// The editor of an existing text item: title, body, list "Everyday", tag billing.
pub fn text_item(ui: &ItemEditor) {
    ui.set_is_new(false);
    ui.set_kind_index(0);
    ui.set_item_title("Thanks, received".into());
    ui.set_content(
        "Thanks for sending this over. I'll review it today and get back to you by the end of the day."
            .into(),
    );
    ui.set_list_names(list_names());
    ui.set_list_index(0);
    ui.set_tags(tag_model(tag_entries()));
    ui.set_tags_on(1);
    ui.invoke_mark_clean();
}

pub fn hotkeys() -> Vec<HotkeySetting> {
    [
        (&["Ctrl", "Alt", "V"][..], "Ctrl+Alt+V"),
        (&["Ctrl", "Shift", "Space"][..], "Ctrl+Shift+Space"),
        (&["Ctrl", "Shift", "2"][..], "Ctrl+Shift+2"),
        (&[][..], ""),
    ]
    .map(|(keys, value)| HotkeySetting {
        keys: strings(keys),
        value: value.into(),
        conflict: SharedString::new(),
        state: if value.is_empty() { 0 } else { 3 },
        alternatives: strings(&[]),
    })
    .to_vec()
}

pub fn settings(ui: &SettingsPage) {
    // The host's part of a section jump: step from the section's mark to its first control.
    let weak = ui.as_weak();
    snipdeck_ui::SettingsFilter::get(ui).on_land(move || {
        if let Some(ui) = weak.upgrade() {
            let prefix = snipdeck_ui::SettingsFilter::get(&ui).get_help_prefix();
            snipdeck_ui::layout::land_on_first_control(ui.window(), &prefix);
        }
    });
    // The page builds its sections in steps on a timer (M26); these tests want the page as it stands once those
    // steps are done. `tests/settings_lazy.rs` runs the timer itself.
    ui.set_sections_built(9);
    // The Typing switches are stops only where typing works (Windows): walk them.
    ui.set_typing_available(true);
    // Today written each way, as the host fills it (Date, Time, Date and time).
    let rows = |texts: &[&str]| {
        ModelRc::new(VecModel::from(
            texts
                .iter()
                .map(|t| (*t).into())
                .collect::<Vec<slint::SharedString>>(),
        ))
    };
    ui.set_moment_previews(ModelRc::new(VecModel::from(vec![
        rows(&[
            "10/17/2026",
            "2026-10-17",
            "17/10/2026",
            "10/17/2026",
            "17 October 2026",
            "%d.%m.%Y",
        ]),
        rows(&["10:30 AM", "10:30", "10:30 AM", "%H:%M"]),
        rows(&[
            "10/17/2026 10:30 AM",
            "2026-10-17 10:30",
            "17/10/2026 10:30",
            "10/17/2026 10:30",
            "17 October 2026 10:30",
            "%Y-%m-%d %H:%M",
        ]),
    ])));
    ui.set_hotkeys(ModelRc::new(VecModel::from(hotkeys())));
    ui.set_languages(strings(&[
        "Follow Windows",
        "English",
        "Deutsch",
        "Francais",
    ]));
    ui.set_language_index(1);
    ui.set_theme_index(0);
    ui.set_autostart(true);
    ui.set_close_to_tray(true);
    ui.set_panel_in_taskbar(false);
    ui.set_panel_hide_on_blur(true);
    ui.set_panel_width(320);
    ui.set_paste_rules(ModelRc::new(VecModel::from(vec![
        PasteRuleRow {
            exe: "keepass.exe".into(),
            choice: 3,
        },
        PasteRuleRow {
            exe: "1password.exe".into(),
            choice: 3,
        },
        PasteRuleRow {
            exe: "windowsterminal.exe".into(),
            choice: 1,
        },
    ])));
    ui.set_last_backup("2026-10-18".into());
    ui.set_has_data_folder(true);
    ui.set_backups(ModelRc::new(VecModel::from(vec![
        BackupRow {
            date: "2026-10-18".into(),
            size: "34 KB".into(),
            kind: 1,
        },
        BackupRow {
            date: "2026-10-17".into(),
            size: "33 KB".into(),
            kind: 1,
        },
    ])));
}

/// The Troubleshoot list with one failing row, one warning and the rest fine.
pub fn help(ui: &HelpWindow) {
    let row = |label: &str, detail: &str, status: i32, fix: i32| HelpCheck {
        label: label.into(),
        detail: detail.into(),
        status,
        fix,
    };
    ui.set_checks(ModelRc::new(VecModel::from(vec![
        row("Data folder", "Writable, with room to spare.", 0, 0),
        row(
            "Library",
            "The integrity check found 1 problem: row 3 missing",
            2,
            0,
        ),
        row(
            "Backups",
            "The newest backup is from 2026-10-10, 9 days ago (2 kept).",
            1,
            1,
        ),
        row("Encryption key", "No item is marked sensitive.", 0, 0),
        row("Shortcuts", "All global shortcuts are set.", 0, 0),
        row("Tray icon", "The icon is in the notification area.", 0, 0),
        row("Crash reports", "No crash report.", 0, 0),
    ])));
    ui.set_problems(2);
    ui.set_version("0.1.0".into());
    ui.set_build_date("2026-10-19".into());
    ui.set_source_url("https://github.com/Braydenh563/Snipdeck".into());
}

/// A group of the Shortcuts tab with one line per `(title, keys)`.
pub fn shortcut_group(title: &str, note: &str, lines: &[(&str, &[&str])]) -> ShortcutGroup {
    ShortcutGroup {
        title: title.into(),
        note: note.into(),
        lines: ModelRc::new(VecModel::from(
            lines
                .iter()
                .map(|(title, keys)| ShortcutLineData {
                    title: (*title).into(),
                    keys: strings(keys),
                    spoken: keys.join("+").into(),
                    plain: false,
                    state: 0,
                })
                .collect::<Vec<_>>(),
        )),
    }
}

/// The Shortcuts tab with a global group (and its note) and a Main window group.
pub fn shortcuts(ui: &HelpWindow) {
    ui.set_shortcut_groups(ModelRc::new(VecModel::from(vec![
        shortcut_group(
            "Anywhere in Windows",
            "Change these in Settings.",
            &[("Show or hide the Panel", &["Ctrl", "Alt", "Space"])],
        ),
        shortcut_group(
            "Main window",
            "",
            &[("New item", &["Ctrl", "N"]), ("Search", &["Ctrl", "F"])],
        ),
    ])));
}

/// The Shortcuts tab with far more lines than a short window shows.
pub fn many_shortcuts(ui: &HelpWindow) {
    let mut groups = vec![shortcut_group(
        "Anywhere in Windows",
        "Change these in Settings.",
        &[("Show or hide the Panel", &["Ctrl", "Alt", "Space"])],
    )];
    groups.extend((0..12).map(|_| {
        shortcut_group(
            "Main window",
            "",
            &[("New item", &["Ctrl", "N"]), ("Search", &["Ctrl", "F"])],
        )
    }));
    groups.push(shortcut_group(
        "Last",
        "The end of the list.",
        &[("Close", &["Esc"])],
    ));
    ui.set_shortcut_groups(ModelRc::new(VecModel::from(groups)));
}

/// The Tips tab with every card, in the words and pictures of `TipTexts`.
pub fn tips(ui: &HelpWindow) {
    let words = TipTexts::get(ui);
    let cards: Vec<TipCard> = (0..words.get_titles().row_count())
        .map(|i| TipCard {
            title: words.get_titles().row_data(i).unwrap_or_default(),
            first_line: words.get_first_lines().row_data(i).unwrap_or_default(),
            second_line: words.get_second_lines().row_data(i).unwrap_or_default(),
            art: i32::try_from(i).unwrap_or_default(),
        })
        .collect();
    ui.set_tips(ModelRc::new(VecModel::from(cards)));
}

/// The welcome tour on `step` (0 to 4), with the defaults of a first run.
pub fn onboarding(ui: &OnboardingWindow, step: i32) {
    ui.set_step(step);
    ui.set_hotkeys(ModelRc::new(VecModel::from(hotkeys())));
    ui.set_autostart(false);
    ui.set_close_to_tray(true);
    ui.set_dock_edge_index(0);
}

pub fn tag_manager(ui: &TagManager) {
    // No tag is nested here, so what each carries itself is what it counts.
    ui.set_own_counts(slint::ModelRc::new(slint::VecModel::from(vec![
        9, 4, 3, 1, 0,
    ])));
    ui.set_tags(tag_model(
        [
            ("billing", 9),
            ("meeting", 4),
            ("sql", 3),
            (
                "a-rather-long-tag-name-that-needs-to-be-elided-somewhere",
                1,
            ),
            ("unused", 0),
        ]
        .map(|(label, count)| ChoiceEntry {
            mixed: false,
            label: label.into(),
            count,
            color: Color::default(),
            icon: slint::Image::default(),
            checked: false,
        })
        .to_vec(),
    ));
}

pub fn list_editor_existing(ui: &ListEditor) {
    ui.set_is_new(false);
    ui.set_name("Everyday".into());
    ui.set_accent(1);
    ui.set_sort_index(0);
    ui.invoke_mark_clean();
}

pub fn board_manager(ui: &BoardManager) {
    let row = |name: &str, lists, items, tinted, start, open, home| BoardEntry {
        name: name.into(),
        lists,
        items,
        icon: slint::Image::default(),
        color: Color::from_rgb_u8(0x3b, 0x82, 0xf6),
        tinted,
        start,
        home,
        open,
    };
    ui.set_boards(ModelRc::new(VecModel::from(vec![
        row("Work", 4, 38, true, true, true, false),
        row("Personal", 2, 7, false, false, false, true),
        row(
            "A rather long board name that has to be elided somewhere",
            1,
            0,
            true,
            false,
            false,
            false,
        ),
    ])));
}

pub fn list_manager(ui: &ListManager) {
    // `run` is the first and last row of the board the list is on.
    let row = |name: &str, items, tinted, can: (bool, bool), run: (i32, i32)| ListEntry {
        name: name.into(),
        items,
        icon: slint::Image::default(),
        color: Color::from_rgb_u8(0x3b, 0x82, 0xf6),
        tinted,
        can_up: can.0,
        can_down: can.1,
        run_start: run.0,
        run_end: run.1,
        palette: false,
        swatches: ModelRc::default(),
    };
    // Two lists of one board, then one of another.
    ui.set_lists(ModelRc::new(VecModel::from(vec![
        row("Work \u{b7} Links", 12, true, (false, true), (0, 1)),
        row("Work \u{b7} Emails", 0, false, (true, false), (0, 1)),
        row(
            "Personal \u{b7} A rather long list name that has to be elided somewhere",
            5,
            true,
            (false, false),
            (2, 2),
        ),
    ])));
}
