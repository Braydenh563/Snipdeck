//! Byte layouts of the Windows clipboard formats Snipdeck writes, built portably so they are
//! unit-tested on Linux. The Windows backend (`windows::clipboard`) only moves these bytes in
//! and out of `HGLOBAL`s. HTML lives in [`crate::cf_html`].

/// `CF_BITMAP`, `CF_METAFILEPICT`, `CF_PALETTE`, `CF_ENHMETAFILE`: GDI handles, not memory.
const GDI_HANDLE_FORMATS: [u32; 4] = [2, 3, 9, 14];
/// `CF_OWNERDISPLAY`, `CF_DSPBITMAP`, `CF_DSPMETAFILEPICT`, `CF_DSPENHMETAFILE`.
const OWNER_HANDLE_FORMATS: [u32; 4] = [0x80, 0x82, 0x83, 0x8E];
/// `CF_PRIVATEFIRST..=CF_PRIVATELAST`: owner-private handles the system does not manage, and
/// `CF_GDIOBJFIRST..=CF_GDIOBJLAST`: GDI objects.
const PRIVATE_AND_GDI_RANGE: std::ops::RangeInclusive<u32> = 0x200..=0x3FF;

/// Whether clipboard `format` holds plain `HGLOBAL` memory whose bytes can be copied and put
/// back later without the owner. The others hold handles that die with their owner.
pub fn is_memory_format(format: u32) -> bool {
    format != 0
        && !GDI_HANDLE_FORMATS.contains(&format)
        && !OWNER_HANDLE_FORMATS.contains(&format)
        && !PRIVATE_AND_GDI_RANGE.contains(&format)
}

/// Whether a snapshot cannot keep `format` even though the clipboard offers it: a metafile
/// (`CF_METAFILEPICT`, `CF_ENHMETAFILE`) is a GDI handle, not memory. The other handle formats
/// are rebuilt by Windows from the memory ones (`CF_BITMAP` and `CF_PALETTE` from `CF_DIB`), so
/// they are not a loss.
pub const fn is_unkeepable_format(format: u32) -> bool {
    matches!(format, 3 | 14)
}

/// The registered formats of OLE's own plumbing: the clipboard owner's live data object, and its
/// links and embedded objects.
const OLE_PLUMBING: [&str; 10] = [
    "DataObject",
    "Ole Private Data",
    "Object Descriptor",
    "Link Source",
    "Link Source Descriptor",
    "ObjectLink",
    "OwnerLink",
    "Embed Source",
    "Embedded Object",
    "Native",
];

/// Whether the registered format `name` is OLE plumbing, which a snapshot must not ask for:
/// rendering a link makes Word put a hidden bookmark in the user's document, and the data object
/// points at a window of its owner, so written back by Snipdeck it is stale. Format names are
/// compared without case, as Windows registers them.
pub fn is_ole_plumbing(name: &str) -> bool {
    OLE_PLUMBING
        .iter()
        .any(|ole| ole.eq_ignore_ascii_case(name))
}

/// `CF_DIB` and `CF_DIBV5`.
const DIB_FORMATS: [u32; 2] = [8, 17];

/// The bitmap formats among `listed` (what the clipboard offers, in its order), the best first:
/// Windows lists what the program put there before the forms it makes from it.
pub fn dibs_in_order(listed: impl IntoIterator<Item = u32>) -> Vec<u32> {
    listed
        .into_iter()
        .filter(|format| DIB_FORMATS.contains(format))
        .collect()
}

/// A picture as copied off the clipboard, still to be converted once the clipboard is closed.
pub enum ClipImage {
    /// PNG bytes, as they are.
    Png(Vec<u8>),
    /// `CF_DIB` or `CF_DIBV5` bytes.
    Dib(Vec<u8>),
}

impl ClipImage {
    /// The picture as PNG. Slow for a big bitmap: never with the clipboard open.
    pub fn into_png(self) -> Option<Vec<u8>> {
        match self {
            Self::Png(png) => Some(png),
            Self::Dib(mut dib) => {
                let png = dib_to_png(&dib);
                // The bytes are content too.
                dib.fill(0);
                std::hint::black_box(&dib);
                png
            }
        }
    }
}

/// Keeps count of what a clipboard snapshot has taken, and whether it left something out: the
/// restore after a paste then has to say so, instead of replacing the user's clipboard with a
/// quiet subset of it.
#[derive(Debug, Clone, Copy)]
pub struct SnapshotBudget {
    limit: usize,
    taken: usize,
    /// A format the snapshot has to do without: too big to keep.
    lost: bool,
    /// A format that is only a loss when nothing else was kept: a metafile (Office puts one next
    /// to the text, RTF and HTML it keeps) or a format the owner would not give.
    lost_softly: bool,
}

impl SnapshotBudget {
    /// A budget of at most `limit` bytes in all.
    pub const fn new(limit: usize) -> Self {
        Self {
            limit,
            taken: 0,
            lost: false,
            lost_softly: false,
        }
    }

    /// The bytes one more format may take.
    pub const fn room(&self) -> usize {
        self.limit - self.taken
    }

    /// Counts a format of `len` bytes that was kept.
    pub const fn took(&mut self, len: usize) {
        self.taken += len;
    }

    /// Notes a format the clipboard offers that the snapshot left out because it was too big.
    pub const fn missed(&mut self) {
        self.lost = true;
    }

    /// Notes a format that the snapshot cannot hold (a metafile) or could not read. It makes the
    /// snapshot incomplete only when no other format was kept: Word, Excel and Outlook put a
    /// metafile beside the text, RTF and HTML, and a paste must still restore those.
    pub const fn missed_softly(&mut self) {
        self.lost_softly = true;
    }

    /// Whether the snapshot left out something that matters.
    pub const fn incomplete(&self) -> bool {
        self.lost || (self.lost_softly && self.taken == 0)
    }
}

/// The value of the `CanIncludeInClipboardHistory` and `CanUploadToCloudClipboard` markers that
/// keeps content out of history and cloud sync: a little-endian `DWORD` 0. The same bytes serve
/// for `ExcludeClipboardContentFromMonitorProcessing`, where only presence matters.
pub const MARKER_DWORD_ZERO: [u8; 4] = 0u32.to_le_bytes();

/// `DROPEFFECT_COPY` as the `Preferred DropEffect` value, so Explorer copies pasted files
/// instead of moving them out of the paste folder.
pub const DROPEFFECT_COPY: [u8; 4] = 1u32.to_le_bytes();

/// `CF_UNICODETEXT` bytes: UTF-16LE with a terminating NUL.
pub fn unicode_text(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// The text of `CF_UNICODETEXT` bytes, up to the first NUL. An odd trailing byte is ignored and
/// unpaired surrogates are replaced.
pub fn from_unicode_text(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| u16::from_le_bytes(pair))
        .take_while(|&unit| unit != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

/// Size of the `DROPFILES` header that precedes the file list in `CF_HDROP`.
const DROPFILES_SIZE: u32 = 20;

/// `CF_HDROP` bytes: a `DROPFILES` header (`pFiles` = 20, `pt` = 0,0, `fNC` = FALSE,
/// `fWide` = TRUE) and the UTF-16 paths, each NUL-terminated, then one more NUL.
///
/// `None` if there are no paths or a path is empty or contains a NUL (it would end the list).
pub fn drop_files<P: AsRef<[u16]>>(paths: &[P]) -> Option<Vec<u8>> {
    if paths.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    out.extend_from_slice(&DROPFILES_SIZE.to_le_bytes()); // pFiles
    out.extend_from_slice(&0i32.to_le_bytes()); // pt.x
    out.extend_from_slice(&0i32.to_le_bytes()); // pt.y
    out.extend_from_slice(&0i32.to_le_bytes()); // fNC
    out.extend_from_slice(&1i32.to_le_bytes()); // fWide
    for path in paths {
        let path = path.as_ref();
        if path.is_empty() || path.contains(&0) {
            return None;
        }
        out.extend(path.iter().flat_map(|unit| unit.to_le_bytes()));
        out.extend_from_slice(&[0, 0]);
    }
    out.extend_from_slice(&[0, 0]);
    Some(out)
}

/// The paths in `CF_HDROP` bytes: the inverse of [`drop_files`]. Reads the `DROPFILES` header's
/// `pFiles` offset and `fWide` flag, then the NUL-separated list up to the empty entry that ends
/// it (or the end of the bytes). Empty if the header is short or `pFiles` points outside the bytes.
/// A narrow (ANSI) list is read as UTF-8, lossily: Explorer always offers the wide form.
pub fn parse_drop_files(bytes: &[u8]) -> Vec<String> {
    let header = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
    };
    let (Some(start), Some(wide)) = (header(0), header(16)) else {
        return Vec::new();
    };
    let Some(list) = usize::try_from(start)
        .ok()
        .filter(|&s| s >= 20)
        .and_then(|s| bytes.get(s..))
    else {
        return Vec::new();
    };
    let mut paths = Vec::new();
    if wide != 0 {
        let units: Vec<u16> = list
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u16::from_le_bytes(pair))
            .collect();
        for entry in units.split(|&unit| unit == 0) {
            if entry.is_empty() {
                break;
            }
            paths.push(String::from_utf16_lossy(entry));
        }
    } else {
        for entry in list.split(|&byte| byte == 0) {
            if entry.is_empty() {
                break;
            }
            paths.push(String::from_utf8_lossy(entry).into_owned());
        }
    }
    paths
}

/// The most files one paste or drop adds. More are refused outright, so a huge selection cannot
/// freeze the window while it is read.
pub const MAX_DROP_FILES: usize = 1000;

/// The files on the clipboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipFiles {
    /// The paths (empty when the clipboard holds no files).
    Files(Vec<String>),
    /// More than [`MAX_DROP_FILES`], or a list too big to read.
    TooMany,
}

