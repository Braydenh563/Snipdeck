//! Clipboard change events for the Recent inbox (SPEC 5.6): what the listener reports and the
//! pure rule for the "keep me out of history" markers.
//!
//! The Windows listener lives in `windows::clipboard` (unverified on Windows until the owner
//! runs it); this module has the parts that run anywhere.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// One clipboard change, read on the clipboard thread.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipboardChange {
    /// The text on the clipboard; `None` when there is none, when the source asked to be left
    /// out (the text is then never read), or when the clipboard stayed busy.
    pub text: Option<String>,
    /// The HTML flavour, as a fragment without the `CF_HTML` header; only read next to text.
    pub html: Option<String>,
    /// The Rich Text Format flavour; only read next to text.
    pub rtf: Option<Vec<u8>>,
    /// The files copied in Explorer (`CF_HDROP`), when there is no text; empty if none, if
    /// the clipboard holds virtual files (Outlook attachments), or if there are too many.
    pub files: Vec<String>,
    /// A picture as PNG bytes, when there is neither text nor files.
    pub image: Option<Vec<u8>>,
    /// The executable that owns the clipboard, when it could be found.
    pub source_app: Option<String>,
    /// The source set `ExcludeClipboardContentFromMonitorProcessing` or
    /// `CanIncludeInClipboardHistory` = 0.
    pub excluded_format: bool,
    /// Snipdeck's own clipboard window wrote it.
    pub own: bool,
}

/// What a listener calls with each change (on the clipboard thread).
pub type ChangeSink = Box<dyn Fn(ClipboardChange) + Send>;

/// The on/off switch of a listener: it reads nothing while the switch is off, so a user who
/// has not opted in has no clipboard text read at all.
#[derive(Debug, Clone, Default)]
pub struct WatchGate(Arc<AtomicBool>);

impl WatchGate {
    /// A closed gate.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens or closes the gate.
    pub fn set(&self, open: bool) {
        self.0.store(open, Ordering::Release);
    }

    /// Whether changes are being collected.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// The HTML and RTF flavours of a text copy are passed on together up to this many bytes; over it
/// they are dropped (and wiped) and only the text goes on.
pub const MAX_RICH_BYTES: usize = 1024 * 1024;

/// The text of a copy with its formatted flavours (`ClipboardText::read_rich`).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct RichClip {
    /// `CF_UNICODETEXT`; `None` when there is none.
    pub text: Option<String>,
    /// The HTML flavour as a fragment without the `CF_HTML` header; only next to text.
    pub html: Option<String>,
    /// The Rich Text Format flavour; only next to text.
    pub rtf: Option<Vec<u8>>,
    /// The copy carries a "keep me out" marker (see [`excluded_by_markers`]); nothing was read.
    pub excluded: bool,
}

// The content may be a secret: never print it.
impl std::fmt::Debug for RichClip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RichClip")
            .field("text", &self.text.is_some())
            .field("html", &self.html.is_some())
            .field("rtf", &self.rtf.is_some())
            .field("excluded", &self.excluded)
            .finish()
    }
}

/// Turns the raw `CF_HTML` and RTF bytes into the flavours that travel with text: the HTML
/// fragment and the RTF bytes. Together over [`MAX_RICH_BYTES`] both are dropped; `CF_HTML` that
/// does not parse is dropped alone.
#[must_use]
pub fn rich_flavours(html: Option<&[u8]>, rtf: Option<&[u8]>) -> (Option<String>, Option<Vec<u8>>) {
    let size = html.map_or(0, <[u8]>::len) + rtf.map_or(0, <[u8]>::len);
    if size > MAX_RICH_BYTES {
        return (None, None);
    }
    (
        html.and_then(crate::cf_html::parse),
        rtf.map(<[u8]>::to_vec),
    )
}

/// The older marker (older `KeePass` and others): present means "viewers must ignore this".
pub const VIEWER_IGNORE_FORMAT: &str = "Clipboard Viewer Ignore";

/// Which "keep me out of history" markers are on the clipboard, read while it is open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Markers {
    /// `ExcludeClipboardContentFromMonitorProcessing` present (any value).
    pub exclude_from_monitoring: bool,
    /// `Clipboard Viewer Ignore` present (any value).
    pub viewer_ignore: bool,
    /// The value of `CanIncludeInClipboardHistory`, when present.
    pub can_include_in_history: Option<u32>,
}

/// Whether the markers on the clipboard say the content must stay out of history: either
/// presence marker, or `CanIncludeInClipboardHistory` present with the value 0.
#[must_use]
pub fn excluded_by_markers(markers: Markers) -> bool {
    markers.exclude_from_monitoring
        || markers.viewer_ignore
        || markers.can_include_in_history == Some(0)
}

