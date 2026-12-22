//! Importing from Beeftext.
//!
//! Reads the JSON file of Beeftext's *Export* command: an object with `groups` (each with a
//! `uuid` and a `name`) and `combos` (each with `keyword`, `snippet`, `name`, and `group`, the
//! uuid of its group). A bare array of combos is accepted too, and the older key `text` is read
//! when `snippet` is missing. This is written from the shape of Beeftext's own exports as
//! remembered; no Beeftext was available to produce a file, so unknown fields are ignored and
//! missing ones tolerated.
//!
//! Groups become lists. Variables map where Snipdeck has an equal: `#{clipboard}`,
//! `#{cursor}`, `#{date}` (Beeftext's locale date, as Snipdeck's `{date}`), `#{time}` and
//! `#{input:Description}` (as `{field:Description}`). Everything else
//! (`#{dateTime:...}`, whose format is Qt's, `#{powershell:...}`, `#{combo:...}`,
//! `#{envVar:...}`, `#{upper:...}`, ...) stays as written, with a note.
//!
//! The file is read whole (at most `Limits::max_json_bytes`) but parsed as a stream: no tree of it
//! is built, junk elements are skipped without keeping them, and the scan stops at `max_items`
//! snips or four times that many elements. `serde_json`'s recursion limit turns deep nesting
//! into an error.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::Path;

use serde::de::{self, DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use snipdeck_core::{CaseMode, Timestamp, TriggerOptions};

use crate::decoded::Decoded;
use crate::error::{Error, Result};
use crate::import::ImportOptions;

use crate::report::{ImportReport, Note, Warning};

use super::expander::{Snip, Tpl, decode_snips, placeholder_name, read_capped};
use super::{decode_text, note_decoding};

/// Imports a Beeftext JSON export into a new board named `Imported from Beeftext` (unless the
/// options say otherwise), one list per group.
///
/// # Errors
///
/// [`Error::File`] if the file cannot be read, [`Error::LimitExceeded`] if it is over the size
/// limit, [`Error::Malformed`] if it is not an export, and storage errors. Combos with no
/// snippet, an empty snippet or one over 5 MB are skipped with a warning.
pub fn decode_beeftext(
    path: &Path,
    now: Timestamp,
    options: &ImportOptions<'_>,
) -> Result<Decoded<'static>> {
    let bytes = read_capped(path, "Beeftext file size", options)?;
    decode_beeftext_bytes(&bytes, now, options)
}

fn decode_beeftext_bytes(
    bytes: &[u8],
    now: Timestamp,
    options: &ImportOptions<'_>,
) -> Result<Decoded<'static>> {
    let mut report = ImportReport::default();
    let (text, how) = decode_text(bytes);
    note_decoding(how, "the Beeftext file", &mut report);
    let parsed = parse_combos(&text, options.limits.max_items, report)?;
    decode_snips(
        parsed.snips,
        ("Imported from Beeftext", "Beeftext"),
        now,
        options,
        parsed.report,
    )
}

/// What a snip still needs from the rest of the file.
struct Pending {
    /// The uuid of its group.
    group: Option<String>,
    /// What the report calls it.
    label: String,
    /// Switched off itself (`"enabled": false`).
    off: bool,
    /// Matched loosely (`"matchingMode": 2`), which has no equal here.
    loose: bool,
}

/// What one parse of the file collected.
struct Parsed {
    snips: Vec<Snip>,
    report: ImportReport,
    /// Array elements looked at (combos, junk or not): the count the limits are held to.
    looked_at: usize,
    max_items: usize,
    /// Group uuid to name.
    names: HashMap<String, String>,
    /// The groups switched off, by uuid.
    off: HashSet<String>,
    /// For each snip in `snips`, resolved once the whole file is read (the groups may come after
    /// the combos).
    combos: Vec<Pending>,
    /// A limit ended the scan on purpose.
    stopped: bool,
}

impl Parsed {
    fn truncated(&mut self, reason: String) {
        self.report.warn(Warning::Truncated { reason });
        self.stopped = true;
    }

