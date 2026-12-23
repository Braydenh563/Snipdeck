//! Quick capture: save the text on the clipboard as a new item in the default list.
//!
//! Slint-free. The controller reads the clipboard and calls [`capture_text`]; the item and its
//! content are written in one store transaction ([`Library::atomically`]), so a content blob is
//! never left without its item.

use snipdeck_core::{
    FileEntry, Format, Formats, Item, ItemId, ItemKind, ListId, Placement, Timestamp,
};
use snipdeck_store::{BlobStore, BoardRepo, ItemRepo, ListRepo};

use crate::drop_read::ReadFile;
use crate::{controller::Library, paste_create::kind_of_text};

/// The largest text a capture saves (SPEC 5.4: over 5 MB is rejected with a toast).
pub const MAX_TEXT_BYTES: usize = 5 * 1024 * 1024;

/// The English title of an item made from a picture that has no file name; the window layer
/// hands the controller the translated one.
pub const PASTED_IMAGE_TITLE: &str = "Pasted image";

/// The list a capture goes into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    /// The list.
    pub id: ListId,
    /// Its name, for the toast.
    pub name: String,
}

/// What a capture did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Captured {
    /// The text is a new item at the top of the list.
    Saved {
        /// The new item.
        item: ItemId,
        /// The list it went into.
        list: String,
    },
    /// There was no text, or only whitespace: nothing was saved.
    Empty,
    /// The text is over [`MAX_TEXT_BYTES`]: nothing was saved.
    TooLarge,
}

/// The default list: `current` (the list the Panel shows) when it still exists, otherwise the
/// first list of the first board that has one. `None` when the library has no list at all.
///
/// # Errors
///
/// Any store error.
pub fn default_list<L: BoardRepo + ListRepo>(
    library: &L,
    current: Option<ListId>,
) -> snipdeck_store::Result<Option<Destination>> {
    let destination = |l: snipdeck_core::List| Destination {
        id: l.id,
        name: l.name.as_str().to_owned(),
    };
    if let Some(list) = current.and_then(|id| library.list(id).ok()) {
        return Ok(Some(destination(list)));
    }
    for board in library.boards()? {
        if let Some(list) = library.lists(board.id)?.into_iter().next() {
            return Ok(Some(destination(list)));
        }
    }
    Ok(None)
}

/// The list a capture made outside Snipdeck goes into (the capture hotkey, Explorer's menu): the
/// list the Panel last showed (`current`), whatever the Panel shows now (a tool tab, its handle,
/// nothing). A palette holds colours, so when that list is one the save goes to the first
/// ordinary list of the same board, else the first ordinary list of the first board that has
/// one; only a library of nothing but palettes saves into one ([`default_list`]).
///
/// # Errors
///
/// Any store error.
pub fn outside_list<L: BoardRepo + ListRepo>(
    library: &L,
    current: Option<ListId>,
) -> snipdeck_store::Result<Option<Destination>> {
    let ordinary = |l: &snipdeck_core::List| l.view != snipdeck_core::ListView::Palette;
    let destination = |l: snipdeck_core::List| Destination {
        id: l.id,
        name: l.name.as_str().to_owned(),
    };
    let shown = current.and_then(|id| library.list(id).ok());
    let mut boards: Vec<snipdeck_core::BoardId> = Vec::new();
    if let Some(list) = shown {
        if ordinary(&list) {
            return Ok(Some(destination(list)));
        }
        boards.push(list.board_id);
    }
    boards.extend(library.boards()?.into_iter().map(|b| b.id));
    for board in boards {
        if let Some(list) = library.lists(board)?.into_iter().find(ordinary) {
            return Ok(Some(destination(list)));
        }
    }
    default_list(library, current)
}

