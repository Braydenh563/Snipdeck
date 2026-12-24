//! What an import did: the same report for every importer.

use core::fmt;

use snipdeck_core::BoardId;

/// Most warnings a report keeps; the rest are only counted in
/// [`ImportReport::warnings_dropped`], so a folder of 100 000 bad files cannot exhaust memory.
pub const MAX_WARNINGS: usize = 200;

/// Most triggers an [`ImportReport`] lists by name.
pub const MAX_TRIGGERS_LISTED: usize = 50;

/// Something the import did not do, or did differently from what the source said. Warnings never
/// fail an import; the caller shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    /// The archive's minor version is newer than this build's; unknown fields were ignored.
    NewerMinorVersion {
        /// The archive's `format_version`.
        found: String,
    },
    /// Files in a folder that are not `.txt` or `.md` were passed over.
    OtherFiles {
        /// How many files.
        count: usize,
    },
    /// The archive holds files this version does not know; they were ignored.
    UnknownEntries {
        /// How many.
        count: usize,
    },
    /// The archive holds assets no item refers to; they were ignored.
    UnreferencedAssets {
        /// How many.
        count: usize,
    },
    /// Encrypted (sensitive) items were skipped because no key was given.
    SensitiveNeedKey {
        /// How many items.
        count: usize,
    },
    /// An encrypted item could not be decrypted with the given key (another computer's key, or
    /// the file was altered), so it was skipped.
    CannotDecrypt {
        /// The item's title.
        title: String,
    },
    /// The archive was exported without its sensitive items.
    SensitiveOmittedByExport {
        /// How many items the exporter left out.
        count: u64,
    },
    /// The exporter could not read some items' attachments and left those items out.
    SkippedByExport {
        /// How many items.
        count: u64,
    },
    /// A file was not valid UTF-8; invalid bytes were replaced with U+FFFD.
    LossyText {
        /// The file or item.
        name: String,
    },
    /// A file was not UTF-8 and was read as Windows Western (Windows-1252) text.
    WindowsText {
        /// The file or item.
        name: String,
    },
    /// A file was larger than the 5 MB text limit and was skipped.
    TooLarge {
        /// The file or item.
        name: String,
        /// Its size in bytes.
        size: u64,
    },
    /// A file or entry was empty and was skipped.
    Empty {
        /// The file or item.
        name: String,
    },
    /// A file or entry could not be read and was skipped.
    Unreadable {
        /// The file or item.
        name: String,
        /// Why.
        reason: String,
    },
    /// A symbolic link was not followed.
    SymlinkSkipped {
        /// The link.
        name: String,
    },
    /// The source holds entries that are not text (images, files, ...), which are not imported.
    NonTextSkipped {
        /// How many.
        count: usize,
    },
    /// Folders inside the imported subfolders were not read (one level of subfolders is).
    DeeperFoldersSkipped {
        /// How many.
        count: usize,
    },
    /// The importer stopped at its cap on items or bytes.
    Truncated {
        /// Why it stopped.
        reason: String,
    },
    /// Something the importer changed or could not carry over; see [`Note`].
    Note(Note),
}

