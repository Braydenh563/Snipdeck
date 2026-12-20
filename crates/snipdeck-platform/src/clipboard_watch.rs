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
    /// The source asked to be left out (see [`excluded_by_markers`]).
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
    /// The value of `CanUploadToCloudClipboard`, when present.
    pub can_upload_to_cloud: Option<u32>,
    /// The copy was made on a browser's own password page ([`is_password_page`] of the
    /// [`SOURCE_URL_FORMAT`] a Chromium browser writes).
    pub from_password_page: bool,
}

/// The format a Chromium browser (Chrome, Edge, Brave, ...) adds to a copy made in a page: the
/// address of that page, as a narrow string (`ClipboardFormatType::InternalSourceUrlType` in
/// Chromium's `clipboard_format_type_win.cc`).
pub const SOURCE_URL_FORMAT: &str = "Chromium internal source URL";

/// The most of a [`SOURCE_URL_FORMAT`] that is read: the pages that matter have short addresses.
pub const SOURCE_URL_LIMIT: usize = 2048;

/// Whether the markers on the clipboard say the content must stay out of history: either
/// presence marker, `CanIncludeInClipboardHistory` or `CanUploadToCloudClipboard` present with
/// the value 0, or a copy made on a browser's password page.
///
/// Microsoft documents the two `Can…` formats as separate wishes (local history, and sync to
/// other devices). A source that forbids only the sync is still treated as a secret: Chromium
/// writes both as 0 for a password and for a private window and writes no other marker, and a
/// program that sets only the second has said the content is not for keeping around.
#[must_use]
pub fn excluded_by_markers(markers: Markers) -> bool {
    markers.exclude_from_monitoring
        || markers.viewer_ignore
        || markers.can_include_in_history == Some(0)
        || markers.can_upload_to_cloud == Some(0)
        || markers.from_password_page
}

/// The ids the marker formats are registered under (0: not registered, never matches).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MarkerIds {
    /// `ExcludeClipboardContentFromMonitorProcessing`.
    pub exclude_monitor: u32,
    /// [`VIEWER_IGNORE_FORMAT`].
    pub viewer_ignore: u32,
    /// `CanIncludeInClipboardHistory`.
    pub history: u32,
    /// `CanUploadToCloudClipboard`.
    pub cloud: u32,
    /// [`SOURCE_URL_FORMAT`].
    pub source_url: u32,
}

/// The markers among the `formats` of a snapshot (format id and bytes).
#[must_use]
pub fn markers_in(formats: &[(u32, Vec<u8>)], ids: MarkerIds) -> Markers {
    let bytes_of = |id: u32| {
        formats
            .iter()
            .find(|(format, _)| id != 0 && *format == id)
            .map(|(_, bytes)| bytes.as_slice())
    };
    Markers {
        exclude_from_monitoring: bytes_of(ids.exclude_monitor).is_some(),
        viewer_ignore: bytes_of(ids.viewer_ignore).is_some(),
        can_include_in_history: bytes_of(ids.history).and_then(dword),
        can_upload_to_cloud: bytes_of(ids.cloud).and_then(dword),
        from_password_page: bytes_of(ids.source_url).is_some_and(source_is_password_page),
    }
}

/// [`is_password_page`] of the bytes of a [`SOURCE_URL_FORMAT`]: the address ends at the first
/// NUL; bytes that are not UTF-8 name no page.
#[must_use]
pub fn source_is_password_page(bytes: &[u8]) -> bool {
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    std::str::from_utf8(&bytes[..end]).is_ok_and(is_password_page)
}

/// The schemes of a Chromium browser's own pages.
const BROWSER_SCHEMES: [&str; 5] = ["chrome", "edge", "brave", "vivaldi", "opera"];

