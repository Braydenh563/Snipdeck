//! Reading a `.snipdeck` archive (SPEC §5.9) and the options shared by every importer.
//!
//! The archive is untrusted. Importing is split so that nothing touches the library until
//! everything has been checked:
//!
//! 1. open the zip and check every entry against [`Limits`] (`archive`);
//! 2. read the manifest and decide whether the version is readable at all;
//! 3. parse `items.json` and validate every id, name, enum key, timestamp, count and reference
//!    into a [`Plan`];
//! 4. verify every asset: size, BLAKE3 hash against its name, UTF-8 and size limits for text,
//!    and decryption of encrypted payloads;
//! 5. decide duplicates, then write the plan (`plan::apply`) in one store transaction.
//!
//! Steps 1 to 4 are read-only, so an archive that fails them changes nothing.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::Path;
use std::str::FromStr;

use snipdeck_core::Content;
use snipdeck_core::{
    BlobRef, BoardId, FileEntry, Format, FormatKind, Formats, GroupId, Inline, ItemId, ItemKind,
    ItemLabel, ListAccent, ListIcon, ListId, ListView, Name, TagId, Timestamp, Trigger,
};
use snipdeck_store::crypto::{DataKey, Slot, decrypt_payload};
use snipdeck_store::name_key;

use crate::archive::{ITEMS, MANIFEST, SafeArchive};
use crate::decoded::Decoded;
use crate::dto::{
    ENCRYPTION, FORMAT_NAME, FormatDto, Header, ItemDto, ItemsDoc, ItemsParseError, ListDto, MAJOR,
    MINOR, Manifest, TagDto, parse_items_doc,
};
use crate::error::{Error, Result};
use crate::importers::truncate_chars;
use crate::limits::{Limits, TEXT_LIMIT};
use crate::plan::{
    AssetRef, ContentHasher, Library, Plan, PlanBoard, PlanFile, PlanFormat, PlanGroup, PlanItem,
    PlanList, SensitiveItem, Source,
};
use crate::report::{ImportReport, Note, Warning};

/// What to do with items that are already in the library.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MergeStrategy {
    /// Import everything as new items with new ids (the default). Importing the same file twice
    /// gives two copies.
    #[default]
    ImportAsNew,
    /// Skip an item whose content (every format, byte for byte; not its title or flags) equals
    /// an item already in the library. Items of the import that equal each other are all kept.
    /// If nothing is left the board is not created.
    SkipDuplicates,
    /// Restoring a Snipdeck backup or rebuilding from one: each archive item is matched by
    /// where it is (board and list name), its title and its content against the library, one
    /// for one, so two items with the same text in different lists both come back, and an item
    /// that is already there is left alone. Boards and lists are reused by name and created only
    /// when the library has none (empty ones included); items go back into their own lists.
    Restore,
}

/// How a `.snipdeck` archive's boards and lists are laid out on import.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BoardLayout {
    /// Everything goes under one new board named after the file (the default). The archive's
    /// lists become that board's lists; when the archive has several boards, each list is named
    /// `Board / List`.
    #[default]
    SingleBoard,
    /// Recreate each of the archive's boards under its own name, with new ids. This is the
    /// layout for restoring a backup.
    KeepBoards,
}

/// Where an import gets the data key for encrypted payloads.
#[derive(Debug, Clone, Copy, Default)]
pub enum KeySource<'k> {
    /// No key: encrypted items are skipped with a warning.
    #[default]
    None,
    /// The library's own unlocked key ([`Library::data_key`]). This is how a restore into the
    /// library an archive came from works: a key borrowed from the library cannot be passed
    /// in while the library is also borrowed mutably for writing.
    Library,
    /// A key the caller holds.
    Given(&'k DataKey),
}

/// Whether triggers in the source are installed. A trigger types text into other programs, so a
/// caller that takes a file from someone else can leave them out after showing the list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Triggers {
    /// Install the source's triggers (the default; a restore of one's own backup).
    #[default]
    Install,
    /// Import every item without its trigger.
    Leave,
}

/// Options shared by every importer. Fields an importer has no use for are ignored.
#[derive(Debug, Clone, Default)]
pub struct ImportOptions<'k> {
    /// Duplicate handling. Applies to every importer.
    pub merge: MergeStrategy,
    /// Archive layout. Applies to `.snipdeck` imports only.
    pub layout: BoardLayout,
    /// The data key for decrypting sensitive items in a `.snipdeck`. Without one, encrypted items
    /// are skipped with a warning.
    pub key: KeySource<'k>,
    /// Data keys the library was sealed under before (`Library::older_keys`), tried after
    /// `key` for a payload it does not open: a backup made before a password change. With
    /// [`KeySource::Library`] an import fills this in itself.
    pub older_keys: &'k [DataKey],
    /// The name of the new board, instead of one derived from the file or folder name.
    pub board_name: Option<String>,
    /// Limits for reading untrusted input.
    pub limits: Limits,
    /// Read and check the whole source and report what the import would add, writing nothing.
    /// The report is worked out from the same plan and the same index of triggers in use as the
    /// write ([`Decoded::preview`](crate::Decoded::preview)); it is not a run that is rolled
    /// back, so a failure that only a write can meet (a locked key ring, a full disk) is not
    /// foreseen. This is the preview the Settings import and Restore show before anything is
    /// written.
    pub dry_run: bool,
    /// Whether the source's triggers are installed.
    pub triggers: Triggers,
}

/// A board name from a file or folder name: trimmed, control characters replaced, shortened to
/// the 100-character name limit, with `fallback` when nothing is left.
pub(crate) fn board_name(raw: &str, fallback: &str) -> Result<Name> {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(Name::MAX_CHARS)
        .collect();
    Ok(Name::new(&cleaned).or_else(|_| Name::new(fallback))?)
}

