//! Using an item (SPEC §5.1a): resolve its content, route it, run the platform pipeline and count
//! the use.

use std::collections::BTreeMap;

use snipdeck_core::{
    CaseShape, Format, Formats, Item, ItemId, ItemKind, PasteFailure, Timestamp, UseMode,
    UseOutcome,
    template::{
        KeyStop, Lang, Locale, MomentFormats, Prompt, RenderContext, RenderError, SnippetLookup,
        SnippetSource, Template, TemplateError, TemplateKey, TimeZone,
        transform::{self, Transform},
    },
};
use snipdeck_platform::{
    edit_box::TextMark,
    keys::{Erase, Key, KeyEvent, unmodified},
    payload::{Data, FilePayload, Payload},
    pipeline::{self, Clipboard, Env, Go, Keyboard, Timing},
    route::{CopyReason, Route},
};
use snipdeck_store::{BlobStore, ItemRepo, TriggerRepo};

/// Everything a use needs from the caller, resolved at the moment of the click.
pub struct UseRequest {
    /// The item to use.
    pub item: ItemId,
    /// Paste, paste as plain text, or copy.
    pub mode: UseMode,
    /// Where the platform layer decided the item can go ([`snipdeck_platform::route::decide`]).
    pub route: Route,
    /// The Target is a terminal ([`snipdeck_platform::keys::is_terminal`]): a paste goes without
    /// the line breaks at the very end of the text.
    pub terminal: bool,
    /// The moment of the use, for `{date}`, `{time}` and the usage count.
    pub now: Timestamp,
    /// The user's answers to a template's prompts, by name.
    pub answers: BTreeMap<String, String>,
    /// The clipboard text for `{clipboard}`, read by the caller before the pipeline touches it.
    pub clipboard_text: Option<String>,
    /// The earlier entries of the clipboard history, newest first, for `{clipboard:2}` and on
    /// (empty unless the template names a position; see `Template::max_clipboard_position`).
    pub clipboard_history: Vec<String>,
    /// The text selected in the Target, for `{selection}`, read before the form opened.
    pub selection: Option<String>,
    /// The time zone for `{date}` and `{time}`.
    pub tz: TimeZone,
    /// The date and clock style for `{date}` and `{time}`.
    pub locale: Locale,
    /// The user's default format for a bare `{date}`, `{time}` and `{datetime}`
    /// ([`template_formats`]); an explicit format in the template wins.
    pub formats: MomentFormats,
    /// A "Paste as..." transform: applied to the text (a template is rendered first) and the
    /// item goes out as plain text only, with the caret left at the end.
    pub transform: Option<Transform>,
    /// Random bytes for each `{uuid}`; `None` draws them from the system.
    pub uuids: Option<Vec<[u8; 16]>>,
    /// The typed trigger to take out of the Target with the paste (none for every other use).
    pub erase: Erase,
    /// What a typed trigger asks of the text that replaces it.
    pub retype: Retype,
}

/// What a typed trigger asks of the text that replaces it: the case of the code typed
/// ([`CaseMode::Adapt`](snipdeck_core::CaseMode)) and the delimiter that ended it, which went
/// with the Backspaces and is typed again after the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Retype {
    /// How the text follows the case typed.
    pub shape: CaseShape,
    /// The delimiter to put back after the text.
    pub delimiter: Option<char>,
}

impl Retype {
    /// The HTML for the delimiter.
    fn html(c: char) -> String {
        match c {
            '\n' | '\r' => "<br>".to_owned(),
            '&' => "&amp;".to_owned(),
            '<' => "&lt;".to_owned(),
            '>' => "&gt;".to_owned(),
            c => c.to_string(),
        }
    }
}

/// The most Left presses sent to put the caret at `{cursor}`.
pub const MAX_CURSOR_PRESSES: usize = 512;

/// What a use did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Used {
    /// What happened, for the toast and the card pull.
    pub outcome: UseOutcome,
    /// For a template with `{cursor}`: how many Left-arrow presses move the caret to it. Sent
    /// after a paste (at most [`MAX_CURSOR_PRESSES`]); a copy has no caret to move.
    pub cursor_from_end: Option<usize>,
    /// What a paste puts into the Target, when that is known: text only, and no `{cursor}` that
    /// moves the caret off the end. The undo of a typed expansion erases it (PANEL-16).
    pub inserted: Option<Inserted>,
    /// Why the use could not be counted, when the paste or copy worked but the store refused the
    /// usage update. The use is best-effort bookkeeping: failing it must not turn a paste that
    /// happened into an error (the user would retry and paste twice). The host may log it.
    pub count_failed: Option<String>,
}

impl Used {
    /// The diagnostic line for a use that worked but could not be counted (`SNIPDECK_LOG=1`).
    #[must_use]
    pub fn count_failed_line(&self) -> Option<String> {
        self.count_failed
            .as_ref()
            .map(|why| format!("use not counted: {why}"))
    }
}

/// The text a paste put into the Target, as far as an undo needs to know it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inserted {
    /// How many characters it has (a line break counts once).
    pub chars: usize,
    /// It has letters of a script written from right to left.
    pub right_to_left: bool,
    /// It, less the character that the Backspace asking for the undo takes.
    pub undone: Option<TextMark>,
}

