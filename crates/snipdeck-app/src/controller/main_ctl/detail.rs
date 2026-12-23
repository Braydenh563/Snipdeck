//! What the Main window's Detail pane shows (SPEC 5.3), and the picture thumbnails of its image
//! rows (MAIN-21).

use jiff::{Timestamp, tz::TimeZone};
use snipdeck_core::{Format, FormatKind, ItemId, ItemKind};
use snipdeck_platform::pipeline::{Clipboard, Keyboard, Timing};

use super::super::{Controller, Library};
use crate::main_window::{DetailView, Key};
use crate::thumb_cache::{DETAIL_SIDE, Thumb};
use crate::{
    binding::MASKED_PREVIEW,
    host::ClipboardText,
    recent::{thumbnail, thumbnail_within},
    usecase,
};

/// The most characters of an item's text the pane shows.
pub(crate) const DETAIL_TEXT_CHARS: usize = 4000;

/// The most characters of an item's text the viewer reads (a larger text is cut with a note).
pub(crate) const VIEWER_TEXT_CHARS: usize = 200_000;
/// The longest side of the viewer's picture, in pixels.
pub(crate) const VIEWER_SIDE: u32 = 2048;

/// What the large read-only viewer shows (Space on a row, "Open in viewer" in the Detail pane).
#[derive(Debug, Clone, PartialEq)]
pub struct ViewerView {
    /// The item.
    pub item: ItemId,
    /// The title, or the first line of the text when there is none.
    pub title: String,
    /// The whole text (the mask for a hidden secret, the file names for a file item).
    pub text: String,
    /// The text was cut at the viewer's limit.
    pub text_cut: bool,
    /// Shown in a monospace face.
    pub code: bool,
    /// A secret that is not held revealed: `text` is the mask.
    pub masked: bool,
    /// A picture item's picture, at most `VIEWER_SIDE` pixels on a side.
    pub image: Option<Thumb>,
    /// A palette's contrast grid: the window words the table (`text` is empty then).
    pub grid: Option<snipdeck_colour::ContrastGrid>,
}

/// The slow part of a [`DetailView`] (the store reads and the picture decode), kept for the
/// item the pane last showed.
#[derive(Debug)]
pub(crate) struct DetailBody {
    /// What it was read for: the item, when it last changed, whether it was shown revealed.
    key: (ItemId, Timestamp, bool),
    text: String,
    text_cut: bool,
    thumb: Option<Thumb>,
    formats: Vec<FormatKind>,
}

/// `at` as local `YYYY-MM-DD HH:MM`.
fn stamp(at: Timestamp, tz: &TimeZone) -> String {
    at.to_zoned(tz.clone())
        .strftime("%Y-%m-%d %H:%M")
        .to_string()
}

