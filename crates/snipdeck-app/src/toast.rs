//! What the toast says after a use. Variants carry the data; the UI layer owns the wording
//! (`@tr`), so translations never live in Rust.

use snipdeck_core::UseOutcome;
use snipdeck_platform::route::{CopyReason, Route};

use crate::{
    controller::LeftOut,
    failure::Cause,
    panel::friendly_app_name,
    settings::{DockEdge, Theme},
    usecase::UseError,
};

/// How the toast is styled (DESIGN.md §4 Toast).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    /// Information.
    Neutral,
    /// It worked (shown with a check icon).
    Success,
    /// It failed (shown with a warning icon).
    Danger,
}

/// What a global shortcut is, for the words that teach it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutState {
    /// Set to this chord, and working as far as is known.
    Set(String),
    /// No chord: the shortcut is off.
    NotSet,
    /// Set to this chord, but another app owns it, so it does nothing.
    Taken(String),
    /// Set to this chord, but it could not be registered (another Snipdeck shortcut has it, or
    /// Windows refused it), so it does nothing.
    NotWorking(String),
}

/// Why "Make a template from these…" made none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoTemplate {
    /// An item holds no plain text (a picture, a file, a template already), or no text at all.
    NotText,
    /// The texts are the same.
    Same,
    /// The texts are not versions of one text.
    TooDifferent,
    /// Too much text to compare.
    TooLong,
    /// The editor holds another item, so the template has nowhere to open.
    EditorOpen,
}

/// The items a copy of several left out, by reason.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CopyGaps {
    /// Sensitive ones: they are copied one at a time, under the rules a single one has.
    pub sensitive: usize,
    /// Ones with no text to join (a picture, files).
    pub without_text: usize,
    /// Ones whose text could not be read (a lost file, damaged text), or that are gone.
    pub unreadable: usize,
}