/// The common ending of every importer: hands the finished plan on for previewing or writing.
pub(crate) fn finish(
    plan: Plan,
    options: &ImportOptions<'_>,
    report: ImportReport,
) -> Decoded<'static> {
    Decoded::new(plan, report, options)
}

/// Reads and checks every source with `decode`, then writes it (or, with `options.dry_run`,
/// only reports what it would add). The one-call form of the two halves in [`Decoded`], for
/// callers that hold the library and have no worker.
pub(crate) fn one_pass<'d, L: Library>(
    lib: &mut L,
    options: &ImportOptions<'_>,
    decode: impl FnOnce(&L, &ImportOptions<'_>) -> Result<Decoded<'d>>,
) -> Result<ImportReport> {
    let decoded = decode(lib, options)?;
    if options.dry_run {
        decoded.preview(lib, None)
    } else {
        decoded.apply(lib, None)
    }
}

/// Imports the `.snipdeck` file at `path`. The default new board is named after the file.
///
/// # Errors
///
/// See [`import_archive`].
pub fn import_archive_path<L: Library>(
    lib: &mut L,
    path: &Path,
    now: Timestamp,
    options: &ImportOptions<'_>,
) -> Result<ImportReport> {
    let file = File::open(path).map_err(|source| Error::File {
        path: path.to_owned(),
        source,
    })?;
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    import_archive(lib, BufReader::new(file), &stem, now, options)
}

/// Reads and checks the `.snipdeck` file at `path` without a library: the half of
/// [`import_archive_path`] that can run on a worker. `options.key` must not be
/// [`KeySource::Library`]: pass the key itself.
///
/// # Errors
///
/// See [`import_archive`].
pub fn decode_archive_path(
    path: &Path,
    now: Timestamp,
    options: &ImportOptions<'_>,
) -> Result<Decoded<'static>> {
    let file = File::open(path).map_err(|source| Error::File {
        path: path.to_owned(),
        source,
    })?;
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    decode_archive(BufReader::new(file), &stem, now, options)
}

/// Imports a `.snipdeck` archive. `source_name` (normally the file name without extension) names
/// the new board unless the options say otherwise.
///
/// Validation covers the zip (limits, names, links), the manifest (format, version, counts),
/// `items.json` (ids, names, keys, timestamps, references, duplicates) and every asset (size and
/// hash). Only then is the library written, in one store transaction (see `plan`).
///
/// # Errors
///
/// An [`Error`] naming the first problem; the library is unchanged. Warnings (sensitive items
/// that need a key, unknown entries) go in the report instead.
pub fn import_archive<L: Library, R: Read + Seek + Send>(
    lib: &mut L,
    reader: R,
    source_name: &str,
    now: Timestamp,
    options: &ImportOptions<'_>,
) -> Result<ImportReport> {
    one_pass(lib, options, |lib, options| {
        // The key may be borrowed from the library; it is dropped with `own` before writing.
        let older;
        let mut own = options.clone();
        if matches!(own.key, KeySource::Library) {
            own.key = lib.data_key().map_or(KeySource::None, KeySource::Given);
            older = lib.older_keys();
            own.older_keys = &older;
        }
        decode_archive(reader, source_name, now, &own)
    })
}

/// Reads and checks a `.snipdeck` archive without a library (see [`import_archive`] for what is
/// validated). The result owns everything it needs, the open archive included.
/// `options.key` must not be [`KeySource::Library`].
///
/// # Errors
///
/// See [`import_archive`].
pub fn decode_archive<'a, R: Read + Seek + Send + 'a>(
    reader: R,
    source_name: &str,
    now: Timestamp,
    options: &ImportOptions<'_>,
) -> Result<Decoded<'a>> {
    let mut archive = SafeArchive::open(reader, options.limits)?;
    let mut report = ImportReport::default();
    let manifest = read_manifest(&archive.read_manifest()?, &mut report)?;
    let doc: ItemsDoc =
        parse_items_doc(&archive.read_items()?, options.limits.max_items).map_err(|e| match e {
            ItemsParseError::TooManyItems => Error::LimitExceeded {
                what: "item count",
                limit: options.limits.max_items as u64,
            },
            ItemsParseError::Malformed(reason) => Error::malformed(ITEMS, reason),
        })?;

    let name = board_name(
        options.board_name.as_deref().unwrap_or(source_name),
        "Imported",
    )?;
    let built = build_plan(&doc, &manifest, &archive, options, name, now)?;
    let mut plan = built.plan;
    if archive.unknown_entries() > 0 {
        report.warn(Warning::UnknownEntries {
            count: archive.unknown_entries(),
        });
    }
    if built.unreferenced > 0 {
        report.warn(Warning::UnreferencedAssets {
            count: built.unreferenced,
        });
    }
    if built.truncated > 0 {
        report.warn(Warning::Note(Note::TitleCut {
            count: built.truncated,
            title_chars: TITLE_CHARS,
            source_chars: SOURCE_APP_CHARS,
        }));
    }
    if built.names_cut > 0 {
        report.warn(Warning::Note(Note::ListNamesCut {
            count: built.names_cut,
        }));
    }
    if manifest.sensitive_omitted > 0 {
        report.warn(Warning::SensitiveOmittedByExport {
            count: manifest.sensitive_omitted,
        });
    }
    if manifest.skipped_unreadable > 0 {
        report.warn(Warning::SkippedByExport {
            count: manifest.skipped_unreadable,
        });
    }

    // Decrypted payloads are moved into the plan here, so the key is no longer needed after.
    let key = match options.key {
        KeySource::None | KeySource::Library => None,
        KeySource::Given(key) => Some(key),
    };
    let keys: Vec<&DataKey> = key.into_iter().chain(options.older_keys).collect();
    verify(
        &mut archive,
        &mut plan,
        &keys,
        options.limits.max_total_bytes,
        options.limits.max_sensitive_bytes,
        &mut report,
    )?;

    let fetch = move |asset: &AssetRef| -> Result<Vec<u8>> {
        // Encrypted payloads were decrypted into the plan; only plain assets are fetched.
        let bytes = archive.read_asset(&asset.hash)?;
        // The file was verified before writing began; check again in case it changed
        // underneath us since.
        if blake3::hash(&bytes).as_bytes() != asset.hash.as_bytes() {
            return Err(Error::AssetMismatch {
                asset: asset.hash.to_string(),
                reason: "it changed while the import was running".to_owned(),
            });
        }
        Ok(bytes)
    };
    Ok(Decoded::with_assets(plan, report, options, Box::new(fetch)))
}