    /// Takes the next element of the combos. `false` means the scan is over (a limit was hit).
    fn take(&mut self, combo: &Combo) -> bool {
        if self.stopped {
            return false;
        }
        if self.looked_at >= self.max_items.saturating_mul(4) {
            self.truncated(format!(
                "stopped after looking at {} entries",
                self.looked_at
            ));
            return false;
        }
        self.looked_at += 1;
        let label = format!("combo {}", self.looked_at);
        let Some(snippet) = combo.snippet.as_deref().or(combo.text.as_deref()) else {
            self.report.items_skipped += 1;
            self.report.warn(Warning::Empty { name: label });
            return true;
        };
        let name = combo.name.as_deref().filter(|n| !n.trim().is_empty());
        let body = convert(snippet, name.unwrap_or(&label), &mut self.report);
        // Beeftext made plain text of these; here the tags stay, so say so.
        if combo.use_html == Some(true) {
            self.report.warn(Warning::Note(Note::MarkupKept {
                what: name.unwrap_or(&label).to_owned(),
            }));
        }
        self.snips.push(Snip {
            group: None,
            name: name.map(str::to_owned),
            abbreviations: combo.keyword.iter().cloned().collect(),
            // 0 is Beeftext's own setting, 1 case-sensitive, 2 case-insensitive.
            fires: Some(TriggerOptions {
                case: if combo.case_sensitivity == Some(2) {
                    CaseMode::Ignore
                } else {
                    CaseMode::Exact
                },
                ..TriggerOptions::default()
            }),
            body,
        });
        self.combos.push(Pending {
            group: combo.group.clone(),
            label: name.map_or(label, str::to_owned),
            off: combo.enabled == Some(false),
            loose: combo.matching_mode == Some(2),
        });
        // The cut is reported here: the shared decoder does not count a blank snippet, so it
        // cannot tell that combos past this one were never read.
        if self.snips.len() > self.max_items {
            self.snips.pop();
            self.combos.pop();
            self.truncated("too many snippets".to_owned());
            return false;
        }
        true
    }
}

/// The fields of a combo the importer reads. A field that is not a string is `None`; the last
/// of a repeated key wins.
#[derive(Default)]
struct Combo {
    snippet: Option<String>,
    text: Option<String>,
    name: Option<String>,
    group: Option<String>,
    keyword: Option<String>,
    enabled: Option<bool>,
    use_html: Option<bool>,
    case_sensitivity: Option<u64>,
    matching_mode: Option<u64>,
}

macro_rules! ignore_scalars {
    ($value:expr) => {
        fn visit_bool<E: de::Error>(self, _: bool) -> core::result::Result<Self::Value, E> {
            Ok($value)
        }
        fn visit_i64<E: de::Error>(self, _: i64) -> core::result::Result<Self::Value, E> {
            Ok($value)
        }
        fn visit_u64<E: de::Error>(self, _: u64) -> core::result::Result<Self::Value, E> {
            Ok($value)
        }
        fn visit_f64<E: de::Error>(self, _: f64) -> core::result::Result<Self::Value, E> {
            Ok($value)
        }
        fn visit_unit<E: de::Error>(self) -> core::result::Result<Self::Value, E> {
            Ok($value)
        }
    };
}

/// A value of any shape, read and dropped without being kept. Unlike `IgnoredAny` (which
/// `serde_json` skips iteratively, with no depth limit) this recurses through the deserializer,
/// so `serde_json`'s recursion limit still turns deep nesting into an error.
struct Skip;

impl<'de> DeserializeSeed<'de> for Skip {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> core::result::Result<(), D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Skip {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }
    fn visit_str<E: de::Error>(self, _: &str) -> core::result::Result<(), E> {
        Ok(())
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> core::result::Result<(), A::Error> {
        while seq.next_element_seed(Skip)?.is_some() {}
        Ok(())
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> core::result::Result<(), A::Error> {
        while map.next_key::<IgnoredAny>()?.is_some() {
            map.next_value_seed(Skip)?;
        }
        Ok(())
    }
    ignore_scalars!(());
}

/// A value of any shape, reduced to its string, if it is one. Nothing else is kept.
struct Lax;

impl<'de> DeserializeSeed<'de> for Lax {
    type Value = Option<String>;
    fn deserialize<D: Deserializer<'de>>(
        self,
        d: D,
    ) -> core::result::Result<Self::Value, D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Lax {
    type Value = Option<String>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }
    fn visit_str<E: de::Error>(self, v: &str) -> core::result::Result<Self::Value, E> {
        Ok(Some(v.to_owned()))
    }
    fn visit_seq<A: SeqAccess<'de>>(
        self,
        mut seq: A,
    ) -> core::result::Result<Self::Value, A::Error> {
        while seq.next_element_seed(Skip)?.is_some() {}
        Ok(None)
    }
    fn visit_map<A: MapAccess<'de>>(
        self,
        mut map: A,
    ) -> core::result::Result<Self::Value, A::Error> {
        while map.next_key::<IgnoredAny>()?.is_some() {
            map.next_value_seed(Skip)?;
        }
        Ok(None)
    }
    ignore_scalars!(None);
}