impl<S, C, K, T> Controller<S, C, K, T>
where
    S: Library,
    C: Clipboard + ClipboardText,
    K: Keyboard,
    T: Timing,
{
    /// Decodes the picture of the item at row `index` for its list row, when it is an image item
    /// that has none yet. Returns whether a picture was added (the window then draws again).
    pub fn main_thumbnail(&mut self, index: usize) -> bool {
        self.main_fresh();
        let Some(Key::Item(id)) = self.main.keys().get(index).copied() else {
            return false;
        };
        // A live picture is stamped by its last change, a trashed one by when it was trashed.
        let (stamp, trashed) = match self.main.item(id) {
            Some(item) if item.kind == ItemKind::Image && !item.sensitive => {
                (item.updated_at, false)
            }
            Some(_) => return false,
            None => match self.main.trashed_image_stamp(id) {
                Some(stamp) => (stamp, true),
                None => return false,
            },
        };
        if self.thumbs.get(id, stamp).is_some() {
            return false;
        }
        let png = if trashed {
            usecase::trashed_png(&self.store, id)
        } else {
            usecase::item_png(&self.store, id)
        };
        let thumb = png
            .ok()
            .flatten()
            .and_then(|png| crate::item_editor::decode_preview(&png))
            .and_then(|p| thumbnail(p.width, p.height, &p.rgba))
            .map(Thumb::new);
        let found = thumb.is_some();
        self.thumbs.put(id, stamp, thumb);
        found
    }

    /// Puts the kept thumbnails into the image rows of `rows`.
    pub(super) fn fill_thumbs(&self, rows: &mut [crate::main_window::Row]) {
        for row in rows {
            if let (Key::Item(id), Some(stamp)) = (row.key, row.image_stamp)
                && let Some(Some(thumb)) = self.thumbs.get(id, stamp)
            {
                row.thumb = Some(thumb.clone());
            }
        }
    }

    /// How many row thumbnails are kept.
    #[must_use]
    pub fn main_thumbnails_kept(&self) -> usize {
        self.thumbs.len()
    }

    /// The Detail pane's view of the item under the cursor, `None` when the cursor is on no item.
    pub(super) fn detail_view(&mut self) -> Option<DetailView> {
        let Key::Item(id) = self.main.keys().get(self.main.cursor()).copied()? else {
            return None;
        };
        let item = self.main.item(id)?.clone();
        let revealed = item.sensitive && self.revealed == Some(id);
        let key = (id, item.updated_at, revealed);
        if self.detail_body.as_ref().is_none_or(|b| b.key != key) {
            self.detail_body = Some(self.read_detail_body(&item, key, revealed));
        }
        let body = self.detail_body.as_ref()?;
        let list_name = self
            .main
            .move_targets()
            .into_iter()
            .find(|t| t.list == item.list_id)
            .map(|t| t.label)
            .unwrap_or_default();
        let tags = self
            .main
            .tags()
            .iter()
            .filter(|t| item.tags.contains(&t.id))
            .map(|t| t.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let title = if item.title.trim().is_empty() {
            if item.sensitive && !revealed {
                String::new()
            } else {
                crate::panel::untitled_name(
                    item.kind,
                    item.preview.lines().next().unwrap_or_default(),
                )
            }
        } else {
            item.title.clone()
        };
        // A use is a quiet change that does not re-read the cached library (L5): ask the store.
        let (use_count, used_at) = self
            .store
            .item(id)
            .map_or((item.use_count, item.last_used_at), |now| {
                (now.use_count, now.last_used_at)
            });
        Some(DetailView {
            item: id,
            kind: item.kind,
            sensitive: item.sensitive,
            title,
            text: body.text.clone(),
            text_cut: body.text_cut,
            thumb: body.thumb.clone(),
            formats: body.formats.clone(),
            use_count,
            last_used: used_at.map(|at| stamp(at, &self.tz)).unwrap_or_default(),
            created: stamp(item.created_at, &self.tz),
            updated: stamp(item.updated_at, &self.tz),
            source_app: item.source_app.clone().unwrap_or_default(),
            list_name,
            tags,
        })
    }

    fn read_detail_body(
        &self,
        item: &snipdeck_core::Item,
        key: (ItemId, Timestamp, bool),
        revealed: bool,
    ) -> DetailBody {
        let formats = self.store.formats(item.id).ok();
        let kinds = formats
            .as_ref()
            .map(|f| f.iter().map(Format::kind).collect())
            .unwrap_or_default();
        let mut text = String::new();
        let mut text_cut = false;
        let mut thumb = None;
        if item.sensitive && !revealed {
            MASKED_PREVIEW.clone_into(&mut text);
        } else if let Some(formats) = &formats {
            if item.kind == ItemKind::Image {
                thumb = usecase::item_png(&self.store, item.id)
                    .ok()
                    .flatten()
                    .and_then(|png| crate::item_editor::decode_preview(&png))
                    .and_then(|p| thumbnail_within(p.width, p.height, &p.rgba, DETAIL_SIDE))
                    .map(Thumb::new);
            } else if let Some(Format::Files(files)) = formats.get(FormatKind::Files) {
                text = files
                    .iter()
                    .map(snipdeck_core::FileEntry::name)
                    .collect::<Vec<_>>()
                    .join("\n");
            } else if let Ok(Some(full)) = usecase::item_text(&self.store, item.id) {
                let mut chars = full.chars();
                text = chars.by_ref().take(DETAIL_TEXT_CHARS).collect();
                text_cut = chars.next().is_some();
            }
        }
        DetailBody {
            key,
            text,
            text_cut,
            thumb,
            formats: kinds,
        }
    }

    /// Opens the viewer on the item at row `index`; a header row opens nothing.
    pub fn main_open_viewer(&mut self, index: usize) {
        self.main_fresh();
        self.viewer = self.main.keys().get(index).and_then(|k| match k {
            Key::Item(id) => Some(*id),
            _ => None,
        });
    }

    /// Closes the viewer.
    pub fn main_close_viewer(&mut self) {
        self.viewer = None;
    }

    /// The viewer's content for the Main window, `None` while it is closed or its item is gone.
    pub(super) fn viewer_view(&self) -> Option<ViewerView> {
        let id = self.viewer?;
        let item = self.main.item(id)?;
        Some(self.viewer_content(item, self.revealed == Some(id)))
    }

    /// What the viewer shows for `item`: the whole text (the mask for a secret that is not
    /// `revealed`), the picture, or the file names.
    pub(crate) fn viewer_content(&self, item: &snipdeck_core::Item, revealed: bool) -> ViewerView {
        let id = item.id;
        let masked = item.sensitive && !revealed;
        let title = if item.title.trim().is_empty() {
            if masked {
                String::new()
            } else {
                crate::panel::untitled_name(
                    item.kind,
                    item.preview.lines().next().unwrap_or_default(),
                )
            }
        } else {
            item.title.clone()
        };
        let mut view = ViewerView {
            item: id,
            title,
            text: String::new(),
            text_cut: false,
            code: item.kind == ItemKind::Code,
            masked,
            image: None,
            grid: None,
        };
        if masked {
            MASKED_PREVIEW.clone_into(&mut view.text);
        } else if item.kind == ItemKind::Image {
            let key = (id, item.updated_at);
            let mut pics = self.viewer_pics.borrow_mut();
            if let Some(at) = pics.iter().position(|(i, t, _)| (*i, *t) == key) {
                view.image.clone_from(&pics[at].2);
            } else {
                view.image = usecase::item_png(&self.store, id)
                    .ok()
                    .flatten()
                    .and_then(|png| crate::item_editor::decode_preview(&png))
                    .and_then(|p| thumbnail_within(p.width, p.height, &p.rgba, VIEWER_SIDE))
                    .map(Thumb::new);
                // One picture for the Main viewer and one for the Panel's; never a sensitive
                // one, which is decoded again each time rather than kept.
                if !item.sensitive {
                    if pics.len() >= 2 {
                        pics.remove(0);
                    }
                    pics.push((id, item.updated_at, view.image.clone()));
                }
            }
        } else if let Ok(formats) = self.store.formats(id)
            && let Some(Format::Files(files)) = formats.get(FormatKind::Files)
        {
            view.text = files
                .iter()
                .map(snipdeck_core::FileEntry::name)
                .collect::<Vec<_>>()
                .join("\n");
        } else if let Ok(Some(full)) = usecase::item_text(&self.store, id) {
            let mut chars = full.chars();
            view.text = chars.by_ref().take(VIEWER_TEXT_CHARS).collect();
            view.text_cut = chars.next().is_some();
        }
        view
    }
}
