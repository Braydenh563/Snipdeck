//! The words of every toast come from the UI crate's `ToastTexts` global, so they follow the
//! language selected for the UI. Rust builds no English for a toast. One process for this file
//! (the testing platform is process-wide).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failure is a failed test"
)]

use snipdeck_app::{
    controller::{LeftOut, LeftOutWhy},
    failure::Cause,
    history::Action,
    settings::{DockEdge, HotkeyAction, Theme},
    toast::{CopyGaps, NoTemplate, ShortcutState, ToastMessage},
    wording::toast_text,
};
use snipdeck_platform::eyedrop::KeyName;
use snipdeck_store::{UnreadableItem, UnreadablePlace, UnreadableWhy};
use snipdeck_ui::PanelWindow;

#[path = "support/mod.rs"]
mod support;
use support::on_ui_thread;

/// The position of `message`'s variant in [`samples`]. The match has no wildcard, so a new
/// `ToastMessage` variant stops this file compiling until it is listed (and so tested).
#[allow(clippy::too_many_lines, reason = "one line per message variant")]
const fn position(message: &ToastMessage) -> usize {
    match message {
        ToastMessage::Pasted { .. } => 0,
        ToastMessage::PastedNotRestored { .. } => 1,
        ToastMessage::Copied => 2,
        ToastMessage::CopiedWithout(_) => 181,
        ToastMessage::NothingCopied(_) => 182,
        ToastMessage::CopiedElevated { .. } => 3,
        ToastMessage::CopiedNothingFocused { .. } => 4,
        ToastMessage::CopiedExcluded { .. } => 5,
        ToastMessage::CopiedTargetGone => 6,
        ToastMessage::ClipboardBusy => 7,
        ToastMessage::TemplateBroken => 8,
        ToastMessage::Locked => 9,
        ToastMessage::Unlocked => 10,
        ToastMessage::MasterPasswordSet => 11,
        ToastMessage::MasterPasswordChanged => 12,
        ToastMessage::MasterPasswordRemoved => 13,
        ToastMessage::MasterPasswordChangedNotOpen => 14,
        ToastMessage::MasterPasswordRemovedNotOpen => 15,
        ToastMessage::UnlockFirst => 16,
        ToastMessage::LockedEditorClosed => 17,
        ToastMessage::LockedFillClosed => 18,
        ToastMessage::LockedEditorKept => 19,
        ToastMessage::Saved { .. } => 20,
        ToastMessage::NothingToSave => 21,
        ToastMessage::TooLargeToSave => 22,
        ToastMessage::NoListToSave => 23,
        ToastMessage::NothingToPasteNext => 24,
        ToastMessage::PasteNextFinished => 25,
        ToastMessage::HotkeyInUse { .. } => 26,
        ToastMessage::HotkeyInvalid { .. } => 27,
        ToastMessage::HotkeyUnavailable { .. } => 28,
        ToastMessage::PanelHidden { .. } => 29,
        ToastMessage::Failed => 30,
        ToastMessage::WindowNotShown => 31,
        ToastMessage::SettingsNotSaved => 32,
        ToastMessage::SettingsDamaged => 33,
        ToastMessage::SettingsUnreadable => 34,
        ToastMessage::ClipboardWatchFailed => 35,
        ToastMessage::ItemsTrashed { .. } => 36,
        ToastMessage::ListTrashed { .. } => 37,
        ToastMessage::BoardTrashed { .. } => 38,
        ToastMessage::Restored { .. } => 39,
        ToastMessage::ItemsMoved { .. } => 40,
        ToastMessage::DeletedForever { .. } => 41,
        ToastMessage::TrashEmptied => 42,
        ToastMessage::LibraryProblem => 43,
        ToastMessage::CrashedLastTime => 44,
        ToastMessage::BackupMade => 45,
        ToastMessage::BackupFailed(_) => 46,
        ToastMessage::BackupRestored { .. } => 47,
        ToastMessage::RestoreFailed(_) => 48,
        ToastMessage::Imported { .. } => 49,
        ToastMessage::ImportFailed(_) => 50,
        ToastMessage::Exported { .. } => 51,
        ToastMessage::ExportFailed(_) => 52,
        ToastMessage::LibraryErased => 53,
        ToastMessage::EraseFailed => 54,
        ToastMessage::FolderNotOpened => 55,
        ToastMessage::LinkNotOpened => 56,
        ToastMessage::AutostartFailed => 57,
        ToastMessage::CannotOpenLog => 58,
        ToastMessage::KeyUnavailable => 59,
        ToastMessage::ItemGone => 60,
        ToastMessage::ListGone => 61,
        ToastMessage::StorageFailed => 62,
        ToastMessage::NotSaved => 63,
        ToastMessage::NotOpened => 64,
        ToastMessage::DraftNotSaved => 65,
        ToastMessage::ItemPlaced { .. } => 66,
        ToastMessage::TaskbarEdge => 67,
        ToastMessage::UseFailed(_) => 68,
        ToastMessage::DailyBackupFailed(_) => 69,
        ToastMessage::TrashPurgeFailed => 70,
        ToastMessage::ChangeFailed(_) => 71,
        ToastMessage::ScreenshotFailed => 72,
        ToastMessage::NotPastedWindowChanged => 164,
        ToastMessage::ClipboardNotPutBack => 165,
        ToastMessage::PastedPartly => 166,
        ToastMessage::Undone { .. } => 73,
        ToastMessage::Redone { .. } => 74,
        ToastMessage::DatabaseRebuilt { .. } => 75,
        ToastMessage::RebuildNeedsRestart => 76,
        ToastMessage::RebuildUnfinished => 77,
        ToastMessage::ImageNotPasteable => 78,
        ToastMessage::HotkeysFailed { .. } => 79,
        ToastMessage::ThemeSet(_) => 80,
        ToastMessage::PanelOnTop(_) => 81,
        ToastMessage::Pinned { .. } => 82,
        ToastMessage::Duplicated => 83,
        ToastMessage::ListAdded => 84,
        ToastMessage::ListSaved => 85,
        ToastMessage::BoardSaved => 86,
        ToastMessage::RecentDeleted => 87,
        ToastMessage::RecentCleared => 88,
        ToastMessage::PickerRecentsCleared => 89,
        ToastMessage::GroupNeedsList => 90,
        ToastMessage::GroupColourFilter => 91,
        ToastMessage::GroupNothing => 92,
        ToastMessage::GroupTooDeep => 93,
        ToastMessage::TagDeleted { .. } => 94,
        ToastMessage::TagMerged { .. } => 95,
        ToastMessage::UndoStopped => 96,
        ToastMessage::HistoryStepLost => 97,
        ToastMessage::SavedAgain { .. } => 98,
        ToastMessage::DockSet(_) => 99,
        ToastMessage::NotRefreshed => 100,
        ToastMessage::IconNotAddable => 101,
        ToastMessage::IconSaved { .. } => 102,
        ToastMessage::EyedropFailed => 103,
        ToastMessage::EyedropHdr { .. } => 104,
        ToastMessage::AddedTo { .. } => 105,
        ToastMessage::LooksSecret => 106,
        ToastMessage::PasteNotAddedEditorOpen => 107,
        ToastMessage::AddedSomeFiles { .. } => 108,
        ToastMessage::FilesNotAdded => 109,
        ToastMessage::DropTo { .. } => 110,
        ToastMessage::TooManyFiles => 111,
        ToastMessage::SwitchToManual { .. } => 112,
        ToastMessage::FileMoved => 113,
        ToastMessage::FilesTooLarge => 114,
        ToastMessage::HelloTurnedOff => 115,
        ToastMessage::HelloNotTurnedOn => 116,
        ToastMessage::HelloEnrolFailed => 117,
        ToastMessage::TriggerOverlaps { .. } => 118,
        ToastMessage::TypingUnavailable => 119,
        ToastMessage::AutostartSwitchedOff => 120,
        ToastMessage::AutostartPolicy => 121,
        ToastMessage::AlreadySaved { .. } => 122,
        ToastMessage::NoColourOnClipboard => 123,
        ToastMessage::EyedropHdrCopied { .. } => 124,
        ToastMessage::EyedropRefused => 125,
        ToastMessage::EyedropEnded { .. } => 126,
        ToastMessage::EyedropKeysBusy { .. } => 127,
        ToastMessage::NameNotExact { .. } => 128,
        ToastMessage::ArchiveBusy => 129,
        ToastMessage::StoreDataReminder => 130,
        ToastMessage::HotkeyOwnAction { .. } => 131,
        ToastMessage::HotkeyRefused { .. } => 132,
        ToastMessage::BackupMadeSkipping { .. } => 133,
        ToastMessage::BackupShrunk { .. } => 134,
        ToastMessage::ExportedSkipping { .. } => 135,
        ToastMessage::LibrarySetAside { .. } => 136,
        ToastMessage::ExportedSome { .. } => 137,
        ToastMessage::ItemsTagged { .. } => 138,
        ToastMessage::CopiedPartlySent => 139,
        ToastMessage::StackRunning => 140,
        ToastMessage::FormClosed => 141,
        ToastMessage::NameTooLong { .. } => 142,
        ToastMessage::ListRestored { .. } => 143,
        ToastMessage::ListRestoredItems { .. } => 144,
        ToastMessage::SavedFromClipboard { .. } => 145,
        ToastMessage::BoardCleared { .. } => 146,
        ToastMessage::DataFolderAtRisk { .. } => 147,
        ToastMessage::SettingsReset => 148,
        ToastMessage::StackMarked { .. } => 149,
        ToastMessage::PasteNextAtStart => 150,
        ToastMessage::ShortcutTip { .. } => 151,
        ToastMessage::NothingToCapture => 152,
        ToastMessage::ExplorerMenuFailed => 153,
        ToastMessage::RestoredWith { .. } => 154,
        ToastMessage::BoardRestored { .. } => 155,
        ToastMessage::MasterNotChanged => 156,
        ToastMessage::StackCleared => 157,
        ToastMessage::PaletteCopied { .. } => 158,
        ToastMessage::AddedFileText { .. } => 159,
        ToastMessage::ColourRecentsCleared => 160,
        ToastMessage::BackupNeedsPassword { .. } => 161,
        ToastMessage::SavedColoursTrashed { .. } => 162,
        ToastMessage::AddedSomeFilesText { .. } => 163,
        ToastMessage::UndoneAsText { .. } => 167,
        ToastMessage::LibraryBeingChecked => 168,
        ToastMessage::DeleteFailed(_) => 169,
        ToastMessage::MasterReSealFailed => 170,
        ToastMessage::MasterItemsUnreadable { .. } => 178,
        ToastMessage::RecentDeleteKept => 183,
        ToastMessage::UnlockedUseAgain => 187,
        ToastMessage::LooksSecretLocked => 188,
        ToastMessage::ItemsNotEncrypted { .. } => 180,
        ToastMessage::TypedTextLost { .. } => 184,
        ToastMessage::ItemFileMissing => 185,
        ToastMessage::SavedWithoutTags { .. } => 186,
        ToastMessage::BackupPasswordAccepted => 171,
        ToastMessage::BackupPasswordLeft => 172,
        ToastMessage::LibraryKeyNotOpened => 173,
        ToastMessage::CopyKeyUnavailable => 174,
        ToastMessage::NoTemplate(_) => 175,
        ToastMessage::AddAlreadyTrashed => 176,
        ToastMessage::UnlockedEditorWaits => 177,
        ToastMessage::RefusedElevated => 179,
    }
}

