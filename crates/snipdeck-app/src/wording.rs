//! The words Rust puts on screen: the toasts, the tray menu's labels and the Panel's menus.
//!
//! The Panel's own strings are `@tr` in Slint and translate with the bundled catalogs. Rust
//! cannot reach those catalogs, so what it shows goes through a UI-crate global that holds the
//! `@tr` text: `ToastTexts` (every toast, read with [`toast_text`]), `TrayTexts` ([`tray_labels`]),
//! `ImportTexts` and `NameTexts` (colour labels, list icons and the spoken key names). The Panel's
//! item and kebab menus below are still plain English (listed in `docs/HANDOVER.md`).

use slint::Global;
use snipdeck_platform::tray::TrayLabels;
use snipdeck_portable::{Note, Warning};
use snipdeck_store::{UnreadableItem, UnreadablePlace, UnreadableWhy};
use snipdeck_ui::{
    FormTexts, ImportTexts, MenuTexts, NameTexts, PanelWindow, SettingsPage, StarterTexts,
    TemplateTexts, ToastTexts, TrayTexts, UnreadableTexts,
};

use snipdeck_core::{
    Colour, ItemKind, ListIcon,
    template::{
        FORMAT_SPECIFIERS, PLACEHOLDER_LIST, SnippetProblem, TemplateErrorKind, UnitHint,
        transform::Transform, usage,
    },
};

use crate::{
    commands::{KeyWords, PHRASES},
    controller::LeftOutWhy,
    item_editor::{AttachmentView, EditorProblem, SaveFailure, TemplateProblem},
    settings::{DockEdge, HotkeyAction, Theme},
    starter::StarterWords,
    toast::{NoTemplate, ToastMessage},
};

/// The text of the message box shown when the app cannot start, in the language selected now.
/// `details` is the reason the start-up code gave.
#[must_use]
pub fn startup_failure_text(window: &PanelWindow, details: &str) -> String {
    ToastTexts::get(window)
        .invoke_startup_failed(details.into())
        .into()
}

/// The sentence the start-up failure window shows for `cause`, in the language selected now.
/// `window` is any window of the UI.
#[must_use]
pub fn open_failure_text<C>(window: &C, cause: crate::open_failure::OpenCause) -> String
where
    for<'a> ToastTexts<'a>: Global<'a, C>,
{
    ToastTexts::get(window)
        .invoke_open_failed(cause.code())
        .into()
}

/// The text of the message box a second launch shows when the running Snipdeck does not answer,
/// in the language selected now.
#[must_use]
pub fn not_answering_text(window: &PanelWindow) -> String {
    ToastTexts::get(window)
        .invoke_already_running_not_answering()
        .into()
}

/// The text of the one-time notice a hidden start shows, in the language selected now. `chord` is
/// the Panel hotkey (empty when it is off).
#[must_use]
pub fn running_notice_text(window: &PanelWindow, chord: &str) -> String {
    let texts = ToastTexts::get(window);
    if chord.is_empty() {
        texts.invoke_running_notice_no_chord().into()
    } else {
        texts.invoke_running_notice(chord.into()).into()
    }
}

/// The tray menu's words in the language selected for the UI now (English until a bundled
/// translation is selected). `window` is any window of the UI: Slint globals are reached
/// through a component.
#[must_use]
pub fn tray_labels<C>(window: &C) -> TrayLabels
where
    for<'a> TrayTexts<'a>: Global<'a, C>,
{
    let texts = TrayTexts::get(window);
    TrayLabels {
        open_panel: texts.get_open_panel().into(),
        open_picker: texts.get_open_picker().into(),
        open_snipdeck: texts.get_open_snipdeck().into(),
        tips: texts.get_tips().into(),
        settings: texts.get_settings().into(),
        help: texts.get_help().into(),
        take_screenshot: texts.get_take_screenshot().into(),
        pause_hotkeys: texts.get_pause_hotkeys().into(),
        pause_history: texts.get_pause_history().into(),
        lock_now: texts.get_lock_now().into(),
        quit: texts.get_quit().into(),
        tooltip_paused: texts.get_tooltip_paused().into(),
    }
}

/// The name the tray icon's hover text starts with.
pub const TRAY_NAME: &str = "Snipdeck";

/// The tray menu's words with each global shortcut beside its entry, and the icon's hover text
/// (the name, then the Panel's and the Picker's shortcut). A shortcut that is off is not shown.
#[must_use]
pub fn tray_words<C>(window: &C, hotkeys: &crate::settings::Hotkeys) -> (TrayLabels, String)
where
    for<'a> TrayTexts<'a>: Global<'a, C>,
{
    let chords = tray_chords(hotkeys);
    let labels = tray_labels(window).with_chords(&chords);
    let tooltip = labels.tooltip(TRAY_NAME, &chords);
    (labels, tooltip)
}

/// The shortcuts the tray tells about, as they are set now.
#[must_use]
pub fn tray_chords(hotkeys: &crate::settings::Hotkeys) -> snipdeck_platform::tray::TrayChords {
    use crate::settings::HotkeyAction;
    let text = |action| crate::commands::chord_text(hotkeys, action);
    snipdeck_platform::tray::TrayChords {
        panel: text(HotkeyAction::TogglePanel),
        picker: text(HotkeyAction::Picker),
    }
}

/// The words of Explorer's right-click entries, from the same global as the tray menu.
#[must_use]
pub fn explorer_labels<C>(window: &C) -> snipdeck_platform::explorer_menu::Labels
where
    for<'a> TrayTexts<'a>: Global<'a, C>,
{
    let texts = TrayTexts::get(window);
    snipdeck_platform::explorer_menu::Labels {
        save_files: texts.get_save_to_snipdeck().into(),
        save_path: texts.get_save_path_to_snipdeck().into(),
    }
}

/// The name of an item colour label: shown beside the colour wherever it appears, so the colour is
/// never the only cue. Worded by the UI crate's `NameTexts` global, in the language selected now.
#[must_use]
pub fn item_label_name<C>(window: &C, label: Colour) -> String
where
    for<'a> NameTexts<'a>: Global<'a, C>,
{
    // A custom colour has no word of its own: it is named by its hex.
    let Some(index) = Colour::NAMED.iter().position(|l| *l == label) else {
        return label.key().into_owned();
    };
    NameTexts::get(window)
        .invoke_label(i32::try_from(index).unwrap_or(0))
        .into()
}

/// The spoken name of a list icon, for the icon picker.
#[must_use]
pub fn list_icon_name<C>(window: &C, icon: ListIcon) -> String
where
    for<'a> NameTexts<'a>: Global<'a, C>,
{
    let index = ListIcon::ALL.iter().position(|i| *i == icon).unwrap_or(0);
    NameTexts::get(window)
        .invoke_icon(i32::try_from(index).unwrap_or(0))
        .into()
}

/// The tag of the catalogue the windows are showing.
#[must_use]
pub fn language_tag<C>(window: &C) -> String
where
    for<'a> StarterTexts<'a>: Global<'a, C>,
{
    StarterTexts::get(window).get_language_tag().into()
}

/// What a new library starts with, in the language selected now.
#[must_use]
pub fn starter_words<C>(window: &C) -> StarterWords
where
    for<'a> StarterTexts<'a>: Global<'a, C>,
{
    let texts = StarterTexts::get(window);
    let card = |i: i32| {
        (
            texts.invoke_card_title(i).to_string(),
            texts.invoke_card_text(i).to_string(),
        )
    };
    StarterWords {
        board: texts.get_board().into(),
        list: texts.get_list().into(),
        getting_started: texts.get_getting_started().into(),
        cards: [card(0), card(1), card(2), card(3), card(4)],
        new_list: texts.get_new_list().into(),
        new_palette: texts.get_new_palette().into(),
        new_board: texts.get_new_board().into(),
        blank_name: texts.get_blank_name().into(),
        blank_date: texts.get_blank_date().into(),
        blank: texts.get_blank().into(),
    }
}

/// How assistive technology reads the keys of a shortcut, in the language selected now.
#[must_use]
pub fn key_words<C>(window: &C) -> KeyWords
where
    for<'a> NameTexts<'a>: Global<'a, C>,
{
    let texts = NameTexts::get(window);
    let word = |i: i32| texts.invoke_key(i).to_string();
    KeyWords {
        control: word(0),
        enter: word(1),
        delete: word(2),
        escape: word(3),
        plus: word(4),
        comma: word(5),
        slash: word(6),
        phrases: (0..PHRASES.len())
            .map(|i| {
                texts
                    .invoke_phrase(i32::try_from(i).unwrap_or(0))
                    .to_string()
            })
            .collect(),
    }
}

/// The number `LeftOutTexts` knows a reason by.
#[must_use]
pub const fn left_out_code(why: LeftOutWhy) -> i32 {
    match why {
        LeftOutWhy::AsksPassword => 0,
        LeftOutWhy::NoPassword => 1,
        LeftOutWhy::OtherAccount => 2,
        LeftOutWhy::KeyStore => 3,
        LeftOutWhy::NoKey => 4,
        LeftOutWhy::Damaged => 5,
        LeftOutWhy::LibraryLocked => 6,
    }
}

/// Adds the first `shown` of `items`, each on a line of its own, and how many more there are.
fn push_names(t: &UnreadableTexts<'_>, text: &mut String, items: &[UnreadableItem], shown: usize) {
    let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    for item in items.iter().take(shown) {
        let (place, inside) = match &item.place {
            UnreadablePlace::List(name) => (0, crate::toast::cut_title(name)),
            UnreadablePlace::Trash => (1, String::new()),
            UnreadablePlace::TrashedWith(name) => (2, crate::toast::cut_title(name)),
        };
        text.push('\n');
        text.push_str(&t.invoke_name(
            crate::toast::cut_title(&item.title).into(),
            place,
            inside.into(),
        ));
    }
    if items.len() > shown {
        text.push('\n');
        text.push_str(&t.invoke_more(count(items.len() - shown)));
    }
}