/// The message, before translation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToastMessage {
    /// "Pasted “{item}” into {app}" ("Pasted into {app}" with no item name: a colour or styled text).
    Pasted {
        /// The item's name as the toast shows it ([`item_name`]); empty when there is none.
        item: String,
        /// A readable app name.
        app: String,
    },
    /// "Pasted into {app}. Your earlier clipboard could not be put back."
    PastedNotRestored {
        /// A readable app name.
        app: String,
    },
    /// "Copied".
    Copied,
    /// "Copied, without {count} sensitive items. Copy them one at a time.": several items copied at
    /// once, some of them left out.
    CopiedWithout(CopyGaps),
    /// "Nothing copied. Copy sensitive items one at a time.": every one of several items was left out.
    NothingCopied(CopyGaps),
    /// "Copied. {app} runs as administrator, so Snipdeck can’t paste into it."
    CopiedElevated {
        /// A readable app name.
        app: String,
    },
    /// "Copied. Nothing in {app} can take text right now."
    CopiedNothingFocused {
        /// A readable app name.
        app: String,
    },
    /// "Copied. Pasting into {app} is turned off."
    CopiedExcluded {
        /// A readable app name.
        app: String,
    },
    /// "Copied. The window you were using went away."
    CopiedTargetGone,
    /// "Copied. Only part of the keys went out, so some typed text may be gone."
    CopiedPartlySent,
    /// "Couldn’t reach the clipboard. Another app may be using it."
    ClipboardBusy,
    /// "This template can’t be read. Open it to fix it."
    TemplateBroken,
    /// "Unlock your library to use this item"
    Locked,
    /// "Library unlocked" (the master password was accepted)
    Unlocked,
    /// "Master password set"
    MasterPasswordSet,
    /// "Master password changed"
    MasterPasswordChanged,
    /// "Master password removed"
    MasterPasswordRemoved,
    /// "Master password changed. Snipdeck couldn’t open the library with it just now; ..."
    MasterPasswordChangedNotOpen,
    /// "Master password removed. Snipdeck couldn’t open the library just now; ..."
    MasterPasswordRemovedNotOpen,
    /// "Windows Hello didn’t work, so it was turned off. You can turn it on again in Settings."
    HelloTurnedOff,
    /// "Windows Hello was not turned on" (the user cancelled the prompt that turns it on)
    HelloNotTurnedOn,
    /// "Windows Hello didn’t work, so it was not turned on" (the prompt that turns it on failed)
    HelloEnrolFailed,
    /// "Unlock your library first, so a copy includes your sensitive items."
    UnlockFirst,
    /// "2 sensitive items in this backup need its master password. Enter it, then restore or
    /// rebuild again. ..." Nothing was written.
    BackupNeedsPassword {
        /// The items that wait for it.
        count: usize,
    },
    /// "Password accepted. Restore or rebuild again to bring back the sensitive items."
    BackupPasswordAccepted,
    /// "Nothing was restored. Restore or rebuild again to go on without the sensitive items."
    /// (the user closed the prompt)
    BackupPasswordLeft,
    /// "Your library locked. The sensitive item you were editing was closed without saving."
    LockedEditorClosed,
    /// "What you were typing in a sensitive item could not be brought back. You have to type it again." (after an unlock: the
    /// text sealed at the lock does not open)
    TypedTextLost {
        /// What else happened, said first: the password was changed or removed.
        done: Option<Box<ToastMessage>>,
    },
    /// The item is there, and the file with its content is missing.
    ItemFileMissing,
    /// Saved, without the ticked tags that were deleted while the editor was open.
    SavedWithoutTags {
        /// The list the item is in.
        list: String,
        /// The names of those tags.
        tags: Vec<String>,
    },
    /// "Your library locked. What you were typing in the sensitive item is kept, and comes back
    /// when you unlock."
    LockedEditorKept,
    /// "Unlocked. What you were typing in the sensitive item comes back when you close this
    /// editor.": another item was opened while the library was locked.
    UnlockedEditorWaits,
    /// "Library unlocked. This item uses your clipboard, so copy what it needs, then paste it
    /// again.": the clipboard may hold the password just typed, so the unlock did not go on.
    UnlockedUseAgain,
    /// "Your library locked after a while. The form for the sensitive template you were filling in
    /// was closed."
    LockedFillClosed,
    /// "Saved to {list}" (quick capture).
    Saved {
        /// The list's name.
        list: String,
    },
    /// "No colour in the clipboard" (Ctrl+V on the Colours tab found none).
    NoColourOnClipboard,
    /// "Already saved in {list}" (a colour saved twice selects the first).
    AlreadySaved {
        /// The list's name.
        list: String,
    },
    /// "≈ royalblue, not exactly a colour name. Nothing copied" (a copy as Name of a colour that no
    /// CSS keyword is exactly).
    NameNotExact {
        /// The nearest keyword.
        name: String,
        /// That keyword's colour, as hex.
        hex: String,
    },
    /// "Saved to `list`. The same text was already in `was_in`." (a capture or a Ctrl+V of text
    /// another item holds): it is saved anyway, and Undo takes it back.
    SavedAgain {
        /// The list the copy went to.
        list: String,
        /// The list that holds the same text.
        was_in: String,
    },
    /// "Added to {list}" / "Added {count} items to {list}" (Ctrl+V on a list), with Undo and Edit.
    AddedTo {
        /// The list's name.
        list: String,
        /// How many items were made.
        count: usize,
    },
    /// "Added to {list} as text. The file itself is not kept." (Explorer's "Save contents to
    /// Snipdeck" on text files: what was saved is the text inside, not a File item), with Undo
    /// and Edit.
    AddedFileText {
        /// The list's name.
        list: String,
    },
    /// "Added to {list}. Some were skipped: folders, and files that are empty, too large or
    /// unreadable." (Ctrl+V or a drop where some could not be used), with Undo and Edit.
    AddedSomeFiles {
        /// The list's name.
        list: String,
    },
    /// Both of the above: the text was saved, and some files were not.
    AddedSomeFilesText {
        /// The list's name.
        list: String,
    },
    /// "Nothing was added. Folders, and files or pictures that are empty, too large or
    /// unreadable, are skipped."
    FilesNotAdded,
    /// "Snipdeck is running as administrator, so it did not open that. Close Snipdeck, then start
    /// it normally." (a file or an Explorer save from a later launch)
    RefusedElevated,
    /// "That is too many files to add at once"
    TooManyFiles,
    /// "Drop to add to {list}" (files dragged over a window).
    DropTo {
        /// The list's name.
        list: String,
    },
    /// "That looks like a password or key, so it was not saved. Check it, then save." (Ctrl+V
    /// with a secret on the clipboard opens the editor instead of saving)
    LooksSecret,
    /// "This looks like a password or key, and your library is locked, so it was not saved.
    /// Unlock it, then save again."
    LooksSecretLocked,
    /// "An item is open in the editor, so the pasted text was not added. Close it, then paste
    /// again." (Ctrl+V with a secret while an item editor is open)
    PasteNotAddedEditorOpen,
    /// "Nothing to save. Copy some text first." (quick capture with no text on the clipboard)
    NothingToSave,
    /// "Nothing to capture: select or copy text first" (the capture hotkey with no selection and
    /// no text on the clipboard)
    NothingToCapture,
    /// "The library could not be unlocked or changed. Nothing was changed." (a master password step
    /// failed after Settings was closed, so the form could not say so)
    MasterNotChanged,
    /// Sealing the library under a new key failed with Settings closed; nothing changed.
    MasterReSealFailed,
    /// Some sensitive items cannot be opened, so the key was not changed (with Settings closed).
    MasterItemsUnreadable {
        /// All of them.
        items: Vec<snipdeck_store::UnreadableItem>,
    },
    /// The library is open and its key in use, and these sensitive items are still plain text:
    /// their content cannot be read, so it cannot be encrypted.
    ItemsNotEncrypted {
        /// What else happened: unlocked, a password set. `None`: nothing worth a word.
        done: Option<Box<ToastMessage>>,
        /// All of them.
        items: Vec<snipdeck_store::UnreadableItem>,
    },
    /// "Copied {count} colours as {how}" (a palette copied whole from its menu)
    PaletteCopied {
        /// How many colours went out.
        count: usize,
        /// The way they were written.
        how: snipdeck_colour::PaletteCopy,
    },
    /// "That text is too large to save" (quick capture over 5 MB)
    TooLargeToSave,
    /// "There is no list to save into. Add a list first."
    NoListToSave,
    /// "Saved from clipboard": the Main window’s Save from clipboard. Its button is Show.
    SavedFromClipboard {
        /// The list it went into.
        list: String,
    },
    /// "Nothing to paste next. Pin an item, or add one to this list."
    NothingToPasteNext,
    /// "A stack is running. End it before you mark more items."
    StackRunning,
    /// "Marked for the paste stack. Press {chord} in your app to paste the next item." (the first
    /// mark of a session; without a chord it points at Settings)
    StackMarked {
        /// The Paste next chord, or `None` when it is switched off.
        chord: Option<String>,
    },
    /// "Paste stack cleared": Clear in the stack bar, Esc, or the End paste stack command. The
    /// toast's button puts the marks and the place in the walk back (audit 5 M11).
    StackCleared,
    /// "The form was closed without pasting"
    FormClosed,
    /// "The taskbar is on that edge. Pick another edge, or move the taskbar."
    TaskbarEdge,
    /// "Already at the first item." (Paste previous or Paste from the first with nothing pasted yet)
    PasteNextAtStart,
    /// "That was the last one. Paste next starts again from the first."
    PasteNextFinished,
    /// "{chord} is used by another app. Choose another in Settings."
    HotkeyInUse {
        /// The chord as typed in Settings, for example `Ctrl+Alt+Space`.
        chord: String,
    },
    /// "{chord} can’t be used as a shortcut. Choose another in Settings."
    HotkeyInvalid {
        /// The chord as typed in Settings.
        chord: String,
    },
    /// "{chord} is already used by another Snipdeck shortcut. Choose another in Settings."
    HotkeyOwnAction {
        /// The chord two Snipdeck shortcuts were given.
        chord: String,
    },
    /// "Windows refused {chord} (Windows error {code}). Choose another in Settings."
    HotkeyRefused {
        /// The chord Windows refused.
        chord: String,
        /// The Windows error code.
        code: u32,
    },
    /// "Shortcuts are unavailable, so {chord} is not active. Restart Snipdeck to try again."
    HotkeyUnavailable {
        /// The chord that could not be registered.
        chord: String,
    },
    /// "These shortcuts are not working: {chords}. Settings > Shortcuts says why." (more than one
    /// hotkey could not be registered)
    HotkeysFailed {
        /// The chords, joined with ", ".
        chords: String,
    },
    /// "Tip: {action} is {chord}" (one clause, so no full stop; the first time a feature with a global shortcut is used with the
    /// mouse; once per action). The chord is the one in the settings, never the default.
    ShortcutTip {
        /// The feature.
        action: crate::settings::HotkeyAction,
        /// What the settings and the last registration say about its chord.
        state: ShortcutState,
    },
    /// "Snipdeck is still running. Press {chord} or click the tray icon to bring the panel back."
    /// (shown once, the first time the Panel hides itself)
    PanelHidden {
        /// The Panel hotkey, or `None` when it is switched off.
        chord: Option<String>,
    },
    /// "Couldn’t use this item. Try again, or restart Snipdeck if it keeps happening." (the
    /// cause is not known)
    Failed,
    /// A use that failed for a cause the error names: "Couldn’t use this item: the disk is full.
    /// Free up some space, then try again."
    UseFailed(Cause),
    /// "Couldn’t open that window" (the Picker or the fill form could not be shown)
    WindowNotShown,
    /// "Couldn’t save your settings. Snipdeck will try again."
    SettingsNotSaved,
    /// "Your settings file was damaged. Snipdeck kept what it could read; the original is saved
    /// as settings.json.bad."
    SettingsDamaged,
    /// "Couldn’t read your settings file, so Snipdeck started with the defaults. Changes to
    /// settings won't be saved until you fix or remove the file."
    SettingsUnreadable,
    /// "Your library couldn’t be opened, so it was moved aside to {folder}." With a backup in
    /// the folder it adds that Settings > Rebuild from backup restores the newest one.
    LibrarySetAside {
        /// The folder the library was moved into (a name inside the data folder).
        folder: String,
        /// Whether the data folder holds a backup to rebuild from.
        has_backup: bool,
    },
    /// "Snipdeck can’t watch the clipboard, so Recent stays empty. Restart Snipdeck to try again."
    ClipboardWatchFailed,
    /// "Moved 3 items to the Trash" (with Undo).
    ItemsTrashed {
        /// How many.
        count: usize,
    },
    /// "Deleted list “Code”" (with Undo).
    ListTrashed {
        /// Its name.
        name: String,
    },
    /// "Cleared 12 items from “Work”" (with Undo): Clear board.
    BoardCleared {
        /// How many items went to the Trash.
        count: usize,
        /// The board's name.
        name: String,
    },
    /// "Deleted board “Work”" (with Undo).
    BoardTrashed {
        /// Its name.
        name: String,
    },
    /// "Restored 2 items".
    Restored {
        /// How many Trash entries came back.
        count: usize,
    },
    /// "Restored 1 item; the board “Work” came back with it": a picked item sat in a trashed
    /// board or list, which cannot stay in the Trash around a live item, so it came back too.
    RestoredWith {
        /// How many Trash entries were picked.
        count: usize,
        /// The name of the board or list that came back with them.
        name: String,
        /// Whether that is a board (else a list).
        board: bool,
    },
    /// "Restored board “Work”": a deleted board came back (Undo, or restored from the Trash),
    /// with the lists and items that went with it.
    BoardRestored {
        /// The board's name.
        name: String,
    },
    /// "Restored list “Work”", with the list that kept its items when it was deleted ("Its items
    /// stayed in “Code”"); `None`: nothing is known to have been kept. Only for a list deleted
    /// before its items were recorded (see [`ToastMessage::ListRestoredItems`]).
    ListRestored {
        /// The list's name.
        name: String,
        /// The list its items went to on delete.
        kept_by: Option<String>,
    },
    /// "Restored list “Work” with 5 of 7 items; 2 had moved": a deleted list came back and its
    /// items that were still where the delete left them went back into it.
    ListRestoredItems {
        /// The list's name.
        name: String,
        /// How many items went back into it.
        back: usize,
        /// How many items the delete had handed to another list.
        total: usize,
    },
    /// "Undid delete": the history took a step back.
    Undone {
        /// What was taken back.
        action: crate::history::Action,
    },
    /// "Open a list to group its items": Ctrl+G in a search or a view of several lists.
    GroupNeedsList,
    /// "Clear the colour filter to group items": the rows show no group headers under it.
    GroupColourFilter,
    /// "Select the items to group first".
    GroupNothing,
    /// "Groups nest three levels deep at most": a nest or a new group inside a group would go
    /// deeper.
    GroupTooDeep,
    /// "Deleted tag work": the items keep their other tags.
    TagDeleted {
        /// The tag's name.
        name: String,
    },
    /// "Merged tag work into Work": the items of the first carry the second now.
    TagMerged {
        /// The tag that went.
        from: String,
        /// The tag its items moved to.
        into: String,
    },
    /// "That edit of a sensitive item cannot be undone": Undo stopped at an edit whose text is
    /// not kept.
    UndoStopped,
    /// "A copy deleted from Recent cannot be brought back": Ctrl+Z in Recent right after deleting there.
    RecentDeleteKept,
    /// "Undid edit, but only the plain text came back": the formats an edit had dropped are no
    /// longer stored, so Undo wrote the text alone.
    UndoneAsText {
        /// What was taken back.
        action: crate::history::Action,
    },
    /// "Snipdeck is checking your library. Try again when the check has finished."
    LibraryBeingChecked,
    /// [`ChangeFailed`](Self::ChangeFailed), then "Nothing was removed." (Delete forever, Empty
    /// Trash)
    DeleteFailed(Cause),
    /// "That step cannot be undone any more: what it changed is gone for good."
    HistoryStepLost,
    /// "Nothing was undone: what that step added is already in the Trash": Undo never deletes for
    /// good what the person put in the Trash.
    AddAlreadyTrashed,
    /// "Redid delete": the history brought a step back.
    Redone {
        /// What was brought back.
        action: crate::history::Action,
    },
    /// "Moved 2 items to Code".
    ItemsMoved {
        /// How many.
        count: usize,
        /// The list they went to.
        list: String,
    },
    /// "Moved to position 2 of 7": says where a keyboard or menu move put the item.
    ItemPlaced {
        /// Its place in the list, from 1.
        position: usize,
        /// How many items the list has.
        total: usize,
    },
    /// "Deleted for good".
    DeletedForever {
        /// How many Trash entries went.
        count: usize,
    },
    /// "The Trash is empty".
    TrashEmptied,
    /// "Snipdeck found a problem in your library. Export a copy to be safe." (the weekly check)
    LibraryProblem,
    /// "Snipdeck ran into a problem. Open the log?" The action opens the log folder
    /// (`crash::open_log_folder`).
    CrashedLastTime,
    /// "Backed up".
    BackupMade,
    /// "Backed up, but {count} items could not be included, such as {first}." (an attachment
    /// could not be read; the rest of the backup is whole)
    BackupMadeSkipping {
        /// How many items were left out.
        count: usize,
        /// The title of the first one.
        first: String,
    },
    /// "This backup holds {now} items, the one before held {was}. The older backups were kept."
    BackupShrunk {
        /// Items in the previous backup.
        was: usize,
        /// Items in this one.
        now: usize,
    },
    /// "Another job on your library is still running. Try again when it has finished." A
    /// backup, export, import, rebuild or restore.
    ArchiveBusy,
    /// "The Store version keeps your library inside the app, so uninstalling removes it. Back up
    /// now also saves a copy in Documents > Snipdeck backups." Shown once (`store_data`).
    StoreDataReminder,
    /// "Your data folder is on a network drive / in a folder {service} syncs. That can damage the
    /// library; keep it on a local disk." Shown at start-up. `service` is empty for a network drive.
    DataFolderAtRisk {
        /// The sync service's name, or empty for a network location.
        service: String,
    },
    /// "Couldn’t make a backup: the disk is full. ..." (a backup the user asked for)
    BackupFailed(Cause),
    /// "Couldn’t make today’s backup. Use Back up now in Settings to try again; ..." (the daily
    /// run)
    DailyBackupFailed(Cause),
    /// "Couldn’t clear old items out of the Trash. ..." (the daily run)
    TrashPurgeFailed,
    /// "Restored 5 items from the backup" (or: nothing was missing).
    BackupRestored {
        /// Items added back.
        items: usize,
        /// How many of them have a twin in the Trash (said after the count when not zero).
        in_trash: usize,
        /// How many of them are items the library had and could not read.
        brought_back: usize,
        /// Items of the library whose damaged files were written again (not among `items`).
        mended: usize,
        /// Sensitive items left out because no key opened them, and why; said last.
        left_out: Option<LeftOut>,
    },
    /// "Couldn’t restore that backup: ..."
    RestoreFailed(Cause),
    /// "Database rebuilt: 5 items restored, 2 recovered. Your old database is kept in the folder ...".
    DatabaseRebuilt {
        /// Items the backup brought back.
        restored: usize,
        /// Items read out of the damaged database that the backup did not hold.
        recovered: usize,
        /// The name of the folder the old database was kept in.
        kept: String,
        /// The damaged database could not be read at all, so newer items were not recovered.
        unreadable: bool,
        /// Sensitive items the old library held that were not in the backup and did not come
        /// back.
        missing_sensitive: usize,
        /// The backup's sensitive items the new library lacks because no key opened them, and
        /// why.
        left_out: Option<LeftOut>,
    },
    /// "Couldn’t reopen your library. Restart Snipdeck; your files are untouched."
    RebuildNeedsRestart,
    /// "Your library was rebuilt, but the cleanup failed. Snipdeck will finish it the next time it starts."
    RebuildUnfinished,
    /// "Images can’t be pasted here. Save the picture as a PNG and add it as an Image item." (Ctrl+V
    /// in the item editor with a picture on the clipboard)
    ImageNotPasteable,
    /// "Imported 5 items".
    Imported {
        /// Items added.
        items: usize,
    },
    /// "Couldn’t import that: ..."
    ImportFailed(Cause),
    /// "Saved {file} in {folder}": an export.
    Exported {
        /// The file's name.
        file: String,
    },
    /// "Saved {file}, but {count} items could not be included, such as {first}."
    ExportedSkipping {
        /// The file's name.
        file: String,
        /// How many items were left out.
        count: usize,
        /// The title of the first one.
        first: String,
    },
    /// "Saved {file}: 12 of 15 items. Sensitive items and items with no text are left out."
    ExportedSome {
        /// The file's name.
        file: String,
        /// Items written.
        written: usize,
        /// Items in the list.
        total: usize,
    },
    /// "Tag added to 3 items" or "Tag removed from 3 items" (a bulk tag toggle).
    ItemsTagged {
        /// How many items changed.
        count: usize,
        /// Whether the tag was added (otherwise removed).
        added: bool,
    },
    /// "Couldn’t export your library: ..."
    ExportFailed(Cause),
    /// "Your library was erased"
    LibraryErased,
    /// "Couldn’t erase everything. Quit Snipdeck and try again."
    EraseFailed,
    /// "Couldn’t open the folder"
    FolderNotOpened,
    /// "Couldn’t open the link" (a web page that did not open)
    LinkNotOpened,
    /// "Couldn’t change the Windows startup entry"
    AutostartFailed,
    /// "Couldn’t change the Explorer right-click menu" (the registry write for the Settings
    /// switch failed; the switch goes back to what it was)
    ExplorerMenuFailed,
    /// "Windows has Snipdeck switched off under Settings > Apps > Startup. Switch it on there."
    /// (the Store build; only the user can switch the startup task back on)
    AutostartSwitchedOff,
    /// "Your organisation’s policy keeps Snipdeck from starting with Windows"
    AutostartPolicy,
    /// "Couldn’t open the log folder"
    CannotOpenLog,
    /// "Saved. This trigger overlaps the trigger of “{other}”, so one of them may never fire."
    TriggerOverlaps {
        /// The title of the other item whose trigger overlaps.
        other: String,
    },
    /// "Couldn’t start typing triggers. Nothing will be expanded or suggested."
    TypingUnavailable,
    /// "Couldn’t open the encryption key. Nothing was saved." (a save in the item editor)
    KeyUnavailable,
    /// "Snipdeck couldn’t open the key to your sensitive items, so they stay locked. ..." (at
    /// start-up)
    LibraryKeyNotOpened,
    /// "Snipdeck couldn’t open the key to your sensitive items, so the copy would lack them.
    /// Nothing was done." (a backup, export or restore refused)
    CopyKeyUnavailable,
    /// "This item was deleted. Nothing was saved."
    ItemGone,
    /// "That list was deleted. Choose another list."
    ListGone,
    /// "Couldn’t write to your library. Check that the disk has room."
    StorageFailed,
    /// "Couldn’t save this item. Nothing was changed."
    NotSaved,
    /// "Couldn’t open this item"
    NotOpened,
    /// "Couldn’t save a draft of what you typed"
    DraftNotSaved,
    /// A move, reorder or other change to the library that the store refused, for a cause the
    /// error names: "Couldn’t make that change: the disk is full. ..."
    ChangeFailed(Cause),
    /// "Nothing was pasted: another window came to the front. ...": a use that waited for the
    /// paste before it found the user in another window.
    NotPastedWindowChanged,
    /// "Only part of the template was pasted: ...": the clipboard failed between two pieces.
    PastedPartly,
    /// "Couldn’t put back what you had copied. ...": another program held the clipboard all the
    /// while after a selection was read.
    ClipboardNotPutBack,
    /// "Couldn’t start the screenshot tool" (Take screenshot)
    ScreenshotFailed,
    /// "Theme: Dark": the theme was switched from a menu, the palette or Settings.
    ThemeSet(Theme),
    /// "Keep Panel open: on" (`true`: on top) or "Keep Panel open: off": the Panel’s pin
    /// was switched from its button or the palette.
    PanelOnTop(bool),
    /// "Pinned" (`on`) or "Unpinned": the pin of `count` items, in the Panel or the Main window.
    Pinned {
        /// Pinned (`true`) or unpinned.
        on: bool,
        /// How many items changed.
        count: usize,
    },
    /// "Duplicated".
    Duplicated,
    /// The selected items make no template, and why.
    NoTemplate(NoTemplate),
    /// "List added": the Panel’s `+` tab.
    ListAdded,
    /// "List saved": the list editor.
    ListSaved,
    /// "Switch this list to Manual order?": a drag or Alt+Up / Alt+Down in a list that sorts itself.
    /// The toast's button switches list `list` to manual order.
    SwitchToManual {
        /// The list that was dragged in.
        list: snipdeck_core::ListId,
    },
    /// "Settings reset": a section’s Reset on the Settings page. The toast’s button undoes it
    /// (audit 4 M7).
    SettingsReset,
    /// "Board saved": the board editor.
    BoardSaved,
    /// "Removed from Recent".
    RecentDeleted,
    /// "Recent cleared".
    RecentCleared,
    /// "Recently used emoji and colours cleared".
    PickerRecentsCleared,
    /// "Recent colours cleared" (with Undo): Clear beside "Recently used" on the Colours tab.
    ColourRecentsCleared,
    /// "Moved 37 saved colours to the Trash" (with Undo): Remove all beside "Saved" on the Colours tab.
    SavedColoursTrashed {
        /// How many.
        count: usize,
    },
    /// "File moved or deleted": a Recent entry’s files are gone from where they were copied.
    FileMoved,
    /// "Some files were left out: together they are over 64 MB": a files entry passes the total cap.
    FilesTooLarge,
    /// "Names can have at most {max} characters.": a rename that was too long was not applied.
    NameTooLong {
        /// The limit.
        max: usize,
    },
    /// "Panel docked to the left edge" (and the others), or `None`: "Panel floats again".
    DockSet(Option<DockEdge>),
    /// "Couldn’t refresh the view": the change worked, but the list on screen could not be read
    /// again and may be out of date.
    NotRefreshed,
    /// "Icons can’t be added to a list yet" (Symbols: Add to list on an icon)
    IconNotAddable,
    /// "Saved {name}." (Symbols: Save as... wrote the file)
    IconSaved {
        /// The file name written, without its folder.
        name: String,
    },
    /// "Couldn’t pick a colour from the screen" (the eyedropper failed)
    EyedropFailed,
    /// "HDR is on for this screen: {hex} is approximate." (a colour picked on an HDR monitor)
    EyedropHdr {
        /// The picked colour, `#rrggbb`.
        hex: String,
    },
    /// "Copied {hex}. HDR is on for this screen, so it is approximate." (one toast for the copy
    /// and the HDR note)
    EyedropHdrCopied {
        /// The picked colour, `#rrggbb`.
        hex: String,
    },
    /// "Windows won’t let Snipdeck read this screen." (the capture was refused)
    EyedropRefused,
    /// "The screen changed, so the pick ended." / "The pick timed out." (not the user’s doing)
    EyedropEnded {
        /// Whether it was the time limit (else the display changed).
        timed_out: bool,
    },
    /// "Another app keeps {keys}: use the mouse for those" (fallback hotkeys refused)
    EyedropKeysBusy {
        /// The keys; the UI names them in the selected language.
        keys: Vec<snipdeck_platform::eyedrop::KeyName>,
    },
}