/// The files in `CF_HDROP` bytes, or [`ClipFiles::TooMany`] past [`MAX_DROP_FILES`].
pub fn clip_files(bytes: &[u8]) -> ClipFiles {
    let paths = parse_drop_files(bytes);
    if paths.len() > MAX_DROP_FILES {
        ClipFiles::TooMany
    } else {
        ClipFiles::Files(paths)
    }
}

/// Whether `name` can be written directly inside the paste folder. Core validates names when an
/// item is saved; this repeats core's own check (one Windows-valid path component) as the last
/// guard before touching the disk.
pub fn is_plain_file_name(name: &str) -> bool {
    snipdeck_core::Inline::new(Vec::new())
        .and_then(|empty| {
            snipdeck_core::FileEntry::new(name, snipdeck_core::Content::Inline(empty))
        })
        .is_ok()
}

/// `names` made distinct, ignoring case (Windows file names are): a repeat gets " (2)", " (3)"
/// before its extension, so `a.txt` twice becomes `a.txt` and `a (2).txt`. Order is kept.
pub fn distinct_names<S: AsRef<str>>(names: &[S]) -> Vec<String> {
    let mut used = std::collections::HashSet::new();
    names
        .iter()
        .map(|name| {
            let name = name.as_ref();
            if used.insert(name.to_lowercase()) {
                return name.to_owned();
            }
            let (stem, ext) = match name.rfind('.') {
                Some(dot) if dot > 0 => name.split_at(dot),
                _ => (name, ""),
            };
            (2_u32..=u32::MAX)
                .map(|n| format!("{stem} ({n}){ext}"))
                .find(|candidate| used.insert(candidate.to_lowercase()))
                .unwrap_or_else(|| name.to_owned())
        })
        .collect()
}

/// Paste folders are `paste-<random>` inside `%TEMP%\Snipdeck`; the older `paste-<n>` names of
/// earlier versions count as ours too, so they are cleaned up.
pub const PASTE_DIR_PREFIX: &str = "paste-";

/// Whether `name` is a paste folder of ours: the prefix and then only ASCII letters or digits.
pub fn is_paste_dir_name(name: &str) -> bool {
    name.strip_prefix(PASTE_DIR_PREFIX)
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// The folder name for 16 random bytes: `paste-` and 32 hex digits, unpredictable to other users
/// and processes.
pub fn paste_dir_name(random: [u8; 16]) -> String {
    use std::fmt::Write as _;
    let mut name = String::from(PASTE_DIR_PREFIX);
    for byte in random {
        // Writing to a `String` cannot fail.
        let _ = write!(name, "{byte:02x}");
    }
    name
}

/// Creates a fresh, randomly named paste folder under `root` (which must exist). `random` supplies
/// the 16 bytes, so a test can force a name clash.
///
/// # Errors
///
/// The I/O error if the folder cannot be created, or after 16 names were all taken.
pub fn claim_paste_dir(
    root: &std::path::Path,
    mut random: impl FnMut() -> std::io::Result<[u8; 16]>,
) -> std::io::Result<std::path::PathBuf> {
    let mut last = None;
    for _ in 0..16 {
        let dir = root.join(paste_dir_name(random()?));
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => last = Some(error),
            Err(error) => return Err(error),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("no free paste folder name")))
}

/// 16 bytes from the operating system's random generator.
///
/// # Errors
///
/// An I/O error if the system has no randomness.
pub fn os_random() -> std::io::Result<[u8; 16]> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| std::io::Error::other("no system randomness"))?;
    Ok(bytes)
}

/// The most recently modified paste folder of ours under `root` (ties broken by name), if any.
/// The clipboard or a snapshot about to be restored may still point into it, so a paste keeps it.
pub fn newest_paste_dir(root: &std::path::Path) -> Option<std::path::PathBuf> {
    let mut best: Option<(std::time::SystemTime, std::path::PathBuf)> = None;
    for entry in std::fs::read_dir(root).ok()?.flatten() {
        let ours = entry.file_name().to_str().is_some_and(is_paste_dir_name);
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if !ours || !kind.is_dir() {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .unwrap_or(std::time::UNIX_EPOCH);
        let candidate = (modified, entry.path());
        if best.as_ref().is_none_or(|current| candidate > *current) {
            best = Some(candidate);
        }
    }
    best.map(|(_, path)| path)
}

/// Overwrites every regular file under `dir` with zeros (best effort), so a pasted file that came
/// from a sensitive item does not stay readable in freed disk space after it is deleted. Links are
/// never followed, so a link planted in the folder cannot make us overwrite something else. This
/// narrows the window, it is not a secure erase: a journalling or SSD-remapping file system may keep
/// old blocks (see docs/crypto.md).
pub fn scrub_dir(dir: &std::path::Path) {
    use std::io::Write as _;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            scrub_dir(&entry.path());
        } else if kind.is_file() {
            let Ok(len) = entry.metadata().map(|meta| meta.len()) else {
                continue;
            };
            let Ok(mut file) = std::fs::OpenOptions::new().write(true).open(entry.path()) else {
                continue;
            };
            let zeros = vec![0_u8; 64 * 1024];
            let mut left = len;
            while left > 0 {
                let step = usize::try_from(left).map_or(zeros.len(), |n| n.min(zeros.len()));
                if file.write_all(&zeros[..step]).is_err() {
                    break;
                }
                left -= step as u64;
            }
            let _ = file.sync_all();
        }
    }
}

/// The paste folders under `root` that a new paste must leave: the newest (the program it was
/// pasted into may still read it), and those of the files in `dropped`, the `CF_HDROP` of the
/// clipboard that is put back after the paste.
pub fn paste_dirs_in_use(
    root: &std::path::Path,
    dropped: Option<&[u8]>,
) -> Vec<std::path::PathBuf> {
    let files = dropped.map(parse_drop_files).unwrap_or_default();
    let named = files.iter().filter_map(|file| {
        let dir = std::path::Path::new(file).parent()?;
        (dir.parent() == Some(root)).then(|| dir.to_path_buf())
    });
    newest_paste_dir(root).into_iter().chain(named).collect()
}