/// Which sensitive items are still plain text because their content cannot be read, the first
/// `shown` by name.
fn items_not_encrypted<'a, W>(window: &'a W, items: &[UnreadableItem], shown: usize) -> String
where
    UnreadableTexts<'a>: Global<'a, W>,
{
    let t = UnreadableTexts::get(window);
    let count = i32::try_from(items.len()).unwrap_or(i32::MAX);
    let mut text = t.invoke_not_encrypted(count).to_string();
    push_names(&t, &mut text, items, shown);
    text.push('\n');
    text.push_str(&t.invoke_not_encrypted_next());
    text
}

/// Why the master password was not changed: which sensitive items cannot be opened, the first
/// `shown` by name, each on a line of its own, and what to do about them.
#[must_use]
pub fn unreadable_items<'a, W>(window: &'a W, items: &[UnreadableItem], shown: usize) -> String
where
    UnreadableTexts<'a>: Global<'a, W>,
{
    let t = UnreadableTexts::get(window);
    let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    let file = items.iter().any(|i| i.why == UnreadableWhy::File);
    let mut text = t.invoke_message(count(items.len()), file).to_string();
    push_names(&t, &mut text, items, shown);
    text.push('\n');
    text.push_str(&t.invoke_check_first());
    // A trashed item cannot be opened, so the line above needs it restored first.
    if items.iter().any(|i| i.place == UnreadablePlace::Trash) {
        text.push('\n');
        text.push_str(&t.invoke_restore_item_first());
    }
    if items
        .iter()
        .any(|i| matches!(i.place, UnreadablePlace::TrashedWith(_)))
    {
        text.push('\n');
        text.push_str(&t.invoke_restore_first());
    }
    text
}

/// The sentence for an import warning, in the language selected for the UI: the Settings import
/// preview lists these under "Left out or changed". The wording lives in the UI crate's
/// `ImportTexts` global (Rust cannot reach the translation catalogs); `window` is the Settings
/// page, through which the global is reached.
///
/// The importers name an entry that has no title "entry N" (history imports) or "Ditto clip N";
/// those labels are internals and read as "Clip N" here.
#[must_use]
pub fn import_warning_text(window: &SettingsPage, warning: &Warning) -> String {
    let texts = ImportTexts::get(window);
    let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    let name = |name: &str| entry_label(&texts, name);
    let count_u64 = |n: u64| i32::try_from(n).unwrap_or(i32::MAX);
    let text = match warning {
        Warning::NewerMinorVersion { found } => texts.invoke_newer_minor_version(found.into()),
        Warning::UnknownEntries { count: n } => texts.invoke_unknown_entries(count(*n)),
        Warning::OtherFiles { count: n } => texts.invoke_other_files(count(*n)),
        Warning::UnreferencedAssets { count: n } => texts.invoke_unreferenced_assets(count(*n)),
        Warning::SensitiveNeedKey { count: n } => texts.invoke_sensitive_need_key(count(*n)),
        Warning::CannotDecrypt { title } => texts.invoke_cannot_decrypt(title.into()),
        Warning::SensitiveOmittedByExport { count: n } => {
            texts.invoke_sensitive_omitted_by_export(count_u64(*n))
        }
        Warning::SkippedByExport { count: n } => texts.invoke_skipped_by_export(count_u64(*n)),
        Warning::LossyText { name: n } => texts.invoke_lossy_text(name(n)),
        Warning::WindowsText { name: n } => texts.invoke_windows_text(name(n)),
        Warning::TooLarge { name: n, size } => {
            texts.invoke_too_large(name(n), size_text(window, *size).into())
        }
        Warning::Empty { name: n } => texts.invoke_empty(name(n)),
        Warning::Unreadable { name: n, .. } => texts.invoke_unreadable(name(n)),
        Warning::SymlinkSkipped { name: n } => texts.invoke_symlink_skipped(name(n)),
        Warning::NonTextSkipped { count: n } => texts.invoke_non_text_skipped(count(*n)),
        Warning::DeeperFoldersSkipped { count: n } => {
            texts.invoke_deeper_folders_skipped(count(*n))
        }
        Warning::Truncated { .. } => texts.invoke_truncated(),
        Warning::Note(note) => note_text(&texts, note, &count),
    };
    text.into()
}

/// The sentence for what an importer changed in one snippet or file.
fn note_text(
    texts: &ImportTexts<'_>,
    note: &Note,
    count: &dyn Fn(usize) -> i32,
) -> slint::SharedString {
    match note {
        Note::UnmappedVariables { label, tokens } => {
            texts.invoke_note_unmapped_variables(entry_label(texts, label), tokens.into())
        }
        Note::UnmappedEspansoVariables { label, tokens } => {
            texts.invoke_note_unmapped_espanso_variables(entry_label(texts, label), tokens.into())
        }
        Note::VariablesDoNotFit { label } => {
            texts.invoke_note_variables_do_not_fit(entry_label(texts, label))
        }
        Note::TriggerOnlyOne { label, triggers } => {
            texts.invoke_note_trigger_only_one(entry_label(texts, label), triggers.into())
        }
        Note::SwitchedOff { label } => texts.invoke_note_switched_off(entry_label(texts, label)),
        Note::DateShift { what } => texts.invoke_note_date_shift(entry_label(texts, what)),
        Note::DateLanguage { what, locale } => {
            texts.invoke_note_date_language(entry_label(texts, what), locale.into())
        }
        Note::AppFilter { what, apps } => {
            texts.invoke_note_app_filter(entry_label(texts, what), apps.into())
        }
        Note::LooseMatching { label } => {
            texts.invoke_note_loose_matching(entry_label(texts, label))
        }
        Note::CaseStyle { what } => texts.invoke_note_case_style(entry_label(texts, what)),
        Note::TriggerBadShape { label, triggers } => {
            texts.invoke_note_trigger_bad_shape(entry_label(texts, label), triggers.into())
        }
        Note::DisabledFile { name } => texts.invoke_note_disabled_file(name.into()),
        Note::NotAMatch { what } => texts.invoke_note_not_a_match(entry_label(texts, what)),
        Note::RegexTriggerOnly { what } => {
            texts.invoke_note_regex_trigger_only(entry_label(texts, what))
        }
        Note::NoTrigger { what } => texts.invoke_note_no_trigger(entry_label(texts, what)),
        Note::MarkupKept { what } => texts.invoke_note_markup_kept(entry_label(texts, what)),
        Note::NoText { what } => texts.invoke_note_no_text(entry_label(texts, what)),
        Note::DateFormat { what, format } => {
            texts.invoke_note_date_format(entry_label(texts, what), format.into())
        }
        Note::FormField { what, name } => {
            texts.invoke_note_form_field(entry_label(texts, what), name.into())
        }
        Note::ColumnsCut { file } => texts.invoke_note_columns_cut(file.into()),
        Note::TriggerTooShort { title, trigger } => {
            texts.invoke_note_trigger_too_short(title.into(), trigger.into())
        }
        Note::TriggerTaken { title, trigger } => {
            texts.invoke_note_trigger_taken(title.into(), trigger.into())
        }
        Note::TriggerOverlap {
            title,
            trigger,
            others,
        } => texts.invoke_note_trigger_overlap(title.into(), trigger.into(), others.into()),
        Note::FirstRowImported { file } => texts.invoke_note_first_row_imported(file.into()),
        Note::UnclosedQuote { file, row } => {
            texts.invoke_note_unclosed_quote(file.into(), count(*row))
        }
        Note::GroupsFolded { count: n, list } => {
            texts.invoke_note_groups_folded(count(*n), list.into())
        }
        Note::TriggerOnSensitive { item, trigger } => {
            texts.invoke_note_trigger_on_sensitive(item.into(), trigger.into())
        }
        Note::ClipsUnreadable { count: n } => texts.invoke_note_clips_unreadable(count(*n)),
        Note::SecretsLeftOut { count: n } => texts.invoke_note_secrets_left_out(count(*n)),
        Note::ListNamesCut { count: n } => texts.invoke_note_list_names_cut(count(*n)),
        Note::TitleCut {
            count: n,
            title_chars,
            source_chars,
        } => texts.invoke_note_title_cut(count(*n), count(*title_chars), count(*source_chars)),
    }
}

/// An entry's name as the importers wrote it, in the UI language: "entry N" and "Ditto clip N" read
/// "Clip N", and Espanso's "file.yml, match N" has its "match" translated.
fn entry_label(texts: &ImportTexts<'_>, name: &str) -> slint::SharedString {
    let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    if let Some(n) = numbered_label(name) {
        return texts.invoke_clip_name(count(n));
    }
    if let Some((file, n)) = name
        .rsplit_once(", match ")
        .and_then(|(file, n)| Some((file, n.parse::<usize>().ok()?)))
    {
        return texts.invoke_match_name(file.into(), count(n));
    }
    name.into()
}

/// The N in "entry N" or "Ditto clip N", the labels the importers give a clip without a title.
fn numbered_label(name: &str) -> Option<usize> {
    let digits = name
        .strip_prefix("entry ")
        .or_else(|| name.strip_prefix("Ditto clip "))?;
    digits.parse().ok()
}