/// The list a save from the Main window goes into (SPEC 5.4): the list the window has open, else
/// the first list of the board it shows, else a new list called `new_name` on that board (the
/// `bool` is true then, so Undo can take the list away too). Never a list of another board. Without
/// a board (all boards shown) it is [`default_list`].
///
/// # Errors
///
/// Any store error.
pub fn board_list<L: BoardRepo + ListRepo>(
    library: &mut L,
    open: Option<ListId>,
    board: Option<snipdeck_core::BoardId>,
    new_name: &str,
    now: Timestamp,
) -> snipdeck_store::Result<Option<(Destination, bool)>> {
    let destination = |l: &snipdeck_core::List| Destination {
        id: l.id,
        name: l.name.as_str().to_owned(),
    };
    if let Some(list) = open.and_then(|id| library.list(id).ok()) {
        return Ok(Some((destination(&list), false)));
    }
    let Some(board) = board else {
        return Ok(default_list(library, None)?.map(|d| (d, false)));
    };
    if let Some(list) = library.lists(board)?.first() {
        return Ok(Some((destination(list), false)));
    }
    let list = snipdeck_core::List::new(board, snipdeck_core::Name::new(new_name)?, now);
    library.insert_list(&list, Placement::Last)?;
    Ok(Some((destination(&list), true)))
}

/// Saves `text` as a new item at the top of `list`. A single `http(s)` address becomes a link,
/// anything else is text.
///
/// # Errors
///
/// Any store error; nothing is saved then.
pub fn capture_text<L: Library>(
    library: &mut L,
    list: &Destination,
    text: Option<&str>,
    now: Timestamp,
) -> snipdeck_store::Result<Captured> {
    let kind = text.map_or(ItemKind::Text, kind_of_text);
    capture_as(library, list, text, "", kind, false, Placement::First, now)
}

/// Saves `text` as a new item of `kind` in `list`, at `at`, named `title` (empty: from its first line).
/// Blank text saves nothing.
///
/// # Errors
///
/// Any store error; nothing is saved then.
#[allow(
    clippy::too_many_arguments,
    reason = "one save with its list, text, name, kind, sealing, place and clock"
)]
pub fn capture_as<L: Library>(
    library: &mut L,
    list: &Destination,
    text: Option<&str>,
    title: &str,
    kind: ItemKind,
    sensitive: bool,
    at: Placement<ItemId>,
    now: Timestamp,
) -> snipdeck_store::Result<Captured> {
    capture_with(
        library,
        list,
        text,
        (None, None),
        Shape {
            sensitive,
            ..Shape::plain(kind).titled(title)
        },
        at,
        now,
    )
}

/// Saves `text` at the top of `list` with its HTML and RTF flavours (a Recent entry's), as
/// [`capture_text`] does for the text itself.
///
/// # Errors
///
/// Any store error; nothing is saved then.
pub fn capture_rich_text<L: Library>(
    library: &mut L,
    list: &Destination,
    text: &str,
    html: Option<&str>,
    rtf: Option<&[u8]>,
    now: Timestamp,
) -> snipdeck_store::Result<Captured> {
    capture_with(
        library,
        list,
        Some(text),
        (html, rtf),
        Shape::plain(kind_of_text(text)),
        Placement::First,
        now,
    )
}

/// Saves `text` as a new Sensitive item at the top of `list`: sealed with the library key, no
/// preview, no HTML or RTF.
///
/// # Errors
///
/// Any store error; nothing is saved then.
pub fn capture_sensitive_text<L: Library>(
    library: &mut L,
    list: &Destination,
    text: &str,
    now: Timestamp,
) -> snipdeck_store::Result<Captured> {
    let shape = Shape {
        kind: kind_of_text(text),
        sensitive: true,
        title: "",
    };
    capture_with(
        library,
        list,
        Some(text),
        (None, None),
        shape,
        Placement::First,
        now,
    )
}

/// What a captured item is: its kind, and whether it is Sensitive.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shape<'a> {
    pub(crate) kind: ItemKind,
    pub(crate) sensitive: bool,
    /// The item's title; empty to name it from its first line.
    pub(crate) title: &'a str,
}

impl<'a> Shape<'a> {
    /// A plain (not Sensitive), untitled item of `kind`.
    pub(crate) const fn plain(kind: ItemKind) -> Self {
        Self {
            kind,
            sensitive: false,
            title: "",
        }
    }