/// Removes every paste folder of ours under `root` except those in `keep` (best effort: a file still open
/// stays until a later call). The files are zeroed first ([`scrub_dir`]). Returns how many folders
/// were removed. Other names are never touched.
pub fn remove_paste_dirs(root: &std::path::Path, keep: &[std::path::PathBuf]) -> usize {
    let Ok(entries) = std::fs::read_dir(root) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        let ours = entry.file_name().to_str().is_some_and(is_paste_dir_name);
        // `file_type` does not follow links: a link planted under our name is not entered.
        let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if !(ours && is_dir && !keep.contains(&path)) {
            continue;
        }
        scrub_dir(&path);
        if std::fs::remove_dir_all(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// The folder under `base` where the running copy `instance` puts its pasted files. Copies on
/// different data folders run side by side: each cleans up only its own.
pub fn instance_paste_root(base: &std::path::Path, instance: &str) -> std::path::PathBuf {
    base.join(instance)
}

/// Whether `name` is a folder an [`instance_paste_root`] could have: an instance id.
fn is_instance_name(name: &str) -> bool {
    name.len() == 32 && name.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The clean-up at the start of `instance`: removes its own pasted files of the last run, those an
/// earlier version left right under `base`, and those of any copy that is not `running` now (it
/// may never start again, and decrypted bytes must not wait for it). Returns how many went.
pub fn remove_left_paste_files(
    base: &std::path::Path,
    instance: &str,
    running: impl Fn(&str) -> bool,
) -> usize {
    let mut removed = remove_paste_dirs(base, &[]);
    removed += remove_paste_dirs(&instance_paste_root(base, instance), &[]);
    let Ok(entries) = std::fs::read_dir(base) else {
        return removed;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str().filter(|n| is_instance_name(n)) else {
            continue;
        };
        // `file_type` does not follow links.
        let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if !is_dir || name == instance || running(name) {
            continue;
        }
        removed += remove_paste_dirs(&entry.path(), &[]);
        // Only when it is empty now.
        let _ = std::fs::remove_dir(entry.path());
    }
    removed
}

/// The folders of sensitive pastes, numbered from 1 in the order they were made, so that each
/// can go at its own time.
#[derive(Debug, Default)]
pub struct ListedPasteDirs {
    made: u64,
    dirs: Vec<NumberedPasteDir>,
}

impl ListedPasteDirs {
    /// An empty list.
    pub const fn new() -> Self {
        Self {
            made: 0,
            dirs: Vec::new(),
        }
    }

    /// The number of the latest folder listed, removed since or not (0 before the first).
    pub const fn made(&self) -> u64 {
        self.made
    }

    /// Lists `dir`, made under `root`.
    pub fn add(&mut self, root: &std::path::Path, dir: &std::path::Path) {
        self.made += 1;
        self.dirs
            .push((self.made, (root.to_path_buf(), dir.to_path_buf())));
    }

    /// Takes the folders up to number `up_to` off the list, for [`remove_listed_paste_dirs`]: a
    /// deletion can take long, and the list is not to be locked for it.
    pub fn take(&mut self, up_to: u64) -> Vec<NumberedPasteDir> {
        self.dirs
            .extract_if(.., |(number, _)| *number <= up_to)
            .collect()
    }

    /// Lists the folders that could not be removed again, for the next attempt.
    pub fn put_back(&mut self, dirs: Vec<NumberedPasteDir>) {
        self.dirs.extend(dirs);
    }
}

/// A listed folder and its number in [`ListedPasteDirs`].
pub type NumberedPasteDir = (u64, ListedPasteDir);

/// Removes the paste folders in `dirs` and no others, zeroing their files first. A path that is
/// not a paste folder of ours directly under its root, or is a link, is skipped and forgotten.
/// Returns the folders that could not be removed (a file is open).
#[must_use]
pub fn remove_listed_paste_dirs(dirs: Vec<NumberedPasteDir>) -> Vec<NumberedPasteDir> {
    remove_listed_paste_dirs_with(dirs, |dir| {
        scrub_dir(dir);
        std::fs::remove_dir_all(dir).is_ok()
    })
}

fn remove_listed_paste_dirs_with(
    mut dirs: Vec<NumberedPasteDir>,
    mut remove: impl FnMut(&std::path::Path) -> bool,
) -> Vec<NumberedPasteDir> {
    dirs.retain(|(_, (root, dir))| {
        let ours = dir.parent() == Some(root.as_path())
            && dir
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(is_paste_dir_name);
        let is_dir = std::fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_dir());
        ours && is_dir && !remove(dir)
    });
    dirs
}

/// A sensitive paste folder and the root it was made under (`paste_root` in the Windows
/// clipboard: a folder under `%TEMP%\Snipdeck`, or `<profile>\Snipdeck paste files` in a packaged
/// build).
/// Keeping the root with the folder means the cleanup cannot look in the wrong place when the
/// root depends on how the app runs.
pub type ListedPasteDir = (std::path::PathBuf, std::path::PathBuf);

/// The most memory one `CF_DIB` conversion may take for each of its two buffers (the decoded
/// pixels and the DIB). Bigger images are offered as PNG only, so a huge screenshot, or a small
/// PNG whose header claims a huge size, cannot exhaust memory at paste time.
pub const DIB_DECODE_LIMIT: usize = 128 * 1024 * 1024;

/// Size of a `BITMAPINFOHEADER`.
const BITMAPINFOHEADER_SIZE: usize = 40;

/// Bytes of a 24-bit `CF_DIB` of `width` x `height`: the header plus rows padded to four bytes.
/// `None` on overflow or if a dimension does not fit the header's `LONG`.
pub fn dib_size(width: u32, height: u32) -> Option<usize> {
    i32::try_from(width).ok()?;
    i32::try_from(height).ok()?;
    let stride = row_stride(usize::try_from(width).ok()?)?;
    stride
        .checked_mul(usize::try_from(height).ok()?)?
        .checked_add(BITMAPINFOHEADER_SIZE)
}

fn row_stride(width: usize) -> Option<usize> {
    Some(width.checked_mul(3)?.checked_add(3)? & !3)
}

/// `CF_DIB` bytes for a PNG: a `BITMAPINFOHEADER` and 24-bit bottom-up BGR rows padded to four
/// bytes. Transparency is composited over white, because many `CF_DIB` readers ignore or
/// misread alpha and would show transparent areas as black; alpha-aware apps read the PNG.
///
/// `None` if the PNG cannot be decoded, or if its decoded pixels or the DIB would need more than
/// [`DIB_DECODE_LIMIT`] bytes. The size is checked from the header before anything is allocated,
/// and the buffers are reserved fallibly: an allocation failure would abort the process.
pub fn png_to_dib(png_bytes: &[u8]) -> Option<Vec<u8>> {
    png_to_dib_within(png_bytes, DIB_DECODE_LIMIT)
}

fn png_to_dib_within(png_bytes: &[u8], limit: usize) -> Option<Vec<u8>> {
    // `Limits` caps the decoder's own buffers only; the output buffer is ours to check.
    let mut decoder = png::Decoder::new_with_limits(
        std::io::Cursor::new(png_bytes),
        png::Limits { bytes: limit },
    );
    // Palette, tRNS, low bit depths and 16-bit samples all become 8-bit Gray/GrayA/RGB/RGBA.
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let (width, height) = reader.info().size();
    let decoded_size = reader.output_buffer_size()?;
    let dib_size = dib_size(width, height)?;
    if decoded_size > limit || dib_size > limit {
        return None;
    }
    let mut pixels = Vec::new();
    pixels.try_reserve_exact(decoded_size).ok()?;
    pixels.resize(decoded_size, 0);
    let info = reader.next_frame(&mut pixels).ok()?;
    if info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    let channels = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return None,
    };
    let width = usize::try_from(info.width).ok()?;
    let height = usize::try_from(info.height).ok()?;
    let stride = row_stride(width)?;
    let image_size = dib_size.checked_sub(BITMAPINFOHEADER_SIZE)?;
    let rows_len = info.line_size.checked_mul(height)?;
    if rows_len > pixels.len() || width.checked_mul(channels)? > info.line_size {
        return None;
    }
    let mut out = Vec::new();
    out.try_reserve_exact(dib_size).ok()?;
    out.extend_from_slice(&40u32.to_le_bytes()); // biSize
    out.extend_from_slice(&i32::try_from(width).ok()?.to_le_bytes()); // biWidth
    out.extend_from_slice(&i32::try_from(height).ok()?.to_le_bytes()); // biHeight: bottom-up
    out.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    out.extend_from_slice(&24u16.to_le_bytes()); // biBitCount
    out.extend_from_slice(&0u32.to_le_bytes()); // biCompression = BI_RGB
    out.extend_from_slice(&u32::try_from(image_size).ok()?.to_le_bytes()); // biSizeImage
    out.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    out.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    out.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    out.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant
    let padding = stride - width * 3;
    for row in pixels[..rows_len].chunks_exact(info.line_size).rev() {
        for pixel in row[..width * channels].chunks_exact(channels) {
            let (r, g, b, a) = match *pixel {
                [y] => (y, y, y, 255),
                [y, a] => (y, y, y, a),
                [r, g, b] => (r, g, b, 255),
                [r, g, b, a] => (r, g, b, a),
                _ => return None,
            };
            out.extend_from_slice(&[over_white(b, a), over_white(g, a), over_white(r, a)]);
        }
        out.extend(std::iter::repeat_n(0, padding));
    }
    // The decoded pixels are content too.
    pixels.fill(0);
    std::hint::black_box(&pixels);
    Some(out)
}

/// `channel` with straight alpha `alpha` composited over white, rounded.
fn over_white(channel: u8, alpha: u8) -> u8 {
    let (c, a) = (u32::from(channel), u32::from(alpha));
    let blended = (c * a + 255 * (255 - a) + 127) / 255;
    u8::try_from(blended).unwrap_or(u8::MAX)
}

/// A PNG for `CF_DIB` / `CF_DIBV5` bytes: the inverse of [`png_to_dib`], for a screenshot or a
/// picture copied from another program. Reads a `BITMAPINFOHEADER` or its V4/V5 successors with
/// 16, 24 or 32 bits per pixel, `BI_RGB` or `BI_BITFIELDS`, bottom-up or top-down. The PNG has
/// alpha only when a bit mask names it (a 32-bit `BI_RGB` pixel's fourth byte is unused, not
/// transparency). Palette and compressed DIBs are refused.
///
/// `None` if the bytes are not such a DIB, are shorter than the header says, or the decoded
/// pixels would need more than [`DIB_DECODE_LIMIT`] bytes. Sizes are checked from the header
/// before anything is allocated.
pub fn dib_to_png(dib: &[u8]) -> Option<Vec<u8>> {
    dib_to_png_within(dib, DIB_DECODE_LIMIT)
}

/// A bit mask's channel: where it sits and how many bits it has.
#[derive(Clone, Copy)]
struct Mask {
    shift: u32,
    bits: u32,
}

impl Mask {
    fn new(mask: u32) -> Option<Self> {
        let bits = mask.count_ones();
        // One contiguous run of at most 16 bits.
        (bits > 0 && bits <= 16 && (mask >> mask.trailing_zeros()).count_ones() == bits).then_some(
            Self {
                shift: mask.trailing_zeros(),
                bits,
            },
        )
    }

    /// The channel of `pixel` scaled to 0..=255.
    fn get(self, pixel: u32) -> u8 {
        let max = (1u32 << self.bits) - 1;
        let value = (pixel >> self.shift) & max;
        u8::try_from((value * 255 + max / 2) / max).unwrap_or(u8::MAX)
    }
}

fn le_u32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// A checked bitmap: its pixels lie inside its bytes and its decoded form inside the limit.
struct DibView<'a> {
    width: usize,
    rows: usize,
    top_down: bool,
    bytes_per_pixel: usize,
    stride: usize,
    /// Red, green, blue; `None` for 24-bit pixels, which are plain B G R bytes.
    colors: Option<[Mask; 3]>,
    alpha: Option<Mask>,
    out_len: usize,
    data: &'a [u8],
}

/// Whether [`dib_to_png`] can read these bytes. Looks at the header only, so it is quick.
pub fn is_readable_dib(dib: &[u8]) -> bool {
    read_dib(dib, DIB_DECODE_LIMIT).is_some()
}