impl ToastMessage {
    /// The message is about what happened in another app (a paste, or one that did not happen), so it is shown in the toast window
    /// even while the Main window or Settings is open: the target app is then in front of them.
    #[must_use]
    pub const fn lands_elsewhere(&self) -> bool {
        matches!(
            self,
            Self::Pasted { .. }
                | Self::PastedNotRestored { .. }
                | Self::CopiedTargetGone
                | Self::CopiedPartlySent
                | Self::NotPastedWindowChanged
                | Self::ClipboardNotPutBack
                | Self::PastedPartly
        )
    }
}

/// The longest item name a toast quotes, in characters; a longer one ends in "…".
pub const ITEM_NAME_MAX: usize = 32;

/// An item's name as a toast quotes it (blind test 2 M14): the title, else the first line of the
/// preview, trimmed and cut to [`ITEM_NAME_MAX`] characters.
#[must_use]
pub fn item_name(title: &str, preview: &str) -> String {
    let from_preview;
    let name = if title.trim().is_empty() {
        from_preview = hide_placeholders(
            preview
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or_default(),
        );
        from_preview.as_str()
    } else {
        title.trim()
    };
    if name.chars().count() <= ITEM_NAME_MAX {
        return name.to_owned();
    }
    let cut: String = name.chars().take(ITEM_NAME_MAX - 1).collect();
    format!("{}…", cut.trim_end())
}