/// The words for `message`, in the language selected for the UI. The sentences live in the UI
/// crate's `ToastTexts` global (Rust cannot reach the translation catalogs); `window` is any
/// window of the UI, through which the global is reached.
#[must_use]
#[allow(clippy::too_many_lines, reason = "one match arm per toast message")]
pub fn toast_text<C>(window: &C, message: &ToastMessage) -> String
where
    for<'a> ToastTexts<'a>: Global<'a, C>,
    for<'a> FormTexts<'a>: Global<'a, C>,
    for<'a> UnreadableTexts<'a>: Global<'a, C>,
{
    let t = ToastTexts::get(window);
    let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    let text = match message {
        ToastMessage::Pasted { item, app } => t.invoke_pasted(item.into(), app.into()),
        ToastMessage::PastedNotRestored { app } => t.invoke_pasted_not_restored(app.into()),
        ToastMessage::Copied => t.invoke_copied(),
        ToastMessage::CopiedWithout(gaps) => t.invoke_copied_without(
            count(gaps.sensitive),
            count(gaps.without_text),
            count(gaps.unreadable),
        ),
        ToastMessage::NothingCopied(gaps) => t.invoke_nothing_copied(
            count(gaps.sensitive),
            count(gaps.without_text),
            count(gaps.unreadable),
        ),
        ToastMessage::CopiedElevated { app } => t.invoke_copied_elevated(app.into()),
        ToastMessage::CopiedNothingFocused { app } => t.invoke_copied_nothing_focused(app.into()),
        ToastMessage::CopiedExcluded { app } => t.invoke_copied_excluded(app.into()),
        ToastMessage::CopiedTargetGone => t.invoke_copied_target_gone(),
        ToastMessage::CopiedPartlySent => t.invoke_copied_partly_sent(),
        ToastMessage::ClipboardBusy => t.invoke_clipboard_busy(),
        ToastMessage::TemplateBroken => t.invoke_template_broken(),
        ToastMessage::Locked => t.invoke_locked(),
        ToastMessage::Unlocked => t.invoke_unlocked(),
        ToastMessage::MasterPasswordSet => t.invoke_master_password_set(),
        ToastMessage::MasterPasswordChanged => t.invoke_master_password_changed(),
        ToastMessage::MasterPasswordRemoved => t.invoke_master_password_removed(),
        ToastMessage::MasterPasswordChangedNotOpen => t.invoke_master_password_changed_not_open(),
        ToastMessage::HelloTurnedOff => t.invoke_hello_turned_off(),
        ToastMessage::HelloNotTurnedOn => t.invoke_hello_not_turned_on(),
        ToastMessage::HelloEnrolFailed => t.invoke_hello_enrol_failed(),
        ToastMessage::MasterPasswordRemovedNotOpen => t.invoke_master_password_removed_not_open(),
        ToastMessage::LockedEditorClosed => t.invoke_locked_editor_closed(),
        ToastMessage::TypedTextLost { done } => {
            let said = t.invoke_typed_text_lost();
            match done {
                Some(done) => format!("{}\n{said}", toast_text(window, done)).into(),
                None => said,
            }
        }
        ToastMessage::ItemFileMissing => t.invoke_item_file_missing(),
        ToastMessage::SavedWithoutTags { list, tags } => t.invoke_saved_without_tags(
            list.into(),
            tags.join(", ").into(),
            i32::try_from(tags.len()).unwrap_or(i32::MAX),
        ),
        ToastMessage::LockedEditorKept => t.invoke_locked_editor_kept(),
        ToastMessage::UnlockedEditorWaits => t.invoke_unlocked_editor_waits(),
        ToastMessage::UnlockedUseAgain => t.invoke_unlocked_use_again(),
        ToastMessage::LockedFillClosed => t.invoke_locked_fill_closed(),
        ToastMessage::UnlockFirst => t.invoke_unlock_first(),
        ToastMessage::BackupNeedsPassword { count: n } => t.invoke_backup_needs_password(count(*n)),
        ToastMessage::BackupPasswordAccepted => t.invoke_backup_password_accepted(),
        ToastMessage::BackupPasswordLeft => t.invoke_backup_password_left(),
        ToastMessage::Saved { list } => t.invoke_saved(list.into()),
        ToastMessage::SavedFromClipboard { list } => t.invoke_saved_from_clipboard(list.into()),
        ToastMessage::NoColourOnClipboard => t.invoke_no_colour_on_clipboard(),
        ToastMessage::AlreadySaved { list } => t.invoke_already_saved(list.into()),
        ToastMessage::NameNotExact { name, hex } => {
            t.invoke_name_not_exact(name.into(), hex.into())
        }
        ToastMessage::SavedAgain { list, was_in } => {
            t.invoke_saved_again(list.into(), was_in.into())
        }
        ToastMessage::AddedTo { list, .. } => t.invoke_added_to(list.into()),
        ToastMessage::AddedFileText { list } => t.invoke_added_file_text(list.into()),
        ToastMessage::AddedSomeFiles { list } => t.invoke_added_some_files(list.into()),
        ToastMessage::AddedSomeFilesText { list } => t.invoke_added_some_files_text(list.into()),
        ToastMessage::FilesNotAdded => t.invoke_files_not_added(),
        ToastMessage::RefusedElevated => t.invoke_refused_elevated(),
        ToastMessage::FileMoved => t.invoke_file_moved(),
        ToastMessage::FilesTooLarge => t.invoke_files_too_large(),
        ToastMessage::TooManyFiles => t.invoke_too_many_files(),
        ToastMessage::NameTooLong { max } => {
            t.invoke_name_too_long(i32::try_from(*max).unwrap_or(i32::MAX))
        }
        ToastMessage::DropTo { list } => t.invoke_drop_to(list.into()),
        ToastMessage::LooksSecret => t.invoke_looks_secret(),
        ToastMessage::LooksSecretLocked => t.invoke_looks_secret_locked(),
        ToastMessage::PasteNotAddedEditorOpen => t.invoke_paste_not_added_editor_open(),
        ToastMessage::NothingToSave => t.invoke_nothing_to_save(),
        ToastMessage::NothingToCapture => t.invoke_nothing_to_capture(),
        ToastMessage::MasterNotChanged => t.invoke_master_not_changed(),
        ToastMessage::MasterReSealFailed => t.invoke_master_re_seal_failed(),
        ToastMessage::MasterItemsUnreadable { items } => unreadable_items(window, items, 1).into(),
        ToastMessage::ItemsNotEncrypted { done, items } => {
            let said = items_not_encrypted(window, items, 1);
            match done {
                Some(done) => format!("{}\n{said}", toast_text(window, done)).into(),
                None => said.into(),
            }
        }
        ToastMessage::PaletteCopied { count, how } => {
            let how = snipdeck_colour::PaletteCopy::ALL
                .iter()
                .position(|h| h == how)
                .unwrap_or(0);
            t.invoke_palette_copied(
                i32::try_from(*count).unwrap_or(i32::MAX),
                i32::try_from(how).unwrap_or(0),
            )
        }
        ToastMessage::TooLargeToSave => t.invoke_too_large_to_save(),
        ToastMessage::NoListToSave => t.invoke_no_list_to_save(),
        ToastMessage::NothingToPasteNext => t.invoke_nothing_to_paste_next(),
        ToastMessage::StackRunning => t.invoke_stack_running(),
        ToastMessage::StackMarked { chord } => {
            t.invoke_stack_marked(chord.as_deref().unwrap_or_default().into())
        }
        ToastMessage::StackCleared => t.invoke_stack_cleared(),
        ToastMessage::FormClosed => t.invoke_form_closed(),
        ToastMessage::TaskbarEdge => t.invoke_taskbar_edge(),
        ToastMessage::PasteNextAtStart => t.invoke_paste_next_at_start(),
        ToastMessage::PasteNextFinished => t.invoke_paste_next_finished(),
        ToastMessage::HotkeyInUse { chord } => t.invoke_hotkey_in_use(chord.into()),
        ToastMessage::HotkeyInvalid { chord } => t.invoke_hotkey_invalid(chord.into()),
        ToastMessage::HotkeyOwnAction { chord } => t.invoke_hotkey_own_action(chord.into()),
        ToastMessage::HotkeyRefused { chord, code } => {
            t.invoke_hotkey_refused(chord.into(), i32::try_from(*code).unwrap_or(i32::MAX))
        }
        ToastMessage::HotkeyUnavailable { chord } => t.invoke_hotkey_unavailable(chord.into()),
        ToastMessage::HotkeysFailed { chords } => t.invoke_hotkeys_failed(chords.into()),
        ToastMessage::ShortcutTip { action, state } => {
            use crate::toast::ShortcutState;
            let action = match action {
                HotkeyAction::TogglePanel => 0,
                HotkeyAction::Picker => 1,
                HotkeyAction::Capture => 2,
                HotkeyAction::PasteNext => 3,
                HotkeyAction::PasteBack => 4,
                HotkeyAction::PasteRestart => 5,
            };
            let (state, chord) = match state {
                ShortcutState::Set(chord) => (0, chord.as_str()),
                ShortcutState::NotSet => (1, ""),
                ShortcutState::Taken(chord) => (2, chord.as_str()),
                ShortcutState::NotWorking(chord) => (3, chord.as_str()),
            };
            t.invoke_shortcut_tip(action, state, chord.into())
        }
        ToastMessage::PanelHidden { chord } => {
            t.invoke_panel_hidden(chord.as_deref().unwrap_or_default().into())
        }
        ToastMessage::Failed => t.invoke_failed(),
        ToastMessage::UseFailed(cause) => t.invoke_use_failed(cause.code()),
        ToastMessage::WindowNotShown => t.invoke_window_not_shown(),
        ToastMessage::SettingsNotSaved => t.invoke_settings_not_saved(),
        ToastMessage::SettingsDamaged => t.invoke_settings_damaged(),
        ToastMessage::SettingsUnreadable => t.invoke_settings_unreadable(),
        ToastMessage::LibrarySetAside { folder, has_backup } => {
            t.invoke_library_set_aside(folder.into(), *has_backup)
        }
        ToastMessage::ClipboardWatchFailed => t.invoke_clipboard_watch_failed(),
        ToastMessage::ItemsTrashed { count: n } => t.invoke_items_trashed(count(*n)),
        ToastMessage::ListTrashed { name } => t.invoke_list_trashed(name.into()),
        ToastMessage::BoardTrashed { name } => t.invoke_board_trashed(name.into()),
        ToastMessage::BoardCleared { count: n, name } => {
            t.invoke_board_cleared(count(*n), name.into())
        }
        ToastMessage::ListRestored { name, kept_by } => match kept_by {
            Some(kept) => t.invoke_list_restored_kept(name.into(), kept.into()),
            None => t.invoke_list_restored(name.into()),
        },
        ToastMessage::ListRestoredItems { name, back, total } if back == total => {
            t.invoke_list_restored_items(name.into(), count(*total))
        }
        ToastMessage::ListRestoredItems { name, back, total } => t.invoke_list_restored_some(
            name.into(),
            count(*back),
            count(*total),
            count(total.saturating_sub(*back)),
        ),
        ToastMessage::Restored { count: n } => t.invoke_restored(count(*n)),
        ToastMessage::BoardRestored { name } => t.invoke_board_restored(name.into()),
        ToastMessage::RestoredWith {
            count: n,
            name,
            board: true,
        } => t.invoke_restored_with_board(count(*n), name.into()),
        ToastMessage::RestoredWith {
            count: n,
            name,
            board: false,
        } => t.invoke_restored_with_list(count(*n), name.into()),
        ToastMessage::Undone { action } => t.invoke_undone(action_word(&t, *action)),
        ToastMessage::GroupNeedsList => t.invoke_group_needs_list(),
        ToastMessage::GroupColourFilter => t.invoke_group_colour_filter(),
        ToastMessage::GroupNothing => t.invoke_group_nothing(),
        ToastMessage::GroupTooDeep => t.invoke_group_too_deep(),
        ToastMessage::TagDeleted { name } => t.invoke_tag_deleted(name.into()),
        ToastMessage::TagMerged { from, into } => t.invoke_tag_merged(from.into(), into.into()),
        ToastMessage::UndoStopped => t.invoke_undo_stopped(),
        ToastMessage::RecentDeleteKept => t.invoke_recent_delete_kept(),
        ToastMessage::UndoneAsText { action } => t.invoke_undone_as_text(action_word(&t, *action)),
        ToastMessage::HistoryStepLost => t.invoke_history_step_lost(),
        ToastMessage::AddAlreadyTrashed => t.invoke_add_already_trashed(),
        ToastMessage::Redone { action } => t.invoke_redone(action_word(&t, *action)),
        ToastMessage::ItemsMoved { count: n, list } => t.invoke_items_moved(count(*n), list.into()),
        ToastMessage::ItemPlaced { position, total } => {
            t.invoke_item_placed(count(*position), count(*total))
        }
        ToastMessage::DeletedForever { .. } => t.invoke_deleted_forever(),
        ToastMessage::TrashEmptied => t.invoke_trash_emptied(),
        ToastMessage::LibraryProblem => t.invoke_library_problem(),
        ToastMessage::CrashedLastTime => t.invoke_crashed_last_time(),
        ToastMessage::BackupMade => t.invoke_backup_made(),
        ToastMessage::BackupMadeSkipping { count: n, first } => {
            t.invoke_backup_made_skipping(count(*n), first.into())
        }
        ToastMessage::BackupShrunk { was, now } => t.invoke_backup_shrunk(count(*was), count(*now)),
        ToastMessage::ExportedSkipping {
            file,
            count: n,
            first,
        } => t.invoke_exported_skipping(file.into(), count(*n), first.into()),
        ToastMessage::ArchiveBusy => t.invoke_archive_busy(),
        ToastMessage::BackupFailed(cause) => t.invoke_backup_failed(cause.code()),
        ToastMessage::DailyBackupFailed(cause) => t.invoke_daily_backup_failed(cause.code()),
        ToastMessage::TrashPurgeFailed => t.invoke_trash_purge_failed(),
        ToastMessage::BackupRestored {
            items,
            in_trash,
            brought_back,
            mended,
            left_out,
        } => t.invoke_backup_restored(
            count(*items),
            count(*in_trash),
            left_out.map_or(0, |left| count(left.count)),
            left_out.map_or(0, |left| left_out_code(left.why)),
            count(*brought_back),
            count(*mended),
        ),
        ToastMessage::RestoreFailed(cause) => t.invoke_restore_failed(cause.code()),
        ToastMessage::DatabaseRebuilt {
            restored,
            recovered,
            kept,
            unreadable,
            missing_sensitive,
            left_out,
        } => t.invoke_database_rebuilt(
            count(*restored),
            count(*recovered),
            kept.into(),
            *unreadable,
            count(*missing_sensitive),
            left_out.map_or(0, |left| count(left.count)),
            left_out.map_or(0, |left| left_out_code(left.why)),
        ),
        ToastMessage::RebuildNeedsRestart => t.invoke_rebuild_needs_restart(),
        ToastMessage::RebuildUnfinished => t.invoke_rebuild_unfinished(),
        ToastMessage::ImageNotPasteable => t.invoke_image_not_pasteable(),
        ToastMessage::Imported { items } => t.invoke_imported(count(*items)),
        ToastMessage::ImportFailed(cause) => t.invoke_import_failed(cause.code()),
        ToastMessage::Exported { file } => t.invoke_exported(file.into()),
        ToastMessage::ExportFailed(cause) => t.invoke_export_failed(cause.code()),
        ToastMessage::LibraryErased => t.invoke_library_erased(),
        ToastMessage::EraseFailed => t.invoke_erase_failed(),
        ToastMessage::FolderNotOpened => t.invoke_folder_not_opened(),
        ToastMessage::LinkNotOpened => t.invoke_link_not_opened(),
        ToastMessage::AutostartFailed => t.invoke_autostart_failed(),
        ToastMessage::ExplorerMenuFailed => t.invoke_explorer_menu_failed(),
        ToastMessage::StoreDataReminder => t.invoke_store_data_reminder(),
        ToastMessage::DataFolderAtRisk { service } => t.invoke_data_folder_at_risk(service.into()),
        ToastMessage::AutostartSwitchedOff => t.invoke_autostart_switched_off(),
        ToastMessage::AutostartPolicy => t.invoke_autostart_policy(),
        ToastMessage::CannotOpenLog => t.invoke_cannot_open_log(),
        ToastMessage::TypingUnavailable => t.invoke_typing_unavailable(),
        ToastMessage::TriggerOverlaps { other } => t.invoke_trigger_overlaps(other.into()),
        ToastMessage::KeyUnavailable => t.invoke_key_unavailable(),
        ToastMessage::LibraryKeyNotOpened => t.invoke_library_key_not_opened(),
        ToastMessage::CopyKeyUnavailable => t.invoke_copy_key_unavailable(),
        ToastMessage::ItemGone => t.invoke_item_gone(),
        ToastMessage::ListGone => t.invoke_list_gone(),
        ToastMessage::StorageFailed => t.invoke_storage_failed(),
        ToastMessage::NotSaved => t.invoke_not_saved(),
        ToastMessage::NotOpened => t.invoke_not_opened(),
        ToastMessage::DraftNotSaved => t.invoke_draft_not_saved(),
        ToastMessage::ChangeFailed(cause) => t.invoke_change_failed(cause.code()),
        ToastMessage::LibraryBeingChecked => t.invoke_library_being_checked(),
        ToastMessage::DeleteFailed(cause) => t.invoke_delete_failed(cause.code()),
        ToastMessage::NotPastedWindowChanged => t.invoke_not_pasted_window_changed(),
        ToastMessage::PastedPartly => t.invoke_pasted_partly(),
        ToastMessage::ClipboardNotPutBack => t.invoke_clipboard_not_put_back(),
        ToastMessage::ScreenshotFailed => t.invoke_screenshot_failed(),
        ToastMessage::ThemeSet(theme) => t.invoke_theme_set(match theme {
            Theme::System => 0,
            Theme::Light => 1,
            Theme::Dark => 2,
        }),
        ToastMessage::PanelOnTop(on) => t.invoke_panel_on_top(*on),
        ToastMessage::Pinned { on, count } => {
            t.invoke_pinned(*on, i32::try_from(*count).unwrap_or(i32::MAX))
        }
        ToastMessage::Duplicated => t.invoke_duplicated(),
        ToastMessage::NoTemplate(why) => t.invoke_no_template(match why {
            NoTemplate::NotText => 0,
            NoTemplate::Same => 1,
            NoTemplate::TooDifferent => 2,
            NoTemplate::TooLong => 3,
            NoTemplate::EditorOpen => 4,
        }),
        ToastMessage::ListAdded => t.invoke_list_added(),
        ToastMessage::ListSaved => t.invoke_list_saved(),
        ToastMessage::SwitchToManual { .. } => t.invoke_switch_to_manual(),
        ToastMessage::SettingsReset => t.invoke_settings_reset(),
        ToastMessage::BoardSaved => t.invoke_board_saved(),
        ToastMessage::RecentDeleted => t.invoke_recent_deleted(),
        ToastMessage::RecentCleared => t.invoke_recent_cleared(),
        ToastMessage::ExportedSome {
            file,
            written,
            total,
        } => t.invoke_exported_some(file.into(), count(*written), count(*total)),
        ToastMessage::ItemsTagged { count: n, added } => t.invoke_items_tagged(count(*n), *added),
        ToastMessage::PickerRecentsCleared => t.invoke_picker_recents_cleared(),
        ToastMessage::ColourRecentsCleared => t.invoke_colour_recents_cleared(),
        ToastMessage::SavedColoursTrashed { count: n } => t.invoke_saved_colours_trashed(count(*n)),
        ToastMessage::DockSet(edge) => t.invoke_dock_set(match edge {
            None => 0,
            Some(DockEdge::Left) => 1,
            Some(DockEdge::Right) => 2,
            Some(DockEdge::Top) => 3,
            Some(DockEdge::Bottom) => 4,
        }),
        ToastMessage::NotRefreshed => t.invoke_not_refreshed(),
        ToastMessage::IconNotAddable => t.invoke_icon_not_addable(),
        ToastMessage::IconSaved { name } => t.invoke_icon_saved(name.into()),
        ToastMessage::EyedropFailed => t.invoke_eyedrop_failed(),
        ToastMessage::EyedropHdr { hex } => t.invoke_eyedrop_hdr(hex.into()),
        ToastMessage::EyedropHdrCopied { hex } => t.invoke_eyedrop_hdr_copied(hex.into()),
        ToastMessage::EyedropRefused => t.invoke_eyedrop_refused(),
        ToastMessage::EyedropEnded { timed_out } => t.invoke_eyedrop_ended(*timed_out),
        ToastMessage::EyedropKeysBusy { keys } => {
            use snipdeck_platform::eyedrop::KeyName;
            let names: Vec<String> = keys
                .iter()
                .map(|key| {
                    t.invoke_eyedrop_key(match key {
                        KeyName::Escape => 0,
                        KeyName::Enter => 1,
                        KeyName::Space => 2,
                        KeyName::Left => 3,
                        KeyName::Right => 4,
                        KeyName::Up => 5,
                        KeyName::Down => 6,
                        KeyName::Plus => 7,
                        KeyName::Minus => 8,
                        KeyName::Aperture => 9,
                    })
                    .to_string()
                })
                .collect();
            t.invoke_eyedrop_keys_busy(names.join(", ").into())
        }
    };
    text.into()
}

