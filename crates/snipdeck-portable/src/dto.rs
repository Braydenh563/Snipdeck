//! The JSON documents of the `.snipdeck` format, version 1. `docs/format.md` is the normative
//! description; these types are its implementation.
//!
//! Compatibility rule: **no `deny_unknown_fields` anywhere.** A reader of major version 1 must
//! ignore fields it does not know, so a later 1.x can add fields without breaking it. Fields
//! that were required in 1.0 stay required.

use std::cell::Cell;

use serde::de::{Error as _, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

/// The `format` value of every manifest.
pub(crate) const FORMAT_NAME: &str = "snipdeck-archive";
/// The newest major version this build reads and the one it writes.
pub(crate) const MAJOR: u32 = 1;
/// The minor version this build writes.
pub(crate) const MINOR: u32 = 5;
/// The `encryption` value when payloads are `SNENC2` envelopes (`docs/crypto.md`).
pub(crate) const ENCRYPTION: &str = "SNENC2";

/// `manifest.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Manifest {
    pub format: String,
    pub format_version: String,
    pub app_version: String,
    pub created_at: String,
    pub counts: Counts,
    /// `"SNENC2"` when at least one payload is encrypted; absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encryption: Option<String>,
    /// Sensitive items the exporter left out; absent when none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sensitive_omitted: u64,
    /// Items the exporter left out because an attachment could not be read; absent when none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub skipped_unreadable: u64,
    /// The id of the library the archive was made from (backups only); absent in older archives
    /// and in exports that are not backups.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library_id: Option<String>,
    /// The library's `SNKEY1` key record when the backup was made, in hex (backups with
    /// encrypted payloads only; since 1.4). Useless without the OS binding and the master
    /// password (`docs/crypto.md`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_record: Option<String>,
    /// The library's key history (`SNKH1`) when the backup was made, in hex; absent when no
    /// data key was ever replaced.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_history: Option<String>,
}

/// Lower-case hex of `bytes`.
pub(crate) fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// The bytes of a hex string of at most `max` bytes; `None` for anything else (hex digits only:
/// no sign, no space).
pub(crate) fn from_hex(text: &str, max: usize) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2)
        || text.len() / 2 > max
        || !text.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok())
        .collect()
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if signature"
)]
fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// What the archive claims to hold; the importer checks it against the data.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Counts {
    pub boards: u64,
    pub lists: u64,
    pub items: u64,
    pub tags: u64,
    pub assets: u64,
}

/// Just enough of the manifest to decide whether the rest can be read at all.
#[derive(Debug, Deserialize)]
pub(crate) struct Header {
    pub format: Option<String>,
    pub format_version: Option<String>,
}

/// `items.json`.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ItemsDoc {
    #[serde(default)]
    pub tags: Vec<TagDto>,
    pub boards: Vec<BoardDto>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct TagDto {
    pub id: String,
    pub name: String,
    /// Added in 1.3: a colour key; since 1.5 it can also be `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    /// Added in 1.3: the id (in this file) of the tag this one is nested under.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct BoardDto {
    pub id: String,
    pub name: String,
    /// Added in 1.3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    /// Added in 1.3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub lists: Vec<ListDto>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ListDto {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub accent: Option<String>,
    /// Added in 1.1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub view: String,
    pub sort: String,
    pub created_at: String,
    pub updated_at: String,
    /// The list's groups, only those with a written member; added in 1.2.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<GroupDto>,
    #[serde(deserialize_with = "counted_items")]
    pub items: Vec<ItemDto>,
}

/// A group of contiguous items in a list; its members name it in `ItemDto::group`.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct GroupDto {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub collapsed: bool,
    /// Added in 1.3: one of the nine list accent keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    /// Added in 1.3: the id (in this list) of the group this one is nested in. Older readers
    /// ignore it and see a flat group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}

thread_local! {
    /// How many more items [`parse_items_doc`] accepts on this thread.
    static ITEM_BUDGET: Cell<usize> = const { Cell::new(usize::MAX) };
    /// Set when [`counted_items`] stopped the parse for lack of budget.
    static ITEM_BUDGET_SPENT: Cell<bool> = const { Cell::new(false) };
}

/// Why [`parse_items_doc`] failed.
#[derive(Debug)]
pub(crate) enum ItemsParseError {
    /// More than the allowed number of items; the rest of the document was not parsed.
    TooManyItems,
    /// Not valid JSON for [`ItemsDoc`].
    Malformed(String),
}

/// Parses `items.json`, stopping at the first item past `max_items` instead of building the
/// whole (up to 64 MiB) document first.
pub(crate) fn parse_items_doc(bytes: &[u8], max_items: usize) -> Result<ItemsDoc, ItemsParseError> {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            ITEM_BUDGET.with(|b| b.set(usize::MAX));
        }
    }
    let _reset = Reset;
    ITEM_BUDGET.with(|b| b.set(max_items));
    ITEM_BUDGET_SPENT.with(|s| s.set(false));
    serde_json::from_slice(bytes).map_err(|e| {
        if ITEM_BUDGET_SPENT.with(Cell::get) {
            ItemsParseError::TooManyItems
        } else {
            ItemsParseError::Malformed(e.to_string())
        }
    })
}