/// Reads `manifest.json`: checks it is a Snipdeck manifest of a readable version before looking
/// at anything else in it.
fn read_manifest(bytes: &[u8], report: &mut ImportReport) -> Result<Manifest> {
    let header: Header =
        serde_json::from_slice(bytes).map_err(|e| Error::malformed(MANIFEST, e.to_string()))?;
    if header.format.as_deref() != Some(FORMAT_NAME) {
        return Err(Error::UnsupportedFormat(
            "`format` is not `snipdeck-archive`".to_owned(),
        ));
    }
    let version = header
        .format_version
        .ok_or_else(|| Error::UnsupportedFormat("`format_version` is missing".to_owned()))?;
    let (major, minor) = version
        .split_once('.')
        .and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?)))
        .ok_or_else(|| Error::UnsupportedFormat(format!("`{version}` is not `major.minor`")))?;
    if major == 0 {
        return Err(Error::UnsupportedFormat(
            "major version 0 does not exist".to_owned(),
        ));
    }
    if major > MAJOR {
        return Err(Error::FormatTooNew {
            found: version,
            supported_major: MAJOR,
        });
    }
    if minor > MINOR {
        report.warn(Warning::NewerMinorVersion { found: version });
    }
    serde_json::from_slice(bytes).map_err(|e| Error::malformed(MANIFEST, e.to_string()))
}

struct Built {
    plan: Plan,
    /// Assets in the archive that no item refers to.
    unreferenced: usize,
    /// Items whose title or source app was cut to its cap.
    truncated: usize,
    /// Lists whose `Board / List` name was cut.
    names_cut: usize,
}

/// The longest item title an archive may bring, in characters; longer ones are cut.
const TITLE_CHARS: usize = snipdeck_core::Item::TITLE_MAX_CHARS;
/// The longest `source_app` an archive may bring, in characters; longer ones are cut.
const SOURCE_APP_CHARS: usize = 256;

/// An id in the canonical 36-character hyphenated form (`docs/format.md`); the parsers behind
/// `FromStr` also take braces, `urn:uuid:` and unhyphenated forms, which are not the format.
fn parse_id<T: FromStr<Err = snipdeck_core::Error>>(text: &str, what: &str) -> Result<T> {
    let parsed = if text.len() == 36 {
        text.parse().ok()
    } else {
        None
    };
    parsed.ok_or_else(|| {
        Error::malformed(
            ITEMS,
            format!(
                "`{}` is not a valid {what} id",
                crate::error::display_name(text)
            ),
        )
    })
}

fn parse_time(text: &str, what: &str) -> Result<Timestamp> {
    let at: Timestamp = text.parse().map_err(|_| {
        Error::malformed(
            ITEMS,
            format!(
                "`{}` is not a valid {what} time",
                crate::error::display_name(text)
            ),
        )
    })?;
    // Storage holds nanoseconds in an i64: the years 1677 to 2262.
    i64::try_from(at.as_nanosecond()).map_err(|_| {
        Error::malformed(ITEMS, format!("{what} time {at} is outside 1677 to 2262"))
    })?;
    Ok(at)
}

fn parse_name(text: &str, what: &str) -> Result<Name> {
    match Name::new(text) {
        // A name of only invisible characters was accepted once: one such name must not
        // refuse the whole archive.
        Err(snipdeck_core::Error::EmptyName) if !text.trim().is_empty() => {
            Ok(Name::new("Unnamed")?)
        }
        other => other.map_err(|e| Error::malformed(ITEMS, format!("{what} name: {e}"))),
    }
}

/// The options an item's trigger was written with. A key this build does not know reads as the
/// default, so an archive from a newer one still imports.
fn trigger_options(dto: &ItemDto) -> snipdeck_core::TriggerOptions {
    snipdeck_core::TriggerOptions {
        end: dto
            .trigger_fires
            .as_deref()
            .and_then(snipdeck_core::TriggerEnd::from_key)
            .unwrap_or_default(),
        case: dto
            .trigger_case
            .as_deref()
            .and_then(snipdeck_core::CaseMode::from_key)
            .unwrap_or_default(),
    }
}

fn invalid_trigger(id: ItemId, e: &snipdeck_core::Error) -> Error {
    Error::malformed(ITEMS, format!("item {id} has an invalid trigger: {e}"))
}

fn parse_key<T: FromStr<Err = snipdeck_core::Error>>(text: &str, what: &str) -> Result<T> {
    text.parse().map_err(|_| {
        Error::malformed(
            ITEMS,
            format!(
                "`{}` is not a known {what}",
                crate::error::display_name(text)
            ),
        )
    })
}

fn unique<T: Eq + std::hash::Hash + std::fmt::Display + Copy>(
    seen: &mut HashSet<T>,
    id: T,
    kind: &'static str,
) -> Result<()> {
    if seen.insert(id) {
        Ok(())
    } else {
        Err(Error::DuplicateId {
            kind,
            id: id.to_string(),
        })
    }
}