/// A value of any shape, reduced to its boolean or whole number, if it is one.
struct Flag;

#[derive(Clone, Copy)]
enum Scalar {
    Bool(bool),
    Code(u64),
}

impl Scalar {
    fn flag(value: Option<Self>) -> Option<bool> {
        match value {
            Some(Self::Bool(v)) => Some(v),
            _ => None,
        }
    }

    fn code(value: Option<Self>) -> Option<u64> {
        match value {
            Some(Self::Code(v)) => Some(v),
            _ => None,
        }
    }
}

impl<'de> DeserializeSeed<'de> for Flag {
    type Value = Option<Scalar>;
    fn deserialize<D: Deserializer<'de>>(
        self,
        d: D,
    ) -> core::result::Result<Self::Value, D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Flag {
    type Value = Option<Scalar>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }
    fn visit_bool<E: de::Error>(self, v: bool) -> core::result::Result<Self::Value, E> {
        Ok(Some(Scalar::Bool(v)))
    }
    fn visit_str<E: de::Error>(self, _: &str) -> core::result::Result<Self::Value, E> {
        Ok(None)
    }
    fn visit_i64<E: de::Error>(self, _: i64) -> core::result::Result<Self::Value, E> {
        Ok(None)
    }
    fn visit_u64<E: de::Error>(self, v: u64) -> core::result::Result<Self::Value, E> {
        Ok(Some(Scalar::Code(v)))
    }
    fn visit_f64<E: de::Error>(self, _: f64) -> core::result::Result<Self::Value, E> {
        Ok(None)
    }
    fn visit_unit<E: de::Error>(self) -> core::result::Result<Self::Value, E> {
        Ok(None)
    }
    fn visit_seq<A: SeqAccess<'de>>(
        self,
        mut seq: A,
    ) -> core::result::Result<Self::Value, A::Error> {
        while seq.next_element_seed(Skip)?.is_some() {}
        Ok(None)
    }
    fn visit_map<A: MapAccess<'de>>(
        self,
        mut map: A,
    ) -> core::result::Result<Self::Value, A::Error> {
        while map.next_key::<IgnoredAny>()?.is_some() {
            map.next_value_seed(Skip)?;
        }
        Ok(None)
    }
}

/// One element of the combos: an object is read for its fields, anything else is skipped.
struct ComboSeed;

impl<'de> DeserializeSeed<'de> for ComboSeed {
    type Value = Combo;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> core::result::Result<Combo, D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for ComboSeed {
    type Value = Combo;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> core::result::Result<Combo, A::Error> {
        let mut combo = Combo::default();
        while let Some(key) = map.next_key::<Cow<'de, str>>()? {
            let slot = match key.as_ref() {
                "snippet" => &mut combo.snippet,
                "text" => &mut combo.text,
                "name" => &mut combo.name,
                "group" => &mut combo.group,
                "keyword" => &mut combo.keyword,
                "enabled" => {
                    combo.enabled = Scalar::flag(map.next_value_seed(Flag)?);
                    continue;
                }
                "useHtml" => {
                    combo.use_html = Scalar::flag(map.next_value_seed(Flag)?);
                    continue;
                }
                "caseSensitivity" => {
                    combo.case_sensitivity = Scalar::code(map.next_value_seed(Flag)?);
                    continue;
                }
                "matchingMode" => {
                    combo.matching_mode = Scalar::code(map.next_value_seed(Flag)?);
                    continue;
                }
                _ => {
                    map.next_value_seed(Skip)?;
                    continue;
                }
            };
            *slot = map.next_value_seed(Lax)?;
        }
        Ok(combo)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> core::result::Result<Combo, A::Error> {
        while seq.next_element_seed(Skip)?.is_some() {}
        Ok(Combo::default())
    }
    fn visit_str<E: de::Error>(self, _: &str) -> core::result::Result<Combo, E> {
        Ok(Combo::default())
    }
    ignore_scalars!(Combo::default());
}

/// The array of combos, read one element at a time.
struct Combos<'a>(&'a mut Parsed);