    /// The same shape with `title`.
    pub(crate) const fn titled(self, title: &'a str) -> Self {
        Self { title, ..self }
    }
}

pub(crate) fn capture_with<L: Library>(
    library: &mut L,
    list: &Destination,
    text: Option<&str>,
    (html, rtf): (Option<&str>, Option<&[u8]>),
    shape: Shape<'_>,
    at: Placement<ItemId>,
    now: Timestamp,
) -> snipdeck_store::Result<Captured> {
    let Some(text) = text.filter(|t| !t.trim().is_empty()) else {
        return Ok(Captured::Empty);
    };
    if text.len() > MAX_TEXT_BYTES {
        return Ok(Captured::TooLarge);
    }
    let mut item = Item::new(list.id, shape.title.to_owned(), shape.kind, now);
    item.sensitive = shape.sensitive;
    item.preview = Item::preview_of(text, shape.sensitive);
    let id = item.id;
    library.atomically(|batch| {
        let content = batch.put(text.as_bytes().to_vec())?;
        let mut all = vec![Format::Text(content)];
        if let Some(html) = html {
            all.push(Format::Html(batch.put(html.as_bytes().to_vec())?));
        }
        if let Some(rtf) = rtf {
            all.push(Format::Rtf(batch.put(rtf.to_vec())?));
        }
        batch.insert_item(&item, &Formats::new(all)?, at)
    })?;
    Ok(Captured::Saved {
        item: id,
        list: list.name.clone(),
    })
}

/// Saves a picture (PNG bytes) as a new Image item at the top of `list`.
///
/// # Errors
///
/// Any store error; nothing is saved then.
pub fn capture_image<L: Library>(
    library: &mut L,
    list: &Destination,
    png: Vec<u8>,
    title: &str,
    now: Timestamp,
) -> snipdeck_store::Result<Captured> {
    let item = Item::new(list.id, title.to_owned(), ItemKind::Image, now);
    let id = item.id;
    library.atomically(|batch| {
        let formats = Formats::new(vec![Format::Png(batch.put(png)?)])?;
        batch.insert_item(&item, &formats, Placement::First)
    })?;
    Ok(Captured::Saved {
        item: id,
        list: list.name.clone(),
    })
}

/// Saves files (name and bytes, already read) as new items at the top of `list`, the first on
/// top: a picture ([`crate::picture`]) becomes an Image item holding its PNG, anything else (a
/// picture that does not decode too) a File item named like the file. Returns
/// the new items, top first; none for no files.
///
/// Nothing is decoded here: whoever read the files did that ([`ReadFile::converted`]).
///
/// # Errors
///
/// Any store error; nothing is saved then.
pub fn capture_files<L: Library>(
    library: &mut L,
    list: &Destination,
    files: Vec<ReadFile>,
    now: Timestamp,
) -> snipdeck_store::Result<Vec<ItemId>> {
    let mut made = Vec::new();
    library.atomically(|batch| {
        // Last first, so the first file ends up on top.
        for ReadFile { name, bytes, kind } in files.into_iter().rev() {
            let item = Item::new(list.id, name.clone(), kind, now);
            let content = batch.put(bytes)?;
            let format = if kind == ItemKind::Image {
                Format::Png(content)
            } else {
                Format::Files(vec![FileEntry::new(&name, content)?])
            };
            batch.insert_item(&item, &Formats::new(vec![format])?, Placement::First)?;
            made.insert(0, item.id);
        }
        Ok(())
    })?;
    Ok(made)
}

