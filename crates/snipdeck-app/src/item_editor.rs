//! The item editor's data and the checks that need no store: what the window shows
//! ([`ItemEditorView`]), what it hands back ([`EditorInput`]), why a field is refused
//! ([`EditorProblem`]) and how a file chosen for an Image or File item is vetted.
//!
//! Slint-free like the controller that owns the state (`controller/editor_ctl.rs`); the window is
//! bound by [`editor_binding`](crate::editor_binding). Nothing here logs: no function writes
//! item text, a path or a file name to a log or a trace.

use std::{fs, io::Read, path::Path};

use snipdeck_core::{
    Content, FileEntry, Inline, ItemKind, ItemLabel, TriggerOptions,
    template::escape_arg,
    template::{Template, TemplateError, TemplateErrorKind},
};
use snipdeck_platform::system_look::HighContrast;

use crate::{
    main_window::NameError,
    picture::{MAX_PICTURE_PIXELS, PictureError},
};

/// The size of one part of a long text (SPEC 5.4). The field holds one part at a time, so a
/// keystroke re-shapes at most about this much text (M0 S3: 16 KB is the largest size at which
/// typing still fits one frame); longer text is edited part by part and saved whole.
pub const PART_BYTES: usize = 16 * 1024;

/// The most text the editor holds (SPEC 5.4: the same 5 MB the capture accepts). Text pasted past
/// this is refused on Save; a stored text already over it can still be kept or shortened.
pub const MAX_TEXT_BYTES: usize = 5 * 1024 * 1024;

/// The most text a draft file holds: longer text is saved or lost, not drafted (a draft is read
/// back whole and must stay under [`crate::drafts`]' file cap).
pub const DRAFT_TEXT_MAX_BYTES: usize = 128 * 1024;

/// The longest title, in characters: [`snipdeck_core::Item::TITLE_MAX_CHARS`], the one limit for
/// the editor (which shows a counter), the importers and the search index.
pub const TITLE_MAX_CHARS: usize = snipdeck_core::Item::TITLE_MAX_CHARS;

/// The largest file an Image or File item takes. It is the largest entry a `.snipdeck` archive
/// reads back less the envelope a sensitive item's payload gains, so an item that is saved can
/// always be exported and restored, sensitive or not.
#[must_use]
pub fn max_attachment_bytes() -> u64 {
    snipdeck_portable::Limits::default().max_attachment_bytes()
}

/// The largest picture the editor decodes to show a preview, in pixels.
const PREVIEW_MAX_PIXELS: u64 = 16 * 1024 * 1024;

/// The kinds in the order of the window's kind switch (`kind-index`).
pub const KINDS: [ItemKind; 6] = [
    ItemKind::Text,
    ItemKind::Code,
    ItemKind::Link,
    ItemKind::Template,
    ItemKind::Image,
    ItemKind::File,
];

/// The window's `kind-index` of `kind`.
#[must_use]
pub fn kind_index(kind: ItemKind) -> usize {
    KINDS.iter().position(|k| *k == kind).unwrap_or(0)
}

/// The kind of window index `index`; a value out of range reads as Text.
#[must_use]
pub fn kind_at(index: usize) -> ItemKind {
    KINDS.get(index).copied().unwrap_or(ItemKind::Text)
}

/// Whether the kind holds text the editor shows (Text, Code, Link, Template).
#[must_use]
pub fn is_text_kind(kind: ItemKind) -> bool {
    !matches!(kind, ItemKind::Image | ItemKind::File)
}

/// Where a request to open the editor came from, which decides the list a new item goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The Panel (or the Picker): the list on its tab.
    Panel,
    /// The Main window: the list open in its sidebar.
    Main,
}

/// What the fields of the open window hold, handed to the controller on Save and for the draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorInput {
    /// The kind chosen.
    pub kind: ItemKind,
    /// The title field.
    pub title: String,
    /// The text field (what the window shows: only the start of a large text).
    pub content: String,
    /// The Sensitive switch.
    pub sensitive: bool,
    /// The "Always paste as plain text" switch (SPEC 5.1a).
    pub always_plain: bool,
    /// The list chosen: an index into [`ItemEditorView::list_names`].
    pub list_index: usize,
    /// The path field of a new Image or File item.
    pub source_path: String,
    /// The colour label chosen, if any.
    pub label: Option<ItemLabel>,
}

/// What is wrong with a template, as data: the words come from the UI's `TemplateTexts`, so they
/// follow the selected language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateProblem {
    /// The template is sensitive, so the parser's explanation (which quotes the text) is not given.
    Sensitive,
    /// The parser's finding, with no place in the text (one line long, or inside a snippet).
    Parse(TemplateErrorKind),
    /// The parser's finding in a template of several lines: `line` is 1-based.
    ParseAt(TemplateErrorKind, usize),
}

impl TemplateProblem {
    /// `error` found in `text`: it names its line when the text has more than one.
    #[must_use]
    pub fn located(text: &str, error: TemplateError) -> Self {
        if text.contains('\n') {
            let before = text.get(..error.span.start.min(text.len())).unwrap_or(text);
            Self::ParseAt(error.kind, 1 + before.matches('\n').count())
        } else {
            Self::Parse(error.kind)
        }
    }
}

/// Why the editor refuses something. The words are `wording::editor_problem_text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorProblem {
    /// The title is longer than [`TITLE_MAX_CHARS`].
    TitleTooLong {
        /// The limit.
        max: usize,
    },
    /// The title has a line break or another control character.
    TitleHasControl,
    /// There is no text (or only blanks).
    ContentEmpty,
    /// The text is over [`MAX_TEXT_BYTES`].
    ContentTooLong {
        /// The limit in KB.
        max_kb: usize,
    },
    /// The trigger is not 1 to 32 characters without spaces.
    TriggerInvalid,
    /// Another item already has this trigger.
    TriggerTaken,
    /// A code of fewer than three letters or digits that fires without a delimiter: it would fire
    /// inside ordinary words. Refused.
    TriggerTooShort,
    /// A one-character code fires every time it is typed. A warning.
    TriggerOneCharacter,
    /// This code starts another snippet's, so that one would never fire. A warning.
    TriggerHides {
        /// The other snippet's title.
        title: String,
    },
    /// Another snippet's code starts this one, so this one would never fire. A warning.
    TriggerHidden {
        /// The other snippet's title.
        title: String,
    },
    /// A link without a scheme such as `https://`.
    LinkNeedsScheme,
    /// A link with a space or a line break in it.
    LinkHasSpace,
    /// The template does not parse; carries what is wrong, worded by `wording` in the UI language.
    Template(TemplateProblem),
    /// No file chosen.
    SourceEmpty,
    /// No file at that path.
    SourceMissing,
    /// The path is a folder or a device, not a regular file.
    SourceNotAFile,
    /// The file cannot be read (permissions, in use, gone meanwhile).
    SourceUnreadable,
    /// The file is over the limit.
    SourceTooLarge {
        /// The limit in MB.
        max_mb: u64,
    },
    /// The file is empty.
    SourceEmptyFile,
    /// An Image item needs a picture: PNG, JPEG, WebP, GIF or BMP.
    SourceNotPicture,
    /// The picture is cut off or does not decode.
    SourcePictureDamaged,
    /// The picture has more pixels than [`crate::picture::MAX_PICTURE_PIXELS`].
    SourcePictureTooManyPixels {
        /// The limit in megapixels.
        max_mp: u64,
    },
    /// The PNG made of the picture would be over the attachment limit.
    SourcePictureTooLarge {
        /// The limit in MB.
        max_mb: u64,
    },
    /// The file's name cannot be kept (Windows does not allow it).
    SourceBadName,
    /// A new tag's name is refused.
    Tag(NameError),
    /// Saving failed for a reason that belongs to no field.
    Save(SaveFailure),
    /// The editor is back after an unlock and what the item held before cannot be read: Save
    /// writes the text in the editor over it.
    SavedTextUnreadable,
    /// Another item was asked for while this editor is open: it stays, and says so.
    AnotherOpen {
        /// The name of the item in the editor (empty: it has none).
        open: String,
        /// The name of the item asked for (empty: a new one, or it has none).
        asked: String,
    },
    /// Writing the draft failed.
    DraftNotSaved,
    /// The file dialog could not be shown.
    BrowseFailed,
}