/// The markers among the `formats` of a snapshot (format id and bytes), given the ids the
/// three markers are registered under (0: not registered, never matches).
#[must_use]
pub fn markers_in(
    formats: &[(u32, Vec<u8>)],
    exclude_monitor: u32,
    viewer_ignore: u32,
    history: u32,
) -> Markers {
    let has = |id: u32| id != 0 && formats.iter().any(|(format, _)| *format == id);
    Markers {
        exclude_from_monitoring: has(exclude_monitor),
        viewer_ignore: has(viewer_ignore),
        can_include_in_history: formats
            .iter()
            .find(|(format, _)| history != 0 && *format == history)
            .and_then(|(_, bytes)| dword(bytes)),
    }
}

/// The value of a `DWORD` format's bytes (little-endian); `None` for fewer than four bytes.
#[must_use]
pub fn dword(bytes: &[u8]) -> Option<u32> {
    let head: [u8; 4] = bytes.get(..4)?.try_into().ok()?;
    Some(u32::from_le_bytes(head))
}

#[cfg(test)]
mod tests {
    #[test]
    fn markers_are_found_among_a_snapshots_formats() {
        use super::{excluded_by_markers, markers_in};
        let plain = [(13, b"x".to_vec()), (0xC001, vec![1])];
        assert!(!excluded_by_markers(markers_in(
            &plain, 0xC010, 0xC011, 0xC012
        )));
        let kept = [(13, b"x".to_vec()), (0xC012, vec![1, 0, 0, 0])];
        assert!(!excluded_by_markers(markers_in(
            &kept, 0xC010, 0xC011, 0xC012
        )));
        for marked in [
            vec![(0xC010, vec![])],
            vec![(0xC011, vec![])],
            vec![(0xC012, vec![0, 0, 0, 0])],
        ] {
            assert!(excluded_by_markers(markers_in(
                &marked, 0xC010, 0xC011, 0xC012
            )));
        }
        // An unregistered id (0) is never a match.
        assert!(!excluded_by_markers(markers_in(&[(0, vec![])], 0, 0, 0)));
    }

    #[test]
    fn rich_flavours_cap_and_parse() {
        use super::{MAX_RICH_BYTES, rich_flavours};
        assert_eq!(rich_flavours(None, None), (None, None));
        let rtf = b"{\\rtf1 hi}";
        assert_eq!(rich_flavours(None, Some(rtf)), (None, Some(rtf.to_vec())));
        // Not CF_HTML: dropped alone.
        assert_eq!(
            rich_flavours(Some(b"junk"), Some(rtf)),
            (None, Some(rtf.to_vec()))
        );
        let big = vec![b'x'; MAX_RICH_BYTES];
        assert_eq!(rich_flavours(Some(&big), Some(rtf)), (None, None));
    }

    use super::*;

    #[test]
    fn the_markers_decide_exclusion() {
        // (monitor marker present, viewer-ignore present, history value, excluded)
        let cases = [
            (false, false, None, false),
            (false, false, Some(1), false),
            (false, false, Some(0), true),
            (true, false, None, true),
            (true, false, Some(1), true),
            (false, true, None, true),
            (false, true, Some(1), true),
            (true, true, Some(0), true),
        ];
        for (monitor, viewer_ignore, history, excluded) in cases {
            let markers = Markers {
                exclude_from_monitoring: monitor,
                viewer_ignore,
                can_include_in_history: history,
            };
            assert_eq!(
                excluded_by_markers(markers),
                excluded,
                "{monitor} {viewer_ignore} {history:?}"
            );
        }
    }

    #[test]
    fn the_older_viewer_ignore_marker_alone_excludes_a_change() {
        let markers = Markers {
            viewer_ignore: true,
            ..Markers::default()
        };
        assert!(excluded_by_markers(markers));
        assert_eq!(VIEWER_IGNORE_FORMAT, "Clipboard Viewer Ignore");
    }

    #[test]
    fn a_dword_needs_four_bytes() {
        assert_eq!(dword(&[0, 0, 0, 0]), Some(0));
        assert_eq!(dword(&[1, 0, 0, 0, 9]), Some(1));
        assert_eq!(dword(&[1, 0, 0]), None);
    }

    #[test]
    fn the_gate_starts_closed_and_is_shared_by_clones() {
        let gate = WatchGate::new();
        let other = gate.clone();
        assert!(!gate.is_open());
        other.set(true);
        assert!(gate.is_open());
    }
}