/// Reads a list's items, charging each against the budget [`parse_items_doc`] set (no budget
/// elsewhere, so other readers of [`ListDto`] are not limited).
fn counted_items<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<ItemDto>, D::Error> {
    struct Counted;
    impl<'de> Visitor<'de> for Counted {
        type Value = Vec<ItemDto>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a list of items")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut items = Vec::new();
            while let Some(item) = seq.next_element::<ItemDto>()? {
                let left = ITEM_BUDGET.with(Cell::get);
                if left == 0 {
                    ITEM_BUDGET_SPENT.with(|s| s.set(true));
                    return Err(A::Error::custom("too many items"));
                }
                ITEM_BUDGET.with(|b| b.set(left.saturating_sub(1)));
                items.push(item);
            }
            Ok(items)
        }
    }
    d.deserialize_seq(Counted)
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ItemDto {
    pub id: String,
    pub title: String,
    pub kind: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub sensitive: bool,
    #[serde(default)]
    pub always_plain: bool,
    /// The colour label; added in 1.1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The id of the group this item belongs to, from the list's `groups`; added in 1.2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// The typed trigger; added in 1.2. Never present for a sensitive item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<String>,
    /// When the trigger fires, `immediate` or `delimiter`; absent means `immediate`. Added in 1.2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger_fires: Option<String>,
    /// How the trigger reads case, `exact`, `ignore` or `adapt`; absent means `exact`. Added in 1.2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger_case: Option<String>,
    #[serde(default)]
    pub use_count: u32,
    #[serde(default)]
    pub last_used_at: Option<String>,
    #[serde(default)]
    pub source_app: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    /// Tag ids, from the top-level `tags`.
    #[serde(default)]
    pub tags: Vec<String>,
    /// A readable excerpt for people reading the JSON; the importer ignores it. Absent for
    /// sensitive items.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
    pub formats: Vec<FormatDto>,
}

/// One clipboard format of an item. `kind` is `text`, `html`, `rtf`, `image/png` or `files`.
/// Every kind but `files` has `asset`, `size` and `encrypted`; `files` has `files`.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct FormatDto {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub encrypted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<FileDto>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct FileDto {
    pub name: String,
    pub asset: String,
    pub size: u64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub encrypted: bool,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if signature"
)]
fn is_false(b: &bool) -> bool {
    !*b
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEM: &str =
        r#"{"id":"i","title":"t","kind":"text","created_at":"c","updated_at":"u","formats":[]}"#;

    fn doc(items: usize, tail: &str) -> String {
        let items = vec![ITEM; items].join(",");
        format!(
            r#"{{"boards":[{{"id":"b","name":"n","created_at":"c","updated_at":"u","lists":[{{"id":"l","name":"n","view":"v","sort":"s","created_at":"c","updated_at":"u","items":[{items}{tail}]}}]}}]}}"#
        )
    }

    #[test]
    fn the_item_cap_stops_the_parse_at_the_first_item_over_it() {
        let ok = parse_items_doc(doc(3, "").as_bytes(), 3).unwrap();
        assert_eq!(ok.boards[0].lists[0].items.len(), 3);
        // Four tiny items; the garbage after them is never reached.
        let over = doc(4, ",}}}garbage that would be a syntax error");
        assert!(matches!(
            parse_items_doc(over.as_bytes(), 3),
            Err(ItemsParseError::TooManyItems)
        ));
        // Without the cap in play, the same garbage is plainly malformed.
        assert!(matches!(
            parse_items_doc(over.as_bytes(), 100),
            Err(ItemsParseError::Malformed(_))
        ));
    }

    #[test]
    fn the_budget_does_not_leak_to_later_parses() {
        let _ = parse_items_doc(doc(4, "").as_bytes(), 1);
        let again = parse_items_doc(doc(4, "").as_bytes(), 10).unwrap();
        assert_eq!(again.boards[0].lists[0].items.len(), 4);
        assert!(serde_json::from_str::<ItemsDoc>(&doc(9, "")).is_ok());
    }
}

#[cfg(test)]
mod hex_tests {
    use super::{from_hex, to_hex};

    #[test]
    fn hex_round_trips() {
        let bytes = [0x00, 0x0f, 0xa5, 0xff];
        assert_eq!(from_hex(&to_hex(&bytes), 4), Some(bytes.to_vec()));
        assert_eq!(from_hex("", 4), Some(Vec::new()));
        assert_eq!(from_hex("A5", 4), Some(vec![0xa5]));
    }

    #[test]
    fn hostile_hex_is_refused() {
        for text in ["f", "0g", "+f", " f", "-1", "0x", "é", "ffé", "00 0"] {
            assert_eq!(from_hex(text, 16), None, "{text:?}");
        }
        // One byte over the limit.
        assert_eq!(from_hex("0000", 1), None);
    }
}