/// Validates the whole document against the manifest and the archive's entries and turns it
/// into a plan. Nothing is read from assets yet.
fn build_plan<R: Read + Seek>(
    doc: &ItemsDoc,
    manifest: &Manifest,
    archive: &SafeArchive<R>,
    options: &ImportOptions<'_>,
    single_board: Name,
    now: Timestamp,
) -> Result<Built> {
    check_counts(
        doc,
        manifest,
        archive.asset_count(),
        options.limits.max_items,
    )?;

    let mut builder = Builder {
        archive,
        encrypted_declared: manifest.encryption.as_deref() == Some(ENCRYPTION),
        referenced: HashSet::new(),
        tag_index: HashMap::new(),
        seen_lists: HashSet::new(),
        seen_groups: HashSet::new(),
        group_index: HashMap::new(),
        seen_items: HashSet::new(),
        truncated: 0,
        names_cut: 0,
    };
    let (tags, tag_colours, tag_parents) = builder.read_tags(&doc.tags)?;
    let mut plan = Plan {
        tags,
        tag_colours,
        tag_parents,
        boards: Vec::new(),
        reuse_existing: false,
        left_out: Vec::new(),
    };

    let keep_boards = options.layout == BoardLayout::KeepBoards;
    let multi = doc.boards.len() > 1;
    if !keep_boards {
        plan.boards.push(PlanBoard {
            origin: None,
            accent: None,
            icon: None,
            name: single_board,
            created_at: now,
            updated_at: now,
            lists: Vec::new(),
        });
    }
    let mut seen_boards = HashSet::new();
    for board in &doc.boards {
        let board_id: BoardId = parse_id(&board.id, "board")?;
        unique(&mut seen_boards, board_id, "board")?;
        let name = parse_name(&board.name, "board")?;
        let created_at = parse_time(&board.created_at, "board creation")?;
        let updated_at = parse_time(&board.updated_at, "board update")?;

        let prefix = (!keep_boards && multi).then_some(&name);
        let mut lists = Vec::with_capacity(board.lists.len());
        for list in &board.lists {
            lists.push(builder.list(list, prefix)?);
        }
        let accent = board
            .accent
            .as_deref()
            .map(|a| parse_key::<ListAccent>(a, "board accent"))
            .transpose();
        // A merge keeps what it knows: a colour or icon from a newer version is left at the default.
        let accent = if keep_boards {
            accent?
        } else {
            accent.unwrap_or(None)
        };
        let icon = board
            .icon
            .as_deref()
            .map(|i| parse_key::<ListIcon>(i, "board icon"))
            .transpose();
        let icon = if keep_boards {
            icon?
        } else {
            icon.unwrap_or(None)
        };
        if keep_boards {
            plan.boards.push(PlanBoard {
                origin: Some(board_id),
                name,
                accent,
                icon,
                created_at,
                updated_at,
                lists,
            });
        } else if let Some(target) = plan.boards.first_mut() {
            // Merged boards keep their colour and icon: on the new board when there is one of them,
            // else on their lists that have none of their own.
            if multi {
                for list in &mut lists {
                    list.accent = list.accent.or(accent);
                    list.icon = list.icon.or(icon);
                }
            } else {
                target.accent = accent;
                target.icon = icon;
            }
            target.lists.extend(lists);
        }
    }

    distrust_claims(&mut plan, now, options.merge == MergeStrategy::Restore);

    let unreferenced = archive
        .asset_hashes()
        .filter(|h| !builder.referenced.contains(h))
        .count();
    Ok(Built {
        plan,
        unreferenced,
        truncated: builder.truncated,
        names_cut: builder.names_cut,
    })
}

/// What a file says about time and use is a claim, not a fact: nothing may be dated after `now`
/// (it would sort first and, for the Trash, never expire), and use counts only carry over when
/// the file is the user's own backup being restored (DATA-10).
fn distrust_claims(plan: &mut Plan, now: Timestamp, own_backup: bool) {
    let cap = |t: &mut Timestamp| *t = (*t).min(now);
    for board in &mut plan.boards {
        cap(&mut board.created_at);
        cap(&mut board.updated_at);
        for list in &mut board.lists {
            cap(&mut list.created_at);
            cap(&mut list.updated_at);
            for item in &mut list.items {
                cap(&mut item.created_at);
                cap(&mut item.updated_at);
                if own_backup {
                    if let Some(t) = &mut item.last_used_at {
                        cap(t);
                    }
                } else {
                    item.use_count = 0;
                    item.last_used_at = None;
                }
            }
        }
    }
}

/// The manifest's counts must equal what the document and the zip really hold.
fn check_counts(
    doc: &ItemsDoc,
    manifest: &Manifest,
    assets: usize,
    max_items: usize,
) -> Result<()> {
    let lists: usize = doc.boards.iter().map(|b| b.lists.len()).sum();
    let items: usize = doc
        .boards
        .iter()
        .flat_map(|b| &b.lists)
        .map(|l| l.items.len())
        .sum();
    let counts = [
        ("boards", manifest.counts.boards, doc.boards.len()),
        ("lists", manifest.counts.lists, lists),
        ("items", manifest.counts.items, items),
        ("tags", manifest.counts.tags, doc.tags.len()),
        ("assets", manifest.counts.assets, assets),
    ];
    for (what, declared, actual) in counts {
        if declared != actual as u64 {
            return Err(Error::CountMismatch {
                what,
                declared,
                actual: actual as u64,
            });
        }
    }
    if items > max_items {
        return Err(Error::LimitExceeded {
            what: "item count",
            limit: max_items as u64,
        });
    }
    Ok(())
}

/// Validation state while turning the document into a plan.
struct Builder<'a, R: Read + Seek> {
    archive: &'a SafeArchive<R>,
    encrypted_declared: bool,
    /// Assets some item refers to.
    referenced: HashSet<BlobRef>,
    tag_index: HashMap<TagId, usize>,
    seen_lists: HashSet<ListId>,
    seen_groups: HashSet<GroupId>,
    /// The current list's groups by id, as indexes into `PlanList::groups`.
    group_index: HashMap<GroupId, usize>,
    seen_items: HashSet<ItemId>,
    /// Items whose title or source app was cut.
    truncated: usize,
    /// Lists whose `Board / List` name was cut.
    names_cut: usize,
}

