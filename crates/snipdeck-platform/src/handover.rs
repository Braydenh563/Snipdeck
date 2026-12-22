//! What a second launch hands to the running Snipdeck, and how it travels.
//!
//! A launch with no running instance acts on its own command line. A launch that finds one packs the
//! command line into a [`Request`], puts it in a shared [`Mailbox`] and signals the first instance
//! (`windows::single_instance`). **Everything that comes through here is untrusted input**: any
//! process of the same user can write the mailbox, and the shell hands over whatever a web page or
//! a file name says. So:
//!
//! - a request is one of a closed set ([`Request`]); a URL is matched against an allow-list
//!   ([`parse_url`]) and never interpreted; a file must be an absolute `.snipdeck` path
//!   ([`parse_file`]) and only opens the Import preview, which the user confirms;
//! - every text has a length cap, control characters are refused, nothing is passed to a shell;
//! - [`decode`] re-checks what [`encode`] wrote, byte for byte, and refuses anything else.
//!
//! The mailbox layout is plain bytes over a slice, so the framing is tested here and the Windows
//! side only maps memory.

use std::path::PathBuf;

use crate::associations::{EXTENSION, URL_SCHEME};

/// The most characters accepted in a path argument (Windows allows 32 767; no real archive path is
/// near this).
pub const MAX_PATH_CHARS: usize = 1024;
/// The most characters accepted in a URL argument (`snipdeck://settings/` is 20).
pub const MAX_URL_CHARS: usize = 64;
/// The largest frame payload of a file or address request: [`MAX_PATH_CHARS`] characters at four
/// bytes each.
pub const MAX_PAYLOAD_BYTES: usize = MAX_PATH_CHARS * 4;
/// The most files one Explorer save carries. Explorer's own limit for a classic menu entry is 15;
/// a top-level command can pass more, and the rest are counted in [`SaveBatch::left_out`].
pub const MAX_SAVE_FILES: usize = 20;
/// The largest frame payload of an Explorer save: the count left out, then one path per line. The
/// mailbox section is 8 KiB, so this leaves room for the header and the owner.
pub const MAX_SAVE_PAYLOAD_BYTES: usize = 7000;

/// What a `snipdeck:` URL asks for. Nothing else can be asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UrlAction {
    /// `snipdeck://open`: the main window.
    Open,
    /// `snipdeck://panel`: the Panel.
    Panel,
    /// `snipdeck://settings`: the Settings page.
    Settings,
}

impl UrlAction {
    const fn word(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Panel => "panel",
            Self::Settings => "settings",
        }
    }

    fn of_word(word: &str) -> Option<Self> {
        [Self::Open, Self::Panel, Self::Settings]
            .into_iter()
            .find(|a| a.word() == word)
    }
}

/// What an Explorer right-click entry saves from the files it was used on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveMode {
    /// `--save-files`: a text file becomes a Text item and a PNG picture an Image item.
    Files,
    /// `--save-paths`: each file's full path becomes a Text item.
    Paths,
}

impl SaveMode {
    /// The command-line flag that asks for this.
    #[must_use]
    pub const fn flag(self) -> &'static str {
        match self {
            Self::Files => "--save-files",
            Self::Paths => "--save-paths",
        }
    }

    /// The mode a command-line word names.
    #[must_use]
    pub fn of_flag(word: &str) -> Option<Self> {
        [Self::Files, Self::Paths]
            .into_iter()
            .find(|m| m.flag() == word)
    }
}

/// The files an Explorer right-click entry was used on, and what to save from them.
///
/// Every path is absolute, free of control and reserved characters and within
/// [`MAX_PATH_CHARS`]; there are up to [`MAX_SAVE_FILES`] of them, and none when every file of the
/// selection was refused (a network share, a path that is too long): `left_out` then says how
/// many, and the running instance tells the user nothing was added. The paths are untrusted: the
/// running instance only reads them (a regular file under a size cap) and never runs them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveBatch {
    /// What to save.
    pub mode: SaveMode,
    /// The files, in the order Explorer gave them.
    pub paths: Vec<PathBuf>,
    /// How many more files the selection had that were refused or did not fit (a path that is not
    /// an absolute drive path, over [`MAX_SAVE_FILES`] or the frame): the running instance says
    /// so in its toast.
    pub left_out: usize,
}

impl SaveBatch {
    /// The batch for the command-line words after `--save-files` or `--save-paths`. A word that is
    /// not the absolute path of a file (a network share, a path that is too long, an empty word) is
    /// counted in [`left_out`](Self::left_out), not an error: the user chose the file in Explorer,
    /// so the answer is a toast, never a usage message. A selection bigger than one frame keeps
    /// its first files and counts the rest.
    ///
    /// # Errors
    ///
    /// [`RequestError::NoFiles`] for no words.
    pub fn from_arguments(mode: SaveMode, words: &[&str]) -> Result<Self, RequestError> {
        if words.is_empty() {
            return Err(RequestError::NoFiles);
        }
        let paths: Vec<PathBuf> = words
            .iter()
            .filter_map(|w| parse_save_path(w).ok())
            .collect();
        let refused = words.len() - paths.len();
        let fits = Self::fitting(&paths);
        Ok(Self {
            mode,
            paths: paths[..fits].to_vec(),
            left_out: refused + paths.len() - fits,
        })
    }

    /// How many of the first `paths` one frame carries.
    fn fitting(paths: &[PathBuf]) -> usize {
        // The count left out takes at most five digits and a newline.
        let mut bytes = 6_usize;
        let mut fits = 0;
        for path in paths.iter().take(MAX_SAVE_FILES) {
            bytes += path.to_str().map_or(usize::MAX / 2, str::len) + 1;
            if bytes > MAX_SAVE_PAYLOAD_BYTES {
                break;
            }
            fits += 1;
        }
        fits
    }
}