const VARIANTS: usize = 189;

fn s(text: &str) -> String {
    text.to_owned()
}

fn unreadable(title: &str, place: UnreadablePlace) -> UnreadableItem {
    UnreadableItem {
        id: snipdeck_core::ItemId::generate(),
        title: s(title),
        place,
        why: UnreadableWhy::Damaged,
    }
}

const fn gaps(sensitive: usize, without_text: usize, unreadable: usize) -> CopyGaps {
    CopyGaps {
        sensitive,
        without_text,
        unreadable,
    }
}

const fn left_out(count: usize, why: LeftOutWhy) -> LeftOut {
    LeftOut { count, why }
}

/// One message per variant, with the awkward arguments (no app name, a count of one, a count of
/// none) as extra entries.
#[allow(clippy::too_many_lines, reason = "one line per message variant")]
fn samples() -> Vec<ToastMessage> {
    use ToastMessage as M;
    vec![
        M::Pasted {
            item: s("Invoice reply"),
            app: s("Outlook"),
        },
        M::PastedNotRestored { app: s("Outlook") },
        M::Copied,
        M::CopiedWithout(gaps(1, 0, 0)),
        M::CopiedWithout(gaps(0, 2, 0)),
        M::CopiedWithout(gaps(0, 0, 1)),
        M::CopiedWithout(gaps(1, 1, 0)),
        M::CopiedWithout(gaps(0, 1, 1)),
        M::NothingCopied(gaps(2, 0, 0)),
        M::NothingCopied(gaps(0, 2, 0)),
        M::NothingCopied(gaps(0, 0, 2)),
        M::NothingCopied(gaps(1, 1, 0)),
        M::NothingCopied(gaps(0, 1, 1)),
        M::CopiedElevated { app: s("Outlook") },
        M::CopiedNothingFocused { app: s("Outlook") },
        M::CopiedExcluded { app: s("Outlook") },
        M::CopiedTargetGone,
        M::CopiedPartlySent,
        M::ClipboardBusy,
        M::TemplateBroken,
        M::Locked,
        M::Unlocked,
        M::MasterPasswordSet,
        M::MasterPasswordChanged,
        M::MasterPasswordRemoved,
        M::MasterPasswordChangedNotOpen,
        M::MasterPasswordRemovedNotOpen,
        M::UnlockFirst,
        M::BackupNeedsPassword { count: 2 },
        M::BackupNeedsPassword { count: 1 },
        M::BackupPasswordAccepted,
        M::BackupPasswordLeft,
        M::LibraryKeyNotOpened,
        M::CopyKeyUnavailable,
        M::LockedEditorClosed,
        M::TypedTextLost {
            done: Some(Box::new(M::MasterPasswordRemoved)),
        },
        M::ItemFileMissing,
        M::SavedWithoutTags {
            list: s("Work"),
            tags: vec![s("urgent"), s("home")],
        },
        M::LockedEditorKept,
        M::UnlockedEditorWaits,
        M::UnlockedUseAgain,
        M::LockedFillClosed,
        M::Saved { list: s("Notes") },
        M::SavedAgain {
            list: s("Notes"),
            was_in: s("Snippets"),
        },
        M::NothingToSave,
        M::NothingToCapture,
        M::RestoredWith {
            count: 1,
            name: s("Work"),
            board: true,
        },
        M::RestoredWith {
            count: 2,
            name: s("Code"),
            board: false,
        },
        M::BoardRestored { name: s("Work") },
        M::MasterNotChanged,
        M::PaletteCopied {
            count: 5,
            how: snipdeck_colour::PaletteCopy::Hex,
        },
        M::PaletteCopied {
            count: 1,
            how: snipdeck_colour::PaletteCopy::Comma,
        },
        M::TooLargeToSave,
        M::NoListToSave,
        M::SavedFromClipboard { list: s("Notes") },
        M::NothingToPasteNext,
        M::StackRunning,
        M::PasteNextAtStart,
        M::StackMarked {
            chord: Some(s("Ctrl+Shift+U")),
        },
        M::StackMarked { chord: None },
        M::FormClosed,
        M::PasteNextFinished,
        M::HotkeyInUse {
            chord: s("Ctrl+Alt+Space"),
        },
        M::HotkeyInvalid {
            chord: s("Ctrl+Alt+Space"),
        },
        M::HotkeyUnavailable {
            chord: s("Ctrl+Alt+Space"),
        },
        M::HotkeysFailed {
            chords: s("Ctrl+Alt+Space, Ctrl+Alt+V"),
        },
        M::PanelHidden {
            chord: Some(s("Ctrl+Shift+Space")),
        },
        M::Failed,
        M::WindowNotShown,
        M::SettingsNotSaved,
        M::ItemsTrashed { count: 3 },
        M::ListTrashed { name: s("Code") },
        M::BoardTrashed { name: s("Work") },
        M::BoardCleared {
            count: 12,
            name: s("Work"),
        },
        M::Restored { count: 2 },
        M::ItemsMoved {
            count: 2,
            list: s("Code"),
        },
        M::DeletedForever { count: 1 },
        M::TrashEmptied,
        M::LibraryProblem,
        M::CrashedLastTime,
        M::BackupMade,
        M::BackupFailed(Cause::Other),
        M::BackupRestored {
            items: 5,
            in_trash: 2,
            brought_back: 0,
            mended: 0,
            left_out: Some(left_out(3, LeftOutWhy::NoPassword)),
        },
        M::RestoreFailed(Cause::NotArchive),
        M::DatabaseRebuilt {
            restored: 5,
            recovered: 2,
            kept: s("snipdeck.damaged-20261017-1030"),
            unreadable: false,
            missing_sensitive: 1,
            left_out: Some(left_out(2, LeftOutWhy::Damaged)),
        },
        M::RebuildNeedsRestart,
        M::RebuildUnfinished,
        M::ImageNotPasteable,
        M::Imported { items: 5 },
        M::ImportFailed(Cause::TooNew),
        M::Exported {
            file: s("snipdeck.zip"),
        },
        M::ExportedSkipping {
            file: s("snipdeck.zip"),
            count: 2,
            first: s("Screenshot"),
        },
        M::BackupMadeSkipping {
            count: 1,
            first: s("Screenshot"),
        },
        M::BackupShrunk { was: 120, now: 3 },
        M::ExportedSome {
            file: s("list.txt"),
            written: 12,
            total: 15,
        },
        M::ItemsTagged {
            count: 3,
            added: true,
        },
        M::ItemsTagged {
            count: 1,
            added: false,
        },
        M::TagDeleted { name: s("Work") },
        M::TagMerged {
            from: s("Work"),
            into: s("Office"),
        },
        M::ExportFailed(Cause::Locked),
        M::LibraryErased,
        M::EraseFailed,
        M::FolderNotOpened,
        M::LinkNotOpened,
        M::AutostartFailed,
        M::AutostartSwitchedOff,
        M::AutostartPolicy,
        M::ArchiveBusy,
        M::StoreDataReminder,
        M::DataFolderAtRisk { service: s("") },
        M::DataFolderAtRisk {
            service: s("OneDrive"),
        },
        M::CannotOpenLog,
        M::KeyUnavailable,
        M::ItemGone,
        M::ListGone,
        M::StorageFailed,
        M::NotSaved,
        M::NotOpened,
        M::DraftNotSaved,
        M::ItemPlaced {
            position: 2,
            total: 7,
        },
        M::Undone {
            action: Action::Delete,
        },
        M::Redone {
            action: Action::Move,
        },
        // The same messages with the other shapes of their arguments.
        M::Pasted {
            item: String::new(),
            app: String::new(),
        },
        M::Pasted {
            item: s("Invoice reply"),
            app: String::new(),
        },
        M::CopiedElevated { app: String::new() },
        M::PanelHidden { chord: None },
        M::ItemsTrashed { count: 1 },
        M::Restored { count: 1 },
        M::ItemsMoved {
            count: 1,
            list: s("Code"),
        },
        M::UseFailed(Cause::DiskFull),
        M::DailyBackupFailed(Cause::InUse),
        M::TrashPurgeFailed,
        M::LibraryBeingChecked,
        M::DeleteFailed(Cause::Other),
        M::MasterReSealFailed,
        M::MasterItemsUnreadable {
            items: vec![unreadable("Bank", UnreadablePlace::List(s("Work")))],
        },
        M::ItemsNotEncrypted {
            done: Some(Box::new(M::Unlocked)),
            items: vec![unreadable("Bank", UnreadablePlace::List(s("Work")))],
        },
        M::ChangeFailed(Cause::Other),
        M::BackupRestored {
            items: 0,
            in_trash: 0,
            brought_back: 0,
            mended: 0,
            left_out: None,
        },
        M::BackupRestored {
            items: 1,
            in_trash: 1,
            brought_back: 0,
            mended: 0,
            left_out: Some(left_out(1, LeftOutWhy::OtherAccount)),
        },
        M::Imported { items: 0 },
        M::Imported { items: 1 },
        M::TaskbarEdge,
        M::ScreenshotFailed,
        M::NotPastedWindowChanged,
        M::ClipboardNotPutBack,
        M::PastedPartly,
        M::ThemeSet(Theme::System),
        M::ThemeSet(Theme::Light),
        M::ThemeSet(Theme::Dark),
        M::PanelOnTop(true),
        M::PanelOnTop(false),
        M::Pinned { on: true, count: 1 },
        M::Pinned {
            on: false,
            count: 1,
        },
        M::Duplicated,
        M::NoTemplate(NoTemplate::NotText),
        M::NoTemplate(NoTemplate::Same),
        M::NoTemplate(NoTemplate::TooDifferent),
        M::NoTemplate(NoTemplate::TooLong),
        M::NoTemplate(NoTemplate::EditorOpen),
        M::ListAdded,
        M::ListSaved,
        M::BoardSaved,
        M::SettingsReset,
        M::StackCleared,
        M::ShortcutTip {
            action: HotkeyAction::PasteNext,
            state: ShortcutState::Set(s("Ctrl+Alt+V")),
        },
        M::ShortcutTip {
            action: HotkeyAction::Capture,
            state: ShortcutState::NotSet,
        },
        M::ShortcutTip {
            action: HotkeyAction::TogglePanel,
            state: ShortcutState::Taken(s("Ctrl+Alt+Space")),
        },
        M::ShortcutTip {
            action: HotkeyAction::Picker,
            state: ShortcutState::NotWorking(s("Win+Space")),
        },
        M::RecentDeleted,
        M::RecentCleared,
        M::PickerRecentsCleared,
        M::ColourRecentsCleared,
        M::SavedColoursTrashed { count: 37 },
        M::GroupNeedsList,
        M::GroupColourFilter,
        M::GroupNothing,
        M::GroupTooDeep,
        M::TagDeleted { name: s("work") },
        M::TagMerged {
            from: s("work"),
            into: s("Work"),
        },
        M::UndoStopped,
        M::RecentDeleteKept,
        M::UndoneAsText {
            action: snipdeck_app::history::Action::Edit,
        },
        M::HistoryStepLost,
        M::AddAlreadyTrashed,
        M::DockSet(None),
        M::DockSet(Some(DockEdge::Left)),
        M::DockSet(Some(DockEdge::Right)),
        M::DockSet(Some(DockEdge::Top)),
        M::DockSet(Some(DockEdge::Bottom)),
        M::NotRefreshed,
        M::IconNotAddable,
        M::IconSaved {
            name: s("trash.svg"),
        },
        M::EyedropFailed,
        M::EyedropHdr { hex: s("#3a7bd5") },
        M::AddedTo {
            list: s("Notes"),
            count: 1,
        },
        M::LooksSecret,
        M::LooksSecretLocked,
        M::PasteNotAddedEditorOpen,
        M::AddedSomeFiles { list: s("Notes") },
        M::AddedSomeFilesText { list: s("Notes") },
        M::AddedFileText { list: s("Notes") },
        M::FilesNotAdded,
        M::DropTo { list: s("Notes") },
        M::TooManyFiles,
        M::NameTooLong { max: 100 },
        M::FileMoved,
        M::FilesTooLarge,
        M::TriggerOverlaps {
            other: s("Signature"),
        },
        M::TypingUnavailable,
        M::SwitchToManual {
            list: snipdeck_core::ListId::generate(),
        },
        M::HelloTurnedOff,
        M::HelloNotTurnedOn,
        M::HelloEnrolFailed,
        M::SettingsDamaged,
        M::SettingsUnreadable,
        M::LibrarySetAside {
            folder: s("snipdeck.damaged-20261116-1000"),
            has_backup: true,
        },
        M::LibrarySetAside {
            folder: s("snipdeck.damaged-20261116-1000"),
            has_backup: false,
        },
        M::ClipboardWatchFailed,
        M::AlreadySaved {
            list: s("Saved colours"),
        },
        M::NoColourOnClipboard,
        M::EyedropHdrCopied { hex: s("#3a7bd5") },
        M::EyedropRefused,
        M::EyedropEnded { timed_out: true },
        M::EyedropEnded { timed_out: false },
        M::EyedropKeysBusy {
            keys: vec![KeyName::Plus, KeyName::Minus],
        },
        M::NameNotExact {
            name: s("royalblue"),
            hex: s("#4169e1"),
        },
        M::HotkeyOwnAction {
            chord: s("Ctrl+Alt+Space"),
        },
        M::HotkeyRefused {
            chord: s("Ctrl+Alt+Space"),
            code: 5,
        },
        M::ListRestored {
            name: s("Code"),
            kept_by: None,
        },
        M::ListRestored {
            name: s("Code"),
            kept_by: Some(s("Links")),
        },
        M::ListRestoredItems {
            name: s("Code"),
            back: 7,
            total: 7,
        },
        M::ListRestoredItems {
            name: s("Code"),
            back: 5,
            total: 7,
        },
        M::ListRestoredItems {
            name: s("Code"),
            back: 1,
            total: 1,
        },
        M::ListRestoredItems {
            name: s("Code"),
            back: 0,
            total: 1,
        },
        M::ExplorerMenuFailed,
        M::RefusedElevated,
    ]
}