impl<'de> DeserializeSeed<'de> for Combos<'_> {
    /// Whether the value was an array.
    type Value = bool;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> core::result::Result<bool, D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Combos<'_> {
    type Value = bool;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> core::result::Result<bool, A::Error> {
        while let Some(combo) = seq.next_element_seed(ComboSeed)? {
            if !self.0.take(&combo) {
                // Past a limit the rest is walked, not kept: the groups may follow, and a
                // broken tail is still a broken file.
                while seq.next_element_seed(Skip)?.is_some() {}
                break;
            }
        }
        Ok(true)
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> core::result::Result<bool, A::Error> {
        while map.next_key::<IgnoredAny>()?.is_some() {
            map.next_value_seed(Skip)?;
        }
        Ok(false)
    }
    fn visit_str<E: de::Error>(self, _: &str) -> core::result::Result<bool, E> {
        Ok(false)
    }
    ignore_scalars!(false);
}

/// The array of groups: each element's `uuid` with its `name`, and whether it is switched off.
struct Groups<'a>(&'a mut Parsed, usize);

impl<'de> DeserializeSeed<'de> for Groups<'_> {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> core::result::Result<(), D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Groups<'_> {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> core::result::Result<(), A::Error> {
        let cap = self.1;
        while let Some(group) = seq.next_element_seed(GroupSeed)? {
            // Past the cap the elements are still read, so the file stays valid JSON, but not kept.
            let Group {
                uuid: Some(uuid),
                name,
                off,
            } = group
            else {
                continue;
            };
            if off && self.0.off.len() < cap {
                self.0.off.insert(uuid.clone());
            }
            if let (Some(name), true) = (name, self.0.names.len() < cap) {
                self.0.names.insert(uuid, name);
            }
        }
        Ok(())
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> core::result::Result<(), A::Error> {
        while map.next_key::<IgnoredAny>()?.is_some() {
            map.next_value_seed(Skip)?;
        }
        Ok(())
    }
    fn visit_str<E: de::Error>(self, _: &str) -> core::result::Result<(), E> {
        Ok(())
    }
    ignore_scalars!(());
}

/// One group, as much of it as is read.
#[derive(Default)]
struct Group {
    uuid: Option<String>,
    name: Option<String>,
    off: bool,
}

struct GroupSeed;

impl<'de> DeserializeSeed<'de> for GroupSeed {
    type Value = Group;
    fn deserialize<D: Deserializer<'de>>(
        self,
        d: D,
    ) -> core::result::Result<Self::Value, D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for GroupSeed {
    type Value = Group;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }
    fn visit_map<A: MapAccess<'de>>(
        self,
        mut map: A,
    ) -> core::result::Result<Self::Value, A::Error> {
        let mut group = Group::default();
        while let Some(key) = map.next_key::<Cow<'de, str>>()? {
            match key.as_ref() {
                "uuid" => group.uuid = map.next_value_seed(Lax)?,
                "name" => group.name = map.next_value_seed(Lax)?,
                "enabled" => group.off = Scalar::flag(map.next_value_seed(Flag)?) == Some(false),
                _ => {
                    map.next_value_seed(Skip)?;
                }
            }
        }
        Ok(group)
    }
    fn visit_seq<A: SeqAccess<'de>>(
        self,
        mut seq: A,
    ) -> core::result::Result<Self::Value, A::Error> {
        while seq.next_element_seed(Skip)?.is_some() {}
        Ok(Group::default())
    }
    fn visit_str<E: de::Error>(self, _: &str) -> core::result::Result<Self::Value, E> {
        Ok(Group::default())
    }
    ignore_scalars!(Group::default());
}

/// The shape of the top-level value.
enum Shape {
    Array,
    /// An object, and whether it had an array under `combos`.
    Object {
        combos: bool,
    },
    Scalar,
}

struct Top<'a>(&'a mut Parsed);

impl<'de> Visitor<'de> for Top<'_> {
    type Value = Shape;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }
    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> core::result::Result<Shape, A::Error> {
        Combos(self.0).visit_seq(seq)?;
        Ok(Shape::Array)
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> core::result::Result<Shape, A::Error> {
        let mut combos = false;
        while let Some(key) = map.next_key::<Cow<'de, str>>()? {
            match key.as_ref() {
                "combos" => combos = map.next_value_seed(Combos(self.0))?,
                "groups" => {
                    let cap = self.0.max_items.saturating_mul(4);
                    map.next_value_seed(Groups(self.0, cap))?;
                }
                _ => {
                    map.next_value_seed(Skip)?;
                }
            }
        }
        Ok(Shape::Object { combos })
    }
    fn visit_str<E: de::Error>(self, _: &str) -> core::result::Result<Shape, E> {
        Ok(Shape::Scalar)
    }
    ignore_scalars!(Shape::Scalar);
}