/// What a launch asks the running instance to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// A plain launch: show the app.
    Show,
    /// A `.snipdeck` file was opened: show its Import preview.
    OpenFile(PathBuf),
    /// A `snipdeck:` URL was opened.
    Url(UrlAction),
    /// An Explorer right-click entry saves files (or their paths) as items.
    Save(SaveBatch),
}

/// Why an argument is not a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RequestError {
    /// Over the length cap, or containing control or reserved characters.
    #[error("the argument is too long or contains characters that are not allowed")]
    Shape,
    /// A `snipdeck:` URL that is not on the allow-list.
    #[error("that snipdeck: address is not one Snipdeck understands")]
    Url,
    /// A path that is not an absolute `.snipdeck` file.
    #[error("that is not the path of a .snipdeck file")]
    File,
    /// A file or address given together with other arguments.
    #[error("a file or snipdeck: address must be the only argument")]
    NotAlone,
    /// A word after `--save-files` or `--save-paths` that is not the absolute path of a file.
    #[error("that is not the full path of a file")]
    SavePath,
    /// `--save-files` or `--save-paths` with no path after it.
    #[error("no file was given")]
    NoFiles,
}

fn has_forbidden_char(text: &str) -> bool {
    text.chars()
        .any(|c| c.is_control() || matches!(c, '"' | '<' | '>' | '|' | '*' | '?'))
}

/// Whether `text` starts like a URL of ours (`snipdeck:`, any case).
#[must_use]
pub fn is_url_argument(text: &str) -> bool {
    let head = text.as_bytes().get(..=URL_SCHEME.len());
    head.is_some_and(|head| {
        head[..URL_SCHEME.len()].eq_ignore_ascii_case(URL_SCHEME.as_bytes())
            && head[URL_SCHEME.len()] == b':'
    })
}

/// Reads `snipdeck://open`, `snipdeck://panel` or `snipdeck://settings` (any case, one optional
/// trailing `/`). Nothing else: no query, fragment, port, user, extra path or percent escape.
///
/// # Errors
///
/// [`RequestError::Shape`] for a long or non-ASCII text, [`RequestError::Url`] for anything not on
/// the list.
pub fn parse_url(text: &str) -> Result<UrlAction, RequestError> {
    if text.chars().count() > MAX_URL_CHARS || !text.is_ascii() || has_forbidden_char(text) {
        return Err(RequestError::Shape);
    }
    let lower = text.to_ascii_lowercase();
    let rest = lower
        .strip_prefix(URL_SCHEME)
        .and_then(|r| r.strip_prefix("://"))
        .ok_or(RequestError::Url)?;
    let word = rest.strip_suffix('/').unwrap_or(rest);
    UrlAction::of_word(word).ok_or(RequestError::Url)
}

/// Whether `path` is rooted on a drive (`C:\` or `C:/`) or a UNC share (`\\server\share`), and not
/// a device or verbatim path (`\\.\`, `\\?\`).
fn is_absolute_windows_path(path: &str) -> bool {
    let b = path.as_bytes();
    if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/') {
        return true;
    }
    if let Some(rest) = path.strip_prefix(r"\\") {
        let mut parts = rest.split('\\');
        let server = parts.next().unwrap_or_default();
        let share = parts.next().unwrap_or_default();
        let file = parts.next().unwrap_or_default();
        return !matches!(server, "" | "." | "?") && !share.is_empty() && !file.is_empty();
    }
    // Off Windows (development) a Unix absolute path stands in.
    cfg!(not(windows)) && path.starts_with('/')
}

/// Whether an answered hand-over really delivered `request`: the answer has to come from an event
/// that can be believed, and a request that was not written (an untrusted mailbox) only shows the
/// Panel.
#[must_use]
pub fn was_delivered(mailbox_trusted: bool, ack_trusted: bool, request: &Request) -> bool {
    ack_trusted && (mailbox_trusted || matches!(request, Request::Show))
}

/// Whether `request` makes the running Snipdeck read files the launch names. An elevated copy
/// refuses these from a later launch: its mailbox is writable at normal integrity.
#[must_use]
pub fn reads_files(request: &Request) -> bool {
    matches!(request, Request::OpenFile(_) | Request::Save(_))
}

/// The computer a network share path (`\\server\share\...`) is on; `None` for any other path.
/// Such a file may be opened, but only after the user says so: merely reading it can send their
/// Windows sign-in to that computer.
#[must_use]
pub fn unc_server(path: &str) -> Option<&str> {
    let server = path.strip_prefix(r"\\")?.split(['\\', '/']).next()?;
    (!matches!(server, "" | "." | "?")).then_some(server)
}

/// Reads the path of a `.snipdeck` file: absolute, within the cap, with a real name before the
/// extension.
///
/// # Errors
///
/// [`RequestError::Shape`] or [`RequestError::File`].
pub fn parse_file(text: &str) -> Result<PathBuf, RequestError> {
    if text.chars().count() > MAX_PATH_CHARS || has_forbidden_char(text) {
        return Err(RequestError::Shape);
    }
    // The extension is compared on the last component, ignoring case (NTFS does).
    let name = text.rsplit(['\\', '/']).next().unwrap_or_default();
    let stem_len = name.len().saturating_sub(EXTENSION.len());
    let has_extension = name.len() > EXTENSION.len()
        && name.is_char_boundary(stem_len)
        && name[stem_len..].eq_ignore_ascii_case(EXTENSION);
    if !has_extension || !is_absolute_windows_path(text) {
        return Err(RequestError::File);
    }
    Ok(PathBuf::from(text))
}

