//! "Save contents to Snipdeck" from Explorer's right-click menu: reads the files it names.
//!
//! The paths arrive from another process, so they are untrusted: each is only read (never run),
//! must be a regular file of at most [`MAX_FILE_BYTES`], and becomes a Text item (valid UTF-8) or
//! an Image item (PNG). An animated GIF or WebP stays a File item, as a PNG would stop it.
//! Anything else is skipped and counted, never turned into a File item (a drop on a window does
//! that; the menu entry says "Save", not "Attach").
//!
//! A file is read on a worker thread and waited for at most [`READ_WAIT`] in all: a `OneDrive`
//! "online only" file is skipped (reading it would download it) and a mapped drive that no longer
//! answers costs a few seconds, not a frozen app.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use snipdeck_platform::handover::{SaveBatch, SaveMode};

use crate::paste_create::looks_secret;

/// The largest file "Save contents to Snipdeck" reads, in bytes. Text and pictures alike; the cap (times
/// at most [`snipdeck_platform::handover::MAX_SAVE_FILES`] files) bounds what a request can hold.
pub const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;

/// The longest `load` waits for all the files together. What is not read by then is counted as
/// skipped.
pub const READ_WAIT: Duration = Duration::from_secs(2);

/// What one selected file became.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loaded {
    /// A new Text item.
    Text {
        /// The file name.
        title: String,
        /// The content (the file's text, or its full path).
        text: String,
    },
    /// A new Image item.
    Image {
        /// The file name.
        title: String,
        /// The PNG bytes.
        png: Vec<u8>,
    },
    /// A new File item: an animation.
    File {
        /// The file name.
        title: String,
        /// The file's bytes.
        bytes: Vec<u8>,
    },
}

impl Loaded {
    /// Whether this is text that looks like a secret (it is saved Sensitive, so sealed).
    #[must_use]
    pub fn is_secret(&self) -> bool {
        matches!(self, Self::Text { text, .. } if looks_secret(text).is_some())
    }
}

/// The files of `batch`, loaded in order, and how many could not be (a folder, a missing, empty,
/// oversized or unreadable file; bytes that are neither UTF-8 text nor a PNG; a file not read
/// within [`READ_WAIT`]).
#[must_use]
pub fn load(batch: &SaveBatch) -> (Vec<Loaded>, usize) {
    load_within(batch, READ_WAIT, load_one, make)
}

/// [`load`] with the reader, the time limit and the maker given. The files are read one after
/// another on a worker; the caller waits for each until `limit` has passed since the start, then
/// counts the rest as skipped (the worker is left to finish on its own, reading at most one more
/// file). What was read is then made into items.
fn load_within(
    batch: &SaveBatch,
    limit: Duration,
    read: impl Fn(SaveMode, &Path) -> Option<Gathered> + Send + 'static,
    make: impl Fn(Gathered) -> Option<Loaded>,
) -> (Vec<Loaded>, usize) {
    let (mode, paths): (SaveMode, Vec<PathBuf>) = (batch.mode, batch.paths.clone());
    let wanted = paths.len();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for path in paths {
            // A closed channel means the caller gave up: stop reading.
            if tx.send(read(mode, &path)).is_err() {
                break;
            }
        }
    });
    let deadline = Instant::now() + limit;
    let mut read = Vec::new();
    let mut skipped = 0;
    let mut answered = 0;
    while answered < wanted {
        let wait = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(wait) {
            Ok(Some(one)) => read.push(one),
            Ok(None) => skipped += 1,
            Err(_) => break,
        }
        answered += 1;
    }
    // Decoding is not reading: it starts once the files are in and cannot drop one for being slow.
    let mut loaded = Vec::new();
    for one in read {
        match make(one) {
            Some(one) => loaded.push(one),
            None => skipped += 1,
        }
    }
    (loaded, skipped + wanted - answered)
}

/// What was read of one file, before any picture is decoded.
#[derive(Debug)]
enum Gathered {
    /// Nothing more to do.
    Ready(Loaded),
    /// A file's content.
    Content { title: String, bytes: Vec<u8> },
}

fn load_one(mode: SaveMode, path: &Path) -> Option<Gathered> {
    match mode {
        SaveMode::Files => load_file(path),
        SaveMode::Paths => load_path(path).map(Gathered::Ready),
    }
}