/// Reads the combos and groups in one pass, keeping only what an item needs. Nothing is kept
/// past `max_items` snips or past four times that many elements looked at: the rest of the file
/// is walked without being stored (the groups may follow, and a broken tail is still refused),
/// so no tree of the whole file ever exists.
fn parse_combos(text: &str, max_items: usize, report: ImportReport) -> Result<Parsed> {
    let mut parsed = Parsed {
        snips: Vec::new(),
        report,
        looked_at: 0,
        max_items,
        names: HashMap::new(),
        off: HashSet::new(),
        combos: Vec::new(),
        stopped: false,
    };
    let mut de = serde_json::Deserializer::from_str(text);
    let first = Deserializer::deserialize_any(&mut de, Top(&mut parsed));
    let shape = match first {
        Ok(shape) => de.end().map(|()| shape),
        Err(e) => Err(e),
    };
    match shape {
        Ok(Shape::Array | Shape::Object { combos: true }) => {}
        Ok(Shape::Object { combos: false }) => {
            return Err(Error::malformed(
                "the Beeftext file",
                "it has no list of combos",
            ));
        }
        Ok(Shape::Scalar) => {
            return Err(Error::malformed(
                "the Beeftext file",
                "it is not a Beeftext export",
            ));
        }
        Err(_) => {
            return Err(Error::malformed(
                "the Beeftext file",
                "it is not valid JSON",
            ));
        }
    }
    for (snip, combo) in parsed.snips.iter_mut().zip(&parsed.combos) {
        let group = combo.group.as_ref();
        snip.group = group.and_then(|g| parsed.names.get(g)).cloned();
        let off = combo.off || group.is_some_and(|g| parsed.off.contains(g));
        // Nothing to say about a combo with no keyword, or one left out as empty.
        if snip.abbreviations.is_empty() || snip.body.text.trim().is_empty() {
            continue;
        }
        let label = combo.label.clone();
        if off {
            snip.fires = None;
            parsed
                .report
                .warn(Warning::Note(Note::SwitchedOff { label }));
        } else if combo.loose {
            parsed
                .report
                .warn(Warning::Note(Note::LooseMatching { label }));
        }
    }
    Ok(parsed)
}

