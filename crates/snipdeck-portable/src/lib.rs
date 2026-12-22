//! Data portability for Snipdeck (SPEC §5.9, §5.7a): the `.snipdeck` archive, importers for other
//! tools, and the daily local backup.
//!
//! * [`export_to_writer`] / [`export_to_path`] write a library as a `.snipdeck` zip;
//!   [`import_archive`] / [`import_archive_path`] read one. The format is specified in
//!   `docs/format.md`.
//! * [`import_folder`], [`import_ditto`], [`import_copyq_json`] and [`import_entries`] (a clipboard
//!   history already read into [`HistoryEntry`] values) import other sources and
//!   return the same [`ImportReport`]; so do the text-expander importers
//!   [`import_espanso`], [`import_beeftext`], [`import_textexpander_csv`] and
//!   [`import_phraseexpress_csv`].
//! * [`backup`] writes one backup per local day and prunes old ones; restoring is an import.
//!
//! Everything works on any store implementing the repository traits (the [`Library`] bound),
//! takes the clock as an argument, and does its own file I/O only where a path is passed in.
//!
//! # Security model
//!
//! Archives, databases and folders are **untrusted input**. Nothing is extracted to disk; every
//! zip entry is checked against [`Limits`] before it is decompressed and again while it is;
//! hostile names, links, encrypted entries and overlapping data are refused; and an import
//! validates the whole file before it writes the first record, then writes it all in one
//! store transaction (nothing is saved if any part fails; see `plan`). Sensitive items are never written in plain text: they are
//! left out of an export, or encrypted under the library's data key.
//!
//! # Errors versus warnings
//!
//! An [`Error`] means the input is unusable and the library is unchanged. A [`Warning`] in the
//! [`ImportReport`] means the import went ahead but left something out or changed something:
//! sensitive items that need a key, lossy text decoding, skipped files. The caller decides what to tell the user.

#![forbid(unsafe_code)]
#![allow(
    clippy::missing_errors_doc,
    reason = "every call can fail with storage or I/O errors; the `Error` docs list them"
)]

mod archive;
pub mod backup;
mod check;
mod decoded;
mod dto;
mod error;
mod export;
mod folder;
mod import;
mod importers;
mod limits;
mod plan;
mod report;

pub use check::{ArchiveSummary, Depth, KeyMaterial, archive_key_material, check_archive_path};
pub use decoded::{Decoded, Known};
pub use error::{Error, Result, TOTAL_SIZE};
pub use export::{
    ExportOptions, ExportReport, SensitivePolicy, SkippedItem, export_to_path, export_to_writer,
};
pub use folder::{FolderRisk, folder_risks};
pub use import::{
    BoardLayout, ImportOptions, KeySource, MergeStrategy, Triggers, decode_archive,
    decode_archive_path, import_archive, import_archive_path,
};
pub use importers::{
    HistoryEntry, MEMORY_BUDGET, decode_beeftext, decode_copyq_json, decode_ditto, decode_entries,
    decode_espanso, decode_folder, decode_phraseexpress_csv, decode_textexpander_csv,
    import_beeftext, import_copyq_json, import_ditto, import_entries, import_espanso,
    import_folder, import_phraseexpress_csv, import_textexpander_csv,
};
pub use limits::{ENVELOPE_OVERHEAD_BYTES, Limits, TEXT_LIMIT};
pub use plan::{Library, SensitiveItem, sensitive_not_among};
pub use report::{ImportReport, MAX_TRIGGERS_LISTED, MAX_WARNINGS, Note, Warning};