impl<R: Read + Seek> Builder<'_, R> {
    /// Tags: ids unique, names valid. Tags whose names are equal ignoring case merge into one.
    #[expect(
        clippy::type_complexity,
        reason = "the three parallel columns of the plan's tags"
    )]
    fn read_tags(
        &mut self,
        tags: &[TagDto],
    ) -> Result<(Vec<Name>, Vec<Option<ItemLabel>>, Vec<Option<usize>>)> {
        let mut seen = HashSet::new();
        let mut names: Vec<Name> = Vec::new();
        let mut colours: Vec<Option<ItemLabel>> = Vec::new();
        let mut by_key: HashMap<String, usize> = HashMap::new();
        let mut wanted_parents: Vec<(usize, TagId)> = Vec::new();
        for tag in tags {
            let id: TagId = parse_id(&tag.id, "tag")?;
            unique(&mut seen, id, "tag")?;
            let name = parse_name(&tag.name, "tag")?;
            let colour = tag
                .colour
                .as_deref()
                .map(|c| parse_key::<ItemLabel>(c, "tag colour"))
                .transpose()?;
            let index = *by_key.entry(name_key(name.as_str())).or_insert_with(|| {
                names.push(name.clone());
                colours.push(None);
                names.len() - 1
            });
            // Two tags that merge keep the first colour any of them names.
            if colours[index].is_none() {
                colours[index] = colour;
            }
            if let Some(parent) = &tag.parent {
                wanted_parents.push((index, parse_id(parent, "tag parent")?));
            }
            self.tag_index.insert(id, index);
        }
        // Parents by the index of the tag they became (two tags that merged keep the first
        // parent either names). A parent the file does not hold, or a loop, is refused.
        let mut parents: Vec<Option<usize>> = vec![None; names.len()];
        for (index, parent) in wanted_parents {
            let Some(&parent_index) = self.tag_index.get(&parent) else {
                return Err(Error::malformed(
                    ITEMS,
                    "a tag is nested under a tag the file does not hold".to_owned(),
                ));
            };
            if parents[index].is_none() && parent_index != index {
                parents[index] = Some(parent_index);
            }
        }
        // Each tag is walked once: `walk[i]` is the walk (from 1) that first passed tag `i`,
        // so meeting the current walk again is a loop.
        let mut walk = vec![0; names.len()];
        for start in 0..names.len() {
            let mut at = Some(start);
            while let Some(i) = at {
                if walk[i] == start + 1 {
                    return Err(Error::malformed(
                        ITEMS,
                        "the tags are nested in a loop".to_owned(),
                    ));
                }
                if walk[i] != 0 {
                    break;
                }
                walk[i] = start + 1;
                at = parents[i];
            }
        }
        Ok((names, colours, parents))
    }

    /// The nesting of a list's groups (1.3). A parent the list does not hold, a loop, a parent
    /// listed after its child and a nesting deeper than `MAX_GROUP_DEPTH` levels are refused;
    /// an archive without the field has flat groups.
    fn read_group_parents(&self, dto: &ListDto, list: &mut PlanList) -> Result<()> {
        for (index, group) in dto.groups.iter().enumerate() {
            let Some(parent) = &group.parent else {
                continue;
            };
            let parent: GroupId = parse_id(parent, "group parent")?;
            let Some(&at) = self.group_index.get(&parent) else {
                return Err(Error::malformed(
                    ITEMS,
                    "a group is nested in a group the list does not hold".to_owned(),
                ));
            };
            if at >= index {
                return Err(Error::malformed(
                    ITEMS,
                    "the groups are nested in a loop or listed before the group they are in"
                        .to_owned(),
                ));
            }
            list.groups[index].parent = Some(at);
        }
        for index in 0..list.groups.len() {
            let mut depth = 1;
            let mut at = list.groups[index].parent;
            while let Some(up) = at {
                depth += 1;
                if depth > snipdeck_core::MAX_GROUP_DEPTH {
                    return Err(Error::malformed(
                        ITEMS,
                        "the groups are nested deeper than three levels".to_owned(),
                    ));
                }
                at = list.groups[up].parent;
            }
        }
        Ok(())
    }

    /// One list. `prefix` is the archive board's name when boards are being merged into one.
    fn list(&mut self, dto: &ListDto, prefix: Option<&Name>) -> Result<PlanList> {
        let id: ListId = parse_id(&dto.id, "list")?;
        unique(&mut self.seen_lists, id, "list")?;
        let mut name = parse_name(&dto.name, "list")?;
        if let Some(board) = prefix {
            let joined = format!("{board} / {name}");
            self.names_cut += usize::from(joined.chars().count() > Name::MAX_CHARS);
            name = board_name(&joined, "List")?;
        }
        let mut list = PlanList::new(name, parse_time(&dto.created_at, "list creation")?);
        list.origin = Some(id);
        list.updated_at = parse_time(&dto.updated_at, "list update")?;
        list.accent = dto
            .accent
            .as_deref()
            .map(|a| parse_key::<ListAccent>(a, "list accent"))
            .transpose()?;
        list.icon = dto
            .icon
            .as_deref()
            .map(|i| parse_key::<ListIcon>(i, "list icon"))
            .transpose()?;
        list.view = parse_key::<ListView>(&dto.view, "list view")?;
        list.sort = snipdeck_core::Sort::from_key(&dto.sort).map_err(|_| {
            Error::malformed(
                ITEMS,
                format!(
                    "`{}` is not a known list sort",
                    crate::error::display_name(&dto.sort)
                ),
            )
        })?;
        self.group_index.clear();
        for group in &dto.groups {
            let id: GroupId = parse_id(&group.id, "group")?;
            unique(&mut self.seen_groups, id, "group")?;
            self.group_index.insert(id, list.groups.len());
            let colour = group
                .colour
                .as_deref()
                .map(|c| parse_key::<ListAccent>(c, "group colour"))
                .transpose()?;
            list.groups.push(PlanGroup {
                origin: Some(id),
                name: parse_name(&group.name, "group")?,
                collapsed: group.collapsed,
                colour,
                parent: None,
            });
        }
        self.read_group_parents(dto, &mut list)?;
        for item in &dto.items {
            let item_id: ItemId = parse_id(&item.id, "item")?;
            unique(&mut self.seen_items, item_id, "item")?;
            list.items.push(self.item(item, item_id)?);
        }
        Ok(list)
    }

    fn item(&mut self, dto: &ItemDto, id: ItemId) -> Result<PlanItem> {
        let mut tags = BTreeSet::new();
        for tag in &dto.tags {
            let tag_id: TagId = parse_id(tag, "tag")?;
            let index = self.tag_index.get(&tag_id).ok_or_else(|| {
                Error::malformed(
                    ITEMS,
                    format!("item {id} uses tag {tag_id}, which is not in `tags`"),
                )
            })?;
            tags.insert(*index);
        }
        if dto.formats.is_empty() {
            return Err(Error::malformed(ITEMS, format!("item {id} has no formats")));
        }
        // An encrypted payload on an item that says it is not sensitive would be decrypted with
        // the library key and stored as plain text: a tampered `items.json` could strip the flag.
        let any_encrypted = dto.formats.iter().any(|f| {
            f.encrypted
                || f.files
                    .as_deref()
                    .is_some_and(|files| files.iter().any(|file| file.encrypted))
        });
        if any_encrypted && !dto.sensitive {
            return Err(Error::malformed(
                ITEMS,
                format!(
                    "item {id} (`{}`) has an encrypted payload but is not marked sensitive",
                    crate::error::display_name(&dto.title)
                ),
            ));
        }
        let mut kinds = HashSet::new();
        let mut formats = Vec::with_capacity(dto.formats.len());
        for format in &dto.formats {
            let kind: FormatKind = parse_key(&format.kind, "format kind")?;
            if !kinds.insert(kind) {
                return Err(Error::malformed(
                    ITEMS,
                    format!("item {id} repeats the `{kind}` format"),
                ));
            }
            formats.push(self.format(format, kind, id)?);
        }
        check_shape(&formats)?;
        let title = truncate_chars(&dto.title, TITLE_CHARS);
        let source_app = dto
            .source_app
            .as_deref()
            .map(|s| truncate_chars(s, SOURCE_APP_CHARS));
        if title.len() != dto.title.len() || source_app != dto.source_app {
            self.truncated += 1;
        }
        Ok(PlanItem {
            origin: Some(id),
            title,
            kind: parse_key::<ItemKind>(&dto.kind, "item kind")?,
            pinned: dto.pinned,
            sensitive: dto.sensitive,
            always_plain: dto.always_plain,
            label: dto
                .label
                .as_deref()
                .map(|l| parse_key::<ItemLabel>(l, "item label"))
                .transpose()?,
            trigger: dto
                .trigger
                .as_deref()
                .map(|t| {
                    Trigger::new(t)
                        .map(|t| t.with_options(trigger_options(dto)))
                        .map_err(|e| invalid_trigger(id, &e))
                })
                .transpose()?,
            group: dto
                .group
                .as_deref()
                .map(|g| {
                    let gid: GroupId = parse_id(g, "group")?;
                    self.group_index.get(&gid).copied().ok_or_else(|| {
                        Error::malformed(
                            ITEMS,
                            format!("item {id} is in group {gid}, which its list does not list"),
                        )
                    })
                })
                .transpose()?,
            use_count: dto.use_count,
            last_used_at: dto
                .last_used_at
                .as_deref()
                .map(|t| parse_time(t, "last use"))
                .transpose()?,
            source_app,
            created_at: parse_time(&dto.created_at, "item creation")?,
            updated_at: parse_time(&dto.updated_at, "item update")?,
            tags,
            formats,
            preview: dto.preview.clone(),
            content_hash: [0; 32],
        })
    }

    fn format(&mut self, dto: &FormatDto, kind: FormatKind, item: ItemId) -> Result<PlanFormat> {
        let text = matches!(kind, FormatKind::Text | FormatKind::Html | FormatKind::Rtf);
        if kind == FormatKind::Files {
            let files = dto
                .files
                .as_deref()
                .filter(|f| !f.is_empty())
                .ok_or_else(|| {
                    Error::malformed(ITEMS, format!("item {item}: a `files` format needs files"))
                })?;
            if files.len() > Limits::MAX_FILES_PER_FORMAT {
                return Err(Error::LimitExceeded {
                    what: "files per item",
                    limit: Limits::MAX_FILES_PER_FORMAT as u64,
                });
            }
            let mut out = Vec::with_capacity(files.len());
            for (index, file) in files.iter().enumerate() {
                // Validates the name (one Windows-valid path component) as the store would.
                let placeholder = Content::Inline(Inline::new(Vec::new())?);
                FileEntry::new(&file.name, placeholder)?;
                let payload = Payload {
                    asset: &file.asset,
                    size: file.size,
                    encrypted: file.encrypted,
                    slot: Slot::File(u32::try_from(index).unwrap_or(u32::MAX)),
                    text: false,
                };
                out.push(PlanFile {
                    name: file.name.clone(),
                    source: Source::Asset(self.asset_ref(&payload, item)?),
                });
            }
            return Ok(PlanFormat::Files(out));
        }
        let (Some(asset), Some(size)) = (dto.asset.as_deref(), dto.size) else {
            return Err(Error::malformed(
                ITEMS,
                format!("item {item}: the `{kind}` format needs `asset` and `size`"),
            ));
        };
        let payload = Payload {
            asset,
            size,
            encrypted: dto.encrypted,
            slot: Slot::Format(kind),
            text,
        };
        Ok(PlanFormat::Single {
            kind,
            source: Source::Asset(self.asset_ref(&payload, item)?),
        })
    }

    /// Checks one payload reference against the archive and records it as used.
    fn asset_ref(&mut self, payload: &Payload<'_>, item: ItemId) -> Result<AssetRef> {
        let hash: BlobRef = payload.asset.parse().map_err(|_| {
            Error::malformed(
                ITEMS,
                format!(
                    "`{}` is not a lowercase 64-digit hash",
                    crate::error::display_name(payload.asset)
                ),
            )
        })?;
        match self.archive.asset_size(&hash) {
            None => {
                return Err(Error::AssetMismatch {
                    asset: hash.to_string(),
                    reason: "it is not in the archive".to_owned(),
                });
            }
            Some(actual) if actual != payload.size => {
                return Err(Error::AssetMismatch {
                    asset: hash.to_string(),
                    reason: format!(
                        "the item says {} bytes, the archive holds {actual}",
                        payload.size
                    ),
                });
            }
            Some(_) => {}
        }
        if payload.encrypted && !self.encrypted_declared {
            return Err(Error::malformed(
                MANIFEST,
                "an item has an encrypted payload but `encryption` is not `SNENC2`",
            ));
        }
        if payload.text && !payload.encrypted && payload.size > TEXT_LIMIT {
            return Err(Error::LimitExceeded {
                what: "text size",
                limit: TEXT_LIMIT,
            });
        }
        self.referenced.insert(hash);
        Ok(AssetRef {
            hash,
            encrypted_for: payload.encrypted.then_some((item, payload.slot)),
        })
    }
}