fn ui() -> PanelWindow {
    PanelWindow::new().expect("window")
}

#[test]
fn every_toast_message_has_words() {
    on_ui_thread(|| {
        let ui = ui();
        let samples = samples();
        let mut seen = [false; VARIANTS];
        for message in &samples {
            seen[position(message)] = true;
            let text = toast_text(&ui, message);
            assert!(!text.trim().is_empty(), "{message:?} has no words");
            assert!(
                !text.contains("{}") && !text.contains("{0}"),
                "{message:?} left a placeholder open: {text}"
            );
        }
        assert!(seen.iter().all(|s| *s), "a message variant has no sample");
    });
}

/// Copying several items says how many stayed behind and why (audit 7, F7-4).
#[test]
fn copying_several_items_says_what_was_left_out() {
    on_ui_thread(|| {
        let ui = ui();
        let without = |s, t, u| toast_text(&ui, &ToastMessage::CopiedWithout(gaps(s, t, u)));
        let nothing = |s, t, u| toast_text(&ui, &ToastMessage::NothingCopied(gaps(s, t, u)));
        assert_eq!(
            without(1, 0, 0),
            "Copied, without 1 sensitive item. Copy it on its own."
        );
        assert_eq!(
            without(2, 0, 0),
            "Copied, without 2 sensitive items. Copy them one at a time."
        );
        assert_eq!(without(0, 1, 0), "Copied, without 1 item that has no text");
        assert_eq!(
            without(0, 0, 2),
            "Copied, without 2 items that could not be read"
        );
        assert_eq!(
            without(1, 2, 0),
            "Copied, without 3 items that are sensitive, have no text or could not be read"
        );
        assert_eq!(
            without(0, 1, 1),
            "Copied, without 2 items that have no text or could not be read"
        );
        assert_eq!(
            nothing(0, 1, 1),
            "Nothing copied. These items have no text or could not be read."
        );
        assert_eq!(
            nothing(2, 0, 0),
            "Nothing copied. Copy sensitive items one at a time."
        );
        assert_eq!(
            nothing(0, 2, 0),
            "Nothing copied. These items have no text."
        );
        assert_eq!(
            nothing(0, 0, 2),
            "Nothing copied. These items could not be read."
        );
        assert_eq!(
            nothing(1, 1, 0),
            "Nothing copied. These items are sensitive, have no text or could not be read."
        );
        assert!(
            !nothing(0, 0, 0).contains("sensitive"),
            "no sensitive item, no word of one"
        );
    });
}