/// The names of the interface languages Settings offers, each in its own language, after
/// "Follow Windows". The tags are in [`LANGUAGE_TAGS`], in the same order.
pub const LANGUAGE_NAMES: [&str; 7] = [
    "English",
    "Espa\u{f1}ol",
    "Deutsch",
    "Fran\u{e7}ais",
    "Portugu\u{ea}s (Brasil)",
    "\u{65e5}\u{672c}\u{8a9e}",
    "\u{7b80}\u{4f53}\u{4e2d}\u{6587}",
];

/// The locale tags of [`LANGUAGE_NAMES`] (`settings.language`).
pub const LANGUAGE_TAGS: [&str; 7] = ["en", "es", "de", "fr", "pt-BR", "ja", "zh-Hans"];

/// The words of an action in the undo history ("delete", "move"), in the UI's language.
fn action_word(t: &ToastTexts<'_>, action: crate::history::Action) -> slint::SharedString {
    t.invoke_action_word(action.code())
}

/// The tooltip and accessible name of the Undo button: "Undo delete (Ctrl+Z)", or "Nothing to
/// undo" when `action` is `None`.
#[must_use]
pub fn undo_tip<C>(window: &C, action: Option<crate::history::Action>) -> String
where
    for<'a> ToastTexts<'a>: Global<'a, C>,
{
    let t = ToastTexts::get(window);
    let word = action.map(|a| action_word(&t, a)).unwrap_or_default();
    t.invoke_undo_tip(word).into()
}