/// Runs core's own checks on the shape of an item's formats (no repeated kind, no repeated file
/// name) with empty stand-in payloads, so that nothing core would refuse reaches the write.
fn check_shape(formats: &[PlanFormat]) -> Result<()> {
    let stand_in = Content::Inline(Inline::new(Vec::new())?);
    let mut shape = Vec::with_capacity(formats.len());
    for format in formats {
        shape.push(match format {
            PlanFormat::Single { kind, .. } => match kind {
                FormatKind::Text => Format::Text(stand_in.clone()),
                FormatKind::Html => Format::Html(stand_in.clone()),
                FormatKind::Rtf => Format::Rtf(stand_in.clone()),
                FormatKind::Png => Format::Png(stand_in.clone()),
                FormatKind::Files => {
                    return Err(Error::malformed(ITEMS, "`files` is not a single payload"));
                }
            },
            PlanFormat::Files(files) => Format::Files(
                files
                    .iter()
                    .map(|f| FileEntry::new(&f.name, stand_in.clone()))
                    .collect::<core::result::Result<_, _>>()?,
            ),
        });
    }
    Formats::new(shape)?;
    Ok(())
}

/// A payload reference as the document states it.
struct Payload<'a> {
    asset: &'a str,
    size: u64,
    encrypted: bool,
    slot: Slot,
    /// Whether it is a text-like format with the 5 MiB limit.
    text: bool,
}