/// A palette copied whole says how many colours went out and in what form (blind test 5, M12).
#[test]
fn the_palette_copy_toast_counts_the_colours_and_names_the_form() {
    on_ui_thread(|| {
        let ui = ui();
        let say = |count, how| toast_text(&ui, &ToastMessage::PaletteCopied { count, how });
        assert_eq!(
            say(5, snipdeck_colour::PaletteCopy::Hex),
            "Copied 5 colours as HEX"
        );
        assert_eq!(
            say(1, snipdeck_colour::PaletteCopy::Css),
            "Copied 1 colour as CSS variables"
        );
    });
}

/// DESIGN.md "Names": a toast of one clause has no full stop; one of several sentences ends
/// every sentence with one, the last included. Nothing ends in an exclamation mark.
#[test]
fn toast_punctuation_follows_the_one_clause_rule() {
    on_ui_thread(|| {
        let ui = ui();
        let mut bad: Vec<String> = Vec::new();
        for message in samples() {
            let text = toast_text(&ui, &message);
            let text = text.trim();
            let sentences = text.matches(". ").count() + text.matches("? ").count();
            let ends_stop = text.ends_with('.');
            if text.ends_with('!')
                || (sentences == 0 && ends_stop)
                || (sentences > 0 && !ends_stop && !text.ends_with('?'))
            {
                bad.push(format!("{message:?}: {text}"));
            }
        }
        assert_eq!(bad.len(), 0, "{bad:#?}");
    });
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one table of sentences, a row per toast"
)]
fn what_a_toast_carries_reaches_its_sentence() {
    on_ui_thread(|| {
        let ui = ui();
        let said = |m: ToastMessage| toast_text(&ui, &m);
        let pasted = |item: &str, app: &str| ToastMessage::Pasted {
            item: s(item),
            app: s(app),
        };
        assert_eq!(said(pasted("", "Outlook")), "Pasted into Outlook");
        assert_eq!(said(pasted("", "")), "Pasted");
        // Blind test 2 M14: the toast names what went in.
        assert_eq!(
            said(pasted("Invoice reply", "Outlook")),
            "Pasted “Invoice reply” into Outlook"
        );
        assert_eq!(said(pasted("Invoice reply", "")), "Pasted “Invoice reply”");
        assert_eq!(
            said(ToastMessage::PastedNotRestored { app: s("Outlook") }),
            "Pasted into Outlook. Your earlier clipboard could not be put back."
        );
        assert_eq!(
            said(ToastMessage::PastedNotRestored { app: String::new() }),
            "Pasted. Your earlier clipboard could not be put back."
        );
        assert_eq!(
            said(ToastMessage::CopiedElevated { app: String::new() }),
            "Copied. That app runs as administrator, so Snipdeck can’t paste into it."
        );
        assert_eq!(
            said(ToastMessage::ItemsTrashed { count: 1 }),
            "Moved 1 item to the Trash"
        );
        assert_eq!(
            said(ToastMessage::ItemsTrashed { count: 3 }),
            "Moved 3 items to the Trash"
        );
        // MAIN-24, 25: a partial export says how many were written; a bulk tag change counts the items.
        assert_eq!(
            said(ToastMessage::ExportedSome {
                file: s("list.txt"),
                written: 12,
                total: 15
            }),
            "Saved list.txt: 12 of 15 items. Sensitive items and items with no text are left out."
        );
        for (count, added, text) in [
            (1, true, "Tag added to 1 item"),
            (3, true, "Tag added to 3 items"),
            (1, false, "Tag removed from 1 item"),
            (4, false, "Tag removed from 4 items"),
        ] {
            assert_eq!(said(ToastMessage::ItemsTagged { count, added }), text);
        }
        assert_eq!(
            said(ToastMessage::TagDeleted { name: s("Work") }),
            "Deleted the tag “Work”"
        );
        assert_eq!(
            said(ToastMessage::TagMerged {
                from: s("Work"),
                into: s("Office")
            }),
            "Merged the tag “Work” into “Office”"
        );
        let rebuilt = |recovered, unreadable, missing_sensitive| ToastMessage::DatabaseRebuilt {
            restored: 5,
            recovered,
            kept: s("old"),
            unreadable,
            missing_sensitive,
            left_out: None,
        };
        assert_eq!(
            said(rebuilt(2, false, 0)),
            "Library rebuilt: 5 items restored, 2 recovered. Your old library is kept in the folder old."
        );
        assert_eq!(
            said(rebuilt(0, true, 1)),
            "Library rebuilt: 5 items restored. Newer items could not be read. Your old library is kept in the folder old. The current version of 1 sensitive item was not in the backup."
        );
        assert_eq!(
            said(ToastMessage::Undone {
                action: Action::Delete
            }),
            "Undid delete"
        );
        assert_eq!(
            said(ToastMessage::Redone {
                action: Action::Colour
            }),
            "Redid colour change"
        );
        assert_eq!(
            said(ToastMessage::ItemsMoved {
                count: 2,
                list: s("Code")
            }),
            "Moved 2 items to Code"
        );
        assert_eq!(
            said(ToastMessage::ItemPlaced {
                position: 2,
                total: 7
            }),
            "Moved to position 2 of 7"
        );
        assert_eq!(
            said(ToastMessage::ListRestored {
                name: s("Code"),
                kept_by: Some(s("Links"))
            }),
            "Restored list \u{201c}Code\u{201d}; its items stayed in \u{201c}Links\u{201d}"
        );
        assert_eq!(
            said(ToastMessage::RestoredWith {
                count: 1,
                name: s("Work"),
                board: true
            }),
            "Restored 1 item; the board \u{201c}Work\u{201d} came back with it"
        );
        assert_eq!(
            said(ToastMessage::RestoredWith {
                count: 2,
                name: s("Code"),
                board: false
            }),
            "Restored 2 items; the list \u{201c}Code\u{201d} came back with it"
        );
        assert_eq!(
            said(ToastMessage::BoardRestored { name: s("Work") }),
            "Restored board \u{201c}Work\u{201d}"
        );
        assert_eq!(
            said(ToastMessage::ListRestored {
                name: s("Code"),
                kept_by: None
            }),
            "Restored list \u{201c}Code\u{201d}"
        );
        let restored = |back, total| {
            said(ToastMessage::ListRestoredItems {
                name: s("Code"),
                back,
                total,
            })
        };
        assert_eq!(
            restored(7, 7),
            "Restored list \u{201c}Code\u{201d} with its 7 items"
        );
        assert_eq!(
            restored(1, 1),
            "Restored list \u{201c}Code\u{201d} with its 1 item"
        );
        assert_eq!(
            restored(5, 7),
            "Restored list \u{201c}Code\u{201d} with 5 of 7 items; 2 had moved"
        );
        assert_eq!(
            restored(0, 1),
            "Restored list \u{201c}Code\u{201d} with 0 of 1 item; 1 had moved"
        );
        assert_eq!(
            said(ToastMessage::ListTrashed { name: s("Code") }),
            "Deleted list \u{201c}Code\u{201d}"
        );
        assert_eq!(
            said(ToastMessage::BackupRestored {
                items: 0,
                in_trash: 0,
                brought_back: 0,
                mended: 0,
                left_out: None
            }),
            "Nothing to restore: your library already has everything in that backup"
        );
        assert_eq!(
            said(ToastMessage::BackupRestored {
                items: 3,
                in_trash: 0,
                brought_back: 1,
                mended: 0,
                left_out: None
            }),
            "Restored 3 items from the backup. 1 item in this library could not be read and was \
             brought back as a new item; the old one stays where it is."
        );
        assert_eq!(
            said(ToastMessage::BackupRestored {
                items: 3,
                in_trash: 0,
                brought_back: 2,
                mended: 0,
                left_out: None
            }),
            "Restored 3 items from the backup. 2 items in this library could not be read and were \
             brought back as new items; the old ones stay where they are."
        );
        for (items, mended, text) in [
            (0, 1, "1 item with a damaged or missing file was repaired."),
            (
                3,
                2,
                "Restored 3 items from the backup. 2 items with damaged or missing files were \
                 repaired.",
            ),
        ] {
            assert_eq!(
                said(ToastMessage::BackupRestored {
                    items,
                    in_trash: 0,
                    brought_back: 0,
                    mended,
                    left_out: None
                }),
                text
            );
        }
        for (items, in_trash, text) in [
            (5, 0, "Restored 5 items from the backup"),
            (
                1,
                1,
                "Restored 1 item from the backup; 1 of them is also in the Trash",
            ),
            (
                5,
                2,
                "Restored 5 items from the backup; 2 of them are also in the Trash",
            ),
        ] {
            assert_eq!(
                said(ToastMessage::BackupRestored {
                    items,
                    in_trash,
                    brought_back: 0,
                    mended: 0,
                    left_out: None
                }),
                text
            );
        }
        // A restore that left sensitive items out says how many, and why.
        for (items, in_trash, left, text) in [
            (
                5,
                0,
                Some(left_out(1, LeftOutWhy::NoPassword)),
                "Restored 5 items from the backup. 1 sensitive item was left out: this backup\u{2019}s master password wasn\u{2019}t entered. Restore this backup again to enter it.",
            ),
            (
                5,
                2,
                Some(left_out(3, LeftOutWhy::OtherAccount)),
                "Restored 5 items from the backup; 2 of them are also in the Trash. 3 sensitive items were left out: this backup\u{2019}s key belongs to another Windows account or PC, or a Windows password reset locked it. If you can, restore this backup in the Windows account that made it.",
            ),
            // Not "your library already has everything in that backup".
            (
                0,
                0,
                Some(left_out(2, LeftOutWhy::KeyStore)),
                "No items were restored. 2 sensitive items were left out: Windows couldn\u{2019}t open this backup\u{2019}s key. Restart Windows, then try again.",
            ),
            (
                0,
                0,
                Some(left_out(2, LeftOutWhy::NoKey)),
                "No items were restored. 2 sensitive items were left out: your library doesn\u{2019}t have this backup\u{2019}s key. Try another backup.",
            ),
        ] {
            assert_eq!(
                said(ToastMessage::BackupRestored {
                    items,
                    in_trash,
                    brought_back: 0,
                    mended: 0,
                    left_out: left,
                }),
                text
            );
        }
        assert_eq!(
            said(ToastMessage::DatabaseRebuilt {
                restored: 5,
                recovered: 2,
                kept: s("old"),
                unreadable: false,
                missing_sensitive: 0,
                left_out: Some(left_out(3, LeftOutWhy::Damaged)),
            }),
            "Library rebuilt: 5 items restored, 2 recovered. Your old library is kept in the folder old. 3 sensitive items were left out: the data in this backup is damaged."
        );
        assert_eq!(said(ToastMessage::Imported { items: 1 }), "Imported 1 item");
        assert_eq!(said(ToastMessage::ThemeSet(Theme::System)), "Theme: System");
        assert_eq!(said(ToastMessage::ThemeSet(Theme::Light)), "Theme: Light");
        assert_eq!(said(ToastMessage::ThemeSet(Theme::Dark)), "Theme: Dark");
        assert_eq!(said(ToastMessage::PanelOnTop(true)), "Keep Panel open: on");
        assert_eq!(
            said(ToastMessage::Pinned { on: true, count: 1 }),
            "1 item pinned"
        );
        assert_eq!(
            said(ToastMessage::Pinned { on: true, count: 3 }),
            "3 items pinned"
        );
        assert_eq!(
            said(ToastMessage::Pinned {
                on: false,
                count: 1
            }),
            "1 item unpinned"
        );
        assert_eq!(
            said(ToastMessage::Pinned {
                on: false,
                count: 2
            }),
            "2 items unpinned"
        );
        assert_eq!(said(ToastMessage::Duplicated), "Duplicated");
        assert_eq!(said(ToastMessage::ListAdded), "List added");
        assert_eq!(said(ToastMessage::ListSaved), "List saved");
        assert_eq!(
            said(ToastMessage::SwitchToManual {
                list: snipdeck_core::ListId::generate()
            }),
            "Switch this list to Manual order?"
        );
        assert_eq!(said(ToastMessage::BoardSaved), "Board saved");
        assert_eq!(said(ToastMessage::SettingsReset), "Settings reset");
        assert_eq!(said(ToastMessage::StackCleared), "Paste stack cleared");
        assert_eq!(said(ToastMessage::RecentDeleted), "Removed from Recent");
        assert_eq!(said(ToastMessage::RecentCleared), "Recent cleared");
        assert_eq!(
            said(ToastMessage::PickerRecentsCleared),
            "Recently used emoji and colours cleared"
        );
        assert_eq!(
            said(ToastMessage::ColourRecentsCleared),
            "Recent colours cleared"
        );
        assert_eq!(
            said(ToastMessage::SavedColoursTrashed { count: 1 }),
            "Moved 1 saved colour to the Trash"
        );
        assert_eq!(
            said(ToastMessage::SavedColoursTrashed { count: 37 }),
            "Moved 37 saved colours to the Trash"
        );
        assert_eq!(
            said(ToastMessage::GroupNeedsList),
            "Open a list to group its items"
        );
        assert_eq!(
            said(ToastMessage::GroupColourFilter),
            "Clear the colour filter to group items"
        );
        assert_eq!(
            said(ToastMessage::GroupNothing),
            "Select the items to group first"
        );
        assert_eq!(
            said(ToastMessage::GroupTooDeep),
            "Groups nest three levels deep at most"
        );
        assert_eq!(
            said(ToastMessage::TagDeleted { name: s("work") }),
            "Deleted the tag “work”"
        );
        assert_eq!(
            said(ToastMessage::TagMerged {
                from: s("work"),
                into: s("Work")
            }),
            "Merged the tag “work” into “Work”"
        );
        assert_eq!(
            said(ToastMessage::SavedAgain {
                list: s("Notes"),
                was_in: s("Snippets")
            }),
            "Saved to Notes. The same text was already in Snippets."
        );
        assert_eq!(
            said(ToastMessage::UndoStopped),
            "That edit of a sensitive item cannot be undone: its text is not kept"
        );
        assert_eq!(
            said(ToastMessage::RecentDeleteKept),
            "What was deleted from Recent cannot be brought back. Nothing else was undone."
        );
        assert_eq!(
            said(ToastMessage::HistoryStepLost),
            "That step cannot be undone any more: what it changed was deleted for good"
        );
        assert_eq!(
            said(ToastMessage::AddAlreadyTrashed),
            "Nothing was undone: what that step added is already in the Trash"
        );
        assert_eq!(said(ToastMessage::FileMoved), "File moved or deleted");
        assert_eq!(
            said(ToastMessage::NameTooLong { max: 100 }),
            "Names can have at most 100 characters"
        );
        assert_eq!(
            said(ToastMessage::FilesTooLarge),
            "Some files were left out: together they are over 64 MB"
        );
        assert_eq!(
            said(ToastMessage::TriggerOverlaps {
                other: "Signature".into()
            }),
            "Saved. This trigger overlaps the trigger of “Signature”, so one of them may never fire."
        );
        assert_eq!(
            said(ToastMessage::TriggerOverlaps {
                other: String::new()
            }),
            "Saved. This trigger overlaps another trigger, so one of them may never fire.",
            "an untitled item is not named as “”"
        );
        assert_eq!(
            said(ToastMessage::TypingUnavailable),
            "Couldn’t start typing triggers. Nothing will be expanded or suggested."
        );
        assert_eq!(said(ToastMessage::DockSet(None)), "Panel floats again");
        assert_eq!(
            said(ToastMessage::DockSet(Some(DockEdge::Left))),
            "Panel docked to the left edge"
        );
        assert_eq!(
            said(ToastMessage::DockSet(Some(DockEdge::Bottom))),
            "Panel docked to the bottom edge"
        );
        assert_eq!(
            said(ToastMessage::PanelOnTop(false)),
            "Keep Panel open: off"
        );
        assert_eq!(
            said(ToastMessage::Imported { items: 0 }),
            "Nothing new to import"
        );
        let panel = said(ToastMessage::PanelHidden {
            chord: Some(s("Ctrl+Shift+Space")),
        });
        assert!(
            panel.contains("Press Ctrl+Shift+Space or click the tray icon"),
            "{panel}"
        );
        assert!(!said(ToastMessage::PanelHidden { chord: None }).contains("Press"));
        assert_eq!(
            said(ToastMessage::StackMarked {
                chord: Some(s("Ctrl+Shift+U"))
            }),
            "Marked for the paste stack. Press Ctrl+Shift+U in your app to paste the next item."
        );
        assert_eq!(
            said(ToastMessage::StackMarked { chord: None }),
            "Marked for the paste stack. Set a Paste next shortcut in Settings to paste the next item."
        );
        assert!(
            said(ToastMessage::HotkeyInUse {
                chord: s("Ctrl+Alt+Space")
            })
            .starts_with("Ctrl+Alt+Space")
        );
        let tip = |action, state| said(ToastMessage::ShortcutTip { action, state });
        assert_eq!(
            tip(HotkeyAction::PasteNext, ShortcutState::Set(s("Ctrl+Alt+V"))),
            "Tip: Paste next is Ctrl+Alt+V"
        );
        let unset = tip(HotkeyAction::Capture, ShortcutState::NotSet);
        assert!(
            unset.contains("Quick capture") && unset.contains("no shortcut"),
            "{unset}"
        );
        assert!(unset.contains("Settings > Shortcuts"), "{unset}");
        let taken = tip(
            HotkeyAction::TogglePanel,
            ShortcutState::Taken(s("Ctrl+Alt+Space")),
        );
        assert!(
            taken.contains("Ctrl+Alt+Space") && taken.contains("another app"),
            "{taken}"
        );
        assert_eq!(
            said(ToastMessage::HotkeysFailed {
                chords: s("Ctrl+Alt+Space, Ctrl+Alt+V")
            }),
            "These shortcuts are not working: Ctrl+Alt+Space, Ctrl+Alt+V. Settings > Shortcuts says why."
        );
    });
}