/// What an import left out or changed, as data: the UI words each in the selected language;
/// [`fmt::Display`] is the English sentence, for logs and tests. `label` and `what` name the
/// snippet (or file) the note is about; `tokens` is a list of source variables as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// Variables with no Snipdeck equivalent were left as written.
    UnmappedVariables {
        /// The snippet.
        label: String,
        /// The variables, as written in the source, separated by commas.
        tokens: String,
    },
    /// Espanso variables (shell, script, random or unknown) have no Snipdeck equivalent and were
    /// left as written.
    UnmappedEspansoVariables {
        /// The snippet.
        label: String,
        /// The variables, as written in the source, separated by commas.
        tokens: String,
    },
    /// A snippet's variables cannot be one Snipdeck template; it is kept as plain text.
    VariablesDoNotFit {
        /// The snippet.
        label: String,
    },
    /// A snippet keeps one trigger; the other abbreviations were not kept.
    TriggerOnlyOne {
        /// The snippet.
        label: String,
        /// The abbreviations that were not kept, separated by commas.
        triggers: String,
    },
    /// The snippet was switched off in the other app, so it has no trigger.
    SwitchedOff {
        /// The snippet.
        label: String,
    },
    /// An Espanso date has an offset or a time zone Snipdeck cannot write; it is left as written.
    DateShift {
        /// The entry.
        what: String,
    },
    /// An Espanso date was written in a language of its own, which is not carried.
    DateLanguage {
        /// The entry.
        what: String,
        /// The language tag.
        locale: String,
    },
    /// An Espanso match or file was limited to some apps; here it works in every app.
    AppFilter {
        /// The entry or file.
        what: String,
        /// The filters, separated by commas.
        apps: String,
    },
    /// A Beeftext combo was matched loosely, which has no equal here.
    LooseMatching {
        /// The combo.
        label: String,
    },
    /// An Espanso match capitalized every word (`uppercase_style: capitalize_words`).
    CaseStyle {
        /// The entry.
        what: String,
    },
    /// Abbreviations that are not a valid trigger (spaces, or over 32 characters).
    TriggerBadShape {
        /// The snippet.
        label: String,
        /// The abbreviations, separated by commas.
        triggers: String,
    },
    /// An Espanso file whose name starts with `_` is disabled there, so it was skipped.
    DisabledFile {
        /// The file.
        name: String,
    },
    /// An Espanso entry is not a match and was skipped.
    NotAMatch {
        /// The entry.
        what: String,
    },
    /// An Espanso match has only a regex trigger, which Snipdeck cannot use; it was skipped.
    RegexTriggerOnly {
        /// The entry.
        what: String,
    },
    /// An Espanso match has no trigger and was skipped.
    NoTrigger {
        /// The entry.
        what: String,
    },
    /// Markdown or HTML text is kept as written.
    MarkupKept {
        /// The entry.
        what: String,
    },
    /// An Espanso match has no text (an image or other content) and was skipped.
    NoText {
        /// The entry.
        what: String,
    },
    /// A date format Snipdeck does not know was left as written.
    DateFormat {
        /// The entry.
        what: String,
        /// The format.
        format: String,
    },
    /// A form field has no equivalent and was left as written.
    FormField {
        /// The entry.
        what: String,
        /// The field.
        name: String,
    },
    /// Some table rows had more columns than are read.
    ColumnsCut {
        /// The file.
        file: String,
    },
    /// A trigger of one character would fire in the middle of ordinary typing; the snippet came
    /// in without it.
    TriggerTooShort {
        /// The snippet's title.
        title: String,
        /// The trigger.
        trigger: String,
    },
    /// The trigger is already used by another snippet; the snippet came in without it.
    TriggerTaken {
        /// The snippet's title.
        title: String,
        /// The trigger.
        trigger: String,
    },
    /// The trigger starts like others, so the shorter fires first.
    TriggerOverlap {
        /// The snippet's title.
        title: String,
        /// The trigger.
        trigger: String,
        /// The others, separated by commas.
        others: String,
    },
    /// The first row of a CSV file was not a known header, so it was imported as a snippet.
    FirstRowImported {
        /// The file.
        file: String,
    },
    /// A quoted cell of a CSV file is never closed: the rest of the file was read into it.
    UnclosedQuote {
        /// The file.
        file: String,
        /// The row the quote opens in, counted as a spreadsheet counts rows.
        row: usize,
    },
    /// Groups over the list limit, whose snippets went into the default list.
    GroupsFolded {
        /// How many groups.
        count: usize,
        /// The default list's name.
        list: String,
    },
    /// The file gave a sensitive item a trigger; a sensitive item has none.
    TriggerOnSensitive {
        /// The item's title.
        item: String,
        /// The trigger.
        trigger: String,
    },
    /// Ditto rows with no usable id.
    ClipsUnreadable {
        /// How many.
        count: usize,
    },
    /// Clipboard history entries that look like a password or key, which were not imported.
    SecretsLeftOut {
        /// How many.
        count: usize,
    },
    /// `Board / List` names over the limit were cut when boards were made one.
    ListNamesCut {
        /// How many lists.
        count: usize,
    },
    /// Titles or source apps over the limit were cut.
    TitleCut {
        /// How many items.
        count: usize,
        /// The title limit.
        title_chars: usize,
        /// The source-app limit.
        source_chars: usize,
    },
}