/// Whether an item can be imported.
enum Verdict {
    Keep,
    /// It has encrypted payloads and no key was given.
    NeedsKey,
    /// Its encrypted payloads do not open with the key given.
    CannotDecrypt,
}

/// State shared by the asset checks of one import.
struct Verified {
    /// Plain assets already checked, with whether UTF-8 was required.
    plain: HashSet<(BlobRef, bool)>,
    /// Bytes of decrypted payload the plan may still hold in memory.
    decrypt_budget: u64,
    /// The budget at the start, for the error.
    decrypt_limit: u64,
    /// Bytes of encrypted asset the checks may still read. Every reference reads and decrypts
    /// its asset again (the envelope is bound to the item), so many items pointing at one big
    /// asset would otherwise cost one read each without limit.
    read_budget: u64,
    /// The budget at the start, for the error.
    read_budget_limit: u64,
}

/// Result of checking one asset.
enum Checked {
    /// Fine. `decrypted` is the plaintext of an encrypted payload, which replaces the asset in
    /// the plan.
    Ok {
        hash: [u8; 32],
        len: u64,
        decrypted: Option<Vec<u8>>,
    },
    NeedsKey,
    CannotDecrypt,
}

/// Reads and checks every asset the plan uses, computes each item's content hash, and drops the
/// items that cannot be imported because their encrypted payloads cannot be opened.
fn verify<R: Read + Seek>(
    archive: &mut SafeArchive<R>,
    plan: &mut Plan,
    keys: &[&DataKey],
    read_limit: u64,
    decrypt_limit: u64,
    report: &mut ImportReport,
) -> Result<()> {
    let mut verified = Verified {
        plain: HashSet::new(),
        decrypt_budget: decrypt_limit,
        decrypt_limit,
        read_budget: read_limit,
        read_budget_limit: read_limit,
    };
    let mut needs_key = 0_usize;
    let mut left_out = Vec::new();
    for board in &mut plan.boards {
        for list in &mut board.lists {
            let items = std::mem::take(&mut list.items);
            for mut item in items {
                let sealed = is_sealed(&item);
                let verdict = verify_item(archive, &mut item, keys, &mut verified)?;
                if matches!(verdict, Verdict::Keep) {
                    report.sensitive_opened += usize::from(sealed);
                    list.items.push(item);
                    continue;
                }
                report.items_skipped += 1;
                report.sensitive_skipped += 1;
                left_out.push(SensitiveItem {
                    origin: item.origin,
                    board: board.name.to_string(),
                    list: list.name.to_string(),
                    title: item.title.clone(),
                    updated_at: item.updated_at,
                });
                if matches!(verdict, Verdict::NeedsKey) {
                    needs_key += 1;
                } else {
                    report.warn(Warning::CannotDecrypt { title: item.title });
                }
            }
        }
    }
    plan.left_out = left_out;
    if needs_key > 0 {
        // One for them all, so it is kept whatever the number of the others.
        report
            .warnings
            .push(Warning::SensitiveNeedKey { count: needs_key });
    }
    Ok(())
}