/// Beeftext's `#{variable}` syntax to Snipdeck placeholders.
fn convert(src: &str, label: &str, report: &mut ImportReport) -> super::expander::Body {
    let mut tpl = Tpl::default();
    let mut rest = src;
    let mut unmapped: Vec<String> = Vec::new();
    while let Some(start) = rest.find("#{") {
        let after = &rest[start + 2..];
        let Some(end) = after.find('}') else { break };
        let inner = &after[..end];
        let (key, arg) = match inner.split_once(':') {
            Some((k, a)) => (k.trim(), Some(a)),
            None => (inner.trim(), None),
        };
        let placeholder = match (key.to_ascii_lowercase().as_str(), arg) {
            ("clipboard", None) => Some("{clipboard}".to_owned()),
            ("cursor", None) => Some("{cursor}".to_owned()),
            ("date", None) => Some("{date}".to_owned()),
            ("time", None) => Some("{time}".to_owned()),
            ("input", Some(description)) => {
                placeholder_name(description).map(|n| format!("{{field:{n}}}"))
            }
            _ => None,
        };
        tpl.lit(&rest[..start]);
        if let Some(p) = placeholder {
            tpl.ph(&p);
        } else {
            tpl.lit(&rest[start..=start + 2 + end]);
            if !unmapped.iter().any(|u| u == key) {
                unmapped.push(key.to_owned());
            }
        }
        rest = &after[end + 1..];
    }
    tpl.lit(rest);
    if !unmapped.is_empty() {
        report.warn(Warning::Note(Note::UnmappedVariables {
            label: label.to_string(),
            tokens: format!("#{{{}}}", unmapped.join("}, #{")),
        }));
    }
    tpl.finish(src, label, report)
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "unit tests unwrap freely; a failure is the test failing"
    )]

    use std::fmt::Write as _;

    use super::*;

    /// A seeded xorshift: the same file every run, no clock, no entropy.
    struct Xorshift(u64);

    impl Xorshift {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
    }

    /// `n` entries of a seeded mix: combos, combos with a `text` body, junk of several shapes.
    fn mixed_file(n: usize, seed: u64) -> String {
        let mut rng = Xorshift(seed);
        let mut out = String::from("{\"groups\":[{\"uuid\":\"g\",\"name\":\"G\"}],\"combos\":[");
        for i in 0..n {
            if i > 0 {
                out.push(',');
            }
            match rng.next() % 5 {
                0 => out.push('0'),
                1 => out.push_str("[1,[2,{\"a\":[]}]]"),
                2 => out.push_str("{\"keyword\":\"k\"}"),
                3 => write!(
                    out,
                    "{{\"keyword\":\"k{i}\",\"text\":\"t{i}\",\"group\":\"g\"}}"
                )
                .unwrap(),
                _ => write!(out, "{{\"keyword\":\"k{i}\",\"snippet\":\"s{i}\"}}").unwrap(),
            }
        }
        out.push_str("]}");
        out
    }

    fn parse(text: &str, max_items: usize) -> Parsed {
        parse_combos(text, max_items, ImportReport::default()).unwrap()
    }

    fn truncated(parsed: &Parsed) -> bool {
        parsed
            .report
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::Truncated { .. }))
    }

    #[test]
    fn junk_past_the_limit_is_refused_after_a_bounded_look() {
        let max_items = 50;
        let file = format!("[{}0]", "0,".repeat(100_000));
        let parsed = parse(&file, max_items);
        assert!(
            parsed.looked_at <= max_items * 4 + 1,
            "looked at {} of 100001 entries",
            parsed.looked_at
        );
        assert!(parsed.snips.is_empty());
        // The cut itself may be among the warnings dropped once the report is full.
        assert!(parsed.stopped);
    }

    #[test]
    fn combos_past_the_limit_stop_the_parse_early() {
        let max_items = 50;
        let mut file = String::from("[");
        for i in 0..10_000 {
            write!(file, "{{\"keyword\":\"k{i}\",\"snippet\":\"s{i}\"}},").unwrap();
        }
        file.push_str("{\"keyword\":\"z\",\"snippet\":\"z\"}]");
        let parsed = parse(&file, max_items);
        assert!(
            parsed.looked_at <= max_items * 4 + 1,
            "looked at {} entries",
            parsed.looked_at
        );
        assert!(parsed.snips.len() <= max_items + 1);
    }

    #[test]
    fn work_is_linear_in_the_file_for_a_fixed_seed() {
        let max_items = 1_000_000;
        let ops = |n: usize| {
            let parsed = parse(&mixed_file(n, 0x9E37_79B9_7F4A_7C15), max_items);
            assert!(!truncated(&parsed));
            parsed.looked_at + parsed.snips.len()
        };
        let (one, two) = (ops(5_000), ops(10_000));
        assert!(one >= 5_000, "{one}");
        assert!(
            two <= 2 * one + one / 20,
            "{one} entries of work, then {two}"
        );
    }

    #[test]
    fn a_cut_is_reported_even_when_a_kept_combo_is_blank() {
        // A blank snippet is not counted by the shared decoder, so it cannot be left to report
        // the cut: the combos past it were never read.
        let file = r#"[{"keyword":"a","snippet":""},{"keyword":"b","snippet":"b"},
            {"keyword":"c","snippet":"c"},{"keyword":"d","snippet":"d"},{"keyword":"e","snippet":"e"}]"#;
        let parsed = parse(file, 3);
        assert_eq!(parsed.snips.len(), 3);
        assert!(truncated(&parsed));
    }

    #[test]
    fn groups_after_a_cut_still_name_their_lists() {
        let file = r#"{"combos":[{"keyword":"a","snippet":"a","group":"g"},
            {"keyword":"b","snippet":"b","group":"g"},{"keyword":"c","snippet":"c"}],
            "groups":[{"uuid":"g","name":"G"}]}"#;
        let parsed = parse(file, 1);
        assert!(truncated(&parsed));
        assert_eq!(parsed.snips[0].group.as_deref(), Some("G"));
    }

    #[test]
    fn a_broken_tail_past_the_cut_is_still_refused() {
        let file = r#"[{"keyword":"a","snippet":"a"},{"keyword":"b","snippet":"b"},{"keyw"#;
        assert!(parse_combos(file, 1, ImportReport::default()).is_err());
    }

    #[test]
    fn groups_after_the_combos_still_name_their_lists() {
        let file = r#"{"combos":[{"keyword":"a","snippet":"b","group":"g"}],"groups":[{"uuid":"g","name":"G"}]}"#;
        let parsed = parse(file, 10);
        assert_eq!(parsed.snips[0].group.as_deref(), Some("G"));
    }
}