fn read_dib(dib: &[u8], limit: usize) -> Option<DibView<'_>> {
    let header_size = usize::try_from(le_u32(dib, 0)?).ok()?;
    if !matches!(header_size, 40 | 108 | 124) {
        return None;
    }
    let width = i32::from_le_bytes(dib.get(4..8)?.try_into().ok()?);
    let height = i32::from_le_bytes(dib.get(8..12)?.try_into().ok()?);
    let planes = u16::from_le_bytes(dib.get(12..14)?.try_into().ok()?);
    let bit_count = usize::from(u16::from_le_bytes(dib.get(14..16)?.try_into().ok()?));
    let compression = le_u32(dib, 16)?;
    let colors_used = usize::try_from(le_u32(dib, 32)?).ok()?;
    if planes != 1 || width <= 0 || height == 0 || height == i32::MIN {
        return None;
    }
    let top_down = height < 0;
    let width = usize::try_from(width).ok()?;
    let rows = usize::try_from(height.unsigned_abs()).ok()?;
    let (default_masks, has_masks) = match (compression, bit_count) {
        (0, 24) => ([0; 4], false),
        (0, 32) => ([0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0], false),
        (0, 16) => ([0x7C00, 0x03E0, 0x001F, 0], false),
        // BI_BITFIELDS: three masks follow a 40-byte header; V4/V5 headers hold four.
        (3, 16 | 32) => ([0; 4], true),
        _ => return None,
    };
    let mut masks = default_masks;
    let mut pixel_start = header_size;
    if has_masks {
        let count = if header_size == 40 { 3 } else { 4 };
        for (i, mask) in masks.iter_mut().enumerate().take(count) {
            *mask = le_u32(dib, 40 + 4 * i)?;
        }
        if header_size == 40 {
            pixel_start += 12;
        }
    }
    // A colour table before the pixels (rare for 16+ bits) is skipped.
    pixel_start = pixel_start.checked_add(colors_used.checked_mul(4)?)?;
    let bytes_per_pixel = bit_count / 8;
    let stride = width.checked_mul(bit_count)?.checked_add(31)? / 32 * 4;
    let has_alpha = bit_count != 24 && masks[3] != 0;
    let channels = if has_alpha { 4 } else { 3 };
    let out_len = width.checked_mul(rows)?.checked_mul(channels)?;
    let dib_len = stride.checked_mul(rows)?;
    if out_len > limit || dib_len > limit {
        return None;
    }
    let pixel_end = pixel_start.checked_add(dib_len)?;
    let data = dib.get(pixel_start..pixel_end)?;
    let colors = if bit_count == 24 {
        None
    } else {
        Some([
            Mask::new(masks[0])?,
            Mask::new(masks[1])?,
            Mask::new(masks[2])?,
        ])
    };
    let alpha = if has_alpha {
        Some(Mask::new(masks[3])?)
    } else {
        None
    };
    Some(DibView {
        width,
        rows,
        top_down,
        bytes_per_pixel,
        stride,
        colors,
        alpha,
        out_len,
        data,
    })
}

fn dib_to_png_within(dib: &[u8], limit: usize) -> Option<Vec<u8>> {
    let DibView {
        width,
        rows,
        top_down,
        bytes_per_pixel,
        stride,
        colors,
        alpha,
        out_len,
        data,
    } = read_dib(dib, limit)?;
    let has_alpha = alpha.is_some();
    let mut pixels = Vec::new();
    pixels.try_reserve_exact(out_len).ok()?;
    for y in 0..rows {
        let src_row = if top_down { y } else { rows - 1 - y };
        let row = &data[src_row * stride..][..stride];
        for pixel in row.chunks_exact(bytes_per_pixel).take(width) {
            if let Some([r, g, b]) = colors {
                let mut raw = [0u8; 4];
                raw[..bytes_per_pixel].copy_from_slice(pixel);
                let value = u32::from_le_bytes(raw);
                pixels.extend_from_slice(&[r.get(value), g.get(value), b.get(value)]);
                if let Some(a) = alpha {
                    pixels.push(a.get(value));
                }
            } else {
                pixels.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
            }
        }
    }
    // Alpha 0 everywhere is a program (or Windows, making one bitmap form from another) that named
    // the channel and never filled it in: nobody copies a picture that cannot be seen.
    if has_alpha && pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel[3] = u8::MAX;
        }
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(
        &mut out,
        u32::try_from(width).ok()?,
        u32::try_from(rows).ok()?,
    );
    encoder.set_color(if has_alpha {
        png::ColorType::Rgba
    } else {
        png::ColorType::Rgb
    });
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&pixels).ok()?;
    writer.finish().ok()?;
    // The decoded pixels are content too.
    pixels.fill(0);
    std::hint::black_box(&pixels);
    Some(out)
}

/// What a restore needs to know about the clipboard, read while Snipdeck holds it open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestoreCheck {
    /// The transient write being restored is the latest one Snipdeck made.
    pub same_write: bool,
    /// No `WM_DESTROYCLIPBOARD` arrived since that write: nobody emptied the clipboard.
    pub never_emptied: bool,
    /// `GetClipboardOwner()` is still Snipdeck's owner window.
    pub still_owner: bool,
    /// `GetClipboardSequenceNumber()` now.
    pub sequence: u32,
    /// The sequence number Snipdeck last recorded as its own (see [`OwnerLedger`]).
    pub own_sequence: u32,
}

impl RestoreCheck {
    /// Whether the clipboard still holds exactly what Snipdeck put there, so the snapshot may
    /// replace it. Anything else means newer content, which is never overwritten.
    ///
    /// Replacing content requires `EmptyClipboard`, which makes the caller the owner and sends
    /// the old owner `WM_DESTROYCLIPBOARD`, so ownership catches every replacement. The
    /// sequence number additionally catches a format added without emptying.
    pub fn unchanged(&self) -> bool {
        self.same_write
            && self.never_emptied
            && self.still_owner
            && self.sequence == self.own_sequence
    }
}

/// The clipboard owner's bookkeeping: which write is current, whether someone emptied the
/// clipboard since, and which sequence number is Snipdeck's own. The Windows backend feeds it
/// the events in the order they happen on its single thread.
///
/// The sequence number recorded as ours is the one read after a write's `CloseClipboard`. Every
/// format is rendered at the write (no delayed rendering), so a reader never changes it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OwnerLedger {
    generation: u64,
    emptied: bool,
    own_sequence: u32,
    /// The latest write was a restore of content that was not excluded itself: the privacy
    /// markers on it are Snipdeck's (they keep a clipboard manager from recording the restore),
    /// not a source's request to be left out.
    restored_visible: bool,
}

impl OwnerLedger {
    /// Our `EmptyClipboard` succeeded for a new write (or a restore): returns its generation.
    /// Every earlier write's generation stops matching, even if this write then fails.
    pub fn begin_write(&mut self) -> u64 {
        self.generation += 1;
        self.emptied = false;
        self.restored_visible = false;
        self.generation
    }

    /// The write that just began puts a snapshot back; `snapshot_excluded` says whether the
    /// snapshot itself asked to be left out (a password manager's copy).
    pub fn restored(&mut self, snapshot_excluded: bool) {
        self.restored_visible = !snapshot_excluded;
    }

    /// Whether the content found by `excluded_markers` (the markers on the clipboard exclude
    /// it) really asks to be left out: not when the markers are the ones Snipdeck stamped on its
    /// own restore of an ordinary copy, which is still on the clipboard, untouched, and ours.
    pub fn excludes(&self, excluded_markers: bool, still_owner: bool, sequence: u32) -> bool {
        excluded_markers
            && !(self.restored_visible
                && !self.emptied
                && still_owner
                && sequence == self.own_sequence)
    }

    /// The write was closed with the clipboard at `sequence`.
    pub fn wrote(&mut self, sequence: u32) {
        self.own_sequence = sequence;
    }

    /// `WM_DESTROYCLIPBOARD`: someone (possibly we) emptied the clipboard.
    pub fn destroyed(&mut self) {
        self.emptied = true;
    }

    /// The generation of the latest write.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The restore decision for the write `generation`, given what the clipboard shows now.
    pub fn check(&self, generation: u64, still_owner: bool, sequence: u32) -> RestoreCheck {
        RestoreCheck {
            same_write: self.generation == generation,
            never_emptied: !self.emptied,
            still_owner,
            sequence,
            own_sequence: self.own_sequence,
        }
    }
}

/// Which sequence numbers stood for the content that is on the clipboard now: a paste or a
/// selection grab borrows the clipboard and puts the earlier content back, which gives the same
/// content a new number. The timed clear of a Sensitive copy knows the number its write had and
/// must find the copy again after any number of put-backs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SameContent {
    /// Oldest first; the last is the latest put-back's own number.
    numbers: Vec<u32>,
}

impl SameContent {
    /// The content a snapshot found at `from` is on the clipboard again, at `to`.
    pub fn put_back(&mut self, from: u32, to: u32) {
        // Not only the last: a second try after half a put-back starts from the same snapshot.
        if !self.numbers.contains(&from) {
            self.numbers.clear();
            self.numbers.push(from);
        }
        self.numbers.push(to);
    }