#[test]
fn a_failure_toast_names_its_cause_and_ends_with_what_to_do() {
    on_ui_thread(|| {
        let ui = ui();
        let said = |m: ToastMessage| toast_text(&ui, &m);
        assert_eq!(
            said(ToastMessage::DailyBackupFailed(Cause::Other)),
            "Couldn’t make today’s backup. Use Back up now in Settings to try again; if it keeps failing, open the data folder from Settings and check that it can be written to."
        );
        // DATA-35: an unknown cause never blames the disk.
        for m in [
            ToastMessage::DailyBackupFailed(Cause::Other),
            ToastMessage::BackupFailed(Cause::Other),
            ToastMessage::ExportFailed(Cause::Other),
            ToastMessage::TrashPurgeFailed,
        ] {
            assert!(!said(m).contains("disk has room"));
        }
        assert_eq!(
            said(ToastMessage::UseFailed(Cause::DiskFull)),
            "Couldn’t use this item: the disk is full. Free up some space, then try again."
        );
        let causes = [
            Cause::Other,
            Cause::DiskFull,
            Cause::InUse,
            Cause::Locked,
            Cause::NotArchive,
            Cause::TooNew,
            Cause::NotAllowed,
        ];
        let failures: [fn(Cause) -> ToastMessage; 7] = [
            ToastMessage::UseFailed,
            ToastMessage::ChangeFailed,
            ToastMessage::BackupFailed,
            ToastMessage::DailyBackupFailed,
            ToastMessage::RestoreFailed,
            ToastMessage::ImportFailed,
            ToastMessage::ExportFailed,
        ];
        for make in failures {
            let mut texts = Vec::new();
            for cause in causes {
                let text = said(make(cause));
                assert!(text.starts_with("Couldn’t "), "{text}");
                assert!(
                    text.ends_with('.') && !text.ends_with(".."),
                    "ends with the action: {text}"
                );
                texts.push(text);
            }
            // The unknown cause has its own plain sentence, and a cause the error names is
            // never reworded as the unknown one.
            assert_ne!(texts[1], texts[0], "{texts:?}");
            assert_ne!(texts[2], texts[0], "{texts:?}");
            assert_ne!(
                texts[6], texts[0],
                "a permission is not the unknown cause: {texts:?}"
            );
            assert_ne!(
                texts[6], texts[2],
                "a permission is not a file in use: {texts:?}"
            );
        }
        assert!(
            said(ToastMessage::ImportFailed(Cause::NotArchive)).contains("isn’t a file Snipdeck")
        );
        assert!(said(ToastMessage::ImportFailed(Cause::TooNew)).contains("newer Snipdeck"));
    });
}