/// A template's first line without its raw `{placeholders}`: each becomes `…`, and `{{`/`}}`
/// are the literal braces they stand for (blind test 3 Low).
pub(crate) fn hide_placeholders(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                out.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                out.push('}');
            }
            '{' => {
                for d in chars.by_ref() {
                    if d == '}' {
                        break;
                    }
                }
                out.push('…');
            }
            _ => out.push(c),
        }
    }
    out
}

/// A toast: a style and a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    /// Style.
    pub kind: ToastKind,
    /// Message.
    pub message: ToastMessage,
}

/// The toast for a finished use. `route` is what the use was routed with, which names the
/// app when a paste fell back to a copy.
#[must_use]
pub fn after_use(outcome: UseOutcome, route: &Route, pasted_into: Option<&str>) -> Toast {
    use snipdeck_core::PasteFailure::{PartlySent, TargetElevated, TargetUnavailable};
    let neutral = |message| Toast {
        kind: ToastKind::Neutral,
        message,
    };
    let app = |reason: &CopyReason| match reason {
        CopyReason::Elevated { app }
        | CopyReason::NothingFocused { app }
        | CopyReason::Excluded { app } => friendly_app_name(app),
        CopyReason::NoTarget | CopyReason::TargetGone => String::new(),
    };
    match (outcome, route) {
        (UseOutcome::Pasted, _) => Toast {
            kind: ToastKind::Success,
            message: ToastMessage::Pasted {
                item: String::new(),
                app: pasted_into.map(friendly_app_name).unwrap_or_default(),
            },
        },
        // The paste went through; the clipboard the user had before it is gone. Say so.
        (UseOutcome::PastedNotRestored, _) => neutral(ToastMessage::PastedNotRestored {
            app: pasted_into.map(friendly_app_name).unwrap_or_default(),
        }),
        (
            UseOutcome::Copied | UseOutcome::CopiedInstead(_),
            Route::Copy(reason @ CopyReason::Excluded { .. }),
        ) => neutral(ToastMessage::CopiedExcluded { app: app(reason) }),
        (UseOutcome::Copied, _) => Toast {
            kind: ToastKind::Success,
            message: ToastMessage::Copied,
        },
        (UseOutcome::CopiedInstead(TargetElevated), Route::Copy(reason)) => {
            neutral(ToastMessage::CopiedElevated { app: app(reason) })
        }
        (UseOutcome::CopiedInstead(_), Route::Copy(reason @ CopyReason::NothingFocused { .. })) => {
            neutral(ToastMessage::CopiedNothingFocused { app: app(reason) })
        }
        (UseOutcome::CopiedInstead(PartlySent), _) => neutral(ToastMessage::CopiedPartlySent),
        (UseOutcome::CopiedInstead(TargetUnavailable | TargetElevated), _) => {
            neutral(ToastMessage::CopiedTargetGone)
        }
    }
}