    /// The number the content written at `sequence` has now: the latest put-back's when it was
    /// carried over, else `sequence` itself.
    #[must_use]
    pub fn now(&self, sequence: u32) -> u32 {
        match self.numbers.last() {
            Some(&last) if self.numbers.contains(&sequence) => last,
            _ => sequence,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_is_found_again_after_any_number_of_put_backs() {
        let mut same = SameContent::default();
        assert_eq!(same.now(4), 4);
        same.put_back(4, 6);
        same.put_back(6, 8);
        assert_eq!((same.now(4), same.now(6), same.now(8)), (8, 8, 8));
        assert_eq!(same.now(5), 5, "a borrowed item is not the content");
        // Only a part went back at 8, and the second try starts from the same snapshot.
        same.put_back(6, 9);
        assert_eq!((same.now(4), same.now(8)), (9, 9));
        let mut same = SameContent::default();
        same.put_back(4, 8);
        // The user copied something at 9: a put-back of that is not the old content.
        same.put_back(9, 11);
        assert_eq!((same.now(4), same.now(9)), (4, 11));
    }

    #[test]
    fn handle_formats_are_not_memory() {
        for format in [
            0, 2, 3, 9, 14, 0x80, 0x82, 0x83, 0x8E, 0x200, 0x2FF, 0x300, 0x3FF,
        ] {
            assert!(!is_memory_format(format), "{format:#x}");
        }
        // CF_TEXT, CF_DIB, CF_UNICODETEXT, CF_HDROP, CF_LOCALE, CF_DIBV5, CF_DSPTEXT, registered.
        for format in [1, 8, 13, 15, 16, 17, 0x81, 0x400, 0xC000, 0xFFFF] {
            assert!(is_memory_format(format), "{format:#x}");
        }
    }

    #[test]
    fn unicode_text_is_nul_terminated_utf16le() {
        assert_eq!(unicode_text("Aé"), [0x41, 0, 0xE9, 0, 0, 0]);
        assert_eq!(unicode_text("😀").len(), 6);
        assert_eq!(unicode_text(""), [0, 0]);
    }

    #[test]
    fn unicode_text_round_trips_and_stops_at_nul() {
        let mut bytes = unicode_text("héllo 😀\r\nworld");
        bytes.extend_from_slice(&[0x41, 0, 7]); // GlobalSize slack after the NUL, odd length
        assert_eq!(from_unicode_text(&bytes), "héllo 😀\r\nworld");
        assert_eq!(from_unicode_text(&[0x41, 0, 0x42]), "A");
        assert_eq!(from_unicode_text(&[]), "");
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn drop_files_has_the_dropfiles_header_and_a_double_nul_list() {
        let bytes = drop_files(&[wide(r"C:\a.txt"), wide(r"C:\b")]).unwrap();
        assert_eq!(bytes[..4], 20u32.to_le_bytes());
        assert_eq!(bytes[4..16], [0; 12]);
        assert_eq!(bytes[16..20], 1u32.to_le_bytes());
        let list: Vec<u16> = bytes[20..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u16::from_le_bytes(pair))
            .collect();
        let mut expected = wide(r"C:\a.txt");
        expected.push(0);
        expected.extend(wide(r"C:\b"));
        expected.extend([0, 0]);
        assert_eq!(list, expected);
    }

    #[test]
    fn drop_files_rejects_empty_lists_and_bad_paths() {
        assert_eq!(drop_files::<Vec<u16>>(&[]), None);
        assert_eq!(drop_files(&[wide("")]), None);
        assert_eq!(drop_files(&[vec![0x41, 0, 0x42]]), None);
    }

    #[test]
    fn only_single_components_are_plain_file_names() {
        for good in ["a.txt", "Résumé (final).docx", "x", ".hidden"] {
            assert!(is_plain_file_name(good), "{good}");
        }
        for bad in [
            "",
            ".",
            "..",
            "a/b",
            r"a\b",
            "C:x",
            "a?",
            "a\0b",
            "trailing.",
            "NUL.txt",
        ] {
            assert!(!is_plain_file_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn only_our_paste_folder_names_are_recognised() {
        for ours in [
            "paste-0",
            "paste-42",
            "paste-9f86d081884c7d659a2feaa0c55ad015",
        ] {
            assert!(is_paste_dir_name(ours), "{ours}");
        }
        for other in [
            "paste-",
            "paste--1",
            "paste-1.a",
            "Paste-1",
            "other",
            "paste",
        ] {
            assert!(!is_paste_dir_name(other), "{other}");
        }
        assert_eq!(paste_dir_name([0xab; 16]).len(), "paste-".len() + 32);
        assert!(is_paste_dir_name(&paste_dir_name([0; 16])));
    }

    #[test]
    fn a_new_paste_folder_has_a_random_name_and_survives_a_name_clash() {
        let root = tempfile::tempdir().unwrap();
        let first = claim_paste_dir(root.path(), || Ok([1; 16])).unwrap();
        let mut calls = 0;
        let second = claim_paste_dir(root.path(), || {
            calls += 1;
            Ok([if calls == 1 { 1 } else { 2 }; 16])
        })
        .unwrap();
        assert_ne!(first, second);
        assert_eq!(calls, 2, "the clash was retried with a new name");
        let a = claim_paste_dir(root.path(), os_random).unwrap();
        let b = claim_paste_dir(root.path(), os_random).unwrap();
        assert_ne!(a, b);
        let always_taken = claim_paste_dir(root.path(), || Ok([1; 16]));
        assert!(
            always_taken.is_err(),
            "gives up rather than looping forever"
        );
    }

    #[test]
    fn cleanup_removes_every_paste_folder_but_the_kept_one_and_nothing_else() {
        let root = tempfile::tempdir().unwrap();
        let old = claim_paste_dir(root.path(), || Ok([1; 16])).unwrap();
        std::fs::write(old.join("secret.txt"), b"x").unwrap();
        let legacy = root.path().join("paste-7");
        std::fs::create_dir(&legacy).unwrap();
        let keep = claim_paste_dir(root.path(), || Ok([2; 16])).unwrap();
        let other = root.path().join("keep-me");
        std::fs::create_dir(&other).unwrap();
        let file = root.path().join("paste-file");
        std::fs::write(&file, b"not a folder").unwrap();

        assert_eq!(
            remove_paste_dirs(root.path(), std::slice::from_ref(&keep)),
            2
        );
        assert!(!old.exists() && !legacy.exists());
        assert!(keep.is_dir() && other.is_dir() && file.is_file());

        assert_eq!(
            remove_paste_dirs(root.path(), &[]),
            1,
            "the next-start cleanup"
        );
        assert!(!keep.exists() && other.is_dir());
        assert_eq!(remove_paste_dirs(&root.path().join("missing"), &[]), 0);
    }

    #[test]
    fn listed_cleanup_removes_only_the_listed_folders() {
        let root = tempfile::tempdir().unwrap();
        let secret = claim_paste_dir(root.path(), || Ok([1; 16])).unwrap();
        std::fs::write(secret.join("secret.txt"), b"x").unwrap();
        // The folder a plain file item's persistent clipboard still points to.
        let plain = claim_paste_dir(root.path(), || Ok([2; 16])).unwrap();
        let other = root.path().join("keep-me");
        std::fs::create_dir(&other).unwrap();
        let r = root.path().to_path_buf();
        let mut list = ListedPasteDirs::new();
        for dir in [&secret, &other, &r.join("missing")] {
            list.add(&r, dir);
        }
        assert_eq!(remove_listed_paste_dirs(list.take(u64::MAX)), []);
        assert_eq!(list.dirs, []);
        assert!(!secret.exists());
        assert!(plain.is_dir() && other.is_dir(), "not on the list");
    }

    /// PRIVACY-6: the root comes with the folder, so a packaged build (a root other than
    /// `%TEMP%\Snipdeck`) is cleaned too, and a folder that could not go is not forgotten.
    #[test]
    fn listed_cleanup_uses_the_folders_own_root_and_keeps_what_it_could_not_remove() {
        let profile = tempfile::tempdir().unwrap();
        let root = profile.path().join("Snipdeck paste files");
        std::fs::create_dir(&root).unwrap();
        let secret = claim_paste_dir(&root, || Ok([3; 16])).unwrap();
        std::fs::write(secret.join("secret.txt"), b"x").unwrap();
        let mut list = ListedPasteDirs::new();
        list.add(&root, &secret);
        let in_use = remove_listed_paste_dirs_with(list.take(u64::MAX), |_| false);
        assert_eq!(in_use.len(), 1, "a folder that is in use");
        list.put_back(in_use);
        assert_eq!(list.dirs.len(), 1, "stays listed for the next attempt");
        assert_eq!(remove_listed_paste_dirs(list.take(u64::MAX)), []);
        assert!(!secret.exists() && list.dirs.is_empty());
    }

    #[test]
    fn listed_cleanup_leaves_the_folders_made_later() {
        let root = tempfile::tempdir().unwrap();
        let first = claim_paste_dir(root.path(), || Ok([1; 16])).unwrap();
        let second = claim_paste_dir(root.path(), || Ok([2; 16])).unwrap();
        let mut list = ListedPasteDirs::new();
        list.add(root.path(), &first);
        let due = list.made();
        list.add(root.path(), &second);
        assert_eq!(remove_listed_paste_dirs(list.take(due)), []);
        assert!(!first.exists() && second.is_dir());
        assert_eq!(list.made(), 2, "a number is never given again");
        assert_eq!(remove_listed_paste_dirs(list.take(list.made())), []);
        assert!(!second.exists());
    }

    /// The clipboard put back after a paste still names the files of an earlier copy.
    #[test]
    fn a_paste_leaves_the_folder_of_the_files_on_the_clipboard_it_puts_back() {
        let root = tempfile::tempdir().unwrap();
        let age = |dir: &std::path::Path, seconds: u64| {
            let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
            std::fs::File::open(dir)
                .unwrap()
                .set_modified(time)
                .unwrap();
        };
        let copied = claim_paste_dir(root.path(), || Ok([1; 16])).unwrap();
        let older = claim_paste_dir(root.path(), || Ok([2; 16])).unwrap();
        let newest = claim_paste_dir(root.path(), || Ok([3; 16])).unwrap();
        age(&copied, 1_000);
        age(&older, 2_000);
        age(&newest, 3_000);
        let paths: Vec<Vec<u16>> = [
            copied.join("a.txt"),
            copied.join("b.txt"),
            // Not in a paste folder: the user's own file, copied along.
            root.path().join("mine.txt"),
        ]
        .iter()
        .map(|path| wide(path.to_str().unwrap()))
        .collect();
        let dropped = drop_files(&paths).unwrap();
        let keep = paste_dirs_in_use(root.path(), Some(&dropped));
        assert_eq!(remove_paste_dirs(root.path(), &keep), 1);
        assert!(copied.is_dir() && newest.is_dir() && !older.exists());
    }

    #[test]
    fn cleanup_zeroes_a_pasted_file_before_it_is_deleted() {
        let root = tempfile::tempdir().unwrap();
        let dir = claim_paste_dir(root.path(), || Ok([1; 16])).unwrap();
        let file = dir.join("secret.txt");
        std::fs::write(&file, b"top secret bytes").unwrap();
        // A second name for the same data stands for a reader that still has it, and survives the
        // deletion of the folder: what it sees afterwards is what a recovery tool would see.
        let alias = root.path().join("alias");
        std::fs::hard_link(&file, &alias).unwrap();

        assert_eq!(remove_paste_dirs(root.path(), &[]), 1);
        assert!(!dir.exists());
        assert_eq!(std::fs::read(&alias).unwrap(), vec![0_u8; 16]);
    }

    /// The walk the Windows snapshot makes over `(format, size)` pairs, with its rules.
    fn walk(limit: usize, offered: &[(u32, usize)]) -> (Vec<u32>, bool) {
        let mut budget = SnapshotBudget::new(limit);
        let mut kept = Vec::new();
        for &(format, size) in offered {
            if is_unkeepable_format(format) {
                budget.missed_softly();
            } else if !is_memory_format(format) || size == 0 {
                // Rebuilt by Windows, or nothing in it.
            } else if size <= budget.room() {
                budget.took(size);
                kept.push(format);
            } else {
                budget.missed();
            }
        }
        (kept, budget.incomplete())
    }

    #[test]
    fn a_snapshot_that_leaves_a_format_out_says_so() {
        const MIB: usize = 1024 * 1024;
        // A big screenshot: the PNG fits, then the 59 MB DIB does not.
        let (kept, incomplete) = walk(64 * MIB, &[(0xC0F0, 10 * MIB), (8, 59 * MIB), (17, MIB)]);
        assert_eq!(kept, [0xC0F0, 17]);
        assert!(incomplete, "the DIB is gone, so Paint would paste nothing");
        // A metafile on its own is a loss: nothing else of the clipboard was kept.
        assert!(
            walk(64 * MIB, &[(14, 500), (3, 500)]).1,
            "an enhanced metafile and nothing else"
        );
        assert!(
            walk(64 * MIB, &[(13, 0), (14, 500)]).1,
            "an empty text is no text"
        );
        // Word, Excel and Outlook: the metafile comes with text, RTF and HTML that are kept.
        let (kept, incomplete) = walk(
            64 * MIB,
            &[
                (1, 40),
                (13, 80),
                (0xC0A1, 900),
                (0xC0A2, 1200),
                (14, 5000),
                (3, 90),
            ],
        );
        assert_eq!(kept, [1, 13, 0xC0A1, 0xC0A2]);
        assert!(
            !incomplete,
            "the metafile is not a reason to skip the restore"
        );
        // A format too big to keep is a loss whatever else was kept.
        assert!(walk(100, &[(13, 20), (0xC0A1, 900), (14, 5)]).1);
        // Everything fits; Windows rebuilds CF_BITMAP and CF_PALETTE; an empty format is no loss.
        let (kept, incomplete) = walk(64 * MIB, &[(13, 20), (8, 100), (2, 4), (9, 4), (1, 0)]);
        assert_eq!(kept, [13, 8]);
        assert!(!incomplete);
        // Exactly the limit still fits.
        assert!(!walk(100, &[(13, 100)]).1);
        assert!(walk(100, &[(13, 101)]).1);
    }

    #[test]
    fn the_newest_paste_folder_is_the_one_a_paste_keeps() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(newest_paste_dir(root.path()), None);
        let old = claim_paste_dir(root.path(), || Ok([1; 16])).unwrap();
        let new = claim_paste_dir(root.path(), || Ok([2; 16])).unwrap();
        let other = root.path().join("newer-but-not-ours");
        std::fs::create_dir(&other).unwrap();
        let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        let set = |dir: &std::path::Path, secs: u64| {
            // Windows opens a directory for writing only with backup semantics; Unix opens it
            // read-only.
            let mut options = std::fs::OpenOptions::new();
            #[cfg(windows)]
            {
                use std::os::windows::fs::OpenOptionsExt;
                options.write(true).custom_flags(0x0200_0000); // FILE_FLAG_BACKUP_SEMANTICS
            }
            #[cfg(not(windows))]
            options.read(true);
            options
                .open(dir)
                .unwrap()
                .set_modified(t + std::time::Duration::from_secs(secs))
                .unwrap();
        };
        set(&old, 0);
        set(&new, 10);
        set(&other, 20);
        assert_eq!(newest_paste_dir(root.path()), Some(new.clone()));
        // The paste sequence: keep the newest, drop the rest, then claim a fresh one.
        let keep = paste_dirs_in_use(root.path(), None);
        assert_eq!(remove_paste_dirs(root.path(), &keep), 1);
        assert!(new.is_dir() && !old.exists() && other.is_dir());
    }

    fn encode_png(width: u32, height: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(data).unwrap();
        writer.finish().unwrap();
        out
    }

    fn u32_at(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn dib_header_describes_a_bottom_up_24_bit_bitmap() {
        let png = encode_png(3, 2, png::ColorType::Rgb, &[0; 18]);
        let dib = png_to_dib(&png).unwrap();
        assert_eq!(u32_at(&dib, 0), 40);
        assert_eq!(u32_at(&dib, 4), 3);
        assert_eq!(u32_at(&dib, 8), 2); // positive height: bottom-up
        assert_eq!(dib[12..14], 1u16.to_le_bytes());
        assert_eq!(dib[14..16], 24u16.to_le_bytes());
        assert_eq!(u32_at(&dib, 16), 0); // BI_RGB
        // 3 px * 3 bytes = 9, padded to 12 per row.
        assert_eq!(u32_at(&dib, 20), 24);
        assert_eq!(dib.len(), 40 + 24);
    }

    #[test]
    fn dib_rows_are_bottom_up_bgr_and_padded() {
        // Row 0 (top): red, green. Row 1 (bottom): blue, white.
        let rgb = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255];
        let dib = png_to_dib(&encode_png(2, 2, png::ColorType::Rgb, &rgb)).unwrap();
        let pixels = &dib[40..];
        // First stored row is the bottom one: blue then white, then 2 bytes of padding.
        assert_eq!(pixels[..8], [255, 0, 0, 255, 255, 255, 0, 0]);
        assert_eq!(pixels[8..16], [0, 0, 255, 0, 255, 0, 0, 0]);
    }

    #[test]
    fn dib_composites_transparency_over_white() {
        // Transparent black, opaque black, half-transparent red.
        let rgba = [0, 0, 0, 0, 0, 0, 0, 255, 255, 0, 0, 128];
        let dib = png_to_dib(&encode_png(3, 1, png::ColorType::Rgba, &rgba)).unwrap();
        assert_eq!(dib[40..49], [255, 255, 255, 0, 0, 0, 127, 127, 255]);
    }

    #[test]
    fn dib_accepts_gray_images() {
        let dib = png_to_dib(&encode_png(1, 1, png::ColorType::Grayscale, &[200])).unwrap();
        assert_eq!(dib[40..43], [200, 200, 200]);
        let dib = png_to_dib(&encode_png(1, 1, png::ColorType::GrayscaleAlpha, &[0, 0])).unwrap();
        assert_eq!(dib[40..43], [255, 255, 255]);
    }

    #[test]
    fn invalid_png_has_no_dib() {
        assert_eq!(png_to_dib(b"not a png"), None);
        assert_eq!(png_to_dib(&[]), None);
    }

    fn decode_png(bytes: &[u8]) -> (u32, u32, png::ColorType, Vec<u8>) {
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        buf.truncate(info.buffer_size());
        (info.width, info.height, info.color_type, buf)
    }

    #[test]
    fn dib_round_trips_through_png_for_1x1_odd_and_even_widths() {
        let cases: [(u32, u32); 4] = [(1, 1), (3, 2), (4, 3), (5, 1)];
        for (w, h) in cases {
            let rgb: Vec<u8> = (0..u8::try_from(w * h * 3).unwrap())
                .map(|i| i.wrapping_mul(7).wrapping_add(3))
                .collect();
            let png = encode_png(w, h, png::ColorType::Rgb, &rgb);
            let back = dib_to_png(&png_to_dib(&png).unwrap()).unwrap();
            let (bw, bh, color, pixels) = decode_png(&back);
            assert_eq!((bw, bh, color), (w, h, png::ColorType::Rgb), "{w}x{h}");
            assert_eq!(pixels, rgb, "{w}x{h}");
        }
    }

    #[test]
    fn dib_round_trip_of_alpha_is_composited_over_white() {
        // png_to_dib drops alpha over white, so that is what comes back; opaque pixels are exact.
        let rgba = [10, 20, 30, 255, 0, 0, 0, 0, 255, 0, 0, 128];
        let png = encode_png(3, 1, png::ColorType::Rgba, &rgba);
        let (w, h, _, pixels) = decode_png(&dib_to_png(&png_to_dib(&png).unwrap()).unwrap());
        assert_eq!((w, h), (3, 1));
        assert_eq!(pixels, [10, 20, 30, 255, 255, 255, 255, 127, 127]);
    }

    #[test]
    fn dib_to_png_reads_top_down_and_bitfields() {
        // 2x1, 32 bit, BI_BITFIELDS in a 40-byte header, masks after it, top-down (-1 height).
        let mut dib = Vec::new();
        dib.extend_from_slice(&40u32.to_le_bytes());
        dib.extend_from_slice(&2i32.to_le_bytes());
        dib.extend_from_slice(&(-1i32).to_le_bytes());
        dib.extend_from_slice(&1u16.to_le_bytes());
        dib.extend_from_slice(&32u16.to_le_bytes());
        dib.extend_from_slice(&3u32.to_le_bytes());
        dib.extend_from_slice(&[0; 20]);
        for mask in [0x00FF_0000u32, 0x0000_FF00, 0x0000_00FF] {
            dib.extend_from_slice(&mask.to_le_bytes());
        }
        // Pixels as B, G, R, X: red then blue.
        dib.extend_from_slice(&[0, 0, 255, 0, 255, 0, 0, 0]);
        let (w, h, color, pixels) = decode_png(&dib_to_png(&dib).unwrap());
        assert_eq!((w, h, color), (2, 1, png::ColorType::Rgb));
        assert_eq!(pixels, [255, 0, 0, 0, 0, 255]);
    }

    #[test]
    fn a_bitmap_whose_alpha_was_never_filled_in_is_opaque() {
        let dib = v5_with_alpha(&[[30, 20, 10, 0], [1, 2, 3, 0]]);
        let (_, _, _, pixels) = decode_png(&dib_to_png(&dib).unwrap());
        assert_eq!(pixels, [10, 20, 30, 255, 3, 2, 1, 255]);
        // One visible pixel, and the rest is transparent on purpose.
        let dib = v5_with_alpha(&[[30, 20, 10, 0], [1, 2, 3, 1]]);
        let (_, _, _, pixels) = decode_png(&dib_to_png(&dib).unwrap());
        assert_eq!(pixels, [10, 20, 30, 0, 3, 2, 1, 1]);
    }

    #[test]
    fn a_picture_is_read_in_the_form_its_program_put_there() {
        // CF_BITMAP, CF_DIB, CF_DIBV5 and a registered format.
        assert_eq!(dibs_in_order([2, 8, 17, 0xC001]), [8, 17]);
        assert_eq!(dibs_in_order([17, 0xC001, 8, 2]), [17, 8]);
        assert_eq!(dibs_in_order([13]), Vec::<u32>::new());
    }

    #[test]
    fn ole_plumbing_is_not_snapshotted() {
        for name in [
            "Link Source",
            "DataObject",
            "ole private data",
            "Embed Source",
        ] {
            assert!(is_ole_plumbing(name), "{name}");
        }
        for name in ["HTML Format", "Rich Text Format", "PNG", "Biff12", ""] {
            assert!(!is_ole_plumbing(name), "{name}");
        }
    }

    #[test]
    fn a_second_copy_leaves_the_pasted_files_of_a_running_one() {
        let base = tempfile::tempdir().unwrap();
        let ids = ["a", "b", "c"].map(|c| c.repeat(32));
        let [own, running, gone] = &ids;
        let dir = |root: &std::path::Path| {
            std::fs::create_dir_all(root).unwrap();
            let dir = claim_paste_dir(root, os_random).unwrap();
            std::fs::write(dir.join("a.txt"), b"x").unwrap();
            dir
        };
        let mine = dir(&instance_paste_root(base.path(), own));
        let theirs = dir(&instance_paste_root(base.path(), running));
        let left = dir(&instance_paste_root(base.path(), gone));
        let legacy = dir(base.path());
        let foreign = base.path().join("notes");
        std::fs::create_dir(&foreign).unwrap();
        let removed = remove_left_paste_files(base.path(), own, |id| id == running);
        assert_eq!(removed, 3);
        assert!(theirs.join("a.txt").is_file(), "still on its clipboard");
        assert!(!mine.exists() && !left.exists() && !legacy.exists());
        assert!(!instance_paste_root(base.path(), gone).exists());
        assert!(foreign.exists(), "not ours");
    }

    /// A `BITMAPV5HEADER` bitmap one row high, 32 bit, `BI_BITFIELDS` with an alpha mask, with
    /// these B G R A pixels.
    fn v5_with_alpha(pixels: &[[u8; 4]]) -> Vec<u8> {
        let mut dib = vec![0u8; 124];
        dib[0..4].copy_from_slice(&124u32.to_le_bytes());
        dib[4..8].copy_from_slice(&i32::try_from(pixels.len()).unwrap().to_le_bytes());
        dib[8..12].copy_from_slice(&1i32.to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&32u16.to_le_bytes());
        dib[16..20].copy_from_slice(&3u32.to_le_bytes());
        for (at, mask) in [
            (40, 0x00FF_0000u32),
            (44, 0x0000_FF00),
            (48, 0x0000_00FF),
            (52, 0xFF00_0000),
        ] {
            dib[at..at + 4].copy_from_slice(&mask.to_le_bytes());
        }
        dib.extend_from_slice(pixels.as_flattened());
        dib
    }

    #[test]
    fn dib_to_png_keeps_alpha_when_a_mask_names_it() {
        let dib = v5_with_alpha(&[[30, 20, 10, 128]]);
        let (_, _, color, pixels) = decode_png(&dib_to_png(&dib).unwrap());
        assert_eq!(color, png::ColorType::Rgba);
        assert_eq!(pixels, [10, 20, 30, 128]);
    }

    #[test]
    fn dib_to_png_rejects_truncated_and_oversized() {
        let png = encode_png(4, 4, png::ColorType::Rgb, &[9; 48]);
        let dib = png_to_dib(&png).unwrap();
        assert!(dib_to_png(&dib[..dib.len() - 1]).is_none());
        assert!(dib_to_png(&dib[..30]).is_none());
        assert!(dib_to_png(&[]).is_none());
        // The header claims 30000 x 30000 pixels: refused from the header, before any allocation.
        let mut huge = dib[..40].to_vec();
        huge[4..8].copy_from_slice(&30_000i32.to_le_bytes());
        huge[8..12].copy_from_slice(&30_000i32.to_le_bytes());
        assert!(dib_to_png(&huge).is_none());
        // A small image over a small limit.
        assert!(dib_to_png_within(&dib, 10).is_none());
        assert!(dib_to_png_within(&dib, DIB_DECODE_LIMIT).is_some());
    }

    #[test]
    fn parse_drop_files_round_trips_drop_files() {
        let names = [
            "C:\\a\\b.txt",
            "D:\\Ünï cödé\\日本語.png",
            "E:\\x y\\😀.bin",
        ];
        let wide: Vec<Vec<u16>> = names.iter().map(|n| n.encode_utf16().collect()).collect();
        let bytes = drop_files(&wide).unwrap();
        assert_eq!(parse_drop_files(&bytes), names);
    }

    #[test]
    fn parse_drop_files_survives_bad_input() {
        assert_eq!(parse_drop_files(&[]), Vec::<String>::new());
        assert_eq!(parse_drop_files(&[1, 2, 3]), Vec::<String>::new());
        // pFiles pointing past the end.
        let mut bytes = drop_files(&[[0x41u16]]).unwrap();
        bytes[0..4].copy_from_slice(&999u32.to_le_bytes());
        assert_eq!(parse_drop_files(&bytes), Vec::<String>::new());
        // A list without its final terminator still yields what is complete.
        let mut bytes = drop_files(&[[0x41u16], [0x42u16]]).unwrap();
        bytes.truncate(bytes.len() - 2);
        assert_eq!(parse_drop_files(&bytes), ["A", "B"]);
        // The narrow (ANSI) form.
        let mut narrow = drop_files(&[[0x41u16]]).unwrap()[..20].to_vec();
        narrow[16..20].copy_from_slice(&0i32.to_le_bytes());
        narrow.extend_from_slice(b"C:\\x.txt\0\0");
        assert_eq!(parse_drop_files(&narrow), ["C:\\x.txt"]);
    }

    /// A 40-byte-header DIB of `width` x 1, `bits` per pixel, with `compression`, `colors_used`
    /// and then `after` (masks, colour table, pixels).
    fn small_dib(
        width: i32,
        height: i32,
        bits: u16,
        compression: u32,
        colors_used: u32,
    ) -> Vec<u8> {
        let mut dib = Vec::new();
        dib.extend_from_slice(&40u32.to_le_bytes());
        dib.extend_from_slice(&width.to_le_bytes());
        dib.extend_from_slice(&height.to_le_bytes());
        dib.extend_from_slice(&1u16.to_le_bytes());
        dib.extend_from_slice(&bits.to_le_bytes());
        dib.extend_from_slice(&compression.to_le_bytes());
        dib.extend_from_slice(&[0; 12]);
        dib.extend_from_slice(&colors_used.to_le_bytes());
        dib.extend_from_slice(&[0; 4]);
        dib
    }

    #[test]
    fn dib_to_png_refuses_overflowing_and_negative_extremes() {
        for (w, h) in [
            (i32::MAX, i32::MAX),
            (i32::MAX, 1),
            (1, i32::MAX),
            (1, i32::MIN),
            (0, 1),
            (-1, 1),
            (1, 0),
        ] {
            let mut dib = small_dib(w, h, 24, 0, 0);
            dib.extend_from_slice(&[0; 16]);
            assert_eq!(dib_to_png(&dib), None, "{w}x{h}");
        }
    }

    #[test]
    fn dib_to_png_reads_16_bit_pixels() {
        // BI_RGB is 5-5-5: pure red is 0x7C00, pure blue 0x001F.
        let mut dib = small_dib(2, 1, 16, 0, 0);
        dib.extend_from_slice(&[0x00, 0x7C, 0x1F, 0x00]);
        let (w, _, color, pixels) = decode_png(&dib_to_png(&dib).unwrap());
        assert_eq!((w, color), (2, png::ColorType::Rgb));
        assert_eq!(pixels, [255, 0, 0, 0, 0, 255]);
        // BI_BITFIELDS 5-6-5: green 0x07E0.
        let mut dib = small_dib(1, 1, 16, 3, 0);
        for mask in [0xF800u32, 0x07E0, 0x001F] {
            dib.extend_from_slice(&mask.to_le_bytes());
        }
        dib.extend_from_slice(&[0xE0, 0x07, 0, 0]);
        let (_, _, _, pixels) = decode_png(&dib_to_png(&dib).unwrap());
        assert_eq!(pixels, [0, 255, 0]);
    }

    #[test]
    fn dib_to_png_reads_a_bi_rgb_v5_header_as_opaque() {
        // The alpha byte of 32-bit BI_RGB pixels is unused, even in a V5 header.
        let mut dib = vec![0u8; 124];
        dib[0..4].copy_from_slice(&124u32.to_le_bytes());
        dib[4..8].copy_from_slice(&1i32.to_le_bytes());
        dib[8..12].copy_from_slice(&1i32.to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&32u16.to_le_bytes());
        dib.extend_from_slice(&[30, 20, 10, 0]); // B G R, unused
        let (_, _, color, pixels) = decode_png(&dib_to_png(&dib).unwrap());
        assert_eq!(color, png::ColorType::Rgb);
        assert_eq!(pixels, [10, 20, 30]);
    }

    #[test]
    fn dib_to_png_skips_a_colour_table_before_the_pixels() {
        let mut dib = small_dib(1, 1, 24, 0, 2);
        dib.extend_from_slice(&[9; 8]); // two table entries
        dib.extend_from_slice(&[3, 2, 1, 0]); // B G R + padding
        let (_, _, _, pixels) = decode_png(&dib_to_png(&dib).unwrap());
        assert_eq!(pixels, [1, 2, 3]);
        // A table the bytes do not hold is truncated input.
        assert_eq!(dib_to_png(&small_dib(1, 1, 24, 0, 2)), None);
    }

    #[test]
    fn parse_drop_files_handles_odd_lengths_and_a_low_offset() {
        // An odd trailing byte after the last complete path is ignored.
        let mut bytes = drop_files(&[[0x41u16]]).unwrap();
        bytes.truncate(bytes.len() - 2);
        bytes.push(0x42);
        assert_eq!(parse_drop_files(&bytes), ["A"]);
        // pFiles inside the header itself is not a list.
        let mut bytes = drop_files(&[[0x41u16]]).unwrap();
        for low in [0u32, 4, 19] {
            bytes[0..4].copy_from_slice(&low.to_le_bytes());
            assert_eq!(parse_drop_files(&bytes), Vec::<String>::new(), "{low}");
        }
    }

    #[test]
    fn clip_files_refuses_more_than_the_file_limit() {
        let few: Vec<Vec<u16>> = (0..3).map(|i| vec![0x41 + i]).collect();
        assert_eq!(
            clip_files(&drop_files(&few).unwrap()),
            ClipFiles::Files(vec!["A".into(), "B".into(), "C".into()])
        );
        let many: Vec<Vec<u16>> = (0..=MAX_DROP_FILES).map(|_| vec![0x41]).collect();
        assert_eq!(clip_files(&drop_files(&many).unwrap()), ClipFiles::TooMany);
        let at_limit: Vec<Vec<u16>> = (0..MAX_DROP_FILES).map(|_| vec![0x41]).collect();
        assert!(matches!(
            clip_files(&drop_files(&at_limit).unwrap()),
            ClipFiles::Files(f) if f.len() == MAX_DROP_FILES
        ));
    }

    #[test]
    fn duplicate_names_get_a_counter_before_the_extension() {
        assert_eq!(
            distinct_names(&[
                "a.txt",
                "A.TXT",
                "b",
                "b",
                "a.txt",
                "a (2).txt",
                ".env",
                ".env"
            ]),
            [
                "a.txt",
                "A (2).TXT",
                "b",
                "b (2)",
                "a (3).txt",
                "a (2) (2).txt",
                ".env",
                ".env (2)"
            ]
        );
        assert_eq!(distinct_names::<&str>(&[]), Vec::<String>::new());
    }

    #[test]
    fn over_white_endpoints() {
        assert_eq!(over_white(0, 0), 255);
        assert_eq!(over_white(0, 255), 0);
        assert_eq!(over_white(77, 255), 77);
        assert_eq!(over_white(255, 128), 255);
    }

    fn untouched() -> RestoreCheck {
        RestoreCheck {
            same_write: true,
            never_emptied: true,
            still_owner: true,
            sequence: 7,
            own_sequence: 7,
        }
    }

    #[test]
    fn restore_only_over_our_own_unchanged_content() {
        assert!(untouched().unchanged());
        let newer_write = RestoreCheck {
            same_write: false,
            ..untouched()
        };
        let emptied = RestoreCheck {
            never_emptied: false,
            ..untouched()
        };
        let other_owner = RestoreCheck {
            still_owner: false,
            ..untouched()
        };
        let format_added = RestoreCheck {
            sequence: 8,
            ..untouched()
        };
        for changed in [newer_write, emptied, other_owner, format_added] {
            assert!(!changed.unchanged(), "{changed:?}");
        }
    }

    /// CRC-32 (IEEE), for hand-built PNG chunks.
    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = !0u32;
        for &byte in bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    fn chunk(kind: [u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = u32::try_from(data.len()).unwrap().to_be_bytes().to_vec();
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
        out
    }

    /// A PNG whose header claims `width` x `height` RGBA, followed by a tiny, truncated IDAT.
    fn png_claiming(width: u32, height: u32) -> Vec<u8> {
        let mut ihdr = width.to_be_bytes().to_vec();
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA, deflate, no filter, no interlace
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        out.extend(chunk(*b"IHDR", &ihdr));
        out.extend(chunk(*b"IDAT", &[0x78, 0x9C, 0x01, 0x00]));
        out.extend(chunk(*b"IEND", &[]));
        out
    }

    #[test]
    fn a_huge_header_is_refused_before_anything_is_allocated() {
        // 60000 x 60000 RGBA would be 14.4 GB; this must return, not abort.
        assert_eq!(png_to_dib(&png_claiming(60_000, 60_000)), None);
        assert_eq!(
            png_to_dib(&png_claiming(u32::MAX >> 1, u32::MAX >> 1)),
            None
        );
    }

    #[test]
    fn the_huge_header_reaches_the_size_check() {
        // Otherwise the test above would pass only because the PNG is malformed.
        let png = png_claiming(60_000, 60_000);
        let reader = png::Decoder::new(std::io::Cursor::new(&png[..]))
            .read_info()
            .unwrap();
        assert_eq!(reader.info().size(), (60_000, 60_000));
        assert!(reader.output_buffer_size().unwrap() > DIB_DECODE_LIMIT);
    }

    #[test]
    fn the_limit_is_inclusive() {
        // 4 x 4 RGBA: 64 decoded bytes (+ filter bytes per the decoder's buffer size); the DIB
        // is 40 + 4 rows * 12 bytes = 88 bytes, the larger of the two.
        let png = encode_png(4, 4, png::ColorType::Rgba, &[9; 64]);
        assert_eq!(dib_size(4, 4), Some(88));
        assert!(png_to_dib_within(&png, 88).is_some());
        assert_eq!(png_to_dib_within(&png, 87), None);
    }

    #[test]
    fn dib_size_rejects_dimensions_the_header_cannot_hold() {
        assert_eq!(dib_size(1, 1), Some(44));
        assert_eq!(dib_size(u32::MAX, 1), None);
        assert_eq!(dib_size(1, 1 << 31), None);
    }

    fn written(ledger: &mut OwnerLedger, sequence: u32) -> u64 {
        ledger.destroyed(); // our own EmptyClipboard notifies us first
        let generation = ledger.begin_write();
        ledger.wrote(sequence);
        generation
    }

    #[test]
    fn markers_stamped_by_our_restore_of_an_ordinary_copy_do_not_exclude_it() {
        let mut ledger = OwnerLedger::default();
        written(&mut ledger, 10);
        // The restore: our own empty, then the snapshot put back, closed at sequence 12.
        ledger.destroyed();
        ledger.begin_write();
        ledger.restored(false);
        ledger.wrote(12);
        assert!(!ledger.excludes(true, true, 12));
        // Nothing to exclude in the first place.
        assert!(!ledger.excludes(false, true, 12));
    }

    #[test]
    fn a_restore_of_a_copy_that_asked_to_be_left_out_stays_excluded() {
        let mut ledger = OwnerLedger::default();
        ledger.begin_write();
        ledger.restored(true);
        ledger.wrote(12);
        assert!(ledger.excludes(true, true, 12));
    }

    #[test]
    fn markers_on_anything_but_our_untouched_restore_exclude() {
        let mut ledger = OwnerLedger::default();
        ledger.begin_write();
        ledger.restored(false);
        ledger.wrote(12);
        // Another app copied since: it owns the clipboard, or the number moved, or it was
        // emptied.
        assert!(ledger.excludes(true, false, 12));
        assert!(ledger.excludes(true, true, 13));
        ledger.destroyed();
        assert!(ledger.excludes(true, true, 12));
        // A later write of ours (a paste) is not a restore.
        ledger.begin_write();
        ledger.wrote(14);
        assert!(ledger.excludes(true, true, 14));
    }

    #[test]
    fn a_write_untouched_since_is_restorable() {
        let mut ledger = OwnerLedger::default();
        let generation = written(&mut ledger, 10);
        assert!(ledger.check(generation, true, 10).unchanged());
    }

    #[test]
    fn any_change_of_the_sequence_number_after_the_write_is_someone_elses() {
        let mut ledger = OwnerLedger::default();
        let generation = written(&mut ledger, 10);
        assert!(!ledger.check(generation, true, 11).unchanged());
    }

    #[test]
    fn a_foreign_empty_clipboard_refuses_the_restore() {
        let mut ledger = OwnerLedger::default();
        let generation = written(&mut ledger, 10);
        ledger.destroyed();
        assert!(!ledger.check(generation, false, 11).unchanged());
        assert!(!ledger.check(generation, true, 10).unchanged());
    }

    #[test]
    fn a_refused_write_invalidates_the_previous_one() {
        let mut ledger = OwnerLedger::default();
        let first = written(&mut ledger, 10);
        // The next write emptied the clipboard, then Windows refused every format.
        ledger.destroyed();
        let second = ledger.begin_write();
        assert_ne!(first, second);
        assert!(!ledger.check(first, true, 10).unchanged());
    }

    #[test]
    fn a_restore_invalidates_the_write_it_restored() {
        let mut ledger = OwnerLedger::default();
        let generation = written(&mut ledger, 10);
        assert!(ledger.check(generation, true, 10).unchanged());
        written(&mut ledger, 12); // the restore is itself a write
        assert!(!ledger.check(generation, true, 12).unchanged());
    }
}
