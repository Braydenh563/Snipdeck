//! Clipboard content with its bytes in hand.
//!
//! `snipdeck_core::Formats` may hold blob references that only the store can read, and the
//! platform layer has no store (it depends on core alone). The app resolves an item's formats
//! into a [`Payload`] and hands that over; the capture path (M5) produces one from the clipboard.

/// A file to place on the clipboard.
#[derive(Clone, PartialEq, Eq)]
pub struct FilePayload {
    /// A single valid Windows path component (core checks this when the item is saved).
    pub name: String,
    /// The file's bytes.
    pub bytes: Vec<u8>,
}

// Names and bytes may be sensitive: show the size only.
impl std::fmt::Debug for FilePayload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FilePayload({} bytes)", self.bytes.len())
    }
}

/// One clipboard representation, bytes included.
#[derive(Clone, PartialEq, Eq)]
pub enum Data {
    /// Plain text.
    Text(String),
    /// An HTML fragment without the Windows `CF_HTML` header (the backend adds and strips it).
    Html(String),
    /// A Rich Text Format document.
    Rtf(Vec<u8>),
    /// A PNG image (the backend converts to and from `CF_DIB`).
    Png(Vec<u8>),
    /// Files, written to a temporary folder when pasted.
    Files(Vec<FilePayload>),
}

// Content may be sensitive: show shapes, never bytes.
impl std::fmt::Debug for Data {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(s) => write!(f, "Text({} bytes)", s.len()),
            Self::Html(s) => write!(f, "Html({} bytes)", s.len()),
            Self::Rtf(b) => write!(f, "Rtf({} bytes)", b.len()),
            Self::Png(b) => write!(f, "Png({} bytes)", b.len()),
            Self::Files(files) => write!(f, "Files({})", files.len()),
        }
    }
}

/// What to write to the clipboard: one or more representations of the same content, the first
/// being the primary one.
#[derive(Debug, Clone)]
pub struct Payload {
    data: Vec<Data>,
    private: bool,
    /// The representations before [`without_final_breaks`](Self::without_final_breaks) cut them.
    uncut: Option<Vec<Data>>,
}

/// Two payloads are equal when they write the same to the clipboard.
impl PartialEq for Payload {
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data && self.private == other.private
    }
}

impl Eq for Payload {}

impl Payload {
    /// Wraps `data`; `None` if it is empty.
    pub fn new(data: Vec<Data>) -> Option<Self> {
        (!data.is_empty()).then_some(Self {
            data,
            private: false,
            uncut: None,
        })
    }

    /// Marks the payload private (a sensitive item): every write of it, a kept copy included,
    /// carries the markers that keep it out of clipboard history, managers and cloud sync
    /// (SPEC §5.7).
    #[must_use]
    pub fn private(mut self) -> Self {
        self.private = true;
        self
    }

    /// Whether the payload must stay out of clipboard history.
    pub fn is_private(&self) -> bool {
        self.private
    }

    /// The representations, primary first.
    pub fn data(&self) -> &[Data] {
        &self.data
    }

    /// The plain text, if there is one.
    pub fn text(&self) -> Option<&str> {
        self.data.iter().find_map(|data| match data {
            Data::Text(text) => Some(text.as_str()),
            _ => None,
        })
    }

    #[must_use]
    /// This payload reduced to its text, or unchanged when it has none (an image or a file).
    pub fn plain_text(&self) -> Self {
        let text = |data: &[Data]| data.iter().find(|d| matches!(d, Data::Text(_))).cloned();
        text(&self.data).map_or_else(
            || self.clone(),
            |cut| Self {
                data: vec![cut],
                private: self.private,
                uncut: self.uncut.as_deref().and_then(text).map(|t| vec![t]),
            },
        )
    }

    /// The payload without the line breaks at the very end of its plain text, for a terminal,
    /// which would run the last line by itself. The first `keep` bytes are never cut (a key
    /// press follows them), and a text that would be left empty stays as it is.
    #[must_use]
    pub fn without_final_breaks(mut self, keep: usize) -> Self {
        let before = self.data.clone();
        for data in &mut self.data {
            if let Data::Text(text) = data {
                let kept = text.trim_end_matches(['\r', '\n']).len().max(keep);
                if kept > 0 {
                    text.truncate(kept);
                }
            }
        }
        if self.data != before {
            self.uncut = Some(before);
        }
        self
    }

    /// The payload as it was before line breaks were cut, to leave on the clipboard when the
    /// paste is not sent; `None` if nothing was cut.
    #[must_use]
    pub fn uncut(&self) -> Option<Self> {
        self.uncut.as_ref().map(|data| Self {
            data: data.clone(),
            private: self.private,
            uncut: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_payload_is_rejected() {
        assert_eq!(Payload::new(vec![]), None);
    }

    #[test]
    fn plain_text_keeps_only_the_text() {
        let payload =
            Payload::new(vec![Data::Html("<b>a</b>".into()), Data::Text("a".into())]).unwrap();
        assert_eq!(payload.plain_text().data(), [Data::Text("a".into())]);
    }

    #[test]
    fn plain_text_of_an_image_is_the_image() {
        let payload = Payload::new(vec![Data::Png(vec![1, 2, 3])]).unwrap();
        assert_eq!(payload.plain_text(), payload);
    }

    #[test]
    fn privacy_survives_plain_text_reduction() {
        let payload = Payload::new(vec![Data::Html("<b>a</b>".into()), Data::Text("a".into())])
            .unwrap()
            .private();
        assert!(payload.is_private());
        assert!(payload.plain_text().is_private());
        assert!(
            !Payload::new(vec![Data::Text("a".into())])
                .unwrap()
                .is_private()
        );
    }

    #[test]
    fn file_debug_never_prints_name_or_bytes() {
        let file = FilePayload {
            name: "passwords.txt".into(),
            bytes: b"hunter2".to_vec(),
        };
        let shown = format!("{file:?}");
        assert!(!shown.contains("passwords") && !shown.contains("hunter2"));
    }

    #[test]
    fn debug_never_prints_content() {
        let shown = format!("{:?}", Data::Text("hunter2".into()));
        assert!(!shown.contains("hunter2"));
    }
}
