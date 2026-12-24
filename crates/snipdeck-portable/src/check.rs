//! Reading a finished archive back to see that it is whole: the "last backup" line, the
//! read-back after every new backup, and the test for "today's backup is already there".

use std::fs::File;
use std::path::Path;

use snipdeck_core::BlobRef;

use crate::archive::SafeArchive;
use crate::dto::{ItemsDoc, Manifest, parse_items_doc};
use crate::error::{Error, Result};
use crate::limits::Limits;

/// What a readable archive holds, from its manifest and `items.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveSummary {
    /// Boards in the archive.
    pub boards: usize,
    /// Lists in the archive.
    pub lists: usize,
    /// Items in the archive.
    pub items: usize,
    /// Tags in the archive.
    pub tags: usize,
    /// Asset files in the archive.
    pub assets: usize,
    /// The creation time the manifest records.
    pub created_at: String,
    /// Items the exporter left out because an attachment could not be read.
    pub skipped: u64,
    /// Sensitive items the exporter left out (no key).
    pub sensitive_omitted: u64,
    /// The library the backup was made from; `None` for archives made before the id existed and
    /// for exports.
    pub library_id: Option<String>,
}

/// How much of an archive [`check_archive_path`] reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    /// The zip directory, the manifest and `items.json`; the counts must agree. Cheap.
    Counts,
    /// As `Counts`, and every asset is read and hashed against its name. Reads the whole file.
    Everything,
}

/// Opens the archive at `path` and checks that it can be read back.
///
/// # Errors
///
/// [`Error::File`] if it cannot be opened, [`Error::MissingEntry`] / [`Error::Malformed`] /
/// [`Error::AssetMismatch`] if it is cut off, damaged or its counts disagree with its contents.
pub fn check_archive_path(path: &Path, depth: Depth) -> Result<ArchiveSummary> {
    read_checked(path, depth).map(|(summary, _)| summary)
}

/// [`check_archive_path`], and the document it read.
pub(crate) fn read_checked(path: &Path, depth: Depth) -> Result<(ArchiveSummary, ItemsDoc)> {
    let file = File::open(path).map_err(|source| Error::File {
        path: path.to_owned(),
        source,
    })?;
    let limits = Limits::default();
    let mut archive = SafeArchive::open(file, limits)?;
    let manifest: Manifest = serde_json::from_slice(&archive.read_manifest()?)
        .map_err(|e| Error::malformed("manifest.json", format!("not readable: {e}")))?;
    let items = archive.read_items()?;
    let doc: ItemsDoc = parse_items_doc(&items, limits.max_items)
        .map_err(|e| Error::malformed("items.json", format!("not readable: {e:?}")))?;

    let lists = doc.boards.iter().map(|b| b.lists.len()).sum::<usize>();
    let items = doc
        .boards
        .iter()
        .flat_map(|b| &b.lists)
        .map(|l| l.items.len())
        .sum::<usize>();
    let disagree = |what: &str, found: usize, said: u64| {
        (found as u64 != said).then(|| format!("{what}: {found} found, {said} in the manifest"))
    };
    let problem = disagree("boards", doc.boards.len(), manifest.counts.boards)
        .or_else(|| disagree("lists", lists, manifest.counts.lists))
        .or_else(|| disagree("items", items, manifest.counts.items))
        .or_else(|| disagree("assets", archive.asset_count(), manifest.counts.assets));
    if let Some(problem) = problem {
        return Err(Error::malformed("manifest.json", problem));
    }

    if depth == Depth::Everything {
        let hashes: Vec<BlobRef> = archive.asset_hashes().copied().collect();
        for asset in hashes {
            let actual = BlobRef::from_bytes(archive.hash_asset(&asset)?);
            if actual != asset {
                return Err(Error::AssetMismatch {
                    asset: asset.to_string(),
                    reason: "its bytes do not match its name".to_owned(),
                });
            }
        }
    }
    let summary = ArchiveSummary {
        boards: doc.boards.len(),
        lists,
        items,
        tags: doc.tags.len(),
        assets: usize::try_from(manifest.counts.assets).unwrap_or(usize::MAX),
        created_at: manifest.created_at,
        skipped: manifest.skipped_unreadable,
        sensitive_omitted: manifest.sensitive_omitted,
        library_id: manifest.library_id,
    };
    Ok((summary, doc))
}

/// The bytes of a backup's `SNKEY1` key record and, if it has one, of its `SNKH1` history.
pub type KeyMaterial = (Vec<u8>, Option<Vec<u8>>);

/// The key record and key history a backup carries (`docs/crypto.md`): the bytes of the
/// `SNKEY1` record and of the `SNKH1` history. `None` for an archive without them (an export,
/// a backup with no encrypted item, or one made before format 1.4). A record that is there but
/// cannot be read comes back empty, which is no valid record.
///
/// # Errors
///
/// [`Error::File`] if the file cannot be opened, [`Error::MissingEntry`] / [`Error::Malformed`]
/// if its manifest cannot be read.
pub fn archive_key_material(path: &Path) -> Result<Option<KeyMaterial>> {
    /// Far above a real record (a few hundred bytes) or history (2.3 kB at most).
    const MAX: usize = 16 * 1024;
    let file = File::open(path).map_err(|source| Error::File {
        path: path.to_owned(),
        source,
    })?;
    let mut archive = SafeArchive::open(file, Limits::default())?;
    let manifest: Manifest = serde_json::from_slice(&archive.read_manifest()?)
        .map_err(|e| Error::malformed("manifest.json", format!("not readable: {e}")))?;
    let Some(record) = manifest.key_record.as_deref() else {
        return Ok(None);
    };
    let record = crate::dto::from_hex(record, MAX).unwrap_or_default();
    let history = manifest
        .key_history
        .as_deref()
        .and_then(|hex| crate::dto::from_hex(hex, MAX));
    Ok(Some((record, history)))
}