#[test]
fn toast_words_follow_the_selected_translation() {
    on_ui_thread(|| {
        let ui = ui();
        let pasted = ToastMessage::Pasted {
            item: String::new(),
            app: s("Outlook"),
        };
        let copied = ToastMessage::Copied;
        assert_eq!(toast_text(&ui, &copied), "Copied");
        slint::select_bundled_translation("de").expect("de is bundled");
        assert_eq!(toast_text(&ui, &copied), "Kopiert");
        assert_eq!(toast_text(&ui, &pasted), "In Outlook eingefügt");
        slint::select_bundled_translation("").expect("back to the source language");
        assert_eq!(toast_text(&ui, &pasted), "Pasted into Outlook");
    });
}

// tools 9: the eyedropper's busy keys are named in the selected language, not fixed English.
#[test]
fn the_eyedropper_busy_keys_follow_the_selected_translation() {
    on_ui_thread(|| {
        let ui = ui();
        let busy = ToastMessage::EyedropKeysBusy {
            keys: vec![KeyName::Left, KeyName::Space, KeyName::Escape],
        };
        assert!(toast_text(&ui, &busy).contains("Left, Space, Esc"));
        slint::select_bundled_translation("de").expect("de is bundled");
        let german = toast_text(&ui, &busy);
        slint::select_bundled_translation("").expect("back to the source language");
        assert!(german.contains("Links, Leertaste, Esc"), "{german}");
    });
}