/// The toast for a use that did not happen.
#[must_use]
pub fn after_error(error: &UseError) -> Toast {
    use snipdeck_store::Error as Store;
    let message = match error {
        UseError::Platform(_) => ToastMessage::ClipboardBusy,
        UseError::Template(_) | UseError::NotText | UseError::Render(_) => {
            ToastMessage::TemplateBroken
        }
        UseError::Store(Store::EncryptionLocked) => ToastMessage::Locked,
        UseError::Store(e) => match Cause::of_store(e) {
            Cause::Other => ToastMessage::Failed,
            cause => ToastMessage::UseFailed(cause),
        },
        // A template that needs answers opens the fill form instead of reaching a toast.
        // No random numbers for `{uuid}` is a plain failure.
        UseError::NeedsAnswers(_) | UseError::NoRandomness => ToastMessage::Failed,
    };
    Toast {
        kind: ToastKind::Danger,
        message,
    }
}

/// `title` cut to fit a toast among other words.
pub(crate) fn cut_title(title: &str) -> String {
    const MAX: usize = 40;
    let mut cut: String = title.chars().take(MAX).collect();
    if title.chars().count() > MAX {
        cut.push('…');
    }
    cut
}

#[cfg(test)]
mod tests {
    use super::*;
    use snipdeck_core::PasteFailure;
    use snipdeck_platform::keys::PasteKey;