/// The tooltip and accessible name of the Redo button: "Redo delete (Ctrl+Y)".
#[must_use]
pub fn redo_tip<C>(window: &C, action: Option<crate::history::Action>) -> String
where
    for<'a> ToastTexts<'a>: Global<'a, C>,
{
    let t = ToastTexts::get(window);
    let word = action.map(|a| action_word(&t, a)).unwrap_or_default();
    t.invoke_redo_tip(word).into()
}

/// The label of a toast's Edit button, in the language shown. `window` is any window of the UI.
#[must_use]
pub fn toast_edit_label<C>(window: &C, toast: &crate::controller::ToastView) -> String
where
    for<'a> ToastTexts<'a>: Global<'a, C>,
{
    let t = ToastTexts::get(window);
    if matches!(toast.message, ToastMessage::SavedFromClipboard { .. }) {
        t.invoke_show_button().into()
    } else {
        t.invoke_edit_button().into()
    }
}

/// Why an import could not be previewed, in words for the page, in the language selected for the
/// UI (the sentences are in the `ImportTexts` global; `window` is the Settings page).
#[must_use]
pub fn import_problem_text(
    window: &SettingsPage,
    problem: crate::controller::ImportProblem,
) -> String {
    use crate::controller::{ImportKind, ImportProblem};
    let texts = ImportTexts::get(window);
    match problem {
        ImportProblem::Unreadable => texts.invoke_problem_unreadable(),
        ImportProblem::NotThisKind(ImportKind::Snipdeck) => texts.invoke_problem_not_snipdeck(),
        ImportProblem::NotThisKind(ImportKind::Ditto) => texts.invoke_problem_not_ditto(),
        ImportProblem::NotThisKind(ImportKind::CopyQ) => texts.invoke_problem_not_copyq(),
        ImportProblem::NotThisKind(ImportKind::Folder) => texts.invoke_problem_not_folder(),
        ImportProblem::NotThisKind(ImportKind::Espanso) => texts.invoke_problem_not_espanso(),
        ImportProblem::NotThisKind(ImportKind::Beeftext) => texts.invoke_problem_not_beeftext(),
        ImportProblem::NotThisKind(ImportKind::TextExpander) => {
            texts.invoke_problem_not_textexpander()
        }
        ImportProblem::NotThisKind(ImportKind::PhraseExpress) => {
            texts.invoke_problem_not_phraseexpress()
        }
        ImportProblem::TooNew => texts.invoke_problem_too_new(),
        ImportProblem::InUse => texts.invoke_problem_in_use(),
        ImportProblem::HistoryOff => texts.invoke_problem_history_off(),
        ImportProblem::HistoryUnavailable => texts.invoke_problem_history_unavailable(),
        ImportProblem::HistoryEmpty => texts.invoke_problem_history_empty(),
        ImportProblem::LibraryFiles => texts.invoke_problem_library_files(),
        ImportProblem::Failed => texts.invoke_problem_failed(),
    }
    .into()
}

/// The name the import preview gives the Windows clipboard history, in the UI's language.
#[must_use]
pub fn history_source_name(window: &SettingsPage) -> String {
    ImportTexts::get(window).invoke_history_name().into()
}

/// The label of `toast`'s button in the language shown ("Undo", "Open log", "Switch"); empty when
/// it has none. `window` is any window of the UI.
#[must_use]
pub fn toast_button_text<C>(window: &C, toast: &crate::controller::ToastView) -> String
where
    for<'a> ToastTexts<'a>: Global<'a, C>,
{
    let t = ToastTexts::get(window);
    if toast.undo {
        t.invoke_undo_button().into()
    } else if toast.open_log {
        t.invoke_open_log_button().into()
    } else if matches!(
        toast.message,
        ToastMessage::SettingsReset
            | ToastMessage::StackCleared
            | ToastMessage::ColourRecentsCleared
    ) {
        t.invoke_undo_button().into()
    } else if matches!(toast.message, ToastMessage::SwitchToManual { .. }) {
        t.invoke_switch_button().into()
    } else {
        String::new()
    }
}

/// The Main window's item-use button: "Use" where a click pastes, "Copy" where it cannot.
/// `window` is any window of the UI, through which the `MenuTexts` global is reached.
#[must_use]
pub fn use_label_text<C>(window: &C, label: crate::panel::UseLabel) -> String
where
    for<'a> MenuTexts<'a>: Global<'a, C>,
{
    let t = MenuTexts::get(window);
    match label {
        crate::panel::UseLabel::Paste => t.invoke_item_use(),
        crate::panel::UseLabel::Copy => t.invoke_item_copy(),
    }
    .into()
}

/// The "Paste stack" row while nothing is marked: it is disabled, and says why.
#[must_use]
pub fn paste_stack_idle_text(window: &PanelWindow) -> String {
    MenuTexts::get(window).invoke_app_paste_stack_idle().into()
}

/// The words of a row of the Panel's kebab menu. The dock row reads "Undock the Panel" while the
/// Panel is `docked`, else it names the edge it would dock to (`dock_target`).
#[must_use]
pub fn app_menu_text(
    window: &PanelWindow,
    entry: crate::controller::AppMenuEntry,
    docked: bool,
    dock_target: Option<DockEdge>,
) -> String {
    use crate::controller::{AppGroup, AppMenuEntry};
    let t = MenuTexts::get(window);
    match entry {
        AppMenuEntry::PasteStack => t.invoke_app_paste_stack(),
        AppMenuEntry::Open => t.invoke_app_open(),
        AppMenuEntry::Commands => t.invoke_app_commands(),
        AppMenuEntry::NewSnippet => t.invoke_app_new_snippet(),
        AppMenuEntry::Screenshot => t.invoke_app_screenshot(),
        AppMenuEntry::Settings => t.invoke_app_settings(),
        AppMenuEntry::Dock if docked => t.invoke_app_undock(),
        AppMenuEntry::Dock => match dock_target {
            Some(DockEdge::Left) => t.invoke_app_dock_left(),
            Some(DockEdge::Right) => t.invoke_app_dock_right(),
            Some(DockEdge::Top) => t.invoke_app_dock_top(),
            Some(DockEdge::Bottom) => t.invoke_app_dock_bottom(),
            None => t.invoke_app_dock(),
        },
        AppMenuEntry::PauseHotkeys => t.invoke_app_pause_hotkeys(),
        AppMenuEntry::LockNow => t.invoke_app_lock_now(),
        AppMenuEntry::KeepOnTop => t.invoke_app_keep_on_top(),
        AppMenuEntry::SelectOrDelete => t.invoke_app_select_or_delete(),
        AppMenuEntry::MoveFrame => t.invoke_app_move_frame(),
        AppMenuEntry::SizeFrame => t.invoke_app_size_frame(),
        AppMenuEntry::ResetGeometry => t.invoke_app_reset_geometry(),
        AppMenuEntry::Undo | AppMenuEntry::Redo | AppMenuEntry::Separator => return String::new(),
        AppMenuEntry::Troubleshoot => t.invoke_app_troubleshoot(),
        AppMenuEntry::UserGuide => t.invoke_app_user_guide(),
        AppMenuEntry::Shortcuts => t.invoke_app_shortcuts(),
        AppMenuEntry::Tips => t.invoke_app_tips(),
        AppMenuEntry::About => t.invoke_app_about(),
        AppMenuEntry::Quit => t.invoke_app_quit(),
        AppMenuEntry::Group(AppGroup::Window) => t.invoke_app_group_window(),
        AppMenuEntry::Group(AppGroup::Help) => t.invoke_app_group_help(),
    }
    .into()
}