/// Reads one file path of an Explorer save: absolute on a drive (a network share must be reached
/// through a mapped drive: a `\\server\share` path can stall the instance for the length of a
/// network time-out, or send the user's credentials to a host of the sender's choosing), within the
/// cap, no control or reserved characters.
///
/// # Errors
///
/// [`RequestError::Shape`] or [`RequestError::SavePath`].
pub fn parse_save_path(text: &str) -> Result<PathBuf, RequestError> {
    if text.chars().count() > MAX_PATH_CHARS || has_forbidden_char(text) {
        return Err(RequestError::Shape);
    }
    if !is_absolute_windows_path(text) || text.starts_with(r"\\") {
        return Err(RequestError::SavePath);
    }
    Ok(PathBuf::from(text))
}

/// Turns one command-line argument into a request: a `snipdeck:` URL, or a `.snipdeck` path.
///
/// # Errors
///
/// See [`RequestError`].
pub fn classify_argument(text: &str) -> Result<Request, RequestError> {
    if is_url_argument(text) {
        parse_url(text).map(Request::Url)
    } else {
        parse_file(text).map(Request::OpenFile)
    }
}

/// Whether a command line (after the program name) breaks the rule that a request travels alone.
///
/// A file or `snipdeck:` address comes from the shell or a web page, which must not be able to add
/// `--screenshot`, `--data-dir` or any other flag. So when the first argument is not a flag, or any
/// argument is a `snipdeck:` address, the line must be that one argument.
///
/// # Errors
///
/// [`RequestError::NotAlone`].
pub fn check_alone(args: &[&str]) -> Result<(), RequestError> {
    let first_is_request = args
        .first()
        .is_some_and(|a| !a.starts_with('-') && !a.is_empty());
    let has_url = args.iter().any(|a| is_url_argument(a));
    // `--save-files` and `--save-paths` take the paths after them, so a second flag could only be
    // one a hostile caller added: they must come first, and nothing else may be a flag.
    let save_flag_not_first = args.iter().skip(1).any(|a| SaveMode::of_flag(a).is_some());
    let save_with_flags = args.first().is_some_and(|a| SaveMode::of_flag(a).is_some())
        && args.iter().skip(1).any(|a| a.starts_with('-'));
    if save_flag_not_first || save_with_flags {
        return Err(RequestError::NotAlone);
    }
    if (first_is_request || has_url) && args.len() > 1 {
        return Err(RequestError::NotAlone);
    }
    Ok(())
}

// ---- Wire format -----------------------------------------------------------------------------

const MAGIC: [u8; 3] = *b"SDH";
const VERSION: u8 = 1;
const KIND_SHOW: u8 = 0;
const KIND_FILE: u8 = 1;
const KIND_URL: u8 = 2;
const KIND_SAVE_FILES: u8 = 3;
const KIND_SAVE_PATHS: u8 = 4;
const HEADER_LEN: usize = 3 + 1 + 1 + 2;

/// Why bytes are not a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    /// Too short, wrong magic or version, a length that does not match, or trailing bytes.
    #[error("not a hand-over frame")]
    Frame,
    /// A well-formed frame whose content fails the same checks as a command-line argument.
    #[error("the hand-over content is not allowed")]
    Content,
}

/// The bytes for `request`. A path that cannot be sent (too long, not UTF-8, not a `.snipdeck`
/// path) becomes [`Request::Show`]: the launch still raises the app.
#[must_use]
pub fn encode(request: &Request) -> Vec<u8> {
    let (kind, payload): (u8, String) = match request {
        Request::Show => (KIND_SHOW, String::new()),
        Request::Save(batch) => save_payload(batch),
        Request::Url(action) => (KIND_URL, action.word().to_owned()),
        Request::OpenFile(path) => match path.to_str().filter(|p| parse_file(p).is_ok()) {
            Some(text) => (KIND_FILE, text.to_owned()),
            None => (KIND_SHOW, String::new()),
        },
    };
    let len = u16::try_from(payload.len()).unwrap_or(0);
    let mut frame = Vec::with_capacity(HEADER_LEN + payload.len());
    frame.extend_from_slice(&MAGIC);
    frame.push(VERSION);
    frame.push(kind);
    frame.extend_from_slice(&len.to_le_bytes());
    frame.extend_from_slice(payload.as_bytes());
    frame
}

/// The kind and payload of an Explorer save: the count left out, then one path per line. What does
/// not fit (or is not a sendable path) is added to the count; a batch with no path and nothing
/// left out is a plain show, and one with no path but a count is that count alone.
fn save_payload(batch: &SaveBatch) -> (u8, String) {
    let kind = match batch.mode {
        SaveMode::Files => KIND_SAVE_FILES,
        SaveMode::Paths => KIND_SAVE_PATHS,
    };
    let sendable: Vec<&str> = batch
        .paths
        .iter()
        .filter_map(|p| p.to_str())
        .filter(|p| parse_save_path(p).is_ok())
        .collect();
    let owned: Vec<PathBuf> = sendable.iter().map(PathBuf::from).collect();
    let fits = SaveBatch::fitting(&owned);
    let left_out = batch.left_out + (batch.paths.len() - fits);
    if fits == 0 && left_out == 0 {
        return (KIND_SHOW, String::new());
    }
    let left_out = u16::try_from(left_out).unwrap_or(u16::MAX);
    let mut payload = left_out.to_string();
    for path in &sendable[..fits] {
        payload.push('\n');
        payload.push_str(path);
    }
    (kind, payload)
}