impl fmt::Display for Note {
    #[expect(clippy::too_many_lines, reason = "one arm for each note")]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnmappedVariables { label, tokens } => {
                write!(
                    f,
                    "{label}: no Snipdeck equivalent for {tokens}; left as written"
                )
            }
            Self::UnmappedEspansoVariables { label, tokens } => write!(
                f,
                "{label}: no Snipdeck equivalent for {tokens} (shell, script, random or unknown); left as written"
            ),
            Self::VariablesDoNotFit { label } => write!(
                f,
                "{label}: its variables do not fit a Snipdeck template together (for example two cursor marks); kept as plain text"
            ),
            Self::TriggerOnlyOne { label, triggers } => write!(
                f,
                "{label}: `{triggers}` was not kept as a trigger (Snipdeck keeps one trigger per snippet)"
            ),
            Self::SwitchedOff { label } => write!(
                f,
                "{label}: was switched off, so it came in without a trigger"
            ),
            Self::DateShift { what } => write!(
                f,
                "{what}: its date has an offset or time zone that cannot be carried; left as written"
            ),
            Self::DateLanguage { what, locale } => write!(
                f,
                "{what}: its date language ({locale}) was not kept; dates follow your language"
            ),
            Self::AppFilter { what, apps } => write!(
                f,
                "{what}: was limited to some apps ({apps}); here it works in every app"
            ),
            Self::LooseMatching { label } => write!(
                f,
                "{label}: Beeftext's loose matching was not kept; check when this snippet fires"
            ),
            Self::CaseStyle { what } => {
                write!(f, "{what}: its capitalize words style was not carried over")
            }
            Self::TriggerBadShape { label, triggers } => write!(
                f,
                "{label}: `{triggers}` was not kept as a trigger (a trigger has no spaces and at most 32 characters)"
            ),
            Self::DisabledFile { name } => write!(
                f,
                "{name} is disabled in Espanso (its name starts with _) and was skipped"
            ),
            Self::NotAMatch { what } => write!(f, "{what}: is not a match; skipped"),
            Self::RegexTriggerOnly { what } => write!(
                f,
                "{what}: has only a regex trigger, which Snipdeck cannot use; skipped"
            ),
            Self::NoTrigger { what } => write!(f, "{what}: has no trigger; skipped"),
            Self::MarkupKept { what } => {
                write!(f, "{what}: markdown/html text is kept as written")
            }
            Self::NoText { what } => {
                write!(f, "{what}: has no text (image or other content); skipped")
            }
            Self::DateFormat { what, format } => write!(
                f,
                "{what}: the date format {format} is not one Snipdeck knows; left as written"
            ),
            Self::FormField { what, name } => write!(
                f,
                "{what}: the form field [[{name}]] has no Snipdeck equivalent; left as written"
            ),
            Self::ColumnsCut { file } => write!(
                f,
                "{file}: some rows have more than 256 columns; the rest were ignored"
            ),
            Self::TriggerTooShort { title, trigger } => write!(
                f,
                "`{title}`: the trigger `{trigger}` is too short (a trigger needs at least two characters); imported without it"
            ),
            Self::TriggerTaken { title, trigger } => write!(
                f,
                "`{title}`: the trigger `{trigger}` is already used by another snippet; imported without it"
            ),
            Self::TriggerOverlap {
                title,
                trigger,
                others,
            } => write!(
                f,
                "`{title}`: the trigger `{trigger}` and `{others}` start alike, so the shorter one fires first"
            ),
            Self::FirstRowImported { file } => write!(
                f,
                "{file}: the first row is not a known header, so it was imported as a snippet"
            ),
            Self::UnclosedQuote { file, row } => write!(
                f,
                "{file}: the quote opened in row {row} is never closed; everything after it was read into one cell"
            ),
            Self::GroupsFolded { count, list } => write!(
                f,
                "{count} {} over the list limit; their snippets are in `{list}`",
                plural(count, "group was", "groups were")
            ),
            Self::TriggerOnSensitive { item, trigger } => write!(
                f,
                "`{item}`: a sensitive item has no trigger; imported without `{trigger}`"
            ),
            Self::ClipsUnreadable { count } => write!(
                f,
                "{count} {} not be read and {} skipped",
                plural(count, "clip could", "clips could"),
                plural(count, "was", "were")
            ),
            Self::SecretsLeftOut { count } => write!(
                f,
                "{count} {} like a password or key and {} not imported",
                plural(count, "entry looks", "entries look"),
                plural(count, "was", "were")
            ),
            Self::ListNamesCut { count } => write!(
                f,
                "{count} list {} with the board name in front {} cut to fit",
                plural(count, "name", "names"),
                plural(count, "was", "were")
            ),
            Self::TitleCut {
                count,
                title_chars,
                source_chars,
            } => write!(
                f,
                "{count} {} had a title or source app longer than {title_chars} or {source_chars} characters; {} cut",
                plural(count, "item", "items"),
                plural(count, "it was", "they were")
            ),
        }
    }
}