/// The shortcut shown beside a row of the Panel's kebab menu; empty where the row has none.
#[must_use]
pub const fn app_menu_shortcut(entry: crate::controller::AppMenuEntry) -> &'static str {
    use crate::controller::AppMenuEntry;
    match entry {
        AppMenuEntry::Settings => "Ctrl+,",
        AppMenuEntry::Commands => "Ctrl+K",
        AppMenuEntry::UserGuide => "F1",
        AppMenuEntry::Shortcuts => "Ctrl+/",
        _ => "",
    }
}

/// The shortcut shown beside a row of the Panel's item menu; empty where the row has none.
#[must_use]
pub const fn item_menu_shortcut(entry: crate::controller::ItemMenuEntry) -> &'static str {
    use crate::controller::ItemMenuEntry;
    match entry {
        ItemMenuEntry::Use | ItemMenuEntry::ToggleGroup { .. } => "Enter",
        ItemMenuEntry::Copy => "Shift+Enter",
        ItemMenuEntry::Edit => "Ctrl+E",
        ItemMenuEntry::Duplicate => "Ctrl+D",
        ItemMenuEntry::Pin { .. } => "Ctrl+P",
        ItemMenuEntry::Trash => "Del",
        ItemMenuEntry::GroupUp { .. } => "Alt+Up",
        ItemMenuEntry::GroupDown { .. } => "Alt+Down",
        ItemMenuEntry::Group => "Ctrl+G",
        ItemMenuEntry::Rename | ItemMenuEntry::RenameGroup => "F2",
        ItemMenuEntry::Ungroup
        | ItemMenuEntry::DeleteGroup
        | ItemMenuEntry::Stack { .. }
        | ItemMenuEntry::PasteAs
        | ItemMenuEntry::OpenInColours
        | ItemMenuEntry::Palette
        | ItemMenuEntry::MoveTo
        | ItemMenuEntry::Colour
        | ItemMenuEntry::Tags
        | ItemMenuEntry::Sensitive { .. }
        | ItemMenuEntry::Separator => "",
    }
}

/// The words of a row of the Panel's item menu. `window` is the Panel, through which
/// `MenuTexts` is reached.
#[must_use]
pub fn item_menu_label(window: &PanelWindow, entry: crate::controller::ItemMenuEntry) -> String {
    use crate::controller::ItemMenuEntry;
    let t = MenuTexts::get(window);
    match entry {
        ItemMenuEntry::Use => t.invoke_item_use(),
        ItemMenuEntry::Copy => t.invoke_item_copy(),
        ItemMenuEntry::PasteAs => t.invoke_item_paste_as(),
        ItemMenuEntry::OpenInColours => t.invoke_item_open_in_colours(),
        ItemMenuEntry::Palette => t.invoke_item_palette(),
        ItemMenuEntry::Edit => t.invoke_item_edit(),
        ItemMenuEntry::Rename => t.invoke_item_rename(),
        ItemMenuEntry::Duplicate => t.invoke_item_duplicate(),
        ItemMenuEntry::Pin { pinned: false } => t.invoke_item_pin(),
        ItemMenuEntry::Pin { pinned: true } => t.invoke_item_unpin(),
        ItemMenuEntry::Stack { marked: false } => t.invoke_item_stack_add(),
        ItemMenuEntry::Stack { marked: true } => t.invoke_item_stack_remove(),
        ItemMenuEntry::Trash => t.invoke_item_trash(),
        ItemMenuEntry::MoveTo => t.invoke_item_move_to(),
        ItemMenuEntry::Colour => t.invoke_item_colour(),
        ItemMenuEntry::Tags => t.invoke_item_tags(),
        ItemMenuEntry::Sensitive { .. } => t.invoke_item_sensitive(),
        ItemMenuEntry::Group => t.invoke_item_group(),
        ItemMenuEntry::RenameGroup => t.invoke_group_rename(),
        ItemMenuEntry::ToggleGroup { folded: false } => t.invoke_group_fold(),
        ItemMenuEntry::ToggleGroup { folded: true } => t.invoke_group_open(),
        ItemMenuEntry::GroupUp { .. } => t.invoke_group_move_up(),
        ItemMenuEntry::GroupDown { .. } => t.invoke_group_move_down(),
        ItemMenuEntry::Ungroup => t.invoke_group_ungroup(),
        ItemMenuEntry::DeleteGroup => t.invoke_group_delete(),
        ItemMenuEntry::Separator => return String::new(),
    }
    .into()
}

/// A row of the palette menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteChoice {
    /// "Copy all as …".
    Copy(snipdeck_colour::PaletteCopy),
    /// "Export …".
    Export(snipdeck_colour::PaletteFile),
    /// "Contrast grid".
    Grid,
    /// "Shades of a colour…".
    Shades,
}

/// The words of a row of the palette menu.
#[must_use]
pub fn palette_choice(window: &PanelWindow, choice: PaletteChoice) -> String {
    use snipdeck_colour::{PaletteCopy, PaletteFile};
    let t = MenuTexts::get(window);
    let index = match choice {
        PaletteChoice::Copy(PaletteCopy::Hex) => 0,
        PaletteChoice::Copy(PaletteCopy::Css) => 1,
        PaletteChoice::Copy(PaletteCopy::Scss) => 2,
        PaletteChoice::Copy(PaletteCopy::Json) => 3,
        PaletteChoice::Copy(PaletteCopy::Tailwind) => 4,
        PaletteChoice::Copy(PaletteCopy::Comma) => 5,
        PaletteChoice::Export(PaletteFile::Png) => 6,
        PaletteChoice::Export(PaletteFile::Gpl) => 7,
        PaletteChoice::Export(PaletteFile::Txt) => 8,
        PaletteChoice::Grid => 9,
        PaletteChoice::Shades => 10,
    };
    t.invoke_palette_choice(index).into()
}

/// What the Panel viewer shows of a palette's contrast grid, in the window's words.
pub struct GridWords {
    /// The viewer's title.
    pub title: String,
    /// The lines above the grid.
    pub note: String,
    /// Each pair of the grid, row by row.
    pub cells: Vec<snipdeck_ui::GridCell>,
}

/// `number` (written with a `.`, as `ratio_text` does) in the language's decimal mark.
/// `sample` is the translation of "1.5": the character between the digits is the mark. A sample
/// that does not look like that leaves the point.
#[must_use]
pub fn with_decimal_mark(number: &str, sample: &str) -> String {
    let mut chars = sample.chars();
    match (chars.next(), chars.next(), chars.next(), chars.next()) {
        (Some(one), Some(mark), Some(five), None)
            if one.is_ascii_digit() && five.is_ascii_digit() && !mark.is_alphanumeric() =>
        {
            number.replace('.', &mark.to_string())
        }
        _ => number.to_owned(),
    }
}

/// The title, note and cells of the contrast grid of the palette named `name`.
#[must_use]
pub fn palette_grid_words(
    window: &PanelWindow,
    name: &str,
    grid: &snipdeck_colour::ContrastGrid,
) -> GridWords {
    use snipdeck_colour::{Level, ratio_text};
    let t = MenuTexts::get(window);
    let n = grid.colours.len();
    let mut note = vec![
        t.invoke_palette_grid_heading().to_string(),
        t.invoke_palette_grid_legend().to_string(),
    ];
    if grid.translucent {
        note.push(t.invoke_palette_grid_translucent().to_string());
    }
    if grid.total > n {
        let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        note.push(
            t.invoke_palette_grid_cut(count(n), count(grid.total))
                .to_string(),
        );
    }
    let colour = |c: snipdeck_colour::Rgba8| slint::Color::from_argb_u8(c.a, c.r, c.g, c.b);
    let cells = (0..n)
        .flat_map(|fg| (0..n).map(move |bg| (fg, bg)))
        .map(|(fg, bg)| {
            let ratio = grid.ratio(fg, bg).unwrap_or(1.0);
            let level = Level::of(ratio);
            let ratio = with_decimal_mark(&ratio_text(ratio), &t.invoke_decimal_mark_sample());
            let speak = t.invoke_palette_grid_speak(
                grid.colours[fg].to_hex().into(),
                grid.colours[bg].to_hex().into(),
                ratio.as_str().into(),
                match level {
                    Level::Aaa => 0,
                    Level::Aa => 1,
                    Level::Large => 2,
                    Level::Fail => 3,
                },
            );
            snipdeck_ui::GridCell {
                fg: colour(grid.colours[fg]),
                bg: colour(grid.colours[bg]),
                ratio: ratio.into(),
                code: level.code().into(),
                speak,
            }
        })
        .collect();
    GridWords {
        title: t.invoke_palette_grid_title(name.into()).into(),
        note: note.join("\n"),
        cells,
    }
}