    const PASTE: Route = Route::Paste {
        key: PasteKey::CtrlV,
    };

    #[test]
    fn a_toast_quotes_the_title_or_the_first_line_cut_to_a_readable_length() {
        assert_eq!(item_name("  Invoice reply ", "body"), "Invoice reply");
        assert_eq!(item_name("", "\n  Dear team,\nsecond"), "Dear team,");
        assert_eq!(item_name(" ", ""), "");
        assert_eq!(
            item_name("", "Dear {name}, {{ok}}"),
            "Dear …, {ok}",
            "an untitled template never shows its raw placeholders"
        );
        let long = item_name("A very long snippet title that keeps going well past", "");
        assert!(long.chars().count() <= ITEM_NAME_MAX);
        assert_eq!(long, "A very long snippet title that…");
    }

    #[test]
    fn a_paste_names_the_app() {
        let toast = after_use(UseOutcome::Pasted, &PASTE, Some("NOTEPAD.EXE"));
        assert_eq!(toast.kind, ToastKind::Success);
        assert_eq!(
            toast.message,
            ToastMessage::Pasted {
                item: String::new(),
                app: "Notepad".into()
            }
        );
    }

    #[test]
    fn a_paste_that_could_not_restore_the_clipboard_says_so() {
        let restored = after_use(UseOutcome::Pasted, &PASTE, Some("NOTEPAD.EXE"));
        let lost = after_use(UseOutcome::PastedNotRestored, &PASTE, Some("NOTEPAD.EXE"));
        assert_ne!(lost, restored);
        assert_eq!(
            lost.message,
            ToastMessage::PastedNotRestored {
                app: "Notepad".into()
            }
        );
    }