#[test]
fn a_start_up_failure_names_its_reason_and_the_way_back() {
    on_ui_thread(|| {
        let ui = ui();
        let text = snipdeck_app::wording::startup_failure_text(&ui, "C:\\Data: database is locked");
        assert!(text.contains("C:\\Data: database is locked"), "{text}");
        assert!(text.contains("backups folder"), "{text}");
        assert!(!text.contains("{}"), "{text}");
    });
}

/// TOAST-1 and TOAST-2: the button of every kind of toast is worded in the language shown.
#[test]
fn the_toast_button_follows_the_selected_translation() {
    use snipdeck_app::controller::{ToastPhase, ToastView};
    use snipdeck_app::toast::ToastKind;
    on_ui_thread(|| {
        let ui = ui();
        let view = |message: ToastMessage, undo: bool, open_log: bool| ToastView {
            seq: 1,
            kind: ToastKind::Neutral,
            message,
            phase: ToastPhase::Hold,
            undo,
            edit: false,
            open_log,
            outside: false,
        };
        let undo = view(ToastMessage::Copied, true, false);
        let log = view(ToastMessage::CrashedLastTime, false, true);
        let switch = view(
            ToastMessage::SwitchToManual {
                list: snipdeck_core::ListId::generate(),
            },
            false,
            false,
        );
        let none = view(ToastMessage::Copied, false, false);
        let words = |ui: &PanelWindow| {
            [&undo, &log, &switch, &none].map(|v| snipdeck_app::wording::toast_button_text(ui, v))
        };
        assert_eq!(words(&ui), ["Undo", "Open log", "Switch", ""]);
        slint::select_bundled_translation("de").expect("de is bundled");
        let german = words(&ui);
        slint::select_bundled_translation("").expect("back to the source language");
        assert_ne!(german[0], "Undo");
        assert_ne!(german[1], "Open log");
        assert_ne!(german[2], "Switch");
        assert_eq!(german[3], "");
    });
}