/// The words of a "Paste as..." choice.
#[must_use]
pub fn transform_name(
    window: &PanelWindow,
    transform: snipdeck_core::template::transform::Transform,
) -> String {
    let t = MenuTexts::get(window);
    match transform {
        Transform::Plain => t.invoke_paste_as_plain(),
        Transform::Upper => t.invoke_paste_as_upper(),
        Transform::Lower => t.invoke_paste_as_lower(),
        Transform::Title => t.invoke_paste_as_title(),
        Transform::Trimmed => t.invoke_paste_as_trimmed(),
        Transform::Slug => t.invoke_paste_as_slug(),
        Transform::Sentence => t.invoke_paste_as_sentence(),
        Transform::Camel => t.invoke_paste_as_camel(),
        Transform::Snake => t.invoke_paste_as_snake(),
        Transform::UrlEncode => t.invoke_paste_as_urlencode(),
        Transform::FirstWord => t.invoke_paste_as_firstword(),
        Transform::LastWord => t.invoke_paste_as_lastword(),
        Transform::Json => t.invoke_paste_as_json(),
        Transform::Quote => t.invoke_paste_as_quote(),
        Transform::Code => t.invoke_paste_as_code(),
    }
    .into()
}

/// A row of the Symbols cell menu, worded and with its shortcut.
#[must_use]
pub fn symbol_menu_entry(
    window: &PanelWindow,
    entry: &crate::controller::SymbolMenuEntry,
) -> snipdeck_ui::MenuEntry {
    use crate::controller::SymbolMenuEntry;
    let t = MenuTexts::get(window);
    let (text, shortcut, disabled) = match entry {
        SymbolMenuEntry::Paste => (t.invoke_symbol_paste(), "Enter", false),
        SymbolMenuEntry::Copy => (t.invoke_item_copy(), "Shift+Enter", false),
        SymbolMenuEntry::AddToList { list, enabled } => (
            list.as_deref().map_or_else(
                || t.invoke_symbol_add_no_list(),
                |name| t.invoke_symbol_add(name.into()),
            ),
            "Ctrl+S",
            !enabled,
        ),
        SymbolMenuEntry::CopySvg => (t.invoke_symbol_copy_svg(), "", false),
        SymbolMenuEntry::CopyPng => (t.invoke_symbol_copy_png(), "", false),
        SymbolMenuEntry::SaveAsSvg => (t.invoke_symbol_save_svg(), "", false),
        SymbolMenuEntry::SaveAsPng => (t.invoke_symbol_save_png(), "", false),
        SymbolMenuEntry::PngSize(px) => (
            t.invoke_symbol_png_size(i32::try_from(*px).unwrap_or(0)),
            "",
            false,
        ),
        SymbolMenuEntry::PngInk { dark } => (t.invoke_symbol_png_ink(*dark), "", false),
        SymbolMenuEntry::Tone(n) => (t.invoke_symbol_tone(i32::from(*n)), "", false),
        SymbolMenuEntry::Separator => {
            return snipdeck_ui::MenuEntry {
                separator: true,
                ..Default::default()
            };
        }
    };
    snipdeck_ui::MenuEntry {
        text,
        shortcut: shortcut.into(),
        disabled,
        ..Default::default()
    }
}

/// The words of a board menu entry.
#[must_use]
pub fn board_menu_text<C>(window: &C, entry: &crate::controller::BoardMenuEntry) -> String
where
    for<'a> MenuTexts<'a>: Global<'a, C>,
{
    use crate::controller::BoardMenuEntry;
    let t = MenuTexts::get(window);
    match entry {
        BoardMenuEntry::Board { name, .. } => return name.clone(),
        BoardMenuEntry::Separator => return String::new(),
        BoardMenuEntry::New => t.invoke_board_new(),
        BoardMenuEntry::Manage => t.invoke_board_manage(),
        BoardMenuEntry::Clear { .. } => t.invoke_board_clear(),
        BoardMenuEntry::AllBoards { .. } => t.invoke_board_all(),
    }
    .into()
}

/// A count as the `int` a Slint function takes.
fn int<T: TryInto<i32>>(n: T) -> i32 {
    n.try_into().unwrap_or(i32::MAX)
}

/// Why an editor refuses a name, in words.
#[must_use]
pub fn name_error_text<C>(window: &C, error: &crate::main_window::NameError) -> String
where
    for<'a> FormTexts<'a>: Global<'a, C>,
{
    use crate::main_window::NameError;
    let t = FormTexts::get(window);
    match error {
        NameError::Empty => t.invoke_name_empty(),
        NameError::TooLong { max } => t.invoke_name_too_long(int(*max)),
        NameError::ControlChar => t.invoke_name_control_char(),
        NameError::Taken => t.invoke_board_name_taken(),
        NameError::ListTaken => t.invoke_list_name_taken(),
    }
    .into()
}

/// Why the Tag manager refuses a new tag name, in words.
#[must_use]
pub fn tag_rename_error_text<C>(window: &C, error: &crate::controller::TagRenameError) -> String
where
    for<'a> FormTexts<'a>: Global<'a, C>,
{
    use crate::controller::TagRenameError;
    let t = FormTexts::get(window);
    match error {
        TagRenameError::Name(name) => name_error_text(window, name),
        TagRenameError::Exists => t.invoke_tag_exists().into(),
        TagRenameError::Failed => t.invoke_tag_rename_failed().into(),
    }
}

/// The reason a board cannot be deleted, in words.
#[must_use]
pub fn delete_hint_text<C>(window: &C, hint: crate::main_window::DeleteHint) -> String
where
    for<'a> FormTexts<'a>: Global<'a, C>,
{
    match hint {
        crate::main_window::DeleteHint::LastBoard => {
            FormTexts::get(window).invoke_last_board().into()
        }
        crate::main_window::DeleteHint::HomeBoard => {
            FormTexts::get(window).invoke_home_board().into()
        }
    }
}

/// A size for people: "800 bytes", "12 KB", "2.4 MB".
#[must_use]
pub fn size_text<C>(window: &C, bytes: u64) -> String
where
    for<'a> FormTexts<'a>: Global<'a, C>,
{
    const KB: u64 = 1024;
    const MB: u64 = 1024 * 1024;
    let t = FormTexts::get(window);
    if bytes < KB {
        t.invoke_size_bytes(int(bytes))
    } else if bytes < MB {
        t.invoke_size_kb(int(bytes / KB))
    } else {
        let tenths = bytes.saturating_mul(10) / MB;
        t.invoke_size_mb(int(tenths / 10), int(tenths % 10))
    }
    .into()
}

/// What the item editor shows as the name of an existing Image or File item.
#[must_use]
pub fn attachment_name_text<C>(window: &C, attachment: &AttachmentView) -> String
where
    for<'a> FormTexts<'a>: Global<'a, C>,
{
    let t = FormTexts::get(window);
    match attachment.kind {
        ItemKind::Image => t.invoke_attachment_picture().into(),
        _ if attachment.files > 1 => t
            .invoke_attachment_and_more(attachment.name.as_str().into(), int(attachment.files - 1))
            .into(),
        _ => attachment.name.clone(),
    }
}

/// What the item editor shows under the name of an existing Image or File item.
#[must_use]
pub fn attachment_detail_text<C>(window: &C, attachment: &AttachmentView) -> String
where
    for<'a> FormTexts<'a>: Global<'a, C>,
{
    let t = FormTexts::get(window);
    let size = size_text(window, attachment.bytes);
    match (attachment.kind, attachment.dimensions) {
        (ItemKind::Image, Some((w, h))) => t
            .invoke_attachment_image_dimensions(int(w), int(h), size.into())
            .into(),
        (ItemKind::Image, None) => t.invoke_attachment_image(size.into()).into(),
        _ if attachment.files > 1 => t
            .invoke_attachment_files(int(attachment.files), size.into())
            .into(),
        _ => size,
    }
}

/// A word or a few: letters, digits, spaces, `_` and `-`, so it can stand as a field name.
fn is_plain_name(s: &str) -> bool {
    !s.trim().is_empty()
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-'))
}

/// The form to type for a choice that has no options: the one the user began.
fn options_example(choose: bool) -> &'static str {
    if choose {
        "{choose:Name|a|b}"
    } else {
        "{choice:Name|a|b}"
    }
}