/// Why a use did not happen.
#[derive(Debug, thiserror::Error)]
pub enum UseError {
    /// The store failed (missing item, locked key ring, unreadable blob).
    #[error(transparent)]
    Store(#[from] snipdeck_store::Error),
    /// A text format is not valid UTF-8.
    #[error("the item's text is not valid UTF-8")]
    NotText,
    /// The item's template no longer parses.
    #[error(transparent)]
    Template(#[from] TemplateError),
    /// The template cannot be rendered: too large.
    #[error(transparent)]
    Render(#[from] RenderError),
    /// The template needs answers the request did not carry: show the fill form.
    #[error("the template needs answers")]
    NeedsAnswers(Vec<Prompt>),
    /// The clipboard or key injection failed.
    #[error(transparent)]
    Platform(#[from] pipeline::Error),
    /// The system gave no random numbers for `{uuid}`.
    #[error("the system gave no random numbers")]
    NoRandomness,
}

/// Uses an item. The use is counted only when it happened (pasted or copied); if counting it
/// fails the use still succeeds and [`Used::count_failed`] says why.
///
/// # Errors
///
/// See [`UseError`]. Never for the usage count.
pub fn use_item<S, C, K, T>(
    store: &mut S,
    env: &mut Env<'_, C, K, T>,
    request: &UseRequest,
) -> Result<Used, UseError>
where
    S: ItemRepo + TriggerRepo + BlobStore,
    C: Clipboard,
    K: Keyboard,
    T: Timing,
{
    use_item_guarded(store, env, request, &|| Go::Send)
}

/// [`use_item`] that asks `proceed` right before the keys go out and calls the use off when it
/// says no ([`pipeline::Error::Superseded`], as [`UseError::Platform`]).
///
/// # Errors
///
/// See [`UseError`].
pub fn use_item_guarded<S, C, K, T>(
    store: &mut S,
    env: &mut Env<'_, C, K, T>,
    request: &UseRequest,
    proceed: &dyn Fn() -> Go,
) -> Result<Used, UseError>
where
    S: ItemRepo + TriggerRepo + BlobStore,
    C: Clipboard,
    K: Keyboard,
    T: Timing,
{
    match begin_use(store, env, request, proceed)? {
        Started::Done(used) => Ok(used),
        Started::Waiting(mut pending) => loop {
            if let Some(used) = pending.poll(store, env.clipboard, env.keyboard, env.timing) {
                return Ok(used);
            }
            env.timing.sleep(pipeline::POLL_INTERVAL);
        },
    }
}

/// A use begun by [`begin_use`] that has not finished: the paste key is out and the clipboard
/// still holds the item until [`Pending::poll`] says the paste is over.
pub struct Pending<C: Clipboard> {
    waiting: pipeline::Waiting<C>,
    item: ItemId,
    now: Timestamp,
    cursor_from_end: Option<usize>,
    inserted: Option<Inserted>,
}

impl<C: Clipboard> Pending<C> {
    /// The item being used.
    #[must_use]
    pub fn item(&self) -> ItemId {
        self.item
    }

    /// What this paste puts into the Target, when known (see [`Used::inserted`]).
    #[must_use]
    pub fn inserted(&self) -> Option<Inserted> {
        self.inserted
    }

    /// One look, without waiting (see [`pipeline::Waiting::poll`]): `Some` when the paste is
    /// over, with the caret moved and the use counted.
    pub fn poll<S, K, T>(
        &mut self,
        store: &mut S,
        clipboard: &mut C,
        keyboard: &mut K,
        timing: &mut T,
    ) -> Option<Used>
    where
        S: ItemRepo,
        K: Keyboard,
        T: Timing,
    {
        self.poll_watched(store, clipboard, keyboard, timing, &|| true)
    }

    /// [`poll`](Self::poll) that asks `in_front` before the caret keys of a template's
    /// `{cursor}` go out (see [`Watch::in_front`]): the paste ended about half a second after
    /// its key, and the window in front may be another one by now.
    pub fn poll_watched<S, K, T>(
        &mut self,
        store: &mut S,
        clipboard: &mut C,
        keyboard: &mut K,
        timing: &mut T,
        in_front: &dyn Fn() -> bool,
    ) -> Option<Used>
    where
        S: ItemRepo,
        K: Keyboard,
        T: Timing,
    {
        let outcome = self.waiting.poll(clipboard, timing)?;
        Some(finish(
            store,
            keyboard,
            self.item,
            self.now,
            outcome,
            (self.cursor_from_end, self.inserted),
            in_front,
        ))
    }
}

/// How [`begin_use`] stands.
pub enum Started<C: Clipboard> {
    /// Over already: a copy, or a paste that could not send its key.
    Done(Used),
    /// The paste key is out; poll the rest.
    Waiting(Pending<C>),
}

/// What a use asks while it runs, so that its keys only go where the use began.
#[derive(Clone, Copy)]
pub struct Watch<'a> {
    /// Asked right before the first keys go out (see [`use_item_guarded`]): whether the window
    /// the use is aimed at is in front, and for a typed trigger that no key was typed since.
    pub proceed: &'a dyn Fn() -> Go,
    /// Asked before every later send of the same use: the next piece of a template with key
    /// stops, each `{key:...}` press, and the caret keys of `{cursor}`. Whether the window the
    /// use began in is still the one in front. A piece takes about half a second; another window
    /// that comes forward meanwhile must not get the rest (audit A2-14).
    pub in_front: &'a dyn Fn() -> bool,
}

impl<'a> Watch<'a> {
    /// Only the first question: every later send goes out unasked.
    #[must_use]
    pub fn first_only(proceed: &'a dyn Fn() -> Go) -> Self {
        Self {
            proceed,
            in_front: &|| true,
        }
    }
}

/// [`use_item_guarded`] up to the paste key: the paste then finishes by polling
/// ([`Pending::poll`]) instead of blocking the caller's thread.
///
/// # Errors
///
/// See [`UseError`].
pub fn begin_use<S, C, K, T>(
    store: &mut S,
    env: &mut Env<'_, C, K, T>,
    request: &UseRequest,
    proceed: &dyn Fn() -> Go,
) -> Result<Started<C>, UseError>
where
    S: ItemRepo + TriggerRepo + BlobStore,
    C: Clipboard,
    K: Keyboard,
    T: Timing,
{
    begin_use_watched(store, env, request, Watch::first_only(proceed))
}

/// [`begin_use`] that also asks [`Watch::in_front`] before every send after the first.
///
/// # Errors
///
/// See [`UseError`].
pub fn begin_use_watched<S, C, K, T>(
    store: &mut S,
    env: &mut Env<'_, C, K, T>,
    request: &UseRequest,
    watch: Watch<'_>,
) -> Result<Started<C>, UseError>
where
    S: ItemRepo + TriggerRepo + BlobStore,
    C: Clipboard,
    K: Keyboard,
    T: Timing,
{
    let proceed = watch.proceed;
    let item = store.item(request.item)?;
    let formats = store.formats(request.item)?;
    let (mut payload, mut cursor_from_end, keys) = build_payload(store, &item, &formats, request)?;
    // An item set to "always paste as plain text" pastes plain whatever the caller asked.
    let mode = item.effective_mode(request.mode);
    let drops_breaks =
        request.terminal && mode != UseMode::Copy && matches!(request.route, Route::Paste { .. });
    if drops_breaks {
        // A line break before a key press is not at the very end.
        let keep = keys.last().map_or(0, |k| k.at);
        let before = text_graphemes(&payload);
        payload = payload.without_final_breaks(keep);
        let dropped = before.saturating_sub(text_graphemes(&payload));
        cursor_from_end = cursor_from_end.map(|n| n.saturating_sub(dropped));
    }
    if !keys.is_empty() && mode != UseMode::Copy {
        // A template with key presses goes out piece by piece, waiting for each piece (the
        // typed-characters count of a trigger expansion does not cover the keys).
        let outcome = paste_in_pieces(env, &payload, &keys, mode, request, watch)?;
        return Ok(Started::Done(finish(
            store,
            env.keyboard,
            item.id,
            request.now,
            outcome,
            (cursor_from_end, None),
            watch.in_front,
        )));
    }
    let inserted = inserted(&payload, cursor_from_end);
    let began =
        pipeline::begin_item_erasing(env, &payload, mode, &request.route, request.erase, proceed)?;
    Ok(match began {
        pipeline::Began::Done(outcome) => Started::Done(finish(
            store,
            env.keyboard,
            item.id,
            request.now,
            outcome,
            (cursor_from_end, inserted),
            watch.in_front,
        )),
        pipeline::Began::Waiting(waiting) => Started::Waiting(Pending {
            waiting,
            item: item.id,
            now: request.now,
            cursor_from_end,
            inserted,
        }),
    })
}

/// How many graphemes the plain text of `payload` has (the caret's unit).
fn text_graphemes(payload: &Payload) -> usize {
    payload
        .data()
        .iter()
        .find_map(|d| match d {
            Data::Text(t) => Some(unicode_segmentation::UnicodeSegmentation::graphemes(
                t.as_str(),
                true,
            )),
            _ => None,
        })
        .map_or(0, Iterator::count)
}

/// What `payload` puts into a Target: its text, a line break counted once; `None` when
/// it holds a picture or files, has no text, or `{cursor}` leaves the caret before the end. Also
/// `None` when the count would not erase exactly the text: more than one undo may send
/// ([`MAX_BACKSPACES`](snipdeck_platform::keys::MAX_BACKSPACES)), or a character built from
/// several code points (an accent, a skin tone, a joined emoji, a flag), which an app may erase
/// with one Backspace.
fn inserted(payload: &Payload, cursor_from_end: Option<usize>) -> Option<Inserted> {
    if cursor_from_end.is_some_and(|n| n > 0) {
        return None;
    }
    let mut text = None;
    for data in payload.data() {
        match data {
            Data::Text(t) => text = Some(t),
            Data::Html(_) | Data::Rtf(_) => {}
            Data::Png(_) | Data::Files(_) => return None,
        }
    }
    let text = text?.replace("\r\n", "\n");
    let chars = text.chars().count();
    (chars <= snipdeck_platform::keys::MAX_BACKSPACES
        && unicode_segmentation::UnicodeSegmentation::graphemes(text.as_str(), true).count()
            == chars)
        .then(|| Inserted {
            chars,
            right_to_left: snipdeck_platform::keys::has_right_to_left(&text),
            undone: TextMark::after_backspace(&text),
        })
}

/// The paste or copy is over: moves the caret back for a template's `{cursor}` and counts the
/// use (best-effort, never an error). The caret keys only go while `in_front` says the window
/// that was pasted into is still in front: in another one they would move its caret instead.
fn finish<S: ItemRepo, K: Keyboard>(
    store: &mut S,
    keyboard: &mut K,
    item: ItemId,
    now: Timestamp,
    outcome: UseOutcome,
    (cursor_from_end, inserted): (Option<usize>, Option<Inserted>),
    in_front: &dyn Fn() -> bool,
) -> Used {
    if matches!(outcome, UseOutcome::Pasted | UseOutcome::PastedNotRestored)
        && let Some(n) = cursor_from_end.filter(|n| *n > 0)
        && in_front()
    {
        // The paste happened: a failed caret move is not an error. Unverified on Windows
        // (Fable v1 sweep A5).
        let left = |down| KeyEvent {
            key: Key::Left,
            down,
        };
        let presses: Vec<KeyEvent> = (0..n.min(MAX_CURSOR_PRESSES))
            .flat_map(|_| [left(true), left(false)])
            .collect();
        // With Ctrl or Shift still down from the hotkey they would jump words or select.
        let held = keyboard.held_modifiers();
        let _ = keyboard.send(&unmodified(held, presses));
    }
    // The paste or copy has happened: counting it is best-effort and never an error.
    let count_failed = store.record_use(item, now).err().map(|e| e.to_string());
    Used {
        outcome,
        cursor_from_end,
        inserted,
        count_failed,
    }
}

/// A template with key presses (`{key:tab}`) goes out piece by piece: each piece is pasted as
/// an ordinary use, and the key goes out between two pieces. A route that only copies has no
/// key to press ([`UseMode::Copy`] and `Route::Copy` keep the text whole, without the keys).
///
/// Every send is asked for first: the first one `watch.proceed` (as a single paste asks it), each
/// later piece and key `watch.in_front`, a piece once more when its text is on the clipboard. When
/// the window in front is no longer the one the use began in, nothing more is sent and the text not
/// yet pasted is left on the clipboard (without the keys), so a Tab or an Enter never lands in
/// another window. A piece whose keys could not be sent leaves the rest there the same way. With
/// no text left (a key at the end) the clipboard stays as it is: the use counts as pasted when
/// something was sent before that key, and ends in an error when nothing was.
fn paste_in_pieces<C: Clipboard, K: Keyboard, T: Timing>(
    env: &mut Env<'_, C, K, T>,
    payload: &Payload,
    keys: &[KeyStop],
    mode: UseMode,
    request: &UseRequest,
    watch: Watch<'_>,
) -> Result<UseOutcome, pipeline::Error> {
    let proceed = watch.proceed;
    let Some(Data::Text(text)) = payload.data().first() else {
        return pipeline::use_item_erasing(
            env,
            payload,
            mode,
            &request.route,
            request.erase,
            proceed,
        );
    };
    if !matches!(request.route, Route::Paste { .. }) {
        return pipeline::use_item_erasing(
            env,
            payload,
            mode,
            &request.route,
            request.erase,
            proceed,
        );
    }
    let private = payload.is_private();
    // What is copied instead keeps the line breaks a terminal would not get.
    let whole = payload.uncut();
    let whole = match whole.as_ref().map(Payload::data) {
        Some([Data::Text(whole), ..]) => whole,
        _ => text,
    };
    let mut start = 0;
    let mut erase = request.erase;
    let mut worst = UseOutcome::Pasted;
    // Nothing has been sent yet: the next send is the one `proceed` is asked about.
    let mut first = true;
    let copy_rest = |env: &mut Env<'_, C, K, T>, from: usize, why: PasteFailure| {
        copy_text_left(env, &whole[from..], private, why)
    };
    // The same before a key, which may have no text after it. `sent`: what went out so far.
    let stop_at_key = |env: &mut Env<'_, C, K, T>, from, sent: Option<UseOutcome>, error| {
        if from < text.len() {
            copy_rest(env, from, PasteFailure::TargetUnavailable)
        } else {
            sent.ok_or(error)
        }
    };
    for (i, end) in keys.iter().map(|k| k.at).chain([text.len()]).enumerate() {
        let piece = &text[start..end];
        if !piece.is_empty() {
            let one = Payload::new(vec![Data::Text(piece.to_owned())]);
            let one = one.map(|p| if private { p.private() } else { p });
            if let Some(one) = one {
                if !first && !(watch.in_front)() {
                    return copy_rest(env, start, PasteFailure::TargetUnavailable);
                }
                // Asked again once its text is on the clipboard, as a single paste is: that takes
                // a moment too.
                let still_there = || {
                    if (watch.in_front)() {
                        Go::Send
                    } else {
                        Go::CopyInstead
                    }
                };
                let asked: &dyn Fn() -> Go = if first { proceed } else { &still_there };
                let outcome = match request.route {
                    // The sensitive piece before this one is still on the clipboard. (Another
                    // item's piece may come back: what the user copied since does then too.)
                    Route::Paste { key } if private && worst == UseOutcome::PastedNotRestored => {
                        pipeline::paste_and_leave(env, &one, key, asked)?
                    }
                    _ => pipeline::use_item_erasing(env, &one, mode, &request.route, erase, asked)?,
                };
                erase = Erase::default();
                first = false;
                match outcome {
                    UseOutcome::Pasted => {}
                    UseOutcome::PastedNotRestored => worst = outcome,
                    // Only this piece is on the clipboard: the rest belongs there too.
                    UseOutcome::CopiedInstead(why) => return copy_rest(env, start, why),
                    UseOutcome::Copied => return Ok(outcome),
                }
            }
        }
        start = end;
        if let Some(stop) = keys.get(i) {
            // Before the look at the window in front, as in a paste: this may wait.
            let held = pipeline::held_after_release(env.keyboard, env.timing);
            let sent = (!first).then_some(worst);
            let gone = pipeline::Error::Superseded;
            if first {
                // A template that starts with a key: its Backspaces and the key are the first
                // send, and nothing is on the clipboard to put back.
                match proceed() {
                    Go::Send => {}
                    Go::CopyInstead => return stop_at_key(env, start, sent, gone),
                    Go::CallOff | Go::TypedOn => return Err(gone),
                }
            } else if !(watch.in_front)() {
                return stop_at_key(env, start, sent, gone);
            }
            first = false;
            let mut events = erase.events(env.keyboard.right_to_left());
            erase = Erase::default();
            events.extend(key_events(stop.key));
            if let Err(error) = env.keyboard.send(&unmodified(held, events))
                && !error.keys_acted()
            {
                return stop_at_key(env, start, sent, error);
            }
        }
    }
    Ok(worst)
}

/// Nothing more of a template can be sent: copies the `text` left of it, because of `why`.
fn copy_text_left<C: Clipboard, K: Keyboard, T: Timing>(
    env: &mut Env<'_, C, K, T>,
    text: &str,
    private: bool,
    why: PasteFailure,
) -> Result<UseOutcome, pipeline::Error> {
    if let Some(rest) = Payload::new(vec![Data::Text(text.to_owned())]) {
        let rest = if private { rest.private() } else { rest };
        let copy = Route::Copy(CopyReason::NoTarget);
        pipeline::use_item_erasing(env, &rest, UseMode::Copy, &copy, 0, &|| true)?;
    }
    Ok(UseOutcome::CopiedInstead(why))
}

/// The press and release of a template's key.
fn key_events(key: TemplateKey) -> [KeyEvent; 2] {
    let key = match key {
        TemplateKey::Tab => Key::Tab,
        TemplateKey::Enter => Key::Enter,
    };
    [true, false].map(|down| KeyEvent { key, down })
}

/// The source text of template `item`, with the item's title for the form's header (the first
/// line of the text when it has none), or `None` for an item that is not a template.
///
/// # Errors
///
/// A store error, or [`UseError::NotText`] if the template has no text.
pub fn template_source<S: ItemRepo + BlobStore>(
    store: &S,
    item: ItemId,
) -> Result<Option<(String, String)>, UseError> {
    let item = store.item(item)?;
    if item.kind != ItemKind::Template {
        return Ok(None);
    }
    let formats = store.formats(item.id)?;
    let text = text_of(store, &formats)?.ok_or(UseError::NotText)?;
    let title = if !item.title.trim().is_empty() {
        item.title
    } else if item.sensitive {
        // The first line of a sensitive body is never put on the screen.
        String::new()
    } else {
        crate::panel::untitled_name(item.kind, text.lines().next().unwrap_or_default())
    };
    Ok(Some((title, text)))
}

/// The text of `item`, or `None` when it holds none (an image, files). For a sensitive item
/// this reads the real text, so the caller shows it only while the user holds it revealed.
///
/// # Errors
///
/// A store error (a locked key ring for a sensitive item), or [`UseError::NotText`].
pub fn item_text<S: ItemRepo + BlobStore>(
    store: &S,
    item: ItemId,
) -> Result<Option<String>, UseError> {
    let formats = store.formats(item)?;
    text_of(store, &formats)
}

/// The PNG bytes of image item `item`, or `None` when it keeps no picture.
///
/// # Errors
///
/// A store error.
pub fn item_png<S: ItemRepo + BlobStore>(
    store: &S,
    item: ItemId,
) -> Result<Option<Vec<u8>>, UseError> {
    let formats = store.formats(item)?;
    match formats.get(snipdeck_core::FormatKind::Png) {
        Some(Format::Png(content)) => Ok(Some(store.read(content)?.into_owned())),
        _ => Ok(None),
    }
}

/// The stored PNG of a picture in the Trash, or `None` when it has none.
///
/// # Errors
///
/// Fails when the item is not a trash entry (or is sensitive), or the store cannot be read.
pub fn trashed_png<S: snipdeck_store::TrashRepo + BlobStore>(
    store: &S,
    item: ItemId,
) -> Result<Option<Vec<u8>>, UseError> {
    let formats = store.trashed_formats(item)?;
    match formats.get(snipdeck_core::FormatKind::Png) {
        Some(Format::Png(content)) => Ok(Some(store.read(content)?.into_owned())),
        _ => Ok(None),
    }
}

fn text_of<S: BlobStore>(store: &S, formats: &Formats) -> Result<Option<String>, UseError> {
    match formats.get(snipdeck_core::FormatKind::Text) {
        Some(Format::Text(content)) => {
            let bytes = store.read(content)?;
            String::from_utf8(bytes.into_owned())
                .map(Some)
                .map_err(|_| UseError::NotText)
        }
        _ => Ok(None),
    }
}

/// What a use puts on the clipboard: the payload, where the caret ends up, and the key presses
/// that go between pieces of its text.
type Built = (Payload, Option<usize>, Vec<KeyStop>);

fn build_payload<S: ItemRepo + TriggerRepo + BlobStore>(
    store: &S,
    item: &Item,
    formats: &Formats,
    request: &UseRequest,
) -> Result<Built, UseError> {
    let mut cursor = None;
    let mut keys = Vec::new();
    let mut data = Vec::new();
    for format in formats {
        match format {
            // A transformed paste is plain text: no HTML, RTF, picture or files go with it.
            Format::Html(_) | Format::Rtf(_) | Format::Png(_) | Format::Files(_)
                if request.transform.is_some() => {}
            // A text in another case is plain; an RTF twin cannot take a delimiter.
            Format::Html(_) if request.retype.shape != CaseShape::AsIs => {}
            Format::Rtf(_)
                if request.retype.shape != CaseShape::AsIs
                    || request.retype.delimiter.is_some() => {}
            Format::Text(content) => {
                let bytes = store.read(content)?;
                let text = String::from_utf8(bytes.into_owned()).map_err(|_| UseError::NotText)?;
                let mut text = if item.kind == ItemKind::Template {
                    let rendered = render_template(store, &text, request)?;
                    cursor = rendered.cursor_from_end;
                    keys = rendered.keys;
                    rendered.text
                } else {
                    text
                };
                if let Some(transform) = request.transform {
                    text = transform::apply(transform, &text);
                    // The transform can change lengths (`ß` is `SS`): no caret to restore, and
                    // no place for a key press.
                    cursor = None;
                    keys.clear();
                }
                if request.retype.shape != CaseShape::AsIs {
                    text = request.retype.shape.apply(&text);
                    cursor = None;
                }
                if let Some(d) = request.retype.delimiter {
                    text.push(d);
                    cursor = cursor.map(|n| n + 1);
                }
                data.push(Data::Text(text));
            }
            // A template's rich formats cannot be filled in: its text is what gets pasted.
            Format::Html(_) | Format::Rtf(_) if item.kind == ItemKind::Template => {}
            Format::Html(content) => {
                let bytes = store.read(content)?;
                let mut html =
                    String::from_utf8(bytes.into_owned()).map_err(|_| UseError::NotText)?;
                if let Some(d) = request.retype.delimiter {
                    html.push_str(&Retype::html(d));
                }
                data.push(Data::Html(html));
            }
            Format::Rtf(content) => data.push(Data::Rtf(store.read(content)?.into_owned())),
            Format::Png(content) => data.push(Data::Png(store.read(content)?.into_owned())),
            Format::Files(entries) => {
                let mut files = Vec::with_capacity(entries.len());
                for entry in entries {
                    files.push(FilePayload {
                        name: entry.name().to_owned(),
                        bytes: store.read(entry.content())?.into_owned(),
                    });
                }
                data.push(Data::Files(files));
            }
        }
    }
    let payload = Payload::new(data).ok_or(UseError::NotText)?;
    Ok((
        if item.sensitive {
            payload.private()
        } else {
            payload
        },
        cursor,
        keys,
    ))
}

fn render_template<S: ItemRepo + TriggerRepo + BlobStore>(
    store: &S,
    text: &str,
    request: &UseRequest,
) -> Result<snipdeck_core::template::Rendered, UseError> {
    let template = parse_template(store, text)?;
    // Any prompt without an answer opens the form, whatever its kind: a default only prefills
    // it, and a choice, date or tick box alone must still be asked (empty date = today). A
    // prompt inside an `{optional}` section the answers leave unticked is not asked.
    let prompts = template.prompts();
    let active = template.active_prompts(&request.answers);
    if prompts
        .iter()
        .zip(&active)
        .any(|(p, on)| *on && !request.answers.contains_key(&p.name))
    {
        return Err(UseError::NeedsAnswers(prompts));
    }
    let drawn;
    let uuids = if let Some(given) = &request.uuids {
        given.as_slice()
    } else {
        drawn = (0..template.uuid_count())
            .map(|_| {
                let mut bytes = [0u8; 16];
                getrandom::fill(&mut bytes).map_err(|_| UseError::NoRandomness)?;
                Ok(bytes)
            })
            .collect::<Result<Vec<_>, UseError>>()?;
        drawn.as_slice()
    };
    let mut ctx = RenderContext::new(request.now, &request.answers)
        .with_tz(request.tz.clone())
        .with_locale(request.locale)
        .with_moment_formats(request.formats.clone())
        .with_uuids(uuids)
        .with_clipboard_history(&request.clipboard_history);
    if let Some(clipboard) = &request.clipboard_text {
        ctx = ctx.with_clipboard(clipboard);
    }
    if let Some(selection) = &request.selection {
        ctx = ctx.with_selection(selection);
    }
    Ok(template.try_render(&ctx)?)
}

/// How this user writes dates, times and numbers in a template: the language's names, with the
/// numeric order, the clock and the number marks taken from the PC's regional format when
/// Windows tells it (SPEC §5.4).
#[must_use]
pub fn template_locale(language: &str) -> Locale {
    let regional = snipdeck_platform::regional::read();
    Locale::for_tag(&crate::language::effective(language))
        .with_regional(
            regional.short_date.as_deref(),
            regional.short_time.as_deref(),
        )
        .with_number_format(
            regional.decimal.as_deref(),
            regional.thousands.as_deref(),
            regional.grouping.as_deref(),
        )
}

/// The user's default format for a bare `{date}`, `{time}` and `{datetime}` (Settings > Typing,
/// SPEC 5.4a): the locale's own where they chose Windows regional.
#[must_use]
pub fn template_formats(settings: &crate::settings::Settings) -> MomentFormats {
    crate::moment_format::moment_formats(
        &settings.date_format,
        &settings.time_format,
        &settings.datetime_format,
        Lang::of_tag(&crate::language::effective(&settings.language)),
    )
}

/// `src` parsed as a template, with `{snippet:Title}` resolved against the library.
///
/// # Errors
///
/// The template's own error: a bad placeholder, or a snippet that is missing, ambiguous,
/// sensitive, too deep or inside itself.
pub fn parse_template<S: ItemRepo + TriggerRepo + BlobStore>(
    store: &S,
    src: &str,
) -> Result<Template, TemplateError> {
    Template::parse_with(src, &StoreSnippets::new(store))
}

/// The library as the place `{snippet:Title}` looks in: the item with that title (ignoring case
/// and surrounding spaces), else the one with that trigger. A text snippet is inserted as it
/// is, braces and all; a template snippet is inserted as a template. A Sensitive item, or one
/// without text, is refused.
pub struct StoreSnippets<'a, S> {
    store: &'a S,
    items: std::cell::OnceCell<Vec<Item>>,
}

