//! Reading and decoding pictures off the UI thread, for every way in that is not a drop or a
//! paste of files (those are [`crate::drop_read`]'s): the Explorer entry, an editor's Save, a
//! Recent entry saved to a list and a picture pasted from the clipboard. A file made to be slow to
//! decode must not freeze a window.
//!
//! A [`Job`] is data only (no controller, no store), so it may run on any thread; what it found
//! goes back to `Controller::off_ui_done` on the UI thread. A controller without a runner, or on a
//! thread where [`crate::drop_read::use_threads`] was never called, runs both at once.

use snipdeck_core::{ItemKind, ListId};
use snipdeck_platform::handover::{SaveBatch, SaveMode};

use crate::{
    drop_read::ReadFile,
    explorer_save::{self, Loaded},
    item_editor::{self, EditorInput, EditorProblem, Origin, Source},
    paste_create::Clip,
    picture, recent,
};

/// The slow half of a request. `Send`.
#[derive(Debug)]
pub enum Job {
    /// The files Explorer's "Save contents to Snipdeck" named.
    Explorer(SaveBatch),
    /// The picture file an editor's Save names.
    Picture {
        /// Which Save asked. Only the latest one, with nothing edited since, is stored.
        ticket: u64,
        /// The fields as Save found them.
        input: EditorInput,
    },
    /// The files of a Recent entry being saved to a list.
    RecentFiles {
        /// Their paths.
        paths: Vec<String>,
        /// The list chosen.
        list: ListId,
    },
    /// A paste whose content is a picture.
    Paste {
        /// What the clipboard held.
        clip: Clip,
        /// The list the paste was aimed at.
        list: Option<ListId>,
        /// The window that asked.
        origin: Origin,
    },
}

/// What a [`Job`] found.
#[derive(Debug)]
pub enum Done {
    /// See [`Job::Explorer`].
    Explorer {
        /// What was asked for.
        mode: SaveMode,
        /// The items to make.
        loaded: Vec<Loaded>,
        /// How many files give none.
        skipped: usize,
    },
    /// See [`Job::Picture`].
    Picture {
        /// Which Save asked.
        ticket: u64,
        /// The fields as Save found them.
        input: EditorInput,
        /// The picture, or why there is none.
        read: Result<Source, EditorProblem>,
    },
    /// See [`Job::RecentFiles`].
    RecentFiles {
        /// The list chosen.
        list: ListId,
        /// The files that could be read, each already what its item will hold.
        files: Vec<ReadFile>,
        /// How many could not be.
        missing: usize,
        /// Reading stopped at the total size cap.
        capped: bool,
    },
    /// See [`Job::Paste`].
    Paste {
        /// What the clipboard held, its picture checked.
        clip: Clip,
        /// The list the paste was aimed at.
        list: Option<ListId>,
        /// The window that asked.
        origin: Origin,
        /// The picture is damaged or over a limit.
        unusable: bool,
    },
}

impl Job {
    /// Reads and decodes.
    #[must_use]
    pub fn run(self) -> Done {
        match self {
            Self::Explorer(batch) => {
                let (loaded, unreadable) = explorer_save::load(&batch);
                Done::Explorer {
                    mode: batch.mode,
                    loaded,
                    skipped: unreadable + batch.left_out,
                }
            }
            Self::Picture { ticket, input } => {
                let read = item_editor::read_source(ItemKind::Image, &input.source_path);
                Done::Picture {
                    ticket,
                    input,
                    read,
                }
            }
            Self::RecentFiles { paths, list } => {
                let read = recent::read_files(&paths);
                let files = read
                    .files
                    .into_iter()
                    .map(|(name, bytes)| ReadFile::converted(name, bytes))
                    .collect();
                Done::RecentFiles {
                    list,
                    files,
                    missing: read.missing,
                    capped: read.capped,
                }
            }
            Self::Paste {
                mut clip,
                list,
                origin,
            } => {
                let mut unusable = false;
                clip.png = clip.png.map(|png| {
                    let small = u64::try_from(png.len())
                        .is_ok_and(|n| n <= item_editor::max_attachment_bytes());
                    let png = if small {
                        picture::into_png(png).ok()
                    } else {
                        None
                    };
                    unusable = png.is_none();
                    png.unwrap_or_default()
                });
                Done::Paste {
                    clip,
                    list,
                    origin,
                    unusable,
                }
            }
        }
    }
}