/// What is wrong with a template, in the language selected for the UI (the sentences are in the
/// `TemplateTexts` global). The result has no final full stop: "This template can’t be read: {}."
/// adds it. The syntax of a placeholder is passed in as it is written, never translated.
#[must_use]
pub fn template_problem_text<C>(window: &C, problem: &TemplateProblem) -> String
where
    for<'a> TemplateTexts<'a>: Global<'a, C>,
{
    use TemplateErrorKind as K;
    fn code(s: &str) -> slint::SharedString {
        format!("“{s}”").into()
    }
    let t = TemplateTexts::get(window);
    let kind = match problem {
        TemplateProblem::Sensitive => return t.invoke_sensitive().into(),
        TemplateProblem::Parse(kind) | TemplateProblem::ParseAt(kind, _) => kind,
    };
    let text = match kind {
        K::UnmatchedClose => t.invoke_unmatched_close(code("}"), code("}}")),
        K::Unterminated => t.invoke_unterminated(code("{"), code("{{")),
        K::EmptyPlaceholder => t.invoke_empty_placeholder(code("{}"), code("{{"), code("}}")),
        K::EmptyName => t.invoke_empty_name(code("{field:Name}")),
        K::UnclosedSection => t.invoke_unclosed_section(code("{optional:…}"), code("{/optional}")),
        K::NestedSection => t.invoke_nested_section(),
        K::UnmatchedSectionEnd => t.invoke_unmatched_section_end(code("{/optional}")),
        K::NoOptions { choose } => t.invoke_no_options(code(options_example(*choose))),
        K::EmptyOption => t.invoke_empty_option(),
        K::DuplicateOption { option } => t.invoke_duplicate_option(code(option)),
        K::TooManyParts => t.invoke_too_many_parts(code("{field:Name|default}"), code("\\|")),
        K::TwoStartOptions => t.invoke_two_start_options(code("*")),
        K::DuplicateCursor => t.invoke_duplicate_cursor(code("{cursor}")),
        K::TrailingPercent => t.invoke_trailing_percent(code("%"), code("%%")),
        K::Unknown { found, suggestion } => {
            let raw_found = found.as_str();
            let found = code(&format!("{{{found}}}"));
            let help = t.invoke_braces_help(PLACEHOLDER_LIST.into(), code("{{"), code("}}"));
            match suggestion {
                Some(keyword) => t.invoke_unknown_suggest(found, code(usage(keyword)), help),
                // `{name}` is most likely a value to ask for, which is written `{field:name}`.
                None if is_plain_name(raw_found) => {
                    t.invoke_unknown_suggest(found, code(&format!("{{field:{raw_found}}}")), help)
                }
                None => t.invoke_unknown(found, help),
            }
        }
        K::UnexpectedArgument { placeholder } => {
            t.invoke_unexpected_argument(code(&format!("{{{placeholder}}}")))
        }
        K::MissingArgument { placeholder } => {
            t.invoke_missing_argument(code(placeholder), code(usage(placeholder)))
        }
        K::ConflictingPrompt { name } => t.invoke_conflicting_prompt(code(name)),
        K::TooManyPrompts { max } => t.invoke_too_many_prompts(int(*max)),
        K::BadOffset => t.invoke_bad_offset(code("+3d"), code("-90min")),
        K::UnknownOffsetUnit { found, hint } => {
            let hint = match hint {
                UnitHint::MonthOrMinute => 0,
                UnitHint::Days => 1,
                UnitHint::Weeks => 2,
                UnitHint::Months => 3,
                UnitHint::Years => 4,
                UnitHint::Hours => 5,
                UnitHint::Minutes => 6,
                UnitHint::AnyUnit => 7,
            };
            t.invoke_unknown_offset_unit(code(found), hint)
        }
        K::OffsetOutOfRange { unit, max } => {
            t.invoke_offset_out_of_range(code(unit), max.to_string().into())
        }
        K::TooManyOffsets { max } => t.invoke_too_many_offsets(int(*max)),
        K::UnknownFormatSpecifier { specifier } => t.invoke_unknown_format_specifier(
            code(&format!("%{specifier}")),
            FORMAT_SPECIFIERS.into(),
        ),
        K::UnknownKey { found } => {
            t.invoke_unknown_key(code(found), code("{key:tab}"), code("{key:enter}"))
        }
        K::CursorBeforeKey => t.invoke_cursor_before_key(code("{cursor}"), code("{key:…}")),
        K::BadClipboardPosition { max } => {
            t.invoke_bad_clipboard_position(code("{clipboard:N}"), int(*max))
        }
        K::UnknownTransform { found } => {
            t.invoke_unknown_transform(code(found), Transform::keyword_list().into())
        }
        K::BadCalc => t.invoke_bad_calc(code("{calc:…}")),
        K::CalcUnknownName { name } => {
            t.invoke_calc_unknown_name(code(name), code(&format!("{{number:{name}}}")))
        }
        K::ValueUnknownName { name } => {
            t.invoke_value_unknown_name(code(&format!("{{value:{name}}}")), code(name))
        }
        K::Snippet { name, problem } => match problem {
            SnippetProblem::NotFound => t.invoke_snippet_not_found(code(name)),
            SnippetProblem::Ambiguous => t.invoke_snippet_ambiguous(code(name)),
            SnippetProblem::Unusable => t.invoke_snippet_unusable(code(name)),
            SnippetProblem::Cycle => t.invoke_snippet_cycle(code(name)),
            SnippetProblem::TooMuch => t.invoke_snippet_too_much(
                int(snipdeck_core::template::MAX_SNIPPET_DEPTH),
                int(snipdeck_core::template::MAX_SNIPPETS),
            ),
            SnippetProblem::Unavailable => t.invoke_snippet_unavailable(code(name)),
        },
        K::InSnippet { name, error } => {
            let inner = template_problem_text(window, &TemplateProblem::Parse((**error).clone()));
            t.invoke_in_snippet(code(name), inner.into())
        }
    };
    text.into()
}

/// The "Already saved" dialog's body: which item holds the text and where.
#[must_use]
pub fn duplicate_text<C>(window: &C, found: &crate::duplicate::Duplicate) -> String
where
    for<'a> FormTexts<'a>: Global<'a, C>,
{
    FormTexts::get(window)
        .invoke_duplicate_body(found.title.as_str().into(), found.list_name.as_str().into())
        .into()
}

/// The rules under the editor's placeholder list, one row each (a code chip and its words; the
/// limits row has no chip). Built from the engine's own constants, so the help cannot drift from
/// what the parser does.
#[must_use]
pub fn template_help_rules<C>(window: &C) -> Vec<(String, String)>
where
    for<'a> TemplateTexts<'a>: Global<'a, C>,
{
    use snipdeck_core::template::{MAX_OFFSETS, MAX_PROMPTS, MAX_SNIPPET_DEPTH};
    let t = TemplateTexts::get(window);
    vec![
        ("*".into(), t.invoke_choice_help().into()),
        ("{choose:Name|a|b}".into(), t.invoke_choose_help().into()),
        ("{{  }}".into(), t.invoke_escapes_text_help().into()),
        (
            "\\|  \\{  \\}".into(),
            t.invoke_escapes_inside_help().into(),
        ),
        (
            String::new(),
            t.invoke_limits_help(int(MAX_PROMPTS), int(MAX_OFFSETS), int(MAX_SNIPPET_DEPTH))
                .into(),
        ),
    ]
}

/// Why the item editor refuses something, in words.
#[must_use]
#[allow(clippy::too_many_lines, reason = "one match arm per problem")]
pub fn editor_problem_text<C>(window: &C, problem: &EditorProblem) -> String
where
    for<'a> FormTexts<'a>: Global<'a, C>,
    for<'a> TemplateTexts<'a>: Global<'a, C>,
{
    let t = FormTexts::get(window);
    match problem {
        EditorProblem::TitleTooLong { max } => t.invoke_title_too_long(int(*max)),
        EditorProblem::TitleHasControl => t.invoke_title_control_char(),
        EditorProblem::ContentEmpty => t.invoke_content_empty(),
        EditorProblem::ContentTooLong { max_kb } => t.invoke_content_too_long(int(*max_kb)),
        EditorProblem::TriggerInvalid => t.invoke_trigger_invalid(),
        EditorProblem::TriggerTaken => t.invoke_trigger_taken(),
        EditorProblem::TriggerTooShort => t.invoke_trigger_too_short(),
        EditorProblem::TriggerOneCharacter => t.invoke_trigger_one_character(),
        EditorProblem::TriggerHides { title } => t.invoke_trigger_hides(title.as_str().into()),
        EditorProblem::TriggerHidden { title } => t.invoke_trigger_hidden(title.as_str().into()),
        EditorProblem::LinkNeedsScheme => t.invoke_link_needs_scheme(),
        EditorProblem::LinkHasSpace => t.invoke_link_has_space(),
        EditorProblem::Template(TemplateProblem::ParseAt(kind, line)) => t
            .invoke_template_unreadable_at(
                int(*line),
                template_problem_text(window, &TemplateProblem::Parse(kind.clone())).into(),
            ),
        EditorProblem::Template(why) => {
            t.invoke_template_unreadable(template_problem_text(window, why).into())
        }
        EditorProblem::SourceEmpty => t.invoke_source_empty(),
        EditorProblem::SourceMissing => t.invoke_source_missing(),
        EditorProblem::SourceNotAFile => t.invoke_source_not_a_file(),
        EditorProblem::SourceUnreadable => t.invoke_source_unreadable(),
        EditorProblem::SourceTooLarge { max_mb } => t.invoke_source_too_large(int(*max_mb)),
        EditorProblem::SourceEmptyFile => t.invoke_source_empty_file(),
        EditorProblem::SourceNotPicture => t.invoke_source_not_picture(),
        EditorProblem::SourcePictureDamaged => t.invoke_source_picture_damaged(),
        EditorProblem::SourcePictureTooManyPixels { max_mp } => {
            t.invoke_source_picture_too_many_pixels(int(*max_mp))
        }
        EditorProblem::SourcePictureTooLarge { max_mb } => {
            t.invoke_source_picture_too_large(int(*max_mb))
        }
        EditorProblem::SourceBadName => t.invoke_source_bad_name(),
        EditorProblem::Tag(error) => return name_error_text(window, error),
        EditorProblem::Save(failure) => match failure {
            SaveFailure::Locked => t.invoke_save_locked(),
            SaveFailure::KeyUnavailable => t.invoke_save_key_unavailable(),
            SaveFailure::ItemGone => t.invoke_save_item_gone(),
            SaveFailure::FileMissing => t.invoke_save_file_missing(),
            SaveFailure::ListGone => t.invoke_save_list_gone(),
            SaveFailure::Storage => t.invoke_save_storage(),
            SaveFailure::Other => t.invoke_save_other(),
        },
        EditorProblem::AnotherOpen { open, asked } => {
            t.invoke_another_open(open.as_str().into(), asked.as_str().into())
        }
        EditorProblem::SavedTextUnreadable => t.invoke_saved_text_unreadable(),
        EditorProblem::DraftNotSaved => t.invoke_draft_not_saved(),
        EditorProblem::BrowseFailed => t.invoke_browse_failed(),
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::with_decimal_mark;

    #[test]
    fn a_ratio_takes_the_languages_decimal_mark() {
        assert_eq!(with_decimal_mark("4.47", "1.5"), "4.47");
        assert_eq!(with_decimal_mark("4.47", "1,5"), "4,47");
        assert_eq!(with_decimal_mark("21.00", "1,5"), "21,00");
    }

    #[test]
    fn a_sample_that_is_not_a_number_leaves_the_point() {
        for sample in ["", "1", "15", "1.", "a,5", "1,5,", "1x5", " "] {
            assert_eq!(with_decimal_mark("4.47", sample), "4.47", "{sample:?}");
        }
    }
}