/// A refused password change names the items: where each is, the first ones only, and never an
/// empty name.
#[test]
fn unreadable_items_are_named_with_their_place() {
    on_ui_thread(|| {
        let ui = ui();
        let mut items = [
            unreadable("Bank", UnreadablePlace::List(s("Work"))),
            unreadable("", UnreadablePlace::Trash),
            unreadable(&"x".repeat(50), UnreadablePlace::TrashedWith(s("Old list"))),
            unreadable("Fourth", UnreadablePlace::List(s("Work"))),
        ];
        let said = |items: &[UnreadableItem], shown| {
            snipdeck_app::wording::unreadable_items(&ui, items, shown)
        };
        let intro = "Nothing was changed: 4 sensitive items are damaged and can’t be opened. \
                     A backup may still have good copies. To go on without them, delete them, \
                     then delete them for good in the Trash, and try again.";
        let check = "Other items may have the same name. Unlock and open an item before you \
                     delete it: one that opens is fine.";
        let restore = "Restore a trashed list or board before you delete an item in it: \
                       deleting the list or board for good deletes everything inside.";
        let trashed = "To open an item that is in the Trash, restore it first.";
        assert_eq!(
            said(&items, 3),
            format!(
                "{intro}\n“Bank”, in the list “Work”\n“Sensitive item”, in the Trash\n“{}…”, \
                 inside “Old list” in the Trash\nand 1 more\n{check}\n{trashed}\n{restore}",
                "x".repeat(40)
            )
        );
        assert_eq!(
            toast_text(
                &ui,
                &ToastMessage::MasterItemsUnreadable {
                    items: items.to_vec()
                }
            ),
            format!(
                "{intro}\n“Bank”, in the list “Work”\nand 3 more\n{check}\n{trashed}\n{restore}"
            )
        );
        let one = said(&items[..1], 5);
        assert!(!one.contains("more") && !one.contains("Restore"), "{one}");
        // One missing file is enough: it may only be away, so deleting is the last resort.
        items[3].why = UnreadableWhy::File;
        let file = said(&items, 5);
        assert!(!file.contains("items are damaged"), "{file}");
        assert!(
            file.contains("bring its files back and try again. If the files are lost, a backup"),
            "{file}"
        );
    });
}

/// Items the key could not encrypt are named after what else happened, and never called encrypted.
#[test]
fn items_left_in_plain_text_are_named_after_the_unlock() {
    on_ui_thread(|| {
        let ui = ui();
        let items = vec![
            unreadable("Bank", UnreadablePlace::List(s("Work"))),
            unreadable("Card", UnreadablePlace::Trash),
        ];
        let said = |done| {
            let items = items.clone();
            toast_text(&ui, &ToastMessage::ItemsNotEncrypted { done, items })
        };
        let alone = said(None);
        assert!(
            alone.starts_with("2 sensitive items are not encrypted, because "),
            "{alone}"
        );
        assert!(
            alone.contains("\n“Bank”, in the list “Work”\nand 1 more\nNo content was changed. "),
            "{alone}"
        );
        let unlocked = toast_text(&ui, &ToastMessage::Unlocked);
        assert_eq!(
            said(Some(Box::new(ToastMessage::Unlocked))),
            format!("{unlocked}\n{alone}")
        );
    });
}

/// A password step that also lost what was typed says both.
#[test]
fn a_lost_editor_is_named_after_the_password_step() {
    on_ui_thread(|| {
        let ui = ui();
        let done = ToastMessage::MasterPasswordRemoved;
        assert_eq!(
            toast_text(
                &ui,
                &ToastMessage::TypedTextLost {
                    done: Some(Box::new(done.clone()))
                }
            ),
            format!(
                "{}\n{}",
                toast_text(&ui, &done),
                toast_text(&ui, &ToastMessage::TypedTextLost { done: None })
            )
        );
    });
}

/// Japanese and Chinese put no space after "。": sentences that are put together from parts must
/// not leave one, and the other languages keep theirs.
#[test]
fn joined_sentences_are_spaced_as_the_language_does() {
    on_ui_thread(|| {
        let ui = ui();
        let messages = [
            ToastMessage::DatabaseRebuilt {
                restored: 5,
                recovered: 2,
                kept: s("old"),
                unreadable: false,
                missing_sensitive: 1,
                left_out: Some(left_out(2, LeftOutWhy::Damaged)),
            },
            ToastMessage::DeleteFailed(Cause::Other),
            ToastMessage::BackupRestored {
                items: 3,
                in_trash: 0,
                brought_back: 0,
                mended: 0,
                left_out: Some(left_out(3, LeftOutWhy::NoPassword)),
            },
        ];
        for tag in ["de", "es", "fr", "ja", "pt-BR", "zh-Hans"] {
            snipdeck_app::language::apply(tag).expect("bundled language");
            for message in &messages {
                let said = toast_text(&ui, message);
                let cjk = tag == "ja" || tag == "zh-Hans";
                assert_eq!(said.contains('。'), cjk, "{tag}: {said}");
                assert!(!said.contains("。 "), "{tag}: {said}");
                assert_eq!(said.contains(". "), !cjk, "{tag}: {said}");
            }
        }
        snipdeck_app::language::apply("pt-BR").expect("bundled language");
        assert!(toast_text(&ui, &messages[0]).contains("Sua biblioteca antiga foi mantida"));
        slint::select_bundled_translation("").expect("untranslated");
    });
}