impl<'a, S: ItemRepo + TriggerRepo + BlobStore> StoreSnippets<'a, S> {
    /// The library of `store`; nothing is read until a snippet is asked for.
    #[must_use]
    pub fn new(store: &'a S) -> Self {
        Self {
            store,
            items: std::cell::OnceCell::new(),
        }
    }

    fn text_of_item(&self, item: &Item) -> SnippetLookup {
        if item.sensitive || !matches!(item.kind, ItemKind::Text | ItemKind::Template) {
            return SnippetLookup::Unusable;
        }
        let Ok(formats) = self.store.formats(item.id) else {
            return SnippetLookup::Unusable;
        };
        match text_of(self.store, &formats) {
            Ok(Some(text)) if item.kind == ItemKind::Template => SnippetLookup::Found(text),
            Ok(Some(text)) => SnippetLookup::Found(snipdeck_core::template::escape(&text)),
            _ => SnippetLookup::Unusable,
        }
    }
}

impl<S: ItemRepo + TriggerRepo + BlobStore> SnippetSource for StoreSnippets<'_, S> {
    fn snippet(&self, name: &str) -> SnippetLookup {
        let wanted = name.trim().to_lowercase();
        let items = self
            .items
            .get_or_init(|| self.store.all_items().unwrap_or_default());
        let mut titled = items
            .iter()
            .filter(|i| !i.title.trim().is_empty() && i.title.trim().to_lowercase() == wanted);
        if let Some(first) = titled.next() {
            return if titled.next().is_some() {
                SnippetLookup::Ambiguous
            } else {
                self.text_of_item(first)
            };
        }
        let by_trigger = snipdeck_core::Trigger::new(name.trim())
            .ok()
            .and_then(|t| self.store.trigger_holder(&t).ok().flatten());
        match by_trigger.and_then(|id| items.iter().find(|i| i.id == id)) {
            Some(item) => self.text_of_item(item),
            None => SnippetLookup::NotFound,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use snipdeck_core::{Board, Content, Inline, List, Name, Placement};
    use snipdeck_platform::{
        keys::{Modifier, Modifiers, PasteKey},
        route::{CopyReason, Route},
        testing::{FakeClipboard, FakeKeyboard, FakeTiming},
    };
    use snipdeck_store::{BoardRepo, ListRepo, Store};

    fn at(s: &str) -> Timestamp {
        s.parse().expect("timestamp")
    }

    struct World {
        store: Store,
        clipboard: FakeClipboard,
        keyboard: FakeKeyboard,
        timing: FakeTiming,
        list: snipdeck_core::ListId,
    }

    impl World {
        fn new() -> Self {
            let mut store = Store::open_in_memory().expect("store");
            let now = at("2026-10-17T09:00:00Z");
            let board = Board::new(Name::new("Work").expect("name"), now);
            store.insert_board(&board, Placement::Last).expect("board");
            let list = List::new(board.id, Name::new("Replies").expect("name"), now);
            store.insert_list(&list, Placement::Last).expect("list");
            Self {
                store,
                clipboard: FakeClipboard::default(),
                keyboard: FakeKeyboard::default(),
                timing: FakeTiming::default(),
                list: list.id,
            }
        }

        fn add(&mut self, kind: ItemKind, sensitive: bool, text: &str) -> ItemId {
            self.add_titled("t", kind, sensitive, text)
        }

        fn add_titled(
            &mut self,
            title: &str,
            kind: ItemKind,
            sensitive: bool,
            text: &str,
        ) -> ItemId {
            let now = at("2026-10-17T09:00:00Z");
            let mut item = Item::new(self.list, title.into(), kind, now);
            item.sensitive = sensitive;
            item.preview = Item::preview_of(text, sensitive);
            let content = Content::Inline(Inline::new(text.as_bytes().to_vec()).expect("inline"));
            let formats = Formats::new(vec![Format::Text(content)]).expect("formats");
            self.store
                .insert_item(&item, &formats, Placement::Last)
                .expect("item");
            item.id
        }

        fn request(item: ItemId, mode: UseMode, route: Route) -> UseRequest {
            UseRequest {
                item,
                mode,
                route,
                terminal: false,
                now: at("2026-10-17T10:30:00Z"),
                answers: BTreeMap::new(),
                clipboard_text: None,
                clipboard_history: Vec::new(),
                selection: None,
                tz: TimeZone::UTC,
                locale: Locale::for_tag("en"),
                formats: MomentFormats::default(),
                transform: None,
                uuids: None,
                erase: Erase::default(),
                retype: Retype::default(),
            }
        }

        /// A use whose sends after the first are let through `allowed` times, then refused, as
        /// when another window comes to the front part-way.
        fn run_watched(
            &mut self,
            request: &UseRequest,
            proceed: bool,
            allowed: usize,
        ) -> Result<Used, UseError> {
            let mut env = Env {
                clipboard: &mut self.clipboard,
                keyboard: &mut self.keyboard,
                timing: &mut self.timing,
            };
            let asked = std::cell::Cell::new(0);
            let in_front = || {
                asked.set(asked.get() + 1);
                asked.get() <= allowed
            };
            let watch = Watch {
                proceed: &|| proceed.into(),
                in_front: &in_front,
            };
            match begin_use_watched(&mut self.store, &mut env, request, watch)? {
                Started::Done(used) => Ok(used),
                Started::Waiting(mut pending) => loop {
                    let polled = pending.poll_watched(
                        &mut self.store,
                        env.clipboard,
                        env.keyboard,
                        env.timing,
                        &in_front,
                    );
                    if let Some(used) = polled {
                        return Ok(used);
                    }
                    env.timing.sleep(pipeline::POLL_INTERVAL);
                },
            }
        }

        fn run(&mut self, request: &UseRequest) -> Result<Used, UseError> {
            let mut env = Env {
                clipboard: &mut self.clipboard,
                keyboard: &mut self.keyboard,
                timing: &mut self.timing,
            };
            use_item(&mut self.store, &mut env, request)
        }
    }

    const PASTE: Route = Route::Paste {
        key: PasteKey::CtrlV,
    };

    fn inserted_of(text: &str) -> Option<Inserted> {
        inserted(
            &Payload::new(vec![Data::Text(text.to_owned())]).expect("text"),
            None,
        )
    }

    fn chars_of(text: &str) -> Option<usize> {
        inserted_of(text).map(|i| i.chars)
    }

    #[test]
    fn an_expansion_says_whether_it_runs_right_to_left() {
        assert_eq!(
            [";rc", "a \u{5e9}\u{5dc}"].map(|t| inserted_of(t).map(|i| i.right_to_left)),
            [Some(false), Some(true)]
        );
    }

    // audit 3 panel 3: an undo sends at most MAX_BACKSPACES; a longer expansion would be cut short and the code typed
    // into the middle of what is left, so it is not offered.
    #[test]
    fn an_expansion_longer_than_the_backspace_limit_cannot_be_taken_back() {
        let limit = snipdeck_platform::keys::MAX_BACKSPACES;
        assert_eq!(chars_of(&"a".repeat(limit)), Some(limit));
        assert_eq!(chars_of(&"a".repeat(limit + 1)), None);
    }

    // audit 3 panel 4: a Backspace erases what the app counts as one character, often a whole emoji or an accented
    // letter built from two code points. Counting code points would erase the user's own text before it, so an
    // expansion holding such a cluster is not offered for undo.
    #[test]
    fn an_expansion_with_a_multi_code_point_character_cannot_be_taken_back() {
        assert_eq!(chars_of("caf\u{e9} \u{1f600}\r\nok"), Some(9));
        for text in [
            "cafe\u{301}",
            "\u{1f44d}\u{1f3fd}",
            "\u{1f468}\u{200d}\u{1f469}",
            "\u{1f1e9}\u{1f1ea}",
            "\u{2764}\u{fe0f}",
        ] {
            assert_eq!(chars_of(text), None, "{text:?}");
        }
    }

    #[test]
    fn a_paste_goes_through_the_pipeline_and_counts_one_use() {
        let mut w = World::new();
        let id = w.add(ItemKind::Text, false, "hello");
        let request = World::request(id, UseMode::Paste, PASTE);
        let used = w.run(&request).expect("used");
        assert_eq!(used.outcome, UseOutcome::Pasted);
        assert_eq!(w.clipboard.written[0].data(), [Data::Text("hello".into())]);
        let item = w.store.item(id).expect("item");
        assert_eq!(item.use_count, 1);
        assert_eq!(item.last_used_at, Some(request.now));
    }

    /// Gives item `id` an HTML flavour next to its text; optionally marks it always-plain.
    fn add_html(w: &mut World, id: ItemId, always_plain: bool) {
        let existing = w.store.formats(id).expect("formats");
        let mut formats: Vec<Format> = existing.into_iter().cloned().collect();
        formats.push(Format::Html(snipdeck_core::Content::Inline(
            snipdeck_core::Inline::new(b"<b>hello</b>".to_vec()).expect("inline"),
        )));
        let mut item = w.store.item(id).expect("item");
        item.always_plain = always_plain;
        w.store
            .update_item(&item, Some(&Formats::new(formats).expect("formats")))
            .expect("set");
    }

    #[test]
    fn an_always_plain_item_pastes_text_only_but_a_copy_keeps_its_formats() {
        let mut w = World::new();
        let id = w.add(ItemKind::Text, false, "hello");
        add_html(&mut w, id, true);
        w.run(&World::request(id, UseMode::Paste, PASTE))
            .expect("used");
        assert_eq!(texts_written(&w), [[Data::Text("hello".into())]]);
        let copy = World::request(id, UseMode::Copy, Route::Copy(CopyReason::NoTarget));
        w.run(&copy).expect("used");
        assert_eq!(w.clipboard.written[1].data().len(), 2, "a copy stays rich");
    }

    #[test]
    fn an_explicit_plain_paste_drops_the_formats_of_an_ordinary_item() {
        let mut w = World::new();
        let id = w.add(ItemKind::Text, false, "hello");
        add_html(&mut w, id, false);
        w.run(&World::request(id, UseMode::Paste, PASTE))
            .expect("used");
        assert_eq!(w.clipboard.written[0].data().len(), 2);
        w.run(&World::request(id, UseMode::PastePlain, PASTE))
            .expect("used");
        assert_eq!(w.clipboard.written[1].data(), [Data::Text("hello".into())]);
    }

    #[test]
    fn a_copy_leaves_the_text_on_the_clipboard() {
        let mut w = World::new();
        let id = w.add(ItemKind::Text, false, "hello");
        let request = World::request(id, UseMode::Copy, Route::Copy(CopyReason::NoTarget));
        assert_eq!(w.run(&request).expect("used").outcome, UseOutcome::Copied);
        assert_eq!(w.clipboard.log, ["persistent:1"]);
        assert_eq!(
            w.keyboard.sent,
            Vec::<Vec<snipdeck_platform::keys::KeyEvent>>::new()
        );
    }

    /// A store whose usage update fails, to see that a use which happened is not reported as
    /// failed (PR 4 review 4).
    struct NoCount<'a>(&'a mut Store);

    impl ItemRepo for NoCount<'_> {
        fn sensitive_items(&self) -> snipdeck_store::Result<Vec<ItemId>> {
            self.0.sensitive_items()
        }
        fn items(&self, list: snipdeck_core::ListId) -> snipdeck_store::Result<Vec<Item>> {
            self.0.items(list)
        }
        fn all_items(&self) -> snipdeck_store::Result<Vec<Item>> {
            self.0.all_items()
        }
        fn custom_colours(
            &self,
            limit: usize,
        ) -> snipdeck_store::Result<Vec<snipdeck_core::Colour>> {
            self.0.custom_colours(limit)
        }
        fn change_counter(&self) -> u64 {
            self.0.change_counter()
        }
        fn usage_counter(&self) -> u64 {
            self.0.usage_counter()
        }
        fn item(&self, id: ItemId) -> snipdeck_store::Result<Item> {
            self.0.item(id)
        }
        fn formats(&self, id: ItemId) -> snipdeck_store::Result<Formats> {
            self.0.formats(id)
        }
        fn insert_item(
            &mut self,
            item: &Item,
            formats: &Formats,
            at: Placement<ItemId>,
        ) -> snipdeck_store::Result<()> {
            self.0.insert_item(item, formats, at)
        }
        fn update_item(
            &mut self,
            item: &Item,
            formats: Option<&Formats>,
        ) -> snipdeck_store::Result<()> {
            self.0.update_item(item, formats)
        }
        fn move_item(
            &mut self,
            id: ItemId,
            list: snipdeck_core::ListId,
            at: Placement<ItemId>,
        ) -> snipdeck_store::Result<()> {
            self.0.move_item(id, list, at)
        }
        fn seat(&self, id: ItemId) -> snipdeck_store::Result<snipdeck_store::Seat> {
            self.0.seat(id)
        }
        fn seat_item(
            &mut self,
            id: ItemId,
            seat: snipdeck_store::Seat,
        ) -> snipdeck_store::Result<()> {
            self.0.seat_item(id, seat)
        }
        fn record_use(&mut self, _id: ItemId, _at: Timestamp) -> snipdeck_store::Result<()> {
            Err(snipdeck_store::Error::Corrupt("disk full".to_owned()))
        }
        fn search(
            &self,
            query: &snipdeck_core::search::Query,
        ) -> snipdeck_store::Result<snipdeck_core::search::BodyMatches> {
            self.0.search(query)
        }
    }

    impl TriggerRepo for NoCount<'_> {
        fn triggers(&self) -> snipdeck_store::Result<Vec<(snipdeck_core::Trigger, ItemId)>> {
            self.0.triggers()
        }
        fn trigger_of(
            &self,
            item: ItemId,
        ) -> snipdeck_store::Result<Option<snipdeck_core::Trigger>> {
            self.0.trigger_of(item)
        }
        fn trigger_holder(
            &self,
            trigger: &snipdeck_core::Trigger,
        ) -> snipdeck_store::Result<Option<ItemId>> {
            self.0.trigger_holder(trigger)
        }
        fn set_trigger(
            &mut self,
            item: ItemId,
            trigger: Option<&snipdeck_core::Trigger>,
        ) -> snipdeck_store::Result<Vec<snipdeck_core::Trigger>> {
            self.0.set_trigger(item, trigger)
        }
    }

    impl BlobStore for NoCount<'_> {
        fn put(&mut self, bytes: Vec<u8>) -> snipdeck_store::Result<Content> {
            self.0.put(bytes)
        }
        fn read<'a>(
            &self,
            content: &'a Content,
        ) -> snipdeck_store::Result<std::borrow::Cow<'a, [u8]>> {
            self.0.read(content)
        }
    }

    #[test]
    fn a_paste_that_happened_is_a_success_even_when_the_count_cannot_be_saved() {
        let mut w = World::new();
        let id = w.add(ItemKind::Text, false, "hello");
        let request = World::request(id, UseMode::Paste, PASTE);
        let mut env = Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        };
        let used = use_item(&mut NoCount(&mut w.store), &mut env, &request)
            .expect("the paste happened: not an error");
        assert_eq!(used.outcome, UseOutcome::Pasted);
        assert!(
            used.count_failed
                .as_deref()
                .is_some_and(|m| m.contains("disk full")),
            "{:?}",
            used.count_failed
        );
        assert_eq!(w.store.item(id).expect("item").use_count, 0, "not counted");
        assert!(
            used.count_failed_line()
                .is_some_and(|l| l.starts_with("use not counted:") && l.contains("disk full"))
        );
        // A normal use reports nothing.
        let ok = w.run(&request).expect("used");
        assert_eq!(ok.count_failed, None);
        assert_eq!(ok.count_failed_line(), None);
    }

    #[test]
    fn a_failed_clipboard_is_an_error_and_does_not_count_a_use() {
        let mut w = World::new();
        let id = w.add(ItemKind::Text, false, "hello");
        w.clipboard.fail_write = true;
        let request = World::request(id, UseMode::Paste, PASTE);
        assert!(matches!(w.run(&request), Err(UseError::Platform(_))));
        assert_eq!(w.store.item(id).expect("item").use_count, 0);
    }

    #[test]
    fn sensitive_items_are_written_private() {
        let mut w = World::new();
        let id = w.add(ItemKind::Text, true, "hunter2");
        let request = World::request(id, UseMode::Copy, Route::Copy(CopyReason::NoTarget));
        w.run(&request).expect("used");
        assert!(w.clipboard.written[0].is_private());
    }

    #[test]
    fn a_template_is_rendered_with_the_answers() {
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "Hi {field:Name}, on {date}.");
        let mut request = World::request(id, UseMode::Paste, PASTE);
        request.answers.insert("Name".into(), "Sam".into());
        w.run(&request).expect("used");
        let Data::Text(text) = &w.clipboard.written[0].data()[0] else {
            panic!("text expected")
        };
        assert!(text.starts_with("Hi Sam, on "), "{text}");
        assert!(!text.contains('{'), "{text}");
    }

    /// The Settings > Typing formats reach the paste: a bare placeholder (with an offset too)
    /// follows them, an explicit format wins, and Windows regional leaves the locale in charge.
    #[test]
    fn the_date_format_setting_writes_a_bare_placeholder_and_an_explicit_format_wins() {
        let mut w = World::new();
        let id = w.add(
            ItemKind::Template,
            false,
            "{date}|{time}|{datetime}|{date+1d}|{date:%Y}|{time-90min}",
        );
        let text_of_paste = |w: &World| {
            let Data::Text(text) = &w.clipboard.written.last().expect("written").data()[0] else {
                panic!("text expected")
            };
            text.clone()
        };
        // The fixed clock of `World::request`: 2026-10-17 10:30 UTC, English locale.
        let regional = World::request(id, UseMode::Paste, PASTE);
        w.run(&regional).expect("used");
        assert_eq!(
            text_of_paste(&w),
            "10/17/2026|10:30 AM|10/17/2026 10:30 AM|10/18/2026|2026|9:00 AM"
        );
        let mut chosen = World::request(id, UseMode::Paste, PASTE);
        chosen.formats = MomentFormats::new(Some("%d/%m/%Y"), Some("%H:%M"), Some("%-d %B %Y"));
        w.run(&chosen).expect("used");
        assert_eq!(
            text_of_paste(&w),
            "17/10/2026|10:30|17 October 2026|18/10/2026|2026|09:00"
        );
    }

    #[test]
    fn the_formats_come_from_the_settings() {
        use crate::moment_format::{MomentChoice, MomentFormat, MomentKind};
        let settings = crate::settings::Settings {
            date_format: MomentFormat::default().choose(
                MomentKind::Date,
                MomentChoice::Long,
                Lang::En,
            ),
            time_format: MomentFormat::default().choose(
                MomentKind::Time,
                MomentChoice::Iso,
                Lang::En,
            ),
            ..crate::settings::Settings::default()
        };
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "{date}|{time}|{datetime}");
        let mut request = World::request(id, UseMode::Paste, PASTE);
        request.formats = template_formats(&settings);
        w.run(&request).expect("used");
        let Data::Text(text) = &w.clipboard.written[0].data()[0] else {
            panic!("text expected")
        };
        // `{datetime}` was left on Windows regional.
        assert_eq!(text, "17 October 2026|10:30|10/17/2026 10:30 AM");
    }

    fn texts_written(w: &World) -> Vec<Vec<Data>> {
        w.clipboard
            .written
            .iter()
            .map(|p| p.data().to_vec())
            .collect()
    }

    #[test]
    fn paste_as_upper_is_plain_with_caret_at_end() {
        // A template with a caret and an HTML twin: the transform keeps the text only and
        // leaves the caret where the paste ends.
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "Hi {cursor} straße");
        let mut request = World::request(id, UseMode::Paste, PASTE);
        request.transform = Some(Transform::Upper);
        let used = w.run(&request).expect("used");
        assert_eq!(texts_written(&w), [[Data::Text("HI  STRASSE".into())]]);
        assert_eq!(used.cursor_from_end, None);
        assert!(
            w.keyboard.sent.iter().flatten().all(|e| e.key != Key::Left),
            "no caret moves"
        );

        // Rich formats are left behind.
        let mut w = World::new();
        let id = w.add(ItemKind::Text, false, "plain words");
        let existing = w.store.formats(id).expect("formats");
        let mut formats: Vec<Format> = existing.into_iter().cloned().collect();
        let html = snipdeck_core::Content::Inline(
            snipdeck_core::Inline::new(b"<b>plain words</b>".to_vec()).expect("inline"),
        );
        formats.push(Format::Html(html));
        let item = w.store.item(id).expect("item");
        w.store
            .update_item(&item, Some(&Formats::new(formats).expect("formats")))
            .expect("set");
        let mut request = World::request(id, UseMode::Paste, PASTE);
        w.run(&request).expect("used");
        assert_eq!(
            w.clipboard.written[0].data().len(),
            2,
            "html goes along untransformed"
        );
        request.transform = Some(Transform::Title);
        w.run(&request).expect("used");
        assert_eq!(
            w.clipboard.written[1].data(),
            [Data::Text("Plain Words".into())]
        );
    }

    #[test]
    fn paste_as_on_a_sensitive_item_still_goes_out_private() {
        let mut w = World::new();
        let id = w.add(ItemKind::Text, true, "hunter2");
        let mut request = World::request(id, UseMode::Copy, Route::Copy(CopyReason::NoTarget));
        request.transform = Some(Transform::Upper);
        w.run(&request).expect("used");
        assert!(w.clipboard.written[0].is_private());
        assert_eq!(
            w.clipboard.written[0].data(),
            [Data::Text("HUNTER2".into())]
        );
    }

    #[test]
    fn a_paste_as_on_a_picture_is_refused_not_pasted() {
        let mut w = World::new();
        let id = w.add(ItemKind::Text, false, "x");
        let formats = vec![Format::Png(snipdeck_core::Content::Inline(
            snipdeck_core::Inline::new(vec![1, 2, 3]).expect("inline"),
        ))];
        let item = w.store.item(id).expect("item");
        w.store
            .update_item(&item, Some(&Formats::new(formats).expect("formats")))
            .expect("set");
        let mut request = World::request(id, UseMode::Paste, PASTE);
        request.transform = Some(Transform::Upper);
        assert!(matches!(w.run(&request), Err(UseError::NotText)));
        assert_eq!(w.clipboard.written.len(), 0);
    }

    #[test]
    fn uuids_in_a_template_come_from_the_request_and_differ_per_occurrence() {
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "{uuid}|{uuid}");
        let mut request = World::request(id, UseMode::Copy, Route::Copy(CopyReason::NoTarget));
        request.uuids = Some(vec![[0x11; 16], [0x22; 16]]);
        w.run(&request).expect("used");
        assert_eq!(
            w.clipboard.written[0].data(),
            [Data::Text(
                "11111111-1111-4111-9111-111111111111|22222222-2222-4222-a222-222222222222".into()
            )]
        );
        // Without bytes from the caller the system draws them: two distinct v4 ids.
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "{uuid}|{uuid}");
        w.run(&World::request(
            id,
            UseMode::Copy,
            Route::Copy(CopyReason::NoTarget),
        ))
        .expect("used");
        let Data::Text(text) = &w.clipboard.written[0].data()[0] else {
            panic!("text")
        };
        let (a, b) = text.split_once('|').expect("two");
        assert_ne!(a, b);
        assert_eq!(a.len(), 36);
        assert_eq!(a.as_bytes()[14], b'4');
    }

    #[test]
    fn a_template_with_a_cursor_pastes_then_moves_the_caret_back() {
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "Hi {cursor} there");
        w.run(&World::request(id, UseMode::Paste, PASTE))
            .expect("used");
        let lefts: Vec<_> = w
            .keyboard
            .sent
            .last()
            .expect("sent")
            .iter()
            .map(|e| (e.key, e.down))
            .collect();
        let expected: Vec<_> = (0..6)
            .flat_map(|_| [(Key::Left, true), (Key::Left, false)])
            .collect();
        assert_eq!(lefts, expected, "six Left pairs for ' there'");

        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "Hi {cursor} there");
        let copy = World::request(id, UseMode::Copy, Route::Copy(CopyReason::NoTarget));
        w.run(&copy).expect("used");
        assert!(w.keyboard.sent.is_empty(), "a copy sends no keys");
    }

    #[test]
    fn a_dropped_final_line_break_moves_the_caret_one_less() {
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "echo {cursor}\"\r\n");
        let mut request = World::request(id, UseMode::Paste, PASTE);
        request.terminal = true;
        w.run(&request).expect("used");
        let lefts = w
            .keyboard
            .sent
            .iter()
            .flatten()
            .filter(|e| e.key == Key::Left && e.down)
            .count();
        assert_eq!(lefts, 1, "past the quote only");
    }

    #[test]
    fn a_dropped_final_line_break_after_a_key_moves_the_caret_one_less() {
        let mut w = World::new();
        let text = "cd x{key:tab}echo \"{cursor}\"\n";
        let id = w.add(ItemKind::Template, false, text);
        let mut request = World::request(id, UseMode::Paste, PASTE);
        request.terminal = true;
        w.run(&request).expect("used");
        let lefts = w
            .keyboard
            .sent
            .iter()
            .flatten()
            .filter(|e| e.key == Key::Left && e.down)
            .count();
        assert_eq!(lefts, 1, "past the quote only");
    }

    /// The Backspace, Tab and Enter presses of every batch the keyboard was sent, in order.
    fn edit_keys(w: &World) -> Vec<Key> {
        w.keyboard
            .sent
            .iter()
            .flatten()
            .filter(|e| e.down && matches!(e.key, Key::Backspace | Key::Tab | Key::Enter))
            .map(|e| e.key)
            .collect()
    }

    /// How many times the paste key (the V of Ctrl+V) went down.
    fn paste_keys(w: &World) -> usize {
        w.keyboard
            .sent
            .iter()
            .flatten()
            .filter(|e| e.down && e.key == Key::V)
            .count()
    }

    fn written_text(w: &World) -> Vec<String> {
        w.clipboard
            .written
            .iter()
            .filter_map(|p| match p.data().first() {
                Some(Data::Text(t)) => Some(t.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn key_stops_paste_the_text_in_pieces_with_the_keys_between() {
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "Ann{key:tab}Lee{key:enter}Done");
        let mut request = World::request(id, UseMode::Paste, PASTE);
        request.erase = Erase::from(2);
        let used = w.run(&request).expect("used");
        assert_eq!(used.outcome, UseOutcome::Pasted);
        assert_eq!(written_text(&w), ["Ann", "Lee", "Done"]);
        // The typed trigger is erased once, before the first piece.
        assert_eq!(
            edit_keys(&w),
            [Key::Backspace, Key::Backspace, Key::Tab, Key::Enter]
        );
    }

    // Audit A2-14: every send after the first asks whether the same window is still in front.
    #[test]
    fn another_window_in_front_after_the_first_piece_gets_no_key_and_no_text() {
        let mut w = World::new();
        let id = w.add(
            ItemKind::Template,
            false,
            "Ann{key:tab}Secret{key:enter}Done",
        );
        let request = World::request(id, UseMode::Paste, PASTE);
        let used = w.run_watched(&request, true, 0).expect("used");
        assert_eq!(
            used.outcome,
            UseOutcome::CopiedInstead(PasteFailure::TargetUnavailable)
        );
        // The first piece was pasted; the rest is left on the clipboard, whole and without keys.
        assert_eq!(written_text(&w), ["Ann", "SecretDone"]);
        assert_eq!(edit_keys(&w).len(), 0);
        assert_eq!(paste_keys(&w), 1);
    }

    #[test]
    fn another_window_in_front_before_a_later_key_stops_there() {
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "Ann{key:tab}Lee{key:enter}Done");
        let request = World::request(id, UseMode::Paste, PASTE);
        // Tab and "Lee" go out; the window changes before Enter (three looks: before the
        // Tab, before "Lee" is written and before its paste key).
        let used = w.run_watched(&request, true, 3).expect("used");
        assert_eq!(
            used.outcome,
            UseOutcome::CopiedInstead(PasteFailure::TargetUnavailable)
        );
        assert_eq!(written_text(&w), ["Ann", "Lee", "Done"]);
        assert_eq!(edit_keys(&w), [Key::Tab]);
        assert_eq!(paste_keys(&w), 2);
    }

    #[test]
    fn a_last_key_that_cannot_go_out_leaves_the_clipboard_alone() {
        // The window in front changed before the key, or Windows refused it.
        for refused in [false, true] {
            let mut w = World::new();
            let id = w.add(ItemKind::Template, false, "On my way{key:enter}");
            let request = World::request(id, UseMode::Paste, PASTE);
            // One batch goes out: the paste.
            w.keyboard.sends_left = refused.then_some(1);
            let looks = if refused { usize::MAX } else { 0 };
            let used = w.run_watched(&request, true, looks).expect("used");
            assert_eq!(used.outcome, UseOutcome::Pasted, "all its text went in");
            assert_eq!(edit_keys(&w).len(), 0);
            assert_eq!(paste_keys(&w), 1);
            assert_eq!(written_text(&w), ["On my way"], "no empty text after it");
        }
    }

    #[test]
    fn a_template_of_keys_alone_that_cannot_start_writes_nothing() {
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "{key:enter}");
        let request = World::request(id, UseMode::Paste, PASTE);
        let mut env = Env {
            clipboard: &mut w.clipboard,
            keyboard: &mut w.keyboard,
            timing: &mut w.timing,
        };
        let watch = Watch {
            proceed: &|| Go::CopyInstead,
            in_front: &|| false,
        };
        let begun = begin_use_watched(&mut w.store, &mut env, &request, watch);
        assert!(matches!(
            begun.err(),
            Some(UseError::Platform(pipeline::Error::Superseded))
        ));
        assert_eq!(w.clipboard.written.len(), 0);
        assert_eq!(w.keyboard.sent.len(), 0);
    }

    #[test]
    fn the_rest_of_a_sensitive_template_is_copied_as_private() {
        let mut w = World::new();
        let id = w.add(ItemKind::Template, true, "Ann{key:tab}Secret");
        let request = World::request(id, UseMode::Paste, PASTE);
        w.run_watched(&request, true, 0).expect("used");
        let rest = w.clipboard.written.last().expect("the rest");
        assert_eq!(rest.data().first(), Some(&Data::Text("Secret".to_owned())));
        assert!(rest.is_private());
    }

    #[test]
    fn a_template_that_starts_with_a_key_asks_before_that_key() {
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "{key:tab}Lee");
        let mut request = World::request(id, UseMode::Paste, PASTE);
        request.erase = Erase::from(1);
        let err = w.run_watched(&request, false, usize::MAX).expect_err("off");
        assert!(matches!(
            err,
            UseError::Platform(pipeline::Error::Superseded)
        ));
        assert_eq!(w.keyboard.sent.len(), 0);
        assert_eq!(w.clipboard.written.len(), 0);
    }

    #[test]
    fn the_caret_keys_of_a_cursor_stay_out_of_another_window() {
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "Hi {cursor} there");
        let request = World::request(id, UseMode::Paste, PASTE);
        let used = w.run_watched(&request, true, 0).expect("used");
        assert_eq!(used.outcome, UseOutcome::Pasted);
        assert!(w.keyboard.sent.iter().flatten().all(|e| e.key != Key::Left));
    }

    #[test]
    fn a_template_whose_window_stays_in_front_goes_out_whole() {
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "Ann{key:tab}Lee{key:enter}Done");
        let request = World::request(id, UseMode::Paste, PASTE);
        let used = w.run_watched(&request, true, usize::MAX).expect("used");
        assert_eq!(used.outcome, UseOutcome::Pasted);
        assert_eq!(written_text(&w), ["Ann", "Lee", "Done"]);
        assert_eq!(edit_keys(&w), [Key::Tab, Key::Enter]);
    }

    #[test]
    fn a_template_that_starts_with_a_key_erases_the_trigger_before_it() {
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "{key:tab}Lee");
        let mut request = World::request(id, UseMode::Paste, PASTE);
        request.erase = Erase::from(1);
        w.run(&request).expect("used");
        assert_eq!(written_text(&w), ["Lee"]);
        assert_eq!(edit_keys(&w), [Key::Backspace, Key::Tab]);
    }

    /// The first press of `key` in `sent`, and whether every held modifier was let go before it.
    fn bare(sent: &[Vec<KeyEvent>], key: Key, held: &[Modifier]) -> bool {
        let batch = sent
            .iter()
            .find(|b| b.iter().any(|e| e.key == key))
            .expect("the key was sent");
        let at = batch.iter().position(|e| e.key == key).expect("position");
        held.iter().all(|&m| {
            batch[..at].contains(&KeyEvent {
                key: Key::Modifier(m),
                down: false,
            })
        })
    }

    #[test]
    fn held_ctrl_and_shift_are_let_go_before_the_keys_of_a_template() {
        let mut w = World::new();
        w.keyboard.held = Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::default()
        };
        let both = [Modifier::Ctrl, Modifier::Shift];
        let id = w.add(ItemKind::Template, false, "Hi {cursor} there");
        w.run(&World::request(id, UseMode::Paste, PASTE))
            .expect("used");
        assert!(bare(&w.keyboard.sent, Key::Left, &both), "caret keys");

        w.keyboard.sent.clear();
        let id = w.add(ItemKind::Template, false, "{key:tab}Lee{key:enter}Done");
        let mut request = World::request(id, UseMode::Paste, PASTE);
        request.erase = Erase::from(2);
        w.run(&request).expect("used");
        assert!(bare(&w.keyboard.sent, Key::Backspace, &both), "erase");
        assert!(bare(&w.keyboard.sent, Key::Enter, &both), "enter");
    }

    #[test]
    fn a_held_alt_is_waited_for_before_the_window_in_front_is_asked() {
        // Alt+Tab under way as the Tab stop is due: the wait comes first, then the question.
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "{key:tab}Lee");
        let alt = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        w.keyboard.held_script = vec![alt, alt, alt];
        let err = w
            .run_watched(
                &World::request(id, UseMode::Paste, PASTE),
                false,
                usize::MAX,
            )
            .expect_err("off");
        assert!(matches!(
            err,
            UseError::Platform(pipeline::Error::Superseded)
        ));
        assert_eq!(w.keyboard.held_script.len(), 0, "waited first");
        // Only the key that keeps a lone Alt from opening the menu bar: nothing of the template.
        assert_eq!(
            w.keyboard.sent,
            vec![snipdeck_platform::keys::mask_tap().to_vec()]
        );
    }

    #[test]
    fn a_copy_keeps_the_text_whole_and_presses_no_key() {
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "Ann{key:tab}Lee");
        let copy = World::request(id, UseMode::Copy, Route::Copy(CopyReason::NoTarget));
        w.run(&copy).expect("used");
        assert_eq!(written_text(&w), ["AnnLee"]);
        assert_eq!(edit_keys(&w).len(), 0);
        // A copy route with a paste mode is the same: there is nowhere to press a key.
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "Ann{key:tab}Lee");
        let routed = World::request(id, UseMode::Paste, Route::Copy(CopyReason::NoTarget));
        w.run(&routed).expect("used");
        assert_eq!(written_text(&w), ["AnnLee"]);
        assert_eq!(edit_keys(&w).len(), 0);
    }

    #[test]
    fn a_failed_key_press_leaves_the_text_copied_for_the_user() {
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "Ann{key:tab}Lee");
        w.keyboard.fail = true;
        let used = w
            .run(&World::request(id, UseMode::Paste, PASTE))
            .expect("used");
        assert!(
            matches!(used.outcome, UseOutcome::CopiedInstead(_)),
            "{:?}",
            used.outcome
        );
        assert_eq!(edit_keys(&w).len(), 0);
    }

    #[test]
    fn a_first_key_that_went_down_counts_as_sent_although_its_release_did_not_go_out() {
        for accepted in [1, 0] {
            let mut w = World::new();
            let id = w.add(ItemKind::Template, false, "{key:tab}");
            w.keyboard.accept_only = Some(accepted);
            let used = w.run(&World::request(id, UseMode::Paste, PASTE));
            if accepted == 1 {
                assert_eq!(used.expect("used").outcome, UseOutcome::Pasted);
            } else {
                // Nothing went out and there is no text to copy: the use failed.
                assert!(matches!(
                    used,
                    Err(UseError::Platform(pipeline::Error::PartialInput { .. }))
                ));
                assert_eq!(w.clipboard.written.len(), 0);
            }
        }
    }

    #[test]
    fn nested_snippets_resolve_by_title_or_trigger_and_refuse_what_is_unsafe() {
        let mut w = World::new();
        w.add_titled("Sig", ItemKind::Text, false, "Best {regards}");
        w.add_titled("Wrapper", ItemKind::Template, false, "Hi,\n{snippet:sig}");
        let wrapper = w.store.all_items().expect("items")[1].id;
        let used = w
            .run(&World::request(wrapper, UseMode::Paste, PASTE))
            .expect("used");
        assert_eq!(used.outcome, UseOutcome::Pasted);
        // The plain text is taken literally: its braces are not placeholders.
        assert_eq!(written_text(&w), ["Hi,\nBest {regards}"]);

        // A Sensitive item is not a snippet.
        let mut w = World::new();
        w.add_titled("Secret", ItemKind::Text, true, "hunter2");
        let id = w.add_titled("Uses", ItemKind::Template, false, "{snippet:secret}");
        assert!(matches!(
            w.run(&World::request(id, UseMode::Paste, PASTE)),
            Err(UseError::Template(_))
        ));
        assert_eq!(w.clipboard.written.len(), 0);

        // Two items with one title are ambiguous, not silently the first.
        let mut w = World::new();
        w.add_titled("Dup", ItemKind::Text, false, "one");
        w.add_titled("dup ", ItemKind::Text, false, "two");
        let id = w.add_titled("Uses", ItemKind::Template, false, "{snippet:DUP}");
        assert!(matches!(
            w.run(&World::request(id, UseMode::Paste, PASTE)),
            Err(UseError::Template(_))
        ));

        // A snippet that contains itself is a cycle, not a hang.
        let mut w = World::new();
        let id = w.add_titled("Loop", ItemKind::Template, false, "a{snippet:loop}");
        assert!(matches!(
            w.run(&World::request(id, UseMode::Paste, PASTE)),
            Err(UseError::Template(_))
        ));
    }

    #[test]
    fn clipboard_history_positions_and_the_selection_reach_the_render() {
        let mut w = World::new();
        let id = w.add(
            ItemKind::Template,
            false,
            "{clipboard}|{clipboard:2}|{clipboard:3}|{selection}",
        );
        let mut request = World::request(id, UseMode::Paste, PASTE);
        request.clipboard_text = Some("now".into());
        request.clipboard_history = vec!["before".into(), "older".into()];
        request.selection = Some("picked".into());
        w.run(&request).expect("used");
        assert_eq!(written_text(&w), ["now|before|older|picked"]);
    }

    #[test]
    fn a_template_without_its_answers_asks_for_them_and_changes_nothing() {
        let mut w = World::new();
        let id = w.add(ItemKind::Template, false, "Hi {field:Name}");
        let request = World::request(id, UseMode::Paste, PASTE);
        let Err(UseError::NeedsAnswers(prompts)) = w.run(&request) else {
            panic!("expected NeedsAnswers")
        };
        assert_eq!(prompts.len(), 1);
        assert_eq!(prompts[0].name, "Name");
        assert_eq!(w.clipboard.log, Vec::<String>::new());
        assert_eq!(w.store.item(id).expect("item").use_count, 0);
        // The form gets the template's text and a name for its header.
        let (title, text) = template_source(&w.store, id)
            .expect("source")
            .expect("a template");
        assert_eq!(title, "t");
        assert_eq!(text, "Hi {field:Name}");
        // An untitled one is named by its text, without the placeholder syntax.
        let mut item = w.store.item(id).expect("item");
        item.title.clear();
        w.store.update_item(&item, None).expect("update");
        let (title, _) = template_source(&w.store, id)
            .expect("source")
            .expect("a template");
        assert_eq!(title, "Hi …");
    }

    #[test]
    fn every_prompt_kind_opens_the_form_until_it_is_answered() {
        for text in [
            "Hi{optional:PS}, P.S.{/optional}",
            "Due {pickdate:Due}",
            "Size {choice:Size|S|M}",
            "Hi {field:Name|there}",
            "{multiline:Body|Dear all}",
        ] {
            let mut w = World::new();
            let id = w.add(ItemKind::Template, false, text);
            let mut request = World::request(id, UseMode::Copy, Route::Copy(CopyReason::NoTarget));
            assert!(
                matches!(w.run(&request), Err(UseError::NeedsAnswers(_))),
                "{text} asks first"
            );
            let prompts = Template::parse(text).expect("parses").prompts();
            request.answers = prompts
                .iter()
                .map(|p| (p.name.clone(), String::new()))
                .collect();
            w.run(&request).expect("answered, it renders");
        }
    }

    #[test]
    fn plain_items_have_no_template_source() {
        let mut w = World::new();
        let id = w.add(ItemKind::Text, false, "{not a placeholder}");
        assert_eq!(template_source(&w.store, id).expect("source"), None);
    }
}