/// Whether `url` is a browser's own page for saved passwords, where anything copied is a
/// credential: `chrome://password-manager/…`, `edge://wallet/…` (passwords and payment cards),
/// the older `…://settings/passwords` and `…://settings/autofill/passwords`, and Google's
/// `https://passwords.google.com`. A copy made with Ctrl+C on such a page carries none of the
/// exclusion formats (Chromium marks only its own Copy button), so the page is the only sign.
#[must_use]
pub fn is_password_page(url: &str) -> bool {
    let Some((scheme, rest)) = url.trim().split_once("://") else {
        return false;
    };
    let scheme = scheme.to_ascii_lowercase();
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.to_ascii_lowercase();
    let path = path.to_ascii_lowercase();
    if scheme == "https" {
        return host == "passwords.google.com";
    }
    if !BROWSER_SCHEMES.contains(&scheme.as_str()) {
        return false;
    }
    match host.as_str() {
        "password-manager" | "wallet" => true,
        "settings" => path.split('/').any(|part| part == "passwords"),
        _ => false,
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
        use super::MarkerIds;
        let ids = MarkerIds {
            exclude_monitor: 0xC010,
            viewer_ignore: 0xC011,
            history: 0xC012,
            cloud: 0xC013,
            source_url: 0xC014,
        };
        let plain = [(13, b"x".to_vec()), (0xC001, vec![1])];
        assert!(!excluded_by_markers(markers_in(&plain, ids)));
        // Explicitly allowed in history and in the cloud, copied on an ordinary page.
        let kept = [
            (13, b"x".to_vec()),
            (0xC012, vec![1, 0, 0, 0]),
            (0xC013, vec![1, 0, 0, 0]),
            (0xC014, b"https://example.com/login\0".to_vec()),
        ];
        assert!(!excluded_by_markers(markers_in(&kept, ids)));
        for marked in [
            vec![(0xC010, vec![])],
            vec![(0xC011, vec![])],
            vec![(0xC012, vec![0, 0, 0, 0])],
            vec![(0xC013, vec![0, 0, 0, 0])],
            vec![(0xC014, b"edge://wallet/passwords\0".to_vec())],
        ] {
            assert!(excluded_by_markers(markers_in(&marked, ids)), "{marked:?}");
        }
        // An unregistered id (0) is never a match.
        assert!(!excluded_by_markers(markers_in(
            &[(0, vec![])],
            MarkerIds::default()
        )));
    }

    /// #13 (owner, 2026-12-20): "an Edge password-manager copy (copy button and also Ctrl+C)
    /// showed in Recent". Chromium's Copy button writes exactly these two formats as DWORD 0
    /// (`ClipboardWin::WriteConfidentialDataForPassword`) and no presence marker.
    #[test]
    fn a_chromium_password_copy_is_excluded_by_either_of_its_two_formats() {
        for (history, cloud) in [(Some(0), Some(0)), (None, Some(0)), (Some(1), Some(0))] {
            let markers = Markers {
                can_include_in_history: history,
                can_upload_to_cloud: cloud,
                ..Markers::default()
            };
            assert!(excluded_by_markers(markers), "{history:?} {cloud:?}");
        }
        let allowed = Markers {
            can_include_in_history: Some(1),
            can_upload_to_cloud: Some(1),
            ..Markers::default()
        };
        assert!(!excluded_by_markers(allowed));
    }

    #[test]
    fn a_copy_on_a_browsers_password_page_is_excluded_and_other_pages_are_not() {
        for page in [
            "chrome://password-manager/passwords",
            "chrome://password-manager/passwords/example.com",
            "edge://wallet/passwords",
            "edge://wallet/passwords?source=toolbar",
            "EDGE://Wallet/",
            "edge://settings/passwords",
            "edge://settings/autofill/passwords",
            "brave://settings/passwords#x",
            "chrome://settings/passwords/check",
            "https://passwords.google.com/",
            "https://passwords.google.com/options?ep=1",
        ] {
            assert!(is_password_page(page), "{page}");
        }
        for page in [
            "",
            "edge://settings/",
            "edge://settings/profiles",
            "chrome://history/",
            "https://example.com/passwords",
            "https://example.com/?next=chrome://password-manager/",
            "https://passwords.google.com.evil.example/",
            "http://passwords.google.com/",
            "file:///C:/wallet/passwords.txt",
            "wallet",
            "about:blank",
        ] {
            assert!(!is_password_page(page), "{page}");
        }
        // The format's bytes: a narrow string that ends at the first NUL.
        assert!(source_is_password_page(b"edge://wallet/passwords\0junk"));
        assert!(source_is_password_page(b"chrome://password-manager/"));
        assert!(!source_is_password_page(b"https://example.com/\0edge://wallet/"));
        assert!(!source_is_password_page(&[0xFF, 0xFE, b'e']));
        assert!(!source_is_password_page(b""));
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
                ..Markers::default()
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