/// The kind the quick-add box preselects for `text`: a lone web address is a link, text with a
/// placeholder such as `{date}` or `{field:Name}` that parses is a template, several lines of source code
/// are code, anything else is text.
#[must_use]
pub fn detect_kind(text: &str) -> ItemKind {
    let kind = kind_of_text(text);
    if kind != ItemKind::Text {
        return kind;
    }
    let has_placeholder = [
        "{date",
        "{time",
        "{clipboard}",
        "{cursor}",
        "{uuid}",
        "{field:",
        "{choice:",
        "{choose:",
    ]
    .iter()
    .any(|p| text.contains(p));
    if has_placeholder && snipdeck_core::template::Template::parse(text).is_ok() {
        ItemKind::Template
    } else if crate::paste_create::looks_like_code(text) {
        ItemKind::Code
    } else {
        ItemKind::Text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use snipdeck_core::{Board, List, Name};
    use snipdeck_store::Store;

    fn now() -> Timestamp {
        "2026-10-18T09:00:00Z".parse().expect("timestamp")
    }

    /// Boards "Empty" (no lists) and "Work" with lists Notes and Links.
    fn library() -> (Store, ListId, ListId) {
        let mut store = Store::open_in_memory().expect("store");
        let empty = Board::new(Name::new("Empty").expect("name"), now());
        store.insert_board(&empty, Placement::Last).expect("board");
        let work = Board::new(Name::new("Work").expect("name"), now());
        store.insert_board(&work, Placement::Last).expect("board");
        let mut ids = Vec::new();
        for name in ["Notes", "Links"] {
            let list = List::new(work.id, Name::new(name).expect("name"), now());
            store.insert_list(&list, Placement::Last).expect("list");
            ids.push(list.id);
        }
        (store, ids[0], ids[1])
    }

    #[test]
    fn a_choice_with_nothing_chosen_is_a_template_too() {
        assert_eq!(detect_kind("On {choose:Day|Mon|Tue}"), ItemKind::Template);
    }

    #[test]
    fn a_save_from_a_board_with_no_lists_makes_the_first_list_there() {
        let (mut store, _, _) = library();
        let empty = store.boards().expect("boards")[0].id;
        let (made, new) = board_list(&mut store, None, Some(empty), "Snippets", now())
            .expect("choice")
            .expect("some");
        assert!(new, "the board has no list, so one is made");
        assert_eq!(made.name, "Snippets");
        assert_eq!(store.list(made.id).expect("list").board_id, empty);
        // The next save finds it.
        let (again, new) = board_list(&mut store, None, Some(empty), "Snippets", now())
            .expect("choice")
            .expect("some");
        assert_eq!((again.id, new), (made.id, false));
    }

    #[test]
    fn a_save_from_a_board_prefers_the_open_list_then_the_first_one() {
        let (mut store, notes, links) = library();
        let work = store.list(notes).expect("list").board_id;
        let open = board_list(&mut store, Some(links), Some(work), "Snippets", now())
            .expect("choice")
            .expect("some");
        assert_eq!((open.0.id, open.1), (links, false));
        let first = board_list(&mut store, None, Some(work), "Snippets", now())
            .expect("choice")
            .expect("some");
        assert_eq!((first.0.id, first.1), (notes, false));
    }

    fn dest(store: &Store, id: ListId) -> Destination {
        default_list(store, Some(id)).expect("list").expect("some")
    }

    fn cap(
        store: &mut Store,
        list: ListId,
        text: Option<&str>,
        at: Timestamp,
    ) -> snipdeck_store::Result<Captured> {
        let to = dest(store, list);
        capture_text(store, &to, text, at)
    }

    fn text_of(store: &Store, id: ItemId) -> String {
        let formats = store.formats(id).expect("formats");
        let Some(Format::Text(content)) = formats.get(snipdeck_core::FormatKind::Text) else {
            panic!("no text format")
        };
        String::from_utf8(store.read(content).expect("read").into_owned()).expect("utf8")
    }

    #[test]
    fn text_becomes_a_new_item_at_the_top_of_the_list() {
        let (mut store, notes, _) = library();
        let first = cap(&mut store, notes, Some("first"), now()).expect("capture");
        let second = cap(&mut store, notes, Some("second\nline two"), now()).expect("capture");
        let (Captured::Saved { item: a, list }, Captured::Saved { item: b, .. }) = (first, second)
        else {
            panic!("both saved")
        };
        assert_eq!(list, "Notes");
        let items = store.items(notes).expect("items");
        assert_eq!(items.iter().map(|i| i.id).collect::<Vec<_>>(), [b, a]);
        let saved = store.item(b).expect("item");
        assert_eq!(saved.kind, ItemKind::Text);
        assert_eq!(saved.title, "");
        assert_eq!(saved.preview, "second\nline two");
        assert_eq!(saved.use_count, 0);
        assert!(!saved.sensitive);
        assert_eq!(text_of(&store, b), "second\nline two");
    }

    #[test]
    fn nothing_or_blank_text_saves_nothing() {
        let (mut store, notes, _) = library();
        for text in [None, Some(""), Some(" \n\t ")] {
            let outcome = cap(&mut store, notes, text, now()).expect("capture");
            assert_eq!(outcome, Captured::Empty, "{text:?}");
        }
        assert_eq!(store.items(notes).expect("items"), Vec::new());
    }

    #[test]
    fn text_over_the_limit_is_refused_and_text_at_the_limit_is_kept() {
        let (mut store, notes, _) = library();
        let big = "a".repeat(MAX_TEXT_BYTES + 1);
        let outcome = cap(&mut store, notes, Some(&big), now()).expect("capture");
        assert_eq!(outcome, Captured::TooLarge);
        assert_eq!(store.items(notes).expect("items"), Vec::new());

        // Over the inline limit the bytes go to a blob; they read back whole.
        let large = "b".repeat(snipdeck_core::INLINE_LIMIT + 10);
        let Captured::Saved { item, .. } =
            cap(&mut store, notes, Some(&large), now()).expect("capture")
        else {
            panic!("saved")
        };
        assert_eq!(text_of(&store, item), large);
        assert_eq!(
            store.item(item).expect("item").preview.chars().count(),
            Item::PREVIEW_CHARS
        );
    }

    #[test]
    fn a_failed_write_leaves_no_item_behind() {
        let (mut store, notes, _) = library();
        let gone = Destination {
            id: ListId::generate(),
            name: "Gone".into(),
        };
        let before = store.all_items().expect("items").len();
        assert!(capture_text(&mut store, &gone, Some("text"), now()).is_err());
        assert_eq!(store.all_items().expect("items").len(), before);
        // The library still works afterwards.
        assert!(matches!(
            cap(&mut store, notes, Some("ok"), now()),
            Ok(Captured::Saved { .. })
        ));
    }

    #[test]
    fn the_default_list_is_the_current_one_else_the_first_that_exists() {
        let (store, notes, links) = library();
        assert_eq!(dest(&store, links).name, "Links");
        // No current list, or one that was deleted: the first list of the first board with one
        // (the "Empty" board has none).
        for current in [None, Some(ListId::generate())] {
            let d = default_list(&store, current).expect("list").expect("some");
            assert_eq!((d.id, d.name.as_str()), (notes, "Notes"));
        }
        let bare = Store::open_in_memory().expect("store");
        assert_eq!(default_list(&bare, None).expect("list"), None);
    }

    #[test]
    fn a_capture_from_outside_goes_to_the_shown_list_but_never_into_a_palette() {
        let (mut store, notes, links) = library();
        let name = |store: &Store, current| {
            outside_list(store, current)
                .expect("list")
                .expect("some")
                .name
        };
        assert_eq!(name(&store, Some(links)), "Links");
        assert_eq!(name(&store, None), "Notes");
        // The shown list is a palette: the first ordinary list of its board.
        let mut palette = store.list(links).expect("list");
        palette.view = snipdeck_core::ListView::Palette;
        store.update_list(&palette).expect("update");
        assert_eq!(name(&store, Some(links)), "Notes");
        // Its board has only palettes: the first ordinary list of another board.
        let other = Board::new(Name::new("Other").expect("name"), now());
        store.insert_board(&other, Placement::Last).expect("board");
        let swatches = List::new(other.id, Name::new("Swatches").expect("name"), now());
        let mut swatches = swatches;
        swatches.view = snipdeck_core::ListView::Palette;
        store.insert_list(&swatches, Placement::Last).expect("list");
        assert_eq!(name(&store, Some(swatches.id)), "Notes");
        // Nothing but palettes: the shown one, rather than nowhere.
        let mut first = store.list(notes).expect("list");
        first.view = snipdeck_core::ListView::Palette;
        store.update_list(&first).expect("update");
        assert_eq!(name(&store, Some(swatches.id)), "Swatches");
    }

    #[test]
    fn an_animated_picture_is_kept_as_the_file_it_is() {
        use crate::picture::samples::{two_frame_gif, two_frame_webp};
        let (mut store, notes, _) = library();
        let list = dest(&store, notes);
        let gif = two_frame_gif([255, 0, 0, 255], [0, 0, 255, 255]);
        for (name, bytes) in [("spin.gif", gif), ("wave.webp", two_frame_webp())] {
            let saved = capture_files(
                &mut store,
                &list,
                vec![ReadFile::converted(name.to_owned(), bytes.clone())],
                now(),
            )
            .expect("saved");
            let [item] = saved[..] else {
                panic!("{saved:?}");
            };
            assert_eq!(store.item(item).expect("item").kind, ItemKind::File);
            let formats = store.formats(item).expect("formats");
            let Some(Format::Files(files)) = formats.iter().next() else {
                panic!("{formats:?}");
            };
            let held = store.read(files[0].content()).expect("read");
            assert_eq!(held.as_ref(), bytes.as_slice(), "{name}: every frame");
        }
    }

    #[test]
    fn a_picture_file_becomes_an_image_item_holding_a_png() {
        use crate::picture::samples::{CONVERTED, picture};
        let (mut store, notes, _) = library();
        let to = dest(&store, notes);
        let files = CONVERTED
            .into_iter()
            .map(|f| {
                let name = format!("p.{}", f.extensions_str()[0]);
                ReadFile::converted(name, picture(f, 5, 3))
            })
            .collect();
        capture_files(&mut store, &to, files, now()).expect("saved");
        let items = store.items(notes).expect("items");
        assert_eq!(items.len(), 4);
        for item in items {
            assert_eq!(item.kind, ItemKind::Image, "{}", item.title);
            let formats = store.formats(item.id).expect("formats");
            let Some(Format::Png(content)) = formats.iter().next() else {
                panic!("{}: not stored as PNG", item.title);
            };
            let png = snipdeck_store::BlobStore::read(&store, content).expect("read");
            assert_eq!(crate::item_editor::png_size(&png), Some((5, 3)));
        }
    }

    #[test]
    fn any_file_type_is_saved_and_only_a_whole_picture_becomes_an_image_item() {
        let (mut store, notes, _) = library();
        let to = dest(&store, notes);
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, 1, 1);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .and_then(|mut w| w.write_image_data(&[1, 2, 3]))
            .expect("png");
        let files = [
            ("shot.png".to_owned(), png),
            ("photo.jpg".to_owned(), vec![0xFF, 0xD8, 0xFF, 1]),
            ("clip.webp".to_owned(), b"RIFFxxxxWEBP".to_vec()),
            ("data.bin".to_owned(), vec![0, 1, 2]),
            ("Makefile".to_owned(), b"all:".to_vec()),
        ]
        .map(|(name, bytes)| ReadFile::converted(name, bytes))
        .to_vec();
        let made = capture_files(&mut store, &to, files, now()).expect("saved");
        let items = store.items(notes).expect("items");
        let ids: Vec<_> = items.iter().map(|i| i.id).collect();
        assert_eq!(made, ids, "every new item, top first");
        let kinds: Vec<_> = items.iter().map(|i| (i.title.as_str(), i.kind)).collect();
        assert_eq!(
            kinds,
            [
                ("shot.png", ItemKind::Image),
                ("photo.jpg", ItemKind::File),
                ("clip.webp", ItemKind::File),
                ("data.bin", ItemKind::File),
                ("Makefile", ItemKind::File),
            ]
        );
    }
}