/// Reads the payload of an Explorer save, checking it as the command line was.
fn read_save(mode: SaveMode, payload: &str) -> Option<SaveBatch> {
    let mut lines = payload.split('\n');
    let left_out = lines.next()?.parse::<u16>().ok()?;
    let paths = lines
        .map(parse_save_path)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    // A batch of nothing is no request: only a count of refused files can stand alone.
    ((!paths.is_empty() || left_out > 0) && paths.len() <= MAX_SAVE_FILES).then_some(SaveBatch {
        mode,
        paths,
        left_out: usize::from(left_out),
    })
}

/// Reads a frame written by [`encode`], and nothing else.
///
/// # Errors
///
/// See [`DecodeError`].
pub fn decode(bytes: &[u8]) -> Result<Request, DecodeError> {
    let header = bytes.get(..HEADER_LEN).ok_or(DecodeError::Frame)?;
    if header[..3] != MAGIC || header[3] != VERSION {
        return Err(DecodeError::Frame);
    }
    let len = usize::from(u16::from_le_bytes([header[5], header[6]]));
    let cap = if matches!(header[4], KIND_SAVE_FILES | KIND_SAVE_PATHS) {
        MAX_SAVE_PAYLOAD_BYTES
    } else {
        MAX_PAYLOAD_BYTES
    };
    if len > cap || bytes.len() != HEADER_LEN + len {
        return Err(DecodeError::Frame);
    }
    let payload = std::str::from_utf8(&bytes[HEADER_LEN..]).map_err(|_| DecodeError::Content)?;
    match header[4] {
        KIND_SHOW if len == 0 => Ok(Request::Show),
        KIND_FILE => parse_file(payload)
            .map(Request::OpenFile)
            .map_err(|_| DecodeError::Content),
        KIND_URL => UrlAction::of_word(payload)
            .map(Request::Url)
            .ok_or(DecodeError::Content),
        KIND_SAVE_FILES | KIND_SAVE_PATHS => {
            let mode = if header[4] == KIND_SAVE_FILES {
                SaveMode::Files
            } else {
                SaveMode::Paths
            };
            read_save(mode, payload)
                .map(Request::Save)
                .ok_or(DecodeError::Content)
        }
        _ => Err(DecodeError::Frame),
    }
}

// ---- The shared mailbox ----------------------------------------------------------------------

/// The size of the shared memory section the mailbox lives in.
pub const SECTION_BYTES: usize = 8192;
const PID_AT: usize = 0;
const LEN_AT: usize = 8;
const FRAME_AT: usize = 16;

/// The first instance's process id and one pending request, laid out over a byte slice (the shared
/// section on Windows; zeroed memory is a valid empty mailbox).
///
/// One writer at a time (a lock the second launches take) and one reader (the first instance).
#[derive(Debug)]
pub struct Mailbox<'a>(&'a mut [u8]);

impl<'a> Mailbox<'a> {
    /// A mailbox over `bytes`, which must be [`SECTION_BYTES`] long.
    #[must_use]
    pub fn over(bytes: &'a mut [u8]) -> Option<Self> {
        (bytes.len() == SECTION_BYTES).then_some(Self(bytes))
    }

    /// The first instance records its process id.
    pub fn set_owner(&mut self, pid: u32) {
        self.0[PID_AT..PID_AT + 4].copy_from_slice(&pid.to_le_bytes());
    }

    /// The first instance's process id, if it has recorded one yet.
    #[must_use]
    pub fn owner(&self) -> Option<u32> {
        let pid = u32::from_le_bytes([
            self.0[PID_AT],
            self.0[PID_AT + 1],
            self.0[PID_AT + 2],
            self.0[PID_AT + 3],
        ]);
        (pid != 0).then_some(pid)
    }

    /// Puts `request` in the box, replacing any earlier one. Two Explorer saves of the same kind
    /// that arrive before the first instance looks (Explorer starts one process per selected file
    /// for the classic menu) are joined, not replaced: the files keep their order and what no
    /// longer fits is counted as left out.
    pub fn put(&mut self, request: &Request) {
        let joined = match (self.pending(), request) {
            (Some(Request::Save(earlier)), Request::Save(now)) if earlier.mode == now.mode => {
                let mut paths = earlier.paths;
                paths.extend(now.paths.iter().cloned());
                Some(Request::Save(SaveBatch {
                    mode: now.mode,
                    paths,
                    left_out: earlier.left_out + now.left_out,
                }))
            }
            _ => None,
        };
        let frame = encode(joined.as_ref().unwrap_or(request));
        let len = u16::try_from(frame.len()).unwrap_or(0);
        self.0[FRAME_AT..FRAME_AT + frame.len()].copy_from_slice(&frame);
        self.0[LEN_AT..LEN_AT + 2].copy_from_slice(&len.to_le_bytes());
    }

    /// Whether `request` can go in the box now without overwriting a pending Explorer save: the box
    /// is empty, nothing pending is a save, or both are saves of the same mode (they are joined,
    /// see [`Mailbox::put`]). A sender that is told no waits for the first instance to take the save.
    #[must_use]
    pub fn accepts(&self, request: &Request) -> bool {
        match (self.pending(), request) {
            (Some(Request::Save(earlier)), Request::Save(now)) => earlier.mode == now.mode,
            (Some(Request::Save(_)), _) => false,
            _ => true,
        }
    }

    /// Whether a [`Request::Save`] is waiting in the box (left there). The first instance waits a
    /// moment before it takes one, so the saves of the other launches Explorer started for the
    /// same selection are joined into it ([`Mailbox::put`]).
    #[must_use]
    pub fn save_pending(&self) -> bool {
        matches!(self.pending(), Some(Request::Save(_)))
    }