    #[test]
    fn a_plain_copy_is_a_success() {
        let route = Route::Copy(CopyReason::NoTarget);
        let toast = after_use(UseOutcome::Copied, &route, None);
        assert_eq!(
            (toast.kind, toast.message),
            (ToastKind::Success, ToastMessage::Copied)
        );
    }

    #[test]
    fn an_excluded_app_says_pasting_is_off() {
        let route = Route::Copy(CopyReason::Excluded {
            app: "keepass.exe".into(),
        });
        let toast = after_use(UseOutcome::Copied, &route, None);
        assert_eq!(toast.kind, ToastKind::Neutral);
        assert_eq!(
            toast.message,
            ToastMessage::CopiedExcluded {
                app: "Keepass".into()
            }
        );
    }

    #[test]
    fn a_paste_into_an_excluded_app_says_pasting_is_off_too() {
        let route = Route::Copy(CopyReason::Excluded {
            app: "keepass.exe".into(),
        });
        let toast = after_use(
            UseOutcome::CopiedInstead(PasteFailure::TargetUnavailable),
            &route,
            None,
        );
        assert_eq!(
            toast.message,
            ToastMessage::CopiedExcluded {
                app: "Keepass".into()
            }
        );
    }

    #[test]
    fn an_elevated_target_explains_why_it_was_only_copied() {
        let route = Route::Copy(CopyReason::Elevated {
            app: "regedit.exe".into(),
        });
        let toast = after_use(
            UseOutcome::CopiedInstead(PasteFailure::TargetElevated),
            &route,
            None,
        );
        assert_eq!(toast.kind, ToastKind::Neutral);
        assert_eq!(
            toast.message,
            ToastMessage::CopiedElevated {
                app: "Regedit".into()
            }
        );
    }