/// Whether any payload of `item` is encrypted in its archive.
fn is_sealed(item: &PlanItem) -> bool {
    let sealed =
        |source: &Source| matches!(source, Source::Asset(asset) if asset.encrypted_for.is_some());
    item.formats.iter().any(|format| match format {
        PlanFormat::Single { source, .. } => sealed(source),
        PlanFormat::Files(files) => files.iter().any(|file| sealed(&file.source)),
    })
}

fn verify_item<R: Read + Seek>(
    archive: &mut SafeArchive<R>,
    item: &mut PlanItem,
    keys: &[&DataKey],
    verified: &mut Verified,
) -> Result<Verdict> {
    let mut hasher = ContentHasher::new();
    for format in &mut item.formats {
        match format {
            PlanFormat::Single { kind, source } => {
                let text = matches!(kind, FormatKind::Text | FormatKind::Html | FormatKind::Rtf);
                let utf8 = matches!(kind, FormatKind::Text | FormatKind::Html);
                match check_source(archive, source, text, utf8, keys, verified)? {
                    Checked::Ok {
                        hash,
                        len,
                        decrypted,
                    } => {
                        hasher.single(*kind, &hash, len);
                        if let Some(plain) = decrypted {
                            *source = Source::Bytes(plain);
                        }
                    }
                    Checked::NeedsKey => return Ok(Verdict::NeedsKey),
                    Checked::CannotDecrypt => return Ok(Verdict::CannotDecrypt),
                }
            }
            PlanFormat::Files(files) => {
                let mut parts = Vec::with_capacity(files.len());
                for file in files.iter_mut() {
                    match check_source(archive, &file.source, false, false, keys, verified)? {
                        Checked::Ok {
                            hash,
                            len,
                            decrypted,
                        } => {
                            parts.push((file.name.clone(), hash, len));
                            if let Some(plain) = decrypted {
                                file.source = Source::Bytes(plain);
                            }
                        }
                        Checked::NeedsKey => return Ok(Verdict::NeedsKey),
                        Checked::CannotDecrypt => return Ok(Verdict::CannotDecrypt),
                    }
                }
                let parts: Vec<_> = parts.iter().map(|(n, h, l)| (n.as_str(), *h, *l)).collect();
                hasher.files(&parts);
            }
        }
    }
    item.content_hash = hasher.finish();
    Ok(Verdict::Keep)
}

fn check_source<R: Read + Seek>(
    archive: &mut SafeArchive<R>,
    source: &Source,
    text: bool,
    utf8: bool,
    keys: &[&DataKey],
    verified: &mut Verified,
) -> Result<Checked> {
    let Source::Asset(asset) = source else {
        // Archive plans only hold assets until their encrypted payloads are decrypted below.
        return Err(Error::malformed(
            ITEMS,
            "internal: unexpected in-memory payload",
        ));
    };
    let name_mismatch = || Error::AssetMismatch {
        asset: asset.hash.to_string(),
        reason: "its bytes do not match its hash".to_owned(),
    };
    match asset.encrypted_for {
        None => {
            let size = archive.asset_size(&asset.hash).unwrap_or(0);
            if utf8 {
                if verified.plain.insert((asset.hash, true)) {
                    let bytes = archive.read_asset(&asset.hash)?;
                    if blake3::hash(&bytes).as_bytes() != asset.hash.as_bytes() {
                        return Err(name_mismatch());
                    }
                    if std::str::from_utf8(&bytes).is_err() {
                        return Err(Error::AssetMismatch {
                            asset: asset.hash.to_string(),
                            reason: "a text or HTML payload is not valid UTF-8".to_owned(),
                        });
                    }
                }
            } else if verified.plain.insert((asset.hash, false))
                && archive.hash_asset(&asset.hash)? != *asset.hash.as_bytes()
            {
                return Err(name_mismatch());
            }
            Ok(Checked::Ok {
                hash: *asset.hash.as_bytes(),
                len: size,
                decrypted: None,
            })
        }
        Some((item, slot)) => {
            if keys.is_empty() {
                return Ok(Checked::NeedsKey);
            }
            verified.read_budget = verified
                .read_budget
                .checked_sub(archive.asset_size(&asset.hash).unwrap_or(0))
                .ok_or(Error::LimitExceeded {
                    what: "encrypted asset bytes read",
                    limit: verified.read_budget_limit,
                })?;
            let bytes = archive.read_asset(&asset.hash)?;
            if blake3::hash(&bytes).as_bytes() != asset.hash.as_bytes() {
                return Err(name_mismatch());
            }
            // The current key first, then each older one (a backup from before a password
            // change). A failed try costs one pass over the bytes and reveals nothing.
            let opened = keys
                .iter()
                .find_map(|key| decrypt_payload(key, &item, slot, &bytes).ok());
            let Some(plain) = opened else {
                return Ok(Checked::CannotDecrypt);
            };
            if text && plain.len() as u64 > TEXT_LIMIT {
                return Err(Error::LimitExceeded {
                    what: "text size",
                    limit: TEXT_LIMIT,
                });
            }
            if utf8 && std::str::from_utf8(&plain).is_err() {
                return Err(Error::AssetMismatch {
                    asset: asset.hash.to_string(),
                    reason: "a decrypted text or HTML payload is not valid UTF-8".to_owned(),
                });
            }
            let len = plain.len() as u64;
            verified.decrypt_budget =
                verified
                    .decrypt_budget
                    .checked_sub(len)
                    .ok_or(Error::LimitExceeded {
                        what: "decrypted size",
                        limit: verified.decrypt_limit,
                    })?;
            Ok(Checked::Ok {
                hash: *blake3::hash(&plain).as_bytes(),
                len,
                decrypted: Some(plain.to_vec()),
            })
        }
    }
}