/// Why a write to the library failed, in words the user can act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveFailure {
    /// The encryption key is locked (a master password is set).
    Locked,
    /// The encryption key could not be made or opened.
    KeyUnavailable,
    /// The item was deleted meanwhile.
    ItemGone,
    /// The item is there, and the file with its content is missing.
    FileMissing,
    /// The list was deleted meanwhile.
    ListGone,
    /// The disk or database failed.
    Storage,
    /// Anything else the store refused.
    Other,
}

impl SaveFailure {
    /// The failure the store error `error` stands for.
    #[must_use]
    pub fn of(error: &snipdeck_store::Error) -> Self {
        use snipdeck_store::{Error, crypto::CryptoError};
        match error {
            Error::EncryptionLocked | Error::Crypto(CryptoError::PasswordRequired) => Self::Locked,
            Error::Crypto(_) => Self::KeyUnavailable,
            Error::NotFound { entity: "list", .. } => Self::ListGone,
            Error::NotFound { entity: "item", .. } => Self::ItemGone,
            Error::NotFound { entity: "blob", .. } => Self::FileMissing,
            Error::Io(_) | Error::Sqlite(_) | Error::BlobCorrupt { .. } => Self::Storage,
            _ => Self::Other,
        }
    }
}

/// A picture to show in the editor: 8-bit RGBA.
#[derive(Clone, PartialEq, Eq)]
pub struct Preview {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for Preview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Preview")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

/// What an existing Image or File item holds, for the editor to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentView {
    /// The kind (Image or File).
    pub kind: ItemKind,
    /// The first file's name (empty for an image).
    pub name: String,
    /// How many files (1 for an image).
    pub files: usize,
    /// The total size in bytes.
    pub bytes: u64,
    /// The picture's size, for an image.
    pub dimensions: Option<(u32, u32)>,
    /// The picture, when it is small enough to decode.
    pub preview: Option<Preview>,
}

/// Everything the item editor window shows, as plain data. The text fields are the values to
/// start from: the window keeps what the user types and sends it back as an [`EditorInput`].
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent switches the editor shows, not a state"
)]
pub struct ItemEditorView {
    /// Changes with every editor that opens, so the window resets its fields for a new one and
    /// keeps what the user typed while the same one stays up.
    pub seq: u64,
    /// Changes when something asks for the open editor to come to the front.
    pub raise: u64,
    /// A new item (no Delete button, the kind can be any of the six).
    pub is_new: bool,
    /// Dark theme.
    pub dark: bool,
    /// The high-contrast colours, while a Windows high-contrast theme is on.
    pub high_contrast: Option<HighContrast>,
    /// The user's accent, when it is not the built-in blue.
    pub accent: Option<crate::accent::Accent>,
    /// Animations are off.
    pub reduced_motion: bool,
    /// The starting values.
    pub fields: EditorInput,
    /// The text is a template worked out from the items the user selected; a line says so.
    pub learned: bool,
    /// The questions of that template, to be named.
    pub questions: Vec<snipdeck_core::template::learn::Question>,
    /// The names of the lists to choose from.
    pub list_names: Vec<String>,
    /// Every tag with whether this item has it.
    pub tags: Vec<(String, bool)>,
    /// The title is refused.
    pub title_problem: Option<EditorProblem>,
    /// The text is refused.
    pub content_problem: Option<EditorProblem>,
    /// The file is refused.
    pub source_problem: Option<EditorProblem>,
    /// The Sensitive switch is refused.
    pub privacy_problem: Option<EditorProblem>,
    /// The Trigger is refused.
    pub trigger_problem: Option<EditorProblem>,
    /// The Trigger field as it stands.
    pub trigger: String,
    /// When the trigger fires and how it reads case.
    pub trigger_options: TriggerOptions,
    /// A warning about the trigger that does not stop Save.
    pub trigger_note: Option<EditorProblem>,
    /// The text of a new item is already saved: Save waits for "Open it" or "Save anyway".
    pub duplicate: Option<crate::duplicate::Duplicate>,
    /// A failure that belongs to no field.
    pub banner: Option<EditorProblem>,
    /// The item keeps HTML or RTF next to its text: the window says that saving changed text
    /// removes it and offers "Remove formatting".
    pub formatted: bool,
    /// The saved text the notice measures against (empty when the text spans several parts).
    pub saved_text: String,
    /// What an existing Image or File holds.
    pub attachment: Option<AttachmentView>,
    /// The app can open a file dialog.
    pub can_browse: bool,
    /// The fields hold a draft from an earlier session.
    pub restored: bool,
    /// "More options" (Kind, Title, Colour, Tags, Privacy) is open, as the user left it.
    pub more_open: bool,
    /// Opened to add a tag: the keyboard starts in "New tag", not in the text.
    pub focus_tag: bool,
    /// Opened to rename: the keyboard starts in "Title".
    pub focus_title: bool,
}

/// `content` with `token` inserted at the UTF-8 byte offset `caret`, and the offset just after the
/// token. A caret past the end, or inside a character, is moved back to the nearest character start
/// (the field reports byte offsets; this must never split a character).
#[must_use]
pub fn insert_at_caret(content: &str, caret: usize, token: &str) -> (String, usize) {
    let mut at = caret.min(content.len());
    while !content.is_char_boundary(at) {
        at -= 1;
    }
    let mut out = String::with_capacity(content.len() + token.len());
    out.push_str(&content[..at]);
    out.push_str(token);
    out.push_str(&content[at..]);
    (out, at + token.len())
}

/// A placeholder chosen while text from `anchor` to `caret` (byte offsets) is selected. Where the
/// selection can be what the placeholder stands for, it becomes that blank, which starts empty: a
/// choice keeps the words as its first option with nothing chosen, and an optional section wraps them. Where it cannot (the
/// words hold another placeholder, or the placeholder takes none), the token goes in after them and
/// nothing is lost; no token goes inside another one. A new blank gets a name no other one has (in
/// `content` or in `elsewhere`, the rest of a long text) and that name is selected, so typing
/// renames it. An example's token, and any token with nothing but spaces selected, goes in as it
/// is. Returns the new text and the new anchor and caret; the same three when nothing can be done.
#[must_use]
pub fn choose_placeholder(
    content: &str,
    anchor: usize,
    caret: usize,
    token: &str,
    elsewhere: &str,
) -> (String, usize, usize) {
    let clamp = |at: usize| {
        let mut at = at.min(content.len());
        while !content.is_char_boundary(at) {
            at -= 1;
        }
        at
    };
    let (low, high) = (clamp(anchor.min(caret)), clamp(anchor.max(caret)));
    let picked = &content[low..high];
    let words = picked.trim();
    if words.is_empty() {
        // No token goes inside another one: after naming a blank the caret still stands in it.
        let at = past_placeholder(content, clamp(caret));
        if token.starts_with("{optional:") && in_section(content, at) {
            return (content.to_owned(), anchor, caret);
        }
        let (text, after) = insert_at_caret(content, at, token);
        return (text, after, after);
    }
    let start = low + picked.len() - picked.trim_start().len();
    let end = start + words.len();

    let listed = PLACEHOLDER_TOKENS.contains(&token);
    let kind = token[1..].split([':', '}']).next().unwrap_or_default();
    let blank = listed
        && matches!(
            kind,
            "field" | "number" | "pickdate" | "multiline" | "choice" | "optional"
        );
    let holds_section = words.contains("{optional:") || words.contains("{/optional}");
    let inside = in_section(content, start) || in_section(content, past_placeholder(content, end));
    if blank && kind == "optional" && (inside || holds_section) {
        return (content.to_owned(), anchor, caret);
    }
    let braces = words.contains(['{', '}']);
    let takes = listed
        && past_placeholder(content, start) == start
        && past_placeholder(content, end) == end
        && match kind {
            "field" | "number" | "pickdate" | "choice" | "date" | "time" | "datetime" | "uuid"
            | "clipboard" | "selection" => !braces && !words.contains('\n'),
            "multiline" => !braces,
            "optional" => true,
            _ => false,
        };
    let (from, to) = if takes {
        (start, end)
    } else {
        let at = past_placeholder(content, end);
        (at, at)
    };

    // The placeholder as it goes in, and the part of it to leave selected.
    let base = if kind == "pickdate" { "Date" } else { "Name" };
    let name = unused_name(base, &[content, elsewhere]);
    let put = match kind {
        // The words are never the answer to start with (they are often one person's).
        "multiline" if takes => format!("{{{kind}:{name}}}"),
        "choice" if takes => {
            let other = if words == "b" { "a" } else { "b" };
            format!("{{choose:{name}|{}|{other}}}", escape_arg(words))
        }
        "optional" if takes => format!("{{{kind}:{name}}}{words}{{/optional}}"),
        _ if blank => token.replacen(base, &name, 1),
        _ => token.to_owned(),
    };
    let argument = put.find(':').map_or(0, |i| i + 1);
    let select = if blank {
        Some(argument..argument + name.len())
    } else if listed && matches!(kind, "value" | "datetime" | "calc" | "snippet") {
        let end = put[argument..]
            .find(['|', '}'])
            .map_or(argument, |i| argument + i);
        Some(argument..end)
    } else {
        None
    };
    let (anchor, caret) = match select {
        Some(r) => (from + r.start, from + r.end),
        None => (from + put.len(), from + put.len()),
    };
    (
        format!("{}{put}{}", &content[..from], &content[to..]),
        anchor,
        caret,
    )
}