/// Whether Windows file `attributes` say the content is not on this machine (`OFFLINE`,
/// `RECALL_ON_OPEN`, `RECALL_ON_DATA_ACCESS`: a `OneDrive` "online only" file), so that reading it
/// would download it.
fn is_recall(attributes: u32) -> bool {
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_OPEN: u32 = 0x4_0000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
    attributes & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0
}

#[cfg(windows)]
fn attributes_of(meta: &std::fs::Metadata) -> u32 {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes()
}

#[cfg(not(windows))]
fn attributes_of(_meta: &std::fs::Metadata) -> u32 {
    0
}

fn content_is_remote(meta: &std::fs::Metadata) -> bool {
    is_recall(attributes_of(meta))
}

fn title_of(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| path.to_string_lossy(), |n| n.to_string_lossy())
        .into_owned()
}

/// "Save path": the path text, if the file is still there (a stale selection saves nothing).
fn load_path(path: &Path) -> Option<Loaded> {
    path.exists().then(|| Loaded::Text {
        title: title_of(path),
        text: path.to_string_lossy().into_owned(),
    })
}

/// "Save": the file's content.
fn load_file(path: &Path) -> Option<Gathered> {
    // Look before opening: opening a device or pipe name can block.
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_FILE_BYTES || content_is_remote(&meta)
    {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    // One byte over the cap catches a file that grew after the metadata was read.
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if u64::try_from(bytes.len()).ok()? > MAX_FILE_BYTES {
        return None;
    }
    Some(Gathered::Content {
        title: title_of(path),
        bytes,
    })
}

/// The item a file's content gives: a picture or text.
fn make(read: Gathered) -> Option<Loaded> {
    let (title, bytes) = match read {
        Gathered::Ready(loaded) => return Some(loaded),
        Gathered::Content { title, bytes } => (title, bytes),
    };
    if crate::picture::is_animated(&bytes) {
        return Some(Loaded::File { title, bytes });
    }
    // A picture that does not decode is left to the text checks, which refuse binary files.
    let bytes = match crate::picture::still_png(bytes) {
        Ok(png) => return Some(Loaded::Image { title, png }),
        Err(bytes) => bytes,
    };
    let text = String::from_utf8(bytes).ok()?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    // NUL and most other controls mean a binary file that happens to be valid UTF-8.
    if text.trim().is_empty()
        || text
            .chars()
            .any(|c| c.is_control() && !"\n\r\t".contains(c))
    {
        return None;
    }
    Some(Loaded::Text {
        title,
        text: text.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_editor;

    #[test]
    fn a_cloud_placeholder_is_not_read_because_reading_it_downloads_it() {
        assert!(is_recall(0x40_0000), "RECALL_ON_DATA_ACCESS");
        assert!(is_recall(0x4_0000), "RECALL_ON_OPEN");
        assert!(is_recall(0x1000 | 0x20), "OFFLINE with ARCHIVE");
        assert!(!is_recall(0x20), "an ordinary file");
        assert!(!is_recall(0));
    }

    fn one_text(name: &str) -> Loaded {
        Loaded::Text {
            title: name.to_owned(),
            text: name.to_owned(),
        }
    }

    fn paths(names: &[&str]) -> SaveBatch {
        SaveBatch {
            mode: SaveMode::Files,
            paths: names.iter().map(PathBuf::from).collect(),
            left_out: 0,
        }
    }

    #[test]
    fn time_spent_turning_pictures_into_png_does_not_drop_files() {
        let (loaded, skipped) = load_within(
            &paths(&["a", "b", "c"]),
            Duration::from_millis(300),
            |_, p| Some(Gathered::Ready(one_text(&p.to_string_lossy()))),
            |read| {
                std::thread::sleep(Duration::from_millis(250));
                make(read)
            },
        );
        assert_eq!((loaded.len(), skipped), (3, 0));
    }

    #[test]
    fn an_animated_picture_is_kept_as_a_file_rather_than_flattened() {
        use crate::picture::samples::{two_frame_gif, two_frame_webp};
        let dir = tempfile::tempdir().expect("dir");
        let gif = two_frame_gif([255, 0, 0, 255], [0, 0, 255, 255]);
        for (name, bytes) in [("spin.gif", gif), ("wave.webp", two_frame_webp())] {
            let path = dir.path().join(name);
            std::fs::write(&path, &bytes).expect("write");
            let batch = SaveBatch {
                mode: SaveMode::Files,
                paths: vec![path],
                left_out: 0,
            };
            let file = Loaded::File {
                title: name.to_owned(),
                bytes,
            };
            assert_eq!(load(&batch), (vec![file], 0), "{name}");
        }
    }

    #[test]
    fn files_that_answer_in_time_load_in_order() {
        let (loaded, skipped) = load_within(
            &paths(&["a", "b", "c"]),
            Duration::from_secs(30),
            |_, p| (p != Path::new("b")).then(|| Gathered::Ready(one_text(&p.to_string_lossy()))),
            make,
        );
        assert_eq!(loaded, [one_text("a"), one_text("c")]);
        assert_eq!(skipped, 1);
    }

    #[test]
    fn a_file_that_never_answers_is_skipped_with_the_ones_after_it() {
        let (release, wait) = mpsc::channel::<()>();
        let wait = std::sync::Mutex::new(wait);
        let (loaded, skipped) = load_within(
            &paths(&["a", "stuck", "c", "d"]),
            Duration::from_millis(500),
            move |_, p| {
                if p == Path::new("stuck") {
                    // A dead mapped drive: blocks until the test lets go.
                    let _ = wait.lock().expect("lock").recv();
                }
                Some(Gathered::Ready(one_text(&p.to_string_lossy())))
            },
            make,
        );
        assert_eq!(loaded, [one_text("a")]);
        assert_eq!(skipped, 3, "the stuck file and the two after it");
        drop(release);
    }

    fn batch(mode: SaveMode, dir: &tempfile::TempDir, files: &[(&str, &[u8])]) -> SaveBatch {
        let paths = files
            .iter()
            .map(|(name, bytes)| {
                let path = dir.path().join(name);
                std::fs::write(&path, bytes).expect("file");
                path
            })
            .collect();
        SaveBatch {
            mode,
            paths,
            left_out: 0,
        }
    }

    fn png() -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, 1, 1);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("header");
        writer.write_image_data(&[1, 2, 3]).expect("pixel");
        writer.finish().expect("png");
        out
    }

    #[test]
    fn a_text_file_becomes_text_titled_with_its_name() {
        let dir = tempfile::tempdir().expect("dir");
        let b = batch(
            SaveMode::Files,
            &dir,
            &[("notes.txt", "héllo\nworld".as_bytes())],
        );
        let (loaded, skipped) = load(&b);
        assert_eq!(skipped, 0);
        assert_eq!(
            loaded,
            [Loaded::Text {
                title: "notes.txt".into(),
                text: "héllo\nworld".into()
            }]
        );
    }

    #[test]
    fn a_byte_order_mark_is_dropped() {
        let dir = tempfile::tempdir().expect("dir");
        let b = batch(SaveMode::Files, &dir, &[("a.txt", b"\xEF\xBB\xBFhi")]);
        assert_eq!(
            load(&b).0,
            [Loaded::Text {
                title: "a.txt".into(),
                text: "hi".into()
            }]
        );
    }

    #[test]
    fn a_png_becomes_an_image_whatever_its_name() {
        let dir = tempfile::tempdir().expect("dir");
        let b = batch(SaveMode::Files, &dir, &[("shot.dat", &png())]);
        assert_eq!(
            load(&b).0,
            [Loaded::Image {
                title: "shot.dat".into(),
                png: png()
            }]
        );
    }

    #[test]
    fn a_picture_of_any_of_the_five_formats_is_saved_as_a_png() {
        use crate::picture::samples::{CONVERTED, picture};
        let dir = tempfile::tempdir().expect("dir");
        let files: Vec<(String, Vec<u8>)> = CONVERTED
            .into_iter()
            .map(|f| (format!("p.{}", f.extensions_str()[0]), picture(f, 5, 3)))
            .collect();
        let named: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(n, b)| (n.as_str(), b.as_slice()))
            .collect();
        let (loaded, skipped) = load(&batch(SaveMode::Files, &dir, &named));
        assert_eq!((loaded.len(), skipped), (4, 0));
        for item in loaded {
            let Loaded::Image { title, png } = item else {
                panic!("not a picture: {item:?}");
            };
            assert_eq!(item_editor::png_size(&png), Some((5, 3)), "{title}");
        }
    }

    #[test]
    fn a_text_file_that_starts_like_a_picture_is_still_text() {
        let dir = tempfile::tempdir().expect("dir");
        let b = batch(
            SaveMode::Files,
            &dir,
            &[
                ("bmw.txt", b"BMW notes: service in the glove box"),
                ("gif.txt", b"GIF89a is the header of a GIF file"),
            ],
        );
        let (loaded, skipped) = load(&b);
        assert_eq!((loaded.len(), skipped), (2, 0));
        assert!(loaded.iter().all(|l| matches!(l, Loaded::Text { .. })));
    }

    #[test]
    fn binary_empty_blank_and_cut_off_pictures_are_skipped() {
        let dir = tempfile::tempdir().expect("dir");
        let b = batch(
            SaveMode::Files,
            &dir,
            &[
                ("a.exe", b"MZ\x90\x00\x03\x00\x00\x00"),
                ("latin1.txt", b"caf\xE9"),
                ("empty.txt", b""),
                ("blank.txt", b" \n\t "),
                ("photo.jpg", b"\xFF\xD8\xFF\xE0\x00\x10JFIF"),
                ("ok.txt", b"fine"),
            ],
        );
        let (loaded, skipped) = load(&b);
        assert_eq!(skipped, 5);
        assert_eq!(loaded.len(), 1);
    }

    #[test]
    fn a_file_over_the_cap_is_skipped_and_one_at_the_cap_is_kept() {
        let dir = tempfile::tempdir().expect("dir");
        let at = vec![b'a'; usize::try_from(MAX_FILE_BYTES).expect("fits")];
        let mut over = at.clone();
        over.push(b'a');
        let b = batch(
            SaveMode::Files,
            &dir,
            &[("at.txt", &at), ("over.txt", &over)],
        );
        let (loaded, skipped) = load(&b);
        assert_eq!((loaded.len(), skipped), (1, 1));
        assert!(matches!(&loaded[0], Loaded::Text { title, .. } if title == "at.txt"));
    }

    #[test]
    fn folders_and_missing_files_are_skipped() {
        let dir = tempfile::tempdir().expect("dir");
        let b = SaveBatch {
            mode: SaveMode::Files,
            paths: vec![dir.path().to_path_buf(), dir.path().join("gone.txt")],
            left_out: 0,
        };
        assert_eq!(load(&b), (Vec::new(), 2));
    }

    #[test]
    fn several_files_keep_their_order() {
        let dir = tempfile::tempdir().expect("dir");
        let b = batch(
            SaveMode::Files,
            &dir,
            &[("one.txt", b"1"), ("two.txt", b"2"), ("three.txt", b"3")],
        );
        let titles: Vec<String> = load(&b)
            .0
            .into_iter()
            .map(|l| match l {
                Loaded::Text { title, .. }
                | Loaded::Image { title, .. }
                | Loaded::File { title, .. } => title,
            })
            .collect();
        assert_eq!(titles, ["one.txt", "two.txt", "three.txt"]);
    }

    #[test]
    fn save_path_saves_the_full_path_of_any_kind_of_file() {
        let dir = tempfile::tempdir().expect("dir");
        let b = batch(
            SaveMode::Paths,
            &dir,
            &[("a.exe", b"MZ\x00\x00"), ("b.png", &png())],
        );
        let (loaded, skipped) = load(&b);
        assert_eq!(skipped, 0);
        assert_eq!(
            loaded[0],
            Loaded::Text {
                title: "a.exe".into(),
                text: dir.path().join("a.exe").to_string_lossy().into_owned()
            }
        );
        assert_eq!(loaded.len(), 2);
    }

    #[test]
    fn save_path_skips_a_file_that_is_gone() {
        let dir = tempfile::tempdir().expect("dir");
        let b = SaveBatch {
            mode: SaveMode::Paths,
            paths: vec![dir.path().join("gone.txt")],
            left_out: 0,
        };
        assert_eq!(load(&b), (Vec::new(), 1));
    }
}