    /// The pending request, left in the box. `None` when nothing is pending or the frame fails
    /// [`decode`].
    fn pending(&self) -> Option<Request> {
        let len = usize::from(u16::from_le_bytes([self.0[LEN_AT], self.0[LEN_AT + 1]]));
        let end = (FRAME_AT + len).min(SECTION_BYTES);
        (len != 0)
            .then(|| decode(&self.0[FRAME_AT..end]).ok())
            .flatten()
    }

    /// Takes the pending request out, leaving the box empty. `None` when nothing was pending; a
    /// frame that fails [`decode`] counts as [`Request::Show`] (someone launched the app).
    pub fn take(&mut self) -> Option<Request> {
        let len = usize::from(u16::from_le_bytes([self.0[LEN_AT], self.0[LEN_AT + 1]]));
        if len == 0 {
            return None;
        }
        let end = (FRAME_AT + len).min(SECTION_BYTES);
        let request = decode(&self.0[FRAME_AT..end]).unwrap_or(Request::Show);
        self.0[LEN_AT..LEN_AT + 2].fill(0);
        self.0[FRAME_AT..end].fill(0);
        Some(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r"C:\Users\Ann\Documents\Snipdeck\backup.snipdeck";

    #[test]
    fn the_url_allow_list_is_exactly_three_words() {
        assert_eq!(parse_url("snipdeck://open"), Ok(UrlAction::Open));
        assert_eq!(parse_url("snipdeck://panel/"), Ok(UrlAction::Panel));
        assert_eq!(parse_url("SnipDeck://SETTINGS"), Ok(UrlAction::Settings));
        for bad in [
            "snipdeck://",
            "snipdeck://open//",
            "snipdeck://open?x=1",
            "snipdeck://open#a",
            "snipdeck://open/x",
            "snipdeck://user@open",
            "snipdeck://open:80",
            "snipdeck://%6fpen",
            "snipdeck://opens",
            "snipdeck:open",
            "snipdeck:/open",
            "http://open",
            "xsnipdeck://open",
            "snipdeck://open ",
            "snipdeck://open\n",
            "snipdeck://\u{43e}pen",
        ] {
            assert!(parse_url(bad).is_err(), "{bad:?}");
        }
        assert_eq!(
            parse_url(&format!("snipdeck://{}", "a".repeat(80))),
            Err(RequestError::Shape)
        );
    }

    #[test]
    fn delivery_needs_a_believable_answer_and_a_written_request() {
        let file = Request::OpenFile(r"C:\a.snipdeck".into());
        assert!(was_delivered(true, true, &file));
        assert!(!was_delivered(false, true, &file));
        assert!(was_delivered(false, true, &Request::Show));
        assert!(!was_delivered(true, false, &Request::Show));
    }

    #[test]
    fn only_a_file_or_a_save_reads_files() {
        assert!(reads_files(&Request::OpenFile(PathBuf::from(FILE))));
        assert!(!reads_files(&Request::Show));
        assert!(!reads_files(&Request::Url(UrlAction::Panel)));
    }

    #[test]
    fn a_network_path_names_its_computer() {
        assert_eq!(unc_server(r"\\nas\share\a.snipdeck"), Some("nas"));
        assert_eq!(unc_server(r"\\10.0.0.9\s\a.snipdeck"), Some("10.0.0.9"));
        assert_eq!(unc_server(r"\\host/s\a.snipdeck"), Some("host"));
        for local in [
            FILE,
            "/tmp/a.snipdeck",
            r"\\?\C:\a.snipdeck",
            r"\\.\C:\a",
            r"\\",
        ] {
            assert_eq!(unc_server(local), None, "{local:?}");
        }
    }

    #[test]
    fn a_file_must_be_an_absolute_snipdeck_path() {
        assert_eq!(parse_file(FILE), Ok(PathBuf::from(FILE)));
        assert!(parse_file(r"C:/x/Backup.SNIPDECK").is_ok());
        assert!(parse_file(r"\\server\share\a.snipdeck").is_ok());
        for bad in [
            "a.snipdeck",
            r"..\a.snipdeck",
            r"C:a.snipdeck",
            r"C:\x\.snipdeck",
            r"C:\x\a.snipdecks",
            r"C:\x\a.zip",
            r"C:\x\a.snipdeck.exe",
            r"\\?\C:\x\a.snipdeck",
            r"\\.\C:\x\a.snipdeck",
            r"\\server\a.snipdeck",
            "C:\\x\\a\0.snipdeck",
            "C:\\x\\a\n.snipdeck",
            "C:\\x\\\"a.snipdeck",
            r"C:\x\a|b.snipdeck",
            "",
        ] {
            assert!(parse_file(bad).is_err(), "{bad:?}");
        }
        let long = format!(r"C:\{}.snipdeck", "a".repeat(MAX_PATH_CHARS));
        assert_eq!(parse_file(&long), Err(RequestError::Shape));
    }

    #[test]
    fn an_argument_is_a_url_or_a_file() {
        assert_eq!(
            classify_argument("snipdeck://panel"),
            Ok(Request::Url(UrlAction::Panel))
        );
        assert_eq!(
            classify_argument(FILE),
            Ok(Request::OpenFile(PathBuf::from(FILE)))
        );
        assert_eq!(classify_argument("snipdeck://evil"), Err(RequestError::Url));
        assert_eq!(classify_argument("notes.txt"), Err(RequestError::File));
        assert!(!is_url_argument("snip"));
        assert!(!is_url_argument("\u{e9}"));
    }

    #[test]
    fn a_request_is_accepted_only_alone() {
        assert_eq!(check_alone(&[]), Ok(()));
        assert_eq!(check_alone(&["snipdeck://open"]), Ok(()));
        assert_eq!(check_alone(&["--hidden", "--dark"]), Ok(()));
        for line in [
            &["snipdeck://open", "--screenshot", "x.png"][..],
            &["--data-dir", "C:\\x", "snipdeck://open"],
            &["snipdeck://open", "--hidden"],
            &["--hidden", "snipdeck://open"],
            &["snipdeck://open", "snipdeck://panel"],
            &["C:\\a.snipdeck", "--data-dir", "C:\\x"],
        ] {
            assert_eq!(check_alone(line), Err(RequestError::NotAlone), "{line:?}");
        }
    }

    #[test]
    fn frames_round_trip() {
        for request in [
            Request::Show,
            Request::Url(UrlAction::Settings),
            Request::OpenFile(PathBuf::from(FILE)),
        ] {
            assert_eq!(decode(&encode(&request)), Ok(request));
        }
    }

    #[test]
    fn a_path_that_cannot_be_sent_becomes_a_plain_show() {
        let long = PathBuf::from(format!(r"C:\{}.snipdeck", "a".repeat(2000)));
        assert_eq!(decode(&encode(&Request::OpenFile(long))), Ok(Request::Show));
        assert_eq!(
            decode(&encode(&Request::OpenFile(PathBuf::from("rel.snipdeck")))),
            Ok(Request::Show)
        );
    }

    #[test]
    fn decode_refuses_everything_encode_does_not_write() {
        let good = encode(&Request::OpenFile(PathBuf::from(FILE)));
        // Truncated at every length, and with a byte added.
        for n in 0..good.len() {
            assert_eq!(decode(&good[..n]), Err(DecodeError::Frame), "cut at {n}");
        }
        let mut longer = good.clone();
        longer.push(0);
        assert_eq!(decode(&longer), Err(DecodeError::Frame));
        // A flipped magic, version or kind.
        for at in 0..5 {
            let mut bad = good.clone();
            bad[at] ^= 0x40;
            assert!(decode(&bad).is_err(), "byte {at}");
        }
        // Valid frame, hostile content.
        let payload = b"C:\\x\\a.exe";
        let mut frame = vec![b'S', b'D', b'H', 1, KIND_FILE];
        frame.extend_from_slice(&u16::try_from(payload.len()).unwrap().to_le_bytes());
        frame.extend_from_slice(payload);
        assert_eq!(decode(&frame), Err(DecodeError::Content));
        let mut frame = vec![b'S', b'D', b'H', 1, KIND_URL, 4, 0];
        frame.extend_from_slice(b"evil");
        assert_eq!(decode(&frame), Err(DecodeError::Content));
        // A Show with a payload is not a Show.
        let frame = [b'S', b'D', b'H', 1, KIND_SHOW, 1, 0, b'x'];
        assert!(decode(&frame).is_err());
        // Invalid UTF-8.
        let frame = [b'S', b'D', b'H', 1, KIND_FILE, 1, 0, 0xFF];
        assert_eq!(decode(&frame), Err(DecodeError::Content));
        // An oversized declared length.
        let big = u16::try_from(MAX_PAYLOAD_BYTES + 1).unwrap().to_le_bytes();
        assert_eq!(
            decode(&[b'S', b'D', b'H', 1, KIND_FILE, big[0], big[1]]),
            Err(DecodeError::Frame)
        );
    }

    #[test]
    fn the_mailbox_carries_the_owner_and_one_request() {
        let mut bytes = vec![0_u8; SECTION_BYTES];
        let mut mailbox = Mailbox::over(&mut bytes).expect("right size");
        assert_eq!(mailbox.owner(), None);
        assert_eq!(mailbox.take(), None);
        mailbox.set_owner(4242);
        assert_eq!(mailbox.owner(), Some(4242));
        mailbox.put(&Request::OpenFile(PathBuf::from(FILE)));
        assert_eq!(mailbox.take(), Some(Request::OpenFile(PathBuf::from(FILE))));
        assert_eq!(mailbox.take(), None, "taking empties the box");
        assert_eq!(mailbox.owner(), Some(4242), "and keeps the owner");
        assert!(
            bytes[FRAME_AT..].iter().all(|b| *b == 0),
            "nothing left over"
        );
    }

    #[test]
    fn a_damaged_mailbox_still_counts_as_a_launch() {
        let mut bytes = vec![0_u8; SECTION_BYTES];
        bytes[LEN_AT] = 40;
        bytes[FRAME_AT..FRAME_AT + 40].fill(0xAA);
        let mut mailbox = Mailbox::over(&mut bytes).expect("right size");
        assert_eq!(mailbox.take(), Some(Request::Show));
        // A length past the section is clamped, not trusted.
        bytes[LEN_AT..LEN_AT + 2].copy_from_slice(&u16::MAX.to_le_bytes());
        let mut mailbox = Mailbox::over(&mut bytes).expect("right size");
        assert_eq!(mailbox.take(), Some(Request::Show));
        assert!(Mailbox::over(&mut [0_u8; 10]).is_none());
    }

    const NOTE: &str = r"C:\Users\Ann\Documents\note.txt";

    fn save(mode: SaveMode, paths: &[&str]) -> SaveBatch {
        SaveBatch::from_arguments(mode, paths).expect("batch")
    }

    #[test]
    fn save_flags_name_their_mode() {
        assert_eq!(SaveMode::of_flag("--save-files"), Some(SaveMode::Files));
        assert_eq!(SaveMode::of_flag("--save-paths"), Some(SaveMode::Paths));
        assert_eq!(SaveMode::of_flag("--save"), None);
        for mode in [SaveMode::Files, SaveMode::Paths] {
            assert_eq!(SaveMode::of_flag(mode.flag()), Some(mode));
        }
    }

    #[test]
    fn a_save_takes_absolute_paths_only() {
        let batch = save(SaveMode::Files, &[NOTE, r"D:\pics\b.png"]);
        assert_eq!(batch.paths.len(), 2);
        assert_eq!(batch.left_out, 0);
        assert_eq!(
            SaveBatch::from_arguments(SaveMode::Files, &[]),
            Err(RequestError::NoFiles)
        );
        // A word that is not the path of a file the instance could read is counted, never an
        // error: the user picked the file in Explorer and gets a toast.
        for bad in [
            "note.txt",
            r"..\note.txt",
            r"C:note.txt",
            r"\\.\C:\note.txt",
            r"\\server\share\b.png",
            r"\\wsl.localhost\Ubuntu\home\a.txt",
            "--hidden",
            "",
            "C:\\a\nb.txt",
            "C:\\a\0b.txt",
            "C:\\a|b.txt",
            "C:\\a\"b.txt",
            r"\\?\C:\note.txt",
        ] {
            for mode in [SaveMode::Files, SaveMode::Paths] {
                let batch = SaveBatch::from_arguments(mode, &[NOTE, bad]).expect("counted");
                assert_eq!(batch.paths, [PathBuf::from(NOTE)], "{bad:?}");
                assert_eq!(batch.left_out, 1, "{bad:?}");
                let only = SaveBatch::from_arguments(mode, &[bad]).expect("counted");
                assert!(only.paths.is_empty(), "{bad:?}");
                assert_eq!(only.left_out, 1, "{bad:?}");
            }
        }
        let too_long = format!("C:\\{}", "a".repeat(MAX_PATH_CHARS));
        let batch = save(SaveMode::Files, &[too_long.as_str(), r"\\srv\s\a.txt"]);
        assert_eq!(batch.paths.len(), 0);
        assert_eq!(batch.left_out, 2);
    }

    #[test]
    fn a_save_is_pending_until_it_is_taken_and_a_show_is_not_one() {
        let mut bytes = vec![0u8; SECTION_BYTES];
        let mut mailbox = Mailbox::over(&mut bytes).expect("a box");
        assert!(!mailbox.save_pending());
        mailbox.put(&Request::Show);
        assert!(!mailbox.save_pending());
        let one = SaveBatch::from_arguments(SaveMode::Files, &[r"C:\a.txt"]).expect("a batch");
        mailbox.put(&Request::Save(one));
        assert!(mailbox.save_pending());
        assert!(mailbox.take().is_some());
        assert!(!mailbox.save_pending());
    }

    #[test]
    fn a_pending_save_is_not_overwritten_by_anything_that_cannot_join_it() {
        let mut bytes = vec![0u8; SECTION_BYTES];
        let mut mailbox = Mailbox::over(&mut bytes).expect("a box");
        let files = SaveBatch::from_arguments(SaveMode::Files, &[r"C:\a.txt"]).expect("a batch");
        let paths = SaveBatch::from_arguments(SaveMode::Paths, &[r"C:\a.txt"]).expect("a batch");
        assert!(
            mailbox.accepts(&Request::Show),
            "an empty box takes anything"
        );
        mailbox.put(&Request::Save(files.clone()));
        assert!(
            mailbox.accepts(&Request::Save(files)),
            "the same kind is joined"
        );
        assert!(
            !mailbox.accepts(&Request::Save(paths)),
            "the other kind would replace it"
        );
        assert!(!mailbox.accepts(&Request::Show));
        assert!(!mailbox.accepts(&Request::OpenFile(r"C:\a.snipdeck".into())));
        mailbox.take();
        mailbox.put(&Request::Show);
        assert!(mailbox.accepts(&Request::OpenFile(r"C:\a.snipdeck".into())));
    }

    #[test]
    fn a_selection_that_was_all_refused_travels_as_its_count() {
        for mode in [SaveMode::Files, SaveMode::Paths] {
            let batch = save(mode, &[r"\\srv\s\a.txt", r"\\srv\s\b.txt", ""]);
            let request = Request::Save(batch);
            assert_eq!(decode(&encode(&request)), Ok(request.clone()));
            let Request::Save(batch) = request else {
                unreachable!()
            };
            assert_eq!(batch.paths.len(), 0);
            assert_eq!(batch.left_out, 3);
        }
        // Joined in the mailbox with a save that has files, the count adds up.
        let mut bytes = vec![0_u8; SECTION_BYTES];
        let mut mailbox = Mailbox::over(&mut bytes).expect("box");
        mailbox.put(&Request::Save(save(SaveMode::Files, &[r"\\srv\s\a.txt"])));
        mailbox.put(&Request::Save(save(SaveMode::Files, &[NOTE])));
        mailbox.put(&Request::Save(save(SaveMode::Files, &[r"\\srv\s\b.txt"])));
        let Some(Request::Save(joined)) = mailbox.take() else {
            panic!("a save waits");
        };
        assert_eq!(joined.paths, [PathBuf::from(NOTE)]);
        assert_eq!(joined.left_out, 2);
    }

    #[test]
    fn a_big_selection_keeps_its_first_files_and_counts_the_rest() {
        let names: Vec<String> = (0..MAX_SAVE_FILES + 5)
            .map(|n| format!(r"C:\a\{n}.txt"))
            .collect();
        let words: Vec<&str> = names.iter().map(String::as_str).collect();
        let batch = save(SaveMode::Files, &words);
        assert_eq!(batch.paths.len(), MAX_SAVE_FILES);
        assert_eq!(batch.left_out, 5);
        assert_eq!(batch.paths[0], PathBuf::from(r"C:\a\0.txt"));
        // Long paths hit the frame before the count.
        let long = format!(r"C:\{}.txt", "d".repeat(900));
        let words = vec![long.as_str(); MAX_SAVE_FILES];
        let batch = save(SaveMode::Paths, &words);
        assert!(batch.paths.len() < MAX_SAVE_FILES);
        assert_eq!(batch.paths.len() + batch.left_out, MAX_SAVE_FILES);
        let frame = encode(&Request::Save(batch.clone()));
        assert!(frame.len() <= SECTION_BYTES - FRAME_AT);
        assert_eq!(decode(&frame), Ok(Request::Save(batch)));
    }

    #[test]
    fn a_save_travels_with_its_paths_only() {
        assert_eq!(check_alone(&["--save-files", NOTE]), Ok(()));
        assert_eq!(check_alone(&["--save-paths", NOTE, r"C:\b.txt"]), Ok(()));
        for line in [
            &["--save-files", NOTE, "--data-dir", "C:\\x"][..],
            &["--save-files", "--screenshot", "x.png"],
            &["--hidden", "--save-files", NOTE],
            &["--save-files", NOTE, "--save-paths", "C:\\b.txt"],
            &["--save-paths", "snipdeck://open"],
        ] {
            assert_eq!(check_alone(line), Err(RequestError::NotAlone), "{line:?}");
        }
    }

    #[test]
    fn saves_round_trip_with_their_count_left_out() {
        for mode in [SaveMode::Files, SaveMode::Paths] {
            let mut batch = save(mode, &[NOTE, r"C:\Users\Ann\Pictures\a b.png"]);
            batch.left_out = 7;
            let request = Request::Save(batch);
            assert_eq!(decode(&encode(&request)), Ok(request));
        }
    }

    #[test]
    fn a_save_with_nothing_in_it_is_a_plain_show() {
        let batch = SaveBatch {
            mode: SaveMode::Files,
            paths: Vec::new(),
            left_out: 0,
        };
        assert_eq!(decode(&encode(&Request::Save(batch))), Ok(Request::Show));
    }

    #[test]
    fn a_path_the_frame_cannot_carry_is_counted_not_dropped() {
        let batch = SaveBatch {
            mode: SaveMode::Files,
            paths: vec![PathBuf::from("relative.txt")],
            left_out: 1,
        };
        let Ok(Request::Save(read)) = decode(&encode(&Request::Save(batch))) else {
            panic!("a count");
        };
        assert_eq!(read.paths.len(), 0);
        assert_eq!(read.left_out, 2);
    }

    #[test]
    fn decode_refuses_a_hostile_save() {
        let frame = |kind: u8, payload: &str| {
            let mut f = vec![b'S', b'D', b'H', 1, kind];
            f.extend_from_slice(&u16::try_from(payload.len()).unwrap().to_le_bytes());
            f.extend_from_slice(payload.as_bytes());
            f
        };
        assert!(decode(&frame(KIND_SAVE_FILES, "0\nC:\\a.txt")).is_ok());
        for payload in [
            "",
            "0",
            "0\n",
            "x\nC:\\a.txt",
            "70000\nC:\\a.txt",
            "0\nrelative.txt",
            "0\nC:\\a.txt\n",
            "0\nC:\\a.txt\n\nC:\\b.txt",
            "0\n--data-dir",
        ] {
            assert_eq!(
                decode(&frame(KIND_SAVE_PATHS, payload)),
                Err(DecodeError::Content),
                "{payload:?}"
            );
        }
        let many: String = std::iter::once("0".to_owned())
            .chain((0..=MAX_SAVE_FILES).map(|n| format!("C:\\{n}.txt")))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(
            decode(&frame(KIND_SAVE_FILES, &many)),
            Err(DecodeError::Content)
        );
        let huge = format!("0\nC:\\{}", "a".repeat(MAX_SAVE_PAYLOAD_BYTES));
        assert_eq!(
            decode(&frame(KIND_SAVE_FILES, &huge)),
            Err(DecodeError::Frame)
        );
    }

    #[test]
    fn the_mailbox_carries_a_save() {
        let mut bytes = vec![0_u8; SECTION_BYTES];
        let mut mailbox = Mailbox::over(&mut bytes).expect("right size");
        let request = Request::Save(save(SaveMode::Files, &[NOTE]));
        mailbox.put(&request);
        assert_eq!(mailbox.take(), Some(request));
    }

    #[test]
    fn saves_of_the_same_kind_wait_together_in_the_mailbox() {
        let save = |mode, names: &[&str]| {
            Request::Save(SaveBatch {
                mode,
                paths: names
                    .iter()
                    .map(|n| PathBuf::from(format!(r"C:\{n}")))
                    .collect(),
                left_out: 0,
            })
        };
        let mut bytes = vec![0_u8; SECTION_BYTES];
        let mut mailbox = Mailbox::over(&mut bytes).expect("box");
        mailbox.put(&save(SaveMode::Files, &["a.txt"]));
        mailbox.put(&save(SaveMode::Files, &["b.txt", "c.txt"]));
        assert_eq!(
            mailbox.take(),
            Some(save(SaveMode::Files, &["a.txt", "b.txt", "c.txt"]))
        );
        assert_eq!(mailbox.take(), None);
        // A different kind, or anything else, still replaces what waits.
        mailbox.put(&save(SaveMode::Files, &["a.txt"]));
        mailbox.put(&save(SaveMode::Paths, &["b.txt"]));
        assert_eq!(mailbox.take(), Some(save(SaveMode::Paths, &["b.txt"])));
        // Too many for one frame: the first ones stay and the rest are counted.
        for n in 0..(MAX_SAVE_FILES + 3) {
            mailbox.put(&save(SaveMode::Files, &[&format!("{n}.txt")]));
        }
        let Some(Request::Save(batch)) = mailbox.take() else {
            panic!("a save waits");
        };
        assert_eq!(batch.paths.len(), MAX_SAVE_FILES);
        assert_eq!(batch.left_out, 3);
    }
}