/// Whether an optional section is open at `at`.
fn in_section(content: &str, at: usize) -> bool {
    // `{{` is a brace, not the start of a placeholder.
    let before = content[..at].replace("{{", "");
    before.matches("{optional:").count() > before.matches("{/optional}").count()
}

/// `at`, or the end of the `{...}` placeholder (or the `{{` or `}}`) that `at` is inside. A `{` that is never
/// closed holds nothing.
fn past_placeholder(content: &str, at: usize) -> usize {
    let bytes = content.as_bytes();
    let mut i = 0;
    while i < at {
        match bytes[i] {
            b'{' | b'}' if bytes.get(i + 1) == Some(&bytes[i]) => i += 2,
            b'{' => {
                let opened = i;
                let mut depth = 0_usize;
                while i < bytes.len() {
                    match bytes[i] {
                        b'\\' => i += 1,
                        b'{' => depth += 1,
                        b'}' => depth -= 1,
                        _ => {}
                    }
                    i += 1;
                    if depth == 0 {
                        break;
                    }
                }
                if depth > 0 {
                    i = opened + 1;
                }
            }
            _ => i += 1,
        }
    }
    i.clamp(at, bytes.len())
}

/// `base`, or `base 2`, `base 3`...: the first that no prompt in `texts` already has.
fn unused_name(base: &str, texts: &[&str]) -> String {
    const PROMPTS: [&str; 7] = [
        "field",
        "choice",
        "choose",
        "multiline",
        "number",
        "pickdate",
        "optional",
    ];
    let used: Vec<String> = texts
        .iter()
        .flat_map(|text| text.split('{').skip(1))
        .filter_map(|rest| {
            let (kind, args) = rest.split_once(':')?;
            if !PROMPTS.contains(&kind.trim()) {
                return None;
            }
            let name = args.split(['|', '}']).next()?;
            Some(name.trim().to_lowercase())
        })
        .collect();
    std::iter::once(base.to_owned())
        .chain((2..=used.len() + 1).map(|n| format!("{base} {n}")))
        .find(|name| !used.contains(&name.to_lowercase()))
        .unwrap_or_else(|| base.to_owned())
}

/// How many characters of the selected words the "Ask each time" bar shows.
const ASK_WORD_CHARS: usize = 40;

/// The selected words of `text` for the "Ask each time" bar: on one line and cut with an ellipsis;
/// empty when the selection cannot become a question.
#[must_use]
pub fn ask_word(text: &str, is_template: bool, selection: std::ops::Range<usize>) -> String {
    if snipdeck_core::template::ask_places(text, is_template, selection.clone()).is_err() {
        return String::new();
    }
    let words = text[selection]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if words.chars().count() <= ASK_WORD_CHARS {
        return words;
    }
    let mut short: String = words.chars().take(ASK_WORD_CHARS - 1).collect();
    short.truncate(short.trim_end().len());
    short.push('…');
    short
}

/// The placeholder chips of the Template editor, in the order of `editors.slint` (a test keeps the
/// two lists equal). The autocomplete popup lists these and returns an index into them.
pub const PLACEHOLDER_TOKENS: [&str; 19] = [
    "{field:Name}",
    "{choice:Name|a|b}",
    "{multiline:Name|default}",
    "{number:Name}",
    "{pickdate:Date}",
    "{optional:Name}...{/optional}",
    "{value:Name|upper}",
    "{date}",
    "{time}",
    "{datetime:FORMAT}",
    "{uuid}",
    "{clipboard}",
    "{clipboard:2}",
    "{selection}",
    "{cursor}",
    "{key:tab}",
    "{key:enter}",
    "{calc:Qty*Price|2}",
    "{snippet:Title}",
];

/// How many placeholders the popup lists at most.
const MAX_SUGGESTIONS: usize = 6;

/// The open `{word` the caret is in: the byte where the `{` is, the word typed so far and the byte
/// where the placeholder's text ends (past a `}` that already closes it).
fn open_placeholder(content: &str, caret: usize) -> Option<(usize, &str, usize)> {
    let mut caret = caret.min(content.len());
    while !content.is_char_boundary(caret) {
        caret -= 1;
    }
    let before = &content[..caret];
    let brace = before.rfind('{')?;
    let word = &before[brace + 1..];
    // `{{` is a literal brace, not a placeholder.
    let literal = before[..brace]
        .chars()
        .rev()
        .take_while(|&c| c == '{')
        .count()
        % 2
        == 1;
    if literal || !word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let rest = &content[caret..];
    let tail = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    let end = caret + tail + usize::from(rest[tail..].starts_with('}'));
    Some((brace, word, end))
}

/// The placeholders (indexes into [`PLACEHOLDER_TOKENS`]) to suggest for the `{word` before the
/// caret: those whose name starts with the word. Empty outside a `{...`.
#[must_use]
pub fn placeholder_matches(content: &str, caret: usize) -> Vec<usize> {
    let Some((_, word, _)) = open_placeholder(content, caret) else {
        return Vec::new();
    };
    let word = word.to_ascii_lowercase();
    PLACEHOLDER_TOKENS
        .iter()
        .enumerate()
        .filter(|(_, token)| token[1..].to_ascii_lowercase().starts_with(&word))
        .map(|(i, _)| i)
        .take(MAX_SUGGESTIONS)
        .collect()
}

/// `content` with the `{word` before the caret replaced by placeholder `index` (closing brace
/// included), and the caret's byte offset after it.
#[must_use]
pub fn complete_placeholder(content: &str, caret: usize, index: usize) -> Option<(String, usize)> {
    let (start, _, end) = open_placeholder(content, caret)?;
    let token = PLACEHOLDER_TOKENS.get(index)?;
    let mut out = String::with_capacity(content.len() + token.len());
    out.push_str(&content[..start]);
    out.push_str(token);
    out.push_str(&content[end..]);
    Some((out, start + token.len()))
}

/// Whether a popup `height` tall opens above the caret: it does not fit in the room `below`
/// and there is more room `above`. Otherwise it opens below, as usual.
#[must_use]
pub fn popup_flips(below: f32, above: f32, height: f32) -> bool {
    height > below && above > below
}

/// One indent step of the Code and Template editors.
const INDENT: &str = "    ";