/// `one` when `count` is 1, else `many`: the report words read "1 item was", "2 items were".
fn plural<N: PartialEq + From<u8>>(
    count: &N,
    one: &'static str,
    many: &'static str,
) -> &'static str {
    if *count == N::from(1) { one } else { many }
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NewerMinorVersion { found } => write!(
                f,
                "the archive uses format version {found}, newer than this Snipdeck knows; \
                 unknown fields were ignored"
            ),
            Self::OtherFiles { count } => write!(
                f,
                "{count} {} not .txt or .md and {} not imported",
                plural(count, "file is", "files are"),
                plural(count, "was", "were")
            ),
            Self::UnknownEntries { count } => {
                write!(
                    f,
                    "{count} unknown {} in the archive {} ignored",
                    plural(count, "file", "files"),
                    plural(count, "was", "were")
                )
            }
            Self::UnreferencedAssets { count } => {
                write!(
                    f,
                    "{count} {} no item refers to {} ignored",
                    plural(count, "asset", "assets"),
                    plural(count, "was", "were")
                )
            }
            Self::SensitiveNeedKey { count } => write!(
                f,
                "{count} sensitive {} {} encrypted and {} skipped because no key is available",
                plural(count, "item", "items"),
                plural(count, "is", "are"),
                plural(count, "was", "were")
            ),
            Self::CannotDecrypt { title } => write!(
                f,
                "`{title}` could not be decrypted with this computer's key and was skipped"
            ),
            Self::SensitiveOmittedByExport { count } => write!(
                f,
                "{count} sensitive {} {} left out when this file was exported",
                plural(count, "item", "items"),
                plural(count, "was", "were")
            ),
            Self::SkippedByExport { count } => write!(
                f,
                "{count} {} with an unreadable attachment {} left out when this file was exported",
                plural(count, "item", "items"),
                plural(count, "was", "were")
            ),
            Self::LossyText { name } => write!(
                f,
                "`{name}` is not valid UTF-8; unreadable bytes were replaced with \u{fffd}"
            ),
            Self::WindowsText { name } => write!(
                f,
                "`{name}` is not valid UTF-8 and was read as Windows Western text"
            ),
            Self::TooLarge { name, size } => write!(
                f,
                "`{name}` is {size} bytes, over the 5 MB text limit, and was skipped"
            ),
            Self::Empty { name } => write!(f, "`{name}` is empty and was skipped"),
            Self::Unreadable { name, reason } => {
                write!(f, "`{name}` could not be read ({reason}) and was skipped")
            }
            Self::SymlinkSkipped { name } => {
                write!(f, "`{name}` is a symbolic link and was not followed")
            }
            Self::NonTextSkipped { count } => {
                write!(
                    f,
                    "{count} {} without text (images, files) {} skipped",
                    plural(count, "entry", "entries"),
                    plural(count, "was", "were")
                )
            }
            Self::DeeperFoldersSkipped { count } => {
                write!(
                    f,
                    "{count} {} inside subfolders {} not read",
                    plural(count, "folder", "folders"),
                    plural(count, "was", "were")
                )
            }
            Self::Truncated { reason } => write!(f, "the import stopped early: {reason}"),
            Self::Note(note) => note.fmt(f),
        }
    }
}

impl Warning {
    /// Whether this speaks for many entries, or for the source as a whole. There are only ever
    /// a few of these in one import.
    const fn is_about_the_whole(&self) -> bool {
        matches!(
            self,
            Self::Truncated { .. }
                | Self::SensitiveNeedKey { .. }
                | Self::SensitiveOmittedByExport { .. }
                | Self::SkippedByExport { .. }
                | Self::NonTextSkipped { .. }
                | Self::DeeperFoldersSkipped { .. }
                | Self::Note(
                    Note::TitleCut { .. }
                        | Note::GroupsFolded { .. }
                        | Note::ClipsUnreadable { .. }
                        | Note::SecretsLeftOut { .. }
                )
        )
    }
}