    #[test]
    fn nothing_focused_and_a_vanished_target_have_their_own_messages() {
        let route = Route::Copy(CopyReason::NothingFocused {
            app: "explorer.exe".into(),
        });
        let toast = after_use(
            UseOutcome::CopiedInstead(PasteFailure::TargetUnavailable),
            &route,
            None,
        );
        assert_eq!(
            toast.message,
            ToastMessage::CopiedNothingFocused {
                app: "File Explorer".into()
            }
        );
        let toast = after_use(
            UseOutcome::CopiedInstead(PasteFailure::TargetUnavailable),
            &PASTE,
            Some("a.exe"),
        );
        assert_eq!(toast.message, ToastMessage::CopiedTargetGone);
        let toast = after_use(
            UseOutcome::CopiedInstead(PasteFailure::PartlySent),
            &PASTE,
            Some("a.exe"),
        );
        assert_eq!(toast.message, ToastMessage::CopiedPartlySent);
    }

    #[test]
    fn errors_are_danger_toasts_with_a_specific_cause() {
        use snipdeck_platform::pipeline::Error as Platform;
        let busy = after_error(&UseError::Platform(Platform::Clipboard("x".into())));
        assert_eq!(
            (busy.kind, busy.message),
            (ToastKind::Danger, ToastMessage::ClipboardBusy)
        );
        let locked = after_error(&UseError::Store(snipdeck_store::Error::EncryptionLocked));
        assert_eq!(locked.message, ToastMessage::Locked);
        assert_eq!(
            after_error(&UseError::NotText).message,
            ToastMessage::TemplateBroken
        );
    }

    #[test]
    fn a_store_failure_is_worded_by_its_cause_when_the_error_names_one() {
        use std::io::{Error as Io, ErrorKind};
        let store = |e| after_error(&UseError::Store(e)).message;
        assert_eq!(
            store(snipdeck_store::Error::Io(Io::from(ErrorKind::StorageFull))),
            ToastMessage::UseFailed(Cause::DiskFull)
        );
        assert_eq!(
            store(snipdeck_store::Error::Io(Io::from(
                ErrorKind::PermissionDenied
            ))),
            ToastMessage::UseFailed(Cause::NotAllowed)
        );
        assert_eq!(
            store(snipdeck_store::Error::Corrupt("x".into())),
            ToastMessage::Failed,
            "a cause the code cannot tell apart is not invented"
        );
    }
}