/// Tab (`outdent` false) or Shift+Tab in the editor, over the selection from `anchor` to `caret`
/// (byte offsets). With a selection, every line it touches is indented or outdented and the same text
/// stays selected; otherwise Tab puts one step at the caret and Shift+Tab outdents the caret's line.
/// Returns the new text and the new anchor and caret.
#[must_use]
pub fn indent_selection(
    content: &str,
    anchor: usize,
    caret: usize,
    outdent: bool,
) -> (String, usize, usize) {
    let clamp = |mut at: usize| {
        at = at.min(content.len());
        while !content.is_char_boundary(at) {
            at -= 1;
        }
        at
    };
    let (anchor, caret) = (clamp(anchor), clamp(caret));
    let (lo, hi) = (anchor.min(caret), anchor.max(caret));
    if !outdent && lo == hi {
        let mut out = String::with_capacity(content.len() + INDENT.len());
        out.push_str(&content[..lo]);
        out.push_str(INDENT);
        out.push_str(&content[lo..]);
        let at = lo + INDENT.len();
        return (out, at, at);
    }
    // The lines from the one holding `lo` to the one holding `hi` (a `hi` at a line start does not
    // touch that line unless the selection is empty).
    let first = content[..lo].rfind('\n').map_or(0, |i| i + 1);
    let last_edge = if hi > lo && content[..hi].ends_with('\n') {
        hi - 1
    } else {
        hi
    };
    let region_end = content[last_edge..]
        .find('\n')
        .map_or(content.len(), |i| last_edge + i);
    // Each touched line gets (start in the old text, bytes added, bytes removed).
    let mut out = String::with_capacity(content.len() + 16);
    out.push_str(&content[..first]);
    let mut edits: Vec<(usize, usize, usize)> = Vec::new();
    let mut line_start = first;
    for line in content[first..region_end].split('\n') {
        let removed = if !outdent {
            0
        } else if line.starts_with('\t') {
            1
        } else {
            line.bytes()
                .take(INDENT.len())
                .take_while(|&b| b == b' ')
                .count()
        };
        if outdent {
            out.push_str(&line[removed..]);
        } else {
            out.push_str(INDENT);
            out.push_str(line);
        }
        out.push('\n');
        edits.push((line_start, if outdent { 0 } else { INDENT.len() }, removed));
        line_start += line.len() + 1;
    }
    out.pop();
    out.push_str(&content[region_end..]);
    // A position moves by what was added or removed before it; one inside removed spaces lands
    // where they started.
    let map = |pos: usize| {
        let mut new = pos;
        for &(start, added, removed) in &edits {
            if pos > start {
                new = new + added - removed.min(pos - start);
            }
        }
        new
    };
    (out, map(anchor), map(caret))
}

/// `title` trimmed, or why it is refused.
///
/// # Errors
///
/// [`EditorProblem::TitleTooLong`] or [`EditorProblem::TitleHasControl`].
pub fn check_title(title: &str) -> Result<String, EditorProblem> {
    let title = title.trim();
    if title.chars().any(char::is_control) {
        return Err(EditorProblem::TitleHasControl);
    }
    if title.chars().count() > TITLE_MAX_CHARS {
        return Err(EditorProblem::TitleTooLong {
            max: TITLE_MAX_CHARS,
        });
    }
    Ok(title.to_owned())
}

/// `text` as a link: trimmed, with no blanks. A scheme is kept as typed; an address with none that
/// reads as a web host (`www.example.com`, `example.com/path`, `localhost:3000`) gets `https://`.
///
/// # Errors
///
/// [`EditorProblem::LinkNeedsScheme`] or [`EditorProblem::LinkHasSpace`].
pub fn check_link(text: &str) -> Result<String, EditorProblem> {
    let text = text.trim();
    if text.chars().any(char::is_whitespace) {
        return Err(EditorProblem::LinkHasSpace);
    }
    if has_scheme(text) {
        return Ok(text.to_owned());
    }
    if looks_like_web_host(text) {
        return Ok(format!("https://{text}"));
    }
    Err(EditorProblem::LinkNeedsScheme)
}

/// Whether `text` starts with a scheme and what follows it: `mailto:` and `tel:` take anything,
/// every other scheme needs `//` and something after it.
fn has_scheme(text: &str) -> bool {
    let Some((scheme, rest)) = text.split_once(':') else {
        return false;
    };
    let scheme_ok = scheme
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    let rest_ok = if matches!(scheme.to_ascii_lowercase().as_str(), "mailto" | "tel") {
        !rest.is_empty()
    } else {
        rest.strip_prefix("//").is_some_and(|r| !r.is_empty())
    };
    scheme_ok && rest_ok
}

/// Whether `text` (no scheme) reads as `host[:port][/path]`: a dotted host name whose last label is
/// letters (or an IPv4 address), or `localhost`.
fn looks_like_web_host(text: &str) -> bool {
    let authority = text.split(['/', '?', '#']).next().unwrap_or("");
    let host = match authority.rsplit_once(':') {
        Some((h, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => h,
        Some(_) => return false,
        None => authority,
    };
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    let label_ok = |l: &&str| {
        !l.is_empty()
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.chars().all(|c| c.is_alphanumeric() || c == '-')
    };
    if !labels.iter().all(label_ok) {
        return false;
    }
    let tld = labels[labels.len() - 1];
    let ipv4 = labels.len() == 4 && labels.iter().all(|l| l.parse::<u8>().is_ok());
    ipv4 || (tld.chars().count() >= 2 && tld.chars().all(char::is_alphabetic))
}

/// Checks template `text`: it must parse.
///
/// # Errors
///
/// [`EditorProblem::Template`].
pub fn check_template(
    text: &str,
    snippets: &dyn snipdeck_core::template::SnippetSource,
) -> Result<(), EditorProblem> {
    Template::parse_with(text, snippets)
        .map(drop)
        .map_err(|e: TemplateError| EditorProblem::Template(TemplateProblem::located(text, e)))
}

/// `text` for a text kind: not blank and within [`MAX_TEXT_BYTES`].
///
/// # Errors
///
/// [`EditorProblem::ContentEmpty`] or [`EditorProblem::ContentTooLong`].
pub fn check_text(text: &str) -> Result<(), EditorProblem> {
    check_text_within(text, MAX_TEXT_BYTES)
}

/// [`check_text`] with a cap of `max_bytes` (a stored text over the usual cap may be kept).
///
/// # Errors
///
/// [`EditorProblem::ContentEmpty`] or [`EditorProblem::ContentTooLong`].
pub fn check_text_within(text: &str, max_bytes: usize) -> Result<(), EditorProblem> {
    if text.trim().is_empty() {
        return Err(EditorProblem::ContentEmpty);
    }
    if text.len() > max_bytes {
        return Err(EditorProblem::ContentTooLong {
            max_kb: max_bytes / 1024,
        });
    }
    Ok(())
}

/// Cuts `text` into parts of at most [`PART_BYTES`] for the editor to show one at a time. A cut
/// falls after a line break when one is in the second half of the part, else after a space, else
/// on a character boundary, so nothing is lost: the parts joined are `text`. Always at least one
/// part (empty for an empty text).
#[must_use]
pub fn split_parts(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut rest = text;
    while rest.len() > PART_BYTES {
        let head = prefix_of(rest, PART_BYTES);
        let half = head.len() / 2;
        let cut = head
            .rfind('\n')
            .filter(|at| *at >= half)
            .or_else(|| head.rfind(' ').filter(|at| *at >= half))
            .map_or(head.len(), |at| at + 1);
        let (part, tail) = rest.split_at(cut);
        parts.push(part.to_owned());
        rest = tail;
    }
    parts.push(rest.to_owned());
    parts
}

/// Puts `content` in place of part `at` of `parts`. Content grown past [`PART_BYTES`] (a
/// paste) is cut again, so the field never carries more than a part for long. Returns how many
/// parts `content` became. A stale `at` is clamped.
pub fn replace_part(parts: &mut Vec<String>, at: usize, content: &str) -> usize {
    let at = at.min(parts.len().saturating_sub(1));
    let pieces = split_parts(content);
    let n = pieces.len();
    if parts.is_empty() {
        *parts = pieces;
    } else {
        parts.splice(at..=at, pieces);
    }
    n
}

/// A file read for a new Image or File item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The kind (Image or File).
    pub kind: ItemKind,
    /// The file's name.
    pub name: String,
    /// Its bytes; for an Image item, the PNG of the picture.
    pub bytes: Vec<u8>,
}

/// The eight bytes every PNG starts with.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Reads the file at `path` for an Image or File item. The path is canonicalised (so a link is
/// followed to what it names), must exist and be a regular file within the size limit, and an
/// image must be a picture [`crate::picture`] takes, which comes back as PNG.
///
/// # Errors
///
/// A `Source…` [`EditorProblem`].
pub fn read_source(kind: ItemKind, path: &str) -> Result<Source, EditorProblem> {
    let path = typed_path(path);
    if path.is_empty() {
        return Err(EditorProblem::SourceEmpty);
    }
    let canonical = fs::canonicalize(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => EditorProblem::SourceMissing,
        _ => EditorProblem::SourceUnreadable,
    })?;
    let meta = fs::metadata(&canonical).map_err(|_| EditorProblem::SourceUnreadable)?;
    if !meta.is_file() {
        return Err(EditorProblem::SourceNotAFile);
    }
    let limit = max_attachment_bytes();
    if meta.len() > limit {
        return Err(too_large(limit));
    }
    let name = canonical
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or(EditorProblem::SourceBadName)?
        .to_owned();
    // The name must be one Snipdeck can write back out when the item is pasted.
    let empty = Inline::new(Vec::new()).map_err(|_| EditorProblem::SourceUnreadable)?;
    FileEntry::new(&name, Content::Inline(empty)).map_err(|_| EditorProblem::SourceBadName)?;
    let bytes = read_bounded(&canonical, limit)?;
    if bytes.is_empty() {
        return Err(EditorProblem::SourceEmptyFile);
    }
    let bytes = if kind == ItemKind::Image {
        crate::picture::into_png(bytes).map_err(|(why, _)| picture_problem(why))?
    } else {
        bytes
    };
    Ok(Source { kind, name, bytes })
}

