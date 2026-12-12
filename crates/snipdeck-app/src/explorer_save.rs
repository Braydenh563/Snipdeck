//! "Save to Snipdeck" from Explorer's right-click menu: reads the files it names.
//!
//! The paths arrive from another process, so they are untrusted: each is only read (never run),
//! must be a regular file of at most [`MAX_FILE_BYTES`], and becomes a Text item (valid UTF-8) or
//! an Image item (PNG). Anything else is skipped and counted, never turned into a File item (a
//! drop on a window does that; the menu entry says "Save", not "Attach").

use std::io::Read;
use std::path::Path;

use snipdeck_platform::handover::{SaveBatch, SaveMode};

use crate::item_editor;

/// The largest file "Save to Snipdeck" reads, in bytes. Text and pictures alike; the files are
/// read on the thread that applies the request, so the cap (times at most
/// [`snipdeck_platform::handover::MAX_SAVE_FILES`] files) keeps that short.
pub const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;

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
}

/// The files of `batch`, loaded in order, and how many could not be (a folder, a missing, empty,
/// oversized or unreadable file; bytes that are neither UTF-8 text nor a PNG).
#[must_use]
pub fn load(batch: &SaveBatch) -> (Vec<Loaded>, usize) {
    let mut loaded = Vec::new();
    let mut skipped = 0;
    for path in &batch.paths {
        let one = match batch.mode {
            SaveMode::Files => load_file(path),
            SaveMode::Paths => load_path(path),
        };
        match one {
            Some(one) => loaded.push(one),
            None => skipped += 1,
        }
    }
    (loaded, skipped)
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

/// "Save": the file's content as text or a picture.
fn load_file(path: &Path) -> Option<Loaded> {
    // Look before opening: opening a device or pipe name can block.
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_FILE_BYTES {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    // One byte over the cap catches a file that grew after the metadata was read.
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if u64::try_from(bytes.len()).ok()? > MAX_FILE_BYTES {
        return None;
    }
    let title = title_of(path);
    if item_editor::is_png(&bytes) {
        return Some(Loaded::Image { title, png: bytes });
    }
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
    fn binary_empty_blank_and_other_pictures_are_skipped() {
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
                Loaded::Text { title, .. } | Loaded::Image { title, .. } => title,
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