/// The outcome of an import, the same for every importer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Boards created.
    pub boards_added: usize,
    /// Lists created.
    pub lists_added: usize,
    /// Items created.
    pub items_added: usize,
    /// Items in the source that were not imported (duplicates, unreadable, undecryptable, ...).
    pub items_skipped: usize,
    /// How many of `items_skipped` were already in the library (content-identical).
    pub duplicates_skipped: usize,
    /// How many of `items_skipped` are sensitive items that no key given opened (none given,
    /// or a backup whose password was not entered, or another account's key).
    pub sensitive_skipped: usize,
    /// How many sealed sensitive items of the source a given key opened, whether they were then
    /// added or skipped as duplicates. One key seals a whole backup, so with some opened, one
    /// that did not open is damaged and no other key would help.
    pub sensitive_opened: usize,
    /// How many of `items_added` have a content-identical twin in the library's Trash (a
    /// duplicate check looks at live items only, so such an item comes back as a copy). Twins
    /// inside a trashed list or board are not counted, and neither are sensitive ones.
    pub in_trash: usize,
    /// A restore: how many of `items_added` the library has under that id but can no longer
    /// read (damaged, or a file of it is not there).
    pub brought_back: usize,
    /// A restore: how many of the library's items had a damaged or missing file that was
    /// written again from the backup. Nothing is added for them.
    pub mended: usize,
    /// Tags created (existing tags with the same name are reused).
    pub tags_added: usize,
    /// The boards created, in order, so the UI can open the first one.
    pub boards: Vec<BoardId>,
    /// The triggers the import installs (or would install), at most [`MAX_TRIGGERS_LISTED`], so
    /// a preview can show what a file wants to type.
    pub triggers: Vec<String>,
    /// How many triggers in all, which can exceed `triggers.len()`.
    pub triggers_total: usize,
    /// Up to [`MAX_WARNINGS`] warnings.
    pub warnings: Vec<Warning>,
    /// Warnings beyond [`MAX_WARNINGS`], which were counted but not kept.
    pub warnings_dropped: usize,
}

impl ImportReport {
    /// Records a warning, or only counts it once [`MAX_WARNINGS`] are kept. A warning about
    /// the import as a whole (input cut off, a count of things left out) goes ahead of those
    /// about single entries, since the preview shows only the first few, and takes the place of
    /// the last of those when the report is full.
    pub fn warn(&mut self, warning: Warning) {
        let whole = warning.is_about_the_whole();
        if self.warnings.len() >= MAX_WARNINGS {
            self.warnings_dropped += 1;
            match self.warnings.iter().rposition(|w| !w.is_about_the_whole()) {
                Some(last) if whole => drop(self.warnings.remove(last)),
                _ => return,
            }
        }
        if whole {
            let at = self
                .warnings
                .iter()
                .take_while(|w| w.is_about_the_whole())
                .count();
            self.warnings.insert(at, warning);
        } else {
            self.warnings.push(warning);
        }
    }

    /// Whether anything was left out or changed that the user should hear about.
    pub fn has_warnings(&self) -> bool {
        !self.warnings.is_empty() || self.warnings_dropped > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_read_as_one_item_was_and_two_items_were() {
        let said = |count| Warning::SensitiveOmittedByExport { count }.to_string();
        assert_eq!(
            said(1),
            "1 sensitive item was left out when this file was exported"
        );
        assert_eq!(
            said(2),
            "2 sensitive items were left out when this file was exported"
        );
        assert_eq!(
            Warning::SensitiveNeedKey { count: 1 }.to_string(),
            "1 sensitive item is encrypted and was skipped because no key is available"
        );
        assert_eq!(
            Warning::UnknownEntries { count: 0 }.to_string(),
            "0 unknown files in the archive were ignored"
        );
        assert_eq!(
            Warning::DeeperFoldersSkipped { count: 1 }.to_string(),
            "1 folder inside subfolders was not read"
        );
        let cut = |count| {
            Note::TitleCut {
                count,
                title_chars: 10,
                source_chars: 20,
            }
            .to_string()
        };
        assert!(cut(1).starts_with("1 item had") && cut(1).ends_with("it was cut"));
        assert!(cut(2).starts_with("2 items had") && cut(2).ends_with("they were cut"));
        assert_eq!(
            Warning::NonTextSkipped { count: 3 }.to_string(),
            "3 entries without text (images, files) were skipped"
        );
    }
}