/// The path as typed, without blanks or the quotes Explorer's "Copy as path" puts around it.
#[must_use]
pub fn typed_path(path: &str) -> &str {
    path.trim().trim_matches('"').trim()
}

/// Why a chosen picture is refused.
fn picture_problem(why: PictureError) -> EditorProblem {
    match why {
        PictureError::NotAPicture => EditorProblem::SourceNotPicture,
        PictureError::Damaged => EditorProblem::SourcePictureDamaged,
        PictureError::TooManyPixels => EditorProblem::SourcePictureTooManyPixels {
            max_mp: MAX_PICTURE_PIXELS / 1_000_000,
        },
        PictureError::TooLargeAsPng => EditorProblem::SourcePictureTooLarge {
            max_mb: max_attachment_bytes().div_ceil(1024 * 1024),
        },
    }
}

/// The "file too large" problem for `limit` bytes. The limit is a little under a whole number of
/// megabytes (the entry limit less the envelope), so it is rounded up: both places that refuse
/// a file say the same number.
fn too_large(limit: u64) -> EditorProblem {
    EditorProblem::SourceTooLarge {
        max_mb: limit.div_ceil(1024 * 1024),
    }
}

/// The whole file, but never more than `limit` bytes (a file that grows while it is read).
fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>, EditorProblem> {
    let file = fs::File::open(path).map_err(|_| EditorProblem::SourceUnreadable)?;
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|_| EditorProblem::SourceUnreadable)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > limit {
        return Err(too_large(limit));
    }
    Ok(bytes)
}

/// Whether `bytes` start like a PNG whose header the decoder accepts.
#[must_use]
pub fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(&PNG_SIGNATURE) && png_size(bytes).is_some()
}

/// The size of a PNG picture from its header.
#[must_use]
pub fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .ok()?;
    let info = reader.info();
    Some((info.width, info.height))
}

/// The picture of PNG `bytes` as RGBA, or `None` when it is not a PNG, is too big to be worth
/// decoding on the UI thread, or fails to decode.
#[must_use]
pub fn decode_preview(bytes: &[u8]) -> Option<Preview> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let (width, height) = {
        let info = reader.info();
        (info.width, info.height)
    };
    if u64::from(width) * u64::from(height) > PREVIEW_MAX_PIXELS {
        return None;
    }
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buffer).ok()?;
    let data = buffer.get(..frame.buffer_size())?;
    let mut rgba = Vec::with_capacity(data.len() / frame.color_type.samples() * 4);
    match frame.color_type {
        png::ColorType::Rgba => rgba.extend_from_slice(data),
        png::ColorType::Rgb => {
            for px in data.as_chunks::<3>().0 {
                rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
        }
        png::ColorType::Grayscale => {
            for &g in data {
                rgba.extend_from_slice(&[g, g, g, 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for px in data.as_chunks::<2>().0 {
                rgba.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
        }
        png::ColorType::Indexed => return None,
    }
    Some(Preview {
        width: frame.width,
        height: frame.height,
        rgba,
    })
}

/// The start of `text` that fits `max` bytes, cut on a character boundary.
#[must_use]
pub fn prefix_of(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[cfg(test)]
mod tests {

    #[test]
    fn the_autocomplete_list_is_the_editors_chip_list() {
        let slint = include_str!("../../snipdeck-ui/ui/editors.slint");
        let tokens: Vec<&str> = slint
            .lines()
            .filter_map(|l| l.trim().strip_prefix("{ token: \""))
            .filter_map(|l| l.split('"').next())
            .collect();
        assert_eq!(tokens, super::PLACEHOLDER_TOKENS);
    }

    #[test]
    fn a_brace_lists_the_placeholders_and_typing_filters_them() {
        use super::{PLACEHOLDER_TOKENS as T, placeholder_matches as m};
        assert_eq!(m("Hi {", 4).len(), 6, "capped");
        let names = |v: Vec<usize>| v.into_iter().map(|i| T[i]).collect::<Vec<_>>();
        assert_eq!(names(m("{clip", 5)), ["{clipboard}", "{clipboard:2}"]);
        assert_eq!(names(m("{CLIP", 5)), ["{clipboard}", "{clipboard:2}"]);
        assert_eq!(m("{zzz", 4), Vec::<usize>::new());
        // Outside a placeholder, after an escape, past an argument or a closed one: nothing.
        assert_eq!(m("plain", 5), Vec::<usize>::new());
        assert_eq!(m("{{cl", 4), Vec::<usize>::new());
        assert_eq!(m("{field:Na", 9), Vec::<usize>::new());
        assert_eq!(m("{date} x", 8), Vec::<usize>::new());
        // Inside an open one, the text after the caret is not part of the filter.
        assert_eq!(names(m("{clipboard}", 5)), ["{clipboard}", "{clipboard:2}"]);
    }

    #[test]
    fn choosing_a_suggestion_writes_the_whole_placeholder() {
        use super::complete_placeholder as c;
        // {clipboard} is index 11.
        assert_eq!(c("a {cl b", 5, 11), Some(("a {clipboard} b".into(), 13)));
        // The word and a closing brace after the caret are replaced, not doubled.
        assert_eq!(c("{cl}x", 3, 11), Some(("{clipboard}x".into(), 11)));
        assert_eq!(c("{cl", 3, 99), None);
        assert_eq!(c("no brace", 3, 0), None);
        // Multi-byte text before the brace keeps its characters.
        assert_eq!(c("é{d", 4, 7), Some(("é{date}".into(), 8)));
    }

    #[test]
    fn the_popup_opens_above_only_when_it_does_not_fit_below_and_above_has_more_room() {
        use super::popup_flips as f;
        assert!(!f(200.0, 50.0, 100.0), "fits below");
        assert!(f(40.0, 300.0, 100.0), "no room below, room above");
        assert!(!f(40.0, 30.0, 100.0), "no room anywhere: stay below");
        assert!(!f(100.0, 300.0, 100.0), "exact fit stays below");
    }

    #[test]
    fn tab_indents_and_shift_tab_outdents() {
        use super::indent_selection as i;
        // No selection: four spaces at the caret.
        assert_eq!(i("ab", 1, 1, false), ("a    b".into(), 5, 5));
        // A selection on one line stays selected and its line is indented: Tab never deletes text.
        assert_eq!(i("abc", 0, 2, false), ("    abc".into(), 0, 6));
        assert_eq!(
            i("a\nb cd\ne", 6, 4, false),
            ("a\n    b cd\ne".into(), 10, 8)
        );
        // A selection over lines indents each, keeping the selection.
        assert_eq!(
            i("a\nb\nc", 0, 3, false),
            ("    a\n    b\nc".into(), 0, 7 + 4)
        );
        // Outdent removes up to four spaces or a tab from the touched lines.
        assert_eq!(
            i("      a\n\tb\n c\nd", 0, 11, true),
            ("  a\nb\n c\nd".into(), 0, 6)
        );
        // Without a selection the caret's line is outdented and the caret follows.
        assert_eq!(i("    ab", 6, 6, true), ("ab".into(), 2, 2));
        assert_eq!(i("ab", 1, 1, true), ("ab".into(), 1, 1));
        // A selection ending at a line start leaves that line alone.
        assert_eq!(i("a\nb\n", 0, 4, false), ("    a\n    b\n".into(), 0, 12));
    }

    /// Every chip of the editor's placeholder help inserts text that parses (with what a real
    /// template would have around it), so a chip never writes a template the editor then
    /// refuses. The chips are the `token:` lines of `editors.slint`.
    #[test]
    fn library_19_every_placeholder_chip_inserts_a_template_that_parses() {
        struct Any;
        impl snipdeck_core::template::SnippetSource for Any {
            fn snippet(&self, _name: &str) -> snipdeck_core::template::SnippetLookup {
                snipdeck_core::template::SnippetLookup::Found("x".into())
            }
        }
        let slint = include_str!("../../snipdeck-ui/ui/editors.slint");
        let tokens: Vec<&str> = slint
            .lines()
            .filter_map(|l| l.trim().strip_prefix("{ token: \""))
            .filter_map(|l| l.split('"').next())
            .collect();
        assert!(tokens.len() >= 19, "the chips were not found: {tokens:?}");
        for token in tokens {
            let around = if token.starts_with("{value:") {
                "{field:Name}"
            } else if token.starts_with("{calc:") {
                "{number:Qty}{number:Price}"
            } else {
                ""
            };
            let src = format!("{around}{token}");
            let parsed = Template::parse_with(&src, &Any);
            assert!(parsed.is_ok(), "{token}: {:?}", parsed.err());
        }
    }

    #[test]
    fn library_19_a_name_or_option_with_a_bar_or_brace_is_written_with_backslashes() {
        use snipdeck_core::template::escape_arg;
        let option = "a|b {c}";
        let src = format!("{{choice:Size|{}|x}}", escape_arg(option));
        let template = Template::parse(&src).expect("parses");
        let prompts = template.prompts();
        assert!(matches!(
            &prompts[0].kind,
            snipdeck_core::template::PromptKind::Choice { options, .. } if options[0] == option
        ));
    }

    use super::*;
    use snipdeck_core::template::NoSnippets;

    #[test]
    fn both_ways_of_refusing_a_big_file_name_the_same_size() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.bin");
        std::fs::write(&path, [1_u8; 3]).unwrap();
        // The size check on the file's length, and the check on the bytes actually read.
        let by_length = read_source(ItemKind::File, &path.to_string_lossy());
        assert!(by_length.is_ok(), "a small file is fine");
        let limit = max_attachment_bytes();
        assert_eq!(
            too_large(limit),
            EditorProblem::SourceTooLarge { max_mb: 64 }
        );
        assert_eq!(
            read_bounded(&path, 2),
            Err(EditorProblem::SourceTooLarge { max_mb: 1 }),
            "a file that grew while it was read"
        );
    }

    #[test]
    fn a_placeholder_goes_in_at_the_caret_and_the_caret_lands_after_it() {
        let (text, caret) = insert_at_caret("Dear , thanks", 5, "{field:Name}");
        assert_eq!(text, "Dear {field:Name}, thanks");
        assert_eq!(caret, 5 + "{field:Name}".len());
        assert_eq!(insert_at_caret("", 0, "{date}"), ("{date}".to_owned(), 6));
        assert_eq!(insert_at_caret("ab", 2, "X"), ("abX".to_owned(), 3));
    }

    #[test]
    fn a_caret_past_the_end_or_inside_a_character_is_clamped() {
        assert_eq!(insert_at_caret("ab", 99, "X").0, "abX");
        // "é" is two bytes: offset 1 is inside it.
        assert_eq!(insert_at_caret("é!", 1, "X"), ("Xé!".to_owned(), 1));
    }

    /// `marked` holds the selection between `[` and `]`; the answer marks the new one the same way.
    fn choose(marked: &str, token: &str) -> String {
        let from = marked.find('[').expect("start");
        let to = marked.find(']').expect("end") - 1;
        let content = marked.replace(['[', ']'], "");
        let (mut out, anchor, caret) = choose_placeholder(&content, from, to, token, "");
        if anchor == caret {
            out.insert(caret, '^');
        } else {
            out.insert(anchor.max(caret), ']');
            out.insert(anchor.min(caret), '[');
        }
        out
    }

    #[test]
    fn selected_words_become_the_blank_and_its_name_is_ready_to_type_over() {
        assert_eq!(
            choose("Hi [Sarah], bye", "{field:Name}"),
            "Hi {field:[Name]}, bye"
        );
        assert_eq!(
            choose("Order [10482].", "{number:Name}"),
            "Order {number:[Name]}."
        );
        assert_eq!(
            choose("Due [Friday].", "{pickdate:Date}"),
            "Due {pickdate:[Date]}."
        );
    }

    #[test]
    fn a_second_blank_never_shares_the_first_ones_answer() {
        assert_eq!(
            choose("{field:name} and [Bob]", "{field:Name}"),
            "{field:name} and {field:[Name 2]}"
        );
        assert_eq!(
            choose(
                "{optional:Name}x{/optional} {number:Name 2} [7]",
                "{number:Name}"
            ),
            "{optional:Name}x{/optional} {number:Name 2} {number:[Name 3]}"
        );
        // A name used in another part of a long text counts too.
        let (text, ..) = choose_placeholder("Bob", 0, 3, "{field:Name}", "Hi {field:Name}");
        assert_eq!(text, "{field:Name 2}");
    }

    #[test]
    fn selected_words_are_never_a_blanks_answer_to_start_with() {
        assert_eq!(
            choose("Note: [see a|b]", "{multiline:Name|default}"),
            "Note: {multiline:[Name]}"
        );
        // A choice keeps them as its first option, with nothing chosen.
        assert_eq!(
            choose("on [Friday]", "{choice:Name|a|b}"),
            "on {choose:[Name]|Friday|b}"
        );
        // The other option must differ from the selected one.
        assert_eq!(
            choose("plan [b]", "{choice:Name|a|b}"),
            "plan {choose:[Name]|b|a}"
        );
        assert_eq!(
            choose("Hi. [PS: thanks] Bye", "{optional:Name}...{/optional}"),
            "Hi. {optional:[Name]}PS: thanks{/optional} Bye"
        );
    }

    #[test]
    fn a_selection_is_replaced_by_a_placeholder_that_stands_for_it() {
        assert_eq!(choose("on [Friday].", "{date}"), "on {date}^.");
        assert_eq!(
            choose("at [noon]", "{datetime:FORMAT}"),
            "at {datetime:[FORMAT]}"
        );
    }

    #[test]
    fn a_placeholder_never_goes_inside_another_one() {
        // The name a chip has just selected, and a second chip pressed.
        assert_eq!(
            choose("Hi {field:[Name]}", "{number:Name}"),
            "Hi {field:Name}{number:[Name 2]}"
        );
        assert_eq!(
            choose("Hi {field:[Name]}", "{date}"),
            "Hi {field:Name}{date}^"
        );
        // A selection that ends inside one.
        assert_eq!(
            choose("[say {fie]ld:A}", "{field:Name}"),
            "say {field:A}{field:[Name]}"
        );
    }

    #[test]
    fn words_a_placeholder_cannot_hold_are_left_where_they_are() {
        assert_eq!(
            choose("[Sarah]!", "{value:Name|upper}"),
            "Sarah{value:[Name]|upper}!"
        );
        assert_eq!(
            choose("[{number:Qty}] x", "{number:Name}"),
            "{number:Qty}{number:[Name]} x"
        );
        assert_eq!(
            choose("[{{id}}]", "{multiline:Name|default}"),
            "{{id}}{multiline:[Name]|default}"
        );
        assert_eq!(
            choose("[two\nlines]", "{field:Name}"),
            "two\nlines{field:[Name]}"
        );
        // An example's Insert button.
        assert_eq!(
            choose("Dear [Sarah],", "{field:Name|Sam}"),
            "Dear Sarah{field:Name|Sam}^,"
        );
    }

    #[test]
    fn a_chip_with_the_caret_in_a_placeholder_goes_in_after_it() {
        let put = |content: &str, caret: usize, token: &str| {
            choose_placeholder(content, caret, caret, token, "").0
        };
        // A blank was just named: the caret still stands before its closing brace.
        let text = "{field:Customer}!";
        assert_eq!(
            put(text, 15, "{number:Name}"),
            "{field:Customer}{number:Name}!"
        );
        // Outside one, and at a brace that never closes, it goes in at the caret.
        assert_eq!(put(text, 0, "{date}"), "{date}{field:Customer}!");
        assert_eq!(put("a {fie and b", 6, "{date}"), "a {fie{date} and b");
        assert_eq!(put("a {b {date}", 4, "{time}"), "a {b{time} {date}");
    }

    #[test]
    fn an_optional_chip_without_a_selection_does_nothing_inside_a_section() {
        let text = "{optional:Name}words{/optional}";
        let token = PLACEHOLDER_TOKENS
            .into_iter()
            .find(|t| t.starts_with("{optional"))
            .expect("the chip");
        // In the opening tag, and in the words.
        for (anchor, caret) in [(12, 12), (17, 17), (12, 17)] {
            assert_eq!(
                choose_placeholder(text, anchor, caret, token, ""),
                (text.to_owned(), anchor, caret)
            );
        }
        let (after, ..) = choose_placeholder(text, text.len(), text.len(), token, "");
        assert!(after.len() > text.len(), "after the section it goes in");
        // Doubled braces are text, not a section.
        let text = "{{optional:PS}} ";
        let (after, ..) = choose_placeholder(text, text.len(), text.len(), token, "");
        assert!(after.len() > text.len(), "{after}");
    }

    #[test]
    fn an_optional_section_is_never_put_in_or_around_another() {
        let text = "{optional:PS}hello world{/optional}";
        let inner = text.find("world").expect("in the text");
        for (from, to) in [(inner, inner + 5), (0, text.len())] {
            let token = "{optional:Name}...{/optional}";
            assert_eq!(
                choose_placeholder(text, from, to, token, ""),
                (text.to_owned(), from, to)
            );
        }
    }

    #[test]
    fn spaces_around_the_selection_stay_outside_the_blank() {
        assert_eq!(
            choose("Hi[ Sarah ]there", "{field:Name}"),
            "Hi {field:[Name]} there"
        );
        // Only spaces selected: nothing to replace, the token goes in at the caret.
        assert_eq!(choose("a[ ]b", "{date}"), "a {date}^b");
        // Selected right to left.
        let (text, ..) = choose_placeholder("Hi Sarah", 8, 3, "{field:Name}", "");
        assert_eq!(text, "Hi {field:Name}");
    }

    #[test]
    fn a_placeholder_over_awkward_words_still_parses() {
        for token in PLACEHOLDER_TOKENS {
            // These name something that has to exist already, or a format to fill in.
            let needs_more = ["{value", "{calc", "{snippet", "{datetime"];
            if needs_more.iter().any(|start| token.starts_with(start)) {
                continue;
            }
            let (text, ..) = choose_placeholder("say *b|c d", 4, 8, token, "");
            let parsed = snipdeck_core::template::Template::parse(&text);
            assert!(parsed.is_ok(), "{token}: {text} {parsed:?}");
        }
    }

    fn png_bytes(width: u32, height: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("header");
        writer.write_image_data(data).expect("data");
        writer.finish().expect("finish");
        out
    }

    #[test]
    fn kinds_map_to_the_window_order_both_ways() {
        for (i, kind) in KINDS.iter().enumerate() {
            assert_eq!(kind_index(*kind), i);
            assert_eq!(kind_at(i), *kind);
        }
        assert_eq!(kind_at(99), ItemKind::Text, "out of range reads as Text");
        assert!(is_text_kind(ItemKind::Template));
        assert!(!is_text_kind(ItemKind::Image));
        assert!(!is_text_kind(ItemKind::File));
    }

    #[test]
    fn titles_are_trimmed_and_checked() {
        assert_eq!(check_title("  Thanks  ").as_deref(), Ok("Thanks"));
        assert_eq!(check_title("").as_deref(), Ok(""), "a title is optional");
        assert_eq!(check_title("a\nb"), Err(EditorProblem::TitleHasControl));
        assert_eq!(
            check_title(&"x".repeat(TITLE_MAX_CHARS + 1)),
            Err(EditorProblem::TitleTooLong {
                max: TITLE_MAX_CHARS
            })
        );
        assert!(
            check_title(&"é".repeat(TITLE_MAX_CHARS)).is_ok(),
            "chars, not bytes"
        );
    }

    #[test]
    fn links_need_a_scheme_and_no_blanks() {
        for good in [
            "https://example.com/a?b=1",
            " http://x.io ",
            "ftp://host/file",
            "mailto:me@example.com",
            "tel:+4930123",
            "obsidian://open?vault=a",
        ] {
            assert!(check_link(good).is_ok(), "{good:?}");
        }
        assert_eq!(check_link(" https://a.b ").as_deref(), Ok("https://a.b"));
        for bad in [
            "example",
            "user@example.com",
            "example.c0m",
            "a..b",
            "-a.com",
            "example.com:port",
            "https://",
            "://x",
            "1http://x",
            "mailto:",
            ":",
            "",
        ] {
            assert_eq!(
                check_link(bad),
                Err(EditorProblem::LinkNeedsScheme),
                "{bad:?}"
            );
        }
        assert_eq!(check_link("https://a b"), Err(EditorProblem::LinkHasSpace));
        assert_eq!(check_link("https://a\nb"), Err(EditorProblem::LinkHasSpace));
    }

    #[test]
    fn a_web_address_without_a_scheme_gets_https() {
        for (typed, saved) in [
            ("www.example.com", "https://www.example.com"),
            ("example.com/path", "https://example.com/path"),
            (" example.org?q=1 ", "https://example.org?q=1"),
            ("example.com:8080/x", "https://example.com:8080/x"),
            ("localhost:3000", "https://localhost:3000"),
            ("192.168.0.1/admin", "https://192.168.0.1/admin"),
            ("bücher.example/a", "https://bücher.example/a"),
        ] {
            assert_eq!(check_link(typed).as_deref(), Ok(saved), "{typed:?}");
        }
        // A scheme that is there is never replaced.
        assert_eq!(
            check_link("http://example.com").as_deref(),
            Ok("http://example.com")
        );
    }

    #[test]
    fn templates_must_parse_and_prompts_are_allowed() {
        assert!(check_template("Dear {field:Name}, {date}", &NoSnippets).is_ok());
        assert!(check_template("Pick {choice:Size|S|M}", &NoSnippets).is_ok());
        assert!(check_template("Today is {date}", &NoSnippets).is_ok());
        assert!(matches!(
            check_template("Broken {nope}", &NoSnippets),
            Err(EditorProblem::Template(_))
        ));
        assert!(matches!(
            check_template("Open { here", &NoSnippets),
            Err(EditorProblem::Template(_))
        ));
    }

    #[test]
    fn text_must_not_be_blank_or_over_the_cap() {
        assert_eq!(check_text(" \n\t"), Err(EditorProblem::ContentEmpty));
        assert!(check_text(&"a".repeat(MAX_TEXT_BYTES)).is_ok());
        assert_eq!(
            check_text(&"a".repeat(MAX_TEXT_BYTES + 1)),
            Err(EditorProblem::ContentTooLong { max_kb: 5120 })
        );
        // A stored text over the cap may be kept as it is.
        let kept = "a".repeat(MAX_TEXT_BYTES + 10);
        assert!(check_text_within(&kept, kept.len()).is_ok());
    }

    #[test]
    fn text_over_a_part_is_cut_on_lines_and_joins_back_whole() {
        assert_eq!(split_parts(""), [""]);
        assert_eq!(split_parts("short"), ["short"]);
        let lines = "0123456789\n".repeat(5000);
        let parts = split_parts(&lines);
        assert!(parts.len() > 3, "{}", parts.len());
        for p in &parts {
            assert!(p.len() <= PART_BYTES);
            assert!(p.ends_with('\n'), "a cut keeps a line whole");
        }
        assert_eq!(parts.concat(), lines);

        // No line break and no space: a character boundary, never inside a character.
        let wide = "日本語".repeat(20_000);
        let parts = split_parts(&wide);
        assert!(parts.iter().all(|p| p.len() <= PART_BYTES));
        assert_eq!(parts.concat(), wide);
        // A space is the next best place.
        let words = "word ".repeat(10_000);
        let parts = split_parts(&words);
        assert!(parts.iter().all(|p| p.ends_with(' ')));
        assert_eq!(parts.concat(), words);
    }

    #[test]
    fn replacing_a_part_cuts_a_paste_again() {
        let mut parts = vec!["a".to_owned(), "b".to_owned(), "c".to_owned()];
        assert_eq!(replace_part(&mut parts, 1, "B"), 1);
        assert_eq!(parts, ["a", "B", "c"]);
        let big = "line\n".repeat(10_000);
        let n = replace_part(&mut parts, 1, &big);
        assert!(n > 1);
        assert_eq!(parts.len(), 2 + n);
        assert_eq!(parts.concat(), format!("a{big}c"));
        assert_eq!(
            replace_part(&mut parts, 99, "z"),
            1,
            "a stale index is clamped"
        );
        assert_eq!(parts.last().map(String::as_str), Some("z"));
    }

    #[test]
    fn a_prefix_never_cuts_a_character() {
        assert_eq!(prefix_of("abc", 10), "abc");
        assert_eq!(prefix_of("abcdef", 3), "abc");
        // "é" is two bytes: cutting at 1 backs up to 0.
        assert_eq!(prefix_of("éé", 1), "");
        assert_eq!(prefix_of("éé", 3), "é");
        assert_eq!(prefix_of("日本語", 4), "日");
    }

    #[test]
    fn a_source_must_exist_be_a_regular_file_and_fit() {
        let dir = tempfile::tempdir().expect("dir");
        let file = dir.path().join("note.txt");
        fs::write(&file, b"hello").expect("write");
        let ok = read_source(ItemKind::File, file.to_str().expect("utf8")).expect("source");
        assert_eq!(
            (ok.name.as_str(), ok.bytes.as_slice()),
            ("note.txt", &b"hello"[..])
        );
        // Quotes, as Explorer's "Copy as path" makes them.
        let quoted = format!("  \"{}\"  ", file.display());
        assert!(read_source(ItemKind::File, &quoted).is_ok());
        assert_eq!(
            read_source(ItemKind::File, "  "),
            Err(EditorProblem::SourceEmpty)
        );
        assert_eq!(
            read_source(
                ItemKind::File,
                dir.path().join("nope").to_str().expect("utf8")
            ),
            Err(EditorProblem::SourceMissing)
        );
        assert_eq!(
            read_source(ItemKind::File, dir.path().to_str().expect("utf8")),
            Err(EditorProblem::SourceNotAFile)
        );
        let empty = dir.path().join("empty.bin");
        fs::write(&empty, b"").expect("write");
        assert_eq!(
            read_source(ItemKind::File, empty.to_str().expect("utf8")),
            Err(EditorProblem::SourceEmptyFile)
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_followed_and_a_dangling_one_is_missing() {
        let dir = tempfile::tempdir().expect("dir");
        let target = dir.path().join("real.txt");
        fs::write(&target, b"x").expect("write");
        let link = dir.path().join("link.txt");
        std::os::unix::fs::symlink(&target, &link).expect("symlink");
        let got = read_source(ItemKind::File, link.to_str().expect("utf8")).expect("source");
        assert_eq!(got.name, "real.txt", "the name of what the link names");
        let dangling = dir.path().join("dangling");
        std::os::unix::fs::symlink(dir.path().join("gone"), &dangling).expect("symlink");
        assert_eq!(
            read_source(ItemKind::File, dangling.to_str().expect("utf8")),
            Err(EditorProblem::SourceMissing)
        );
    }

    #[test]
    fn a_picture_file_of_any_of_the_five_formats_is_read_as_a_png() {
        use crate::picture::samples::{CONVERTED, picture};
        let dir = tempfile::tempdir().expect("dir");
        for format in CONVERTED {
            let file = dir.path().join("photo.bin");
            let bytes = picture(format, 6, 4);
            fs::write(&file, &bytes).expect("write");
            let path = file.to_str().expect("utf8");
            let source = read_source(ItemKind::Image, path).expect("a picture");
            assert_eq!(png_size(&source.bytes), Some((6, 4)), "{format:?}");
            assert!(is_png(&source.bytes), "{format:?}");
            // A File item keeps the file as it is.
            let kept = read_source(ItemKind::File, path).expect("a file");
            assert_eq!(kept.bytes, bytes, "{format:?}");
        }
    }

    #[test]
    fn a_picture_that_cannot_be_taken_says_why() {
        use crate::picture::samples::{huge, picture};
        use image::ImageFormat;
        let dir = tempfile::tempdir().expect("dir");
        let file = dir.path().join("p");
        let refused = |bytes: &[u8]| {
            fs::write(&file, bytes).expect("write");
            read_source(ItemKind::Image, file.to_str().expect("utf8")).expect_err("refused")
        };
        assert_eq!(refused(b"%PDF-1.7"), EditorProblem::SourceNotPicture);
        let jpeg = picture(ImageFormat::Jpeg, 32, 32);
        assert_eq!(
            refused(&jpeg[..jpeg.len() / 2]),
            EditorProblem::SourcePictureDamaged
        );
        assert_eq!(
            refused(&huge(ImageFormat::Bmp)),
            EditorProblem::SourcePictureTooManyPixels { max_mp: 50 }
        );
    }

    #[test]
    fn an_image_source_must_be_a_picture() {
        let dir = tempfile::tempdir().expect("dir");
        let png = dir.path().join("p.png");
        fs::write(
            &png,
            png_bytes(2, 1, png::ColorType::Rgb, &[1, 2, 3, 4, 5, 6]),
        )
        .expect("write");
        assert!(read_source(ItemKind::Image, png.to_str().expect("utf8")).is_ok());
        let fake = dir.path().join("fake.png");
        fs::write(&fake, b"not a picture").expect("write");
        assert_eq!(
            read_source(ItemKind::Image, fake.to_str().expect("utf8")),
            Err(EditorProblem::SourceNotPicture)
        );
        // The same file is a fine File item.
        assert!(read_source(ItemKind::File, fake.to_str().expect("utf8")).is_ok());
        // A PNG signature with nothing after it is not a picture either.
        fs::write(&fake, PNG_SIGNATURE).expect("write");
        assert_eq!(
            read_source(ItemKind::Image, fake.to_str().expect("utf8")),
            Err(EditorProblem::SourcePictureDamaged)
        );
    }

    #[test]
    fn a_file_name_windows_would_refuse_is_not_kept() {
        let dir = tempfile::tempdir().expect("dir");
        let file = dir.path().join("trailing.");
        if fs::write(&file, b"x").is_ok() && file.exists() {
            let read = read_source(ItemKind::File, file.to_str().expect("utf8"));
            if cfg!(windows) {
                // Windows itself drops the last dot, so the file has a good name and keeps that one.
                assert_eq!(read.expect("a file").name, "trailing");
            } else {
                assert_eq!(read, Err(EditorProblem::SourceBadName));
            }
        }
    }

    #[test]
    fn previews_come_out_as_rgba_whatever_the_colour_type() {
        let rgb = png_bytes(2, 1, png::ColorType::Rgb, &[10, 20, 30, 40, 50, 60]);
        let p = decode_preview(&rgb).expect("preview");
        assert_eq!((p.width, p.height), (2, 1));
        assert_eq!(p.rgba, [10, 20, 30, 255, 40, 50, 60, 255]);
        let rgba = png_bytes(1, 1, png::ColorType::Rgba, &[1, 2, 3, 4]);
        assert_eq!(decode_preview(&rgba).expect("preview").rgba, [1, 2, 3, 4]);
        let gray = png_bytes(2, 1, png::ColorType::Grayscale, &[7, 9]);
        assert_eq!(
            decode_preview(&gray).expect("preview").rgba,
            [7, 7, 7, 255, 9, 9, 9, 255]
        );
        let gray_alpha = png_bytes(1, 1, png::ColorType::GrayscaleAlpha, &[5, 200]);
        assert_eq!(
            decode_preview(&gray_alpha).expect("preview").rgba,
            [5, 5, 5, 200]
        );
        assert_eq!(png_size(&rgb), Some((2, 1)));
        assert!(decode_preview(b"not a png").is_none());
        assert!(png_size(b"not a png").is_none());
    }

    #[test]
    fn store_errors_become_specific_failures() {
        use snipdeck_store::{Error, crypto::CryptoError};
        let cases = [
            (Error::EncryptionLocked, SaveFailure::Locked),
            (
                Error::Crypto(CryptoError::PasswordRequired),
                SaveFailure::Locked,
            ),
            (
                Error::Crypto(CryptoError::Random),
                SaveFailure::KeyUnavailable,
            ),
            (
                Error::NotFound {
                    entity: "list",
                    id: "x".into(),
                },
                SaveFailure::ListGone,
            ),
            (
                Error::NotFound {
                    entity: "item",
                    id: "x".into(),
                },
                SaveFailure::ItemGone,
            ),
            (
                Error::NotFound {
                    entity: "blob",
                    id: "x".into(),
                },
                SaveFailure::FileMissing,
            ),
            (
                Error::NotFound {
                    entity: "tag",
                    id: "x".into(),
                },
                SaveFailure::Other,
            ),
            (
                Error::Io(std::io::Error::other("disk")),
                SaveFailure::Storage,
            ),
            (Error::Invalid("x".into()), SaveFailure::Other),
        ];
        for (error, failure) in cases {
            assert_eq!(SaveFailure::of(&error), failure, "{error}");
        }
    }
}
