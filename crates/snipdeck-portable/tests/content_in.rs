//! Whatever is imported arrives intact, and what could not be brought in is named in the
//! report (finish plan 2026-12-22, package 3).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests unwrap freely; a failure is the test failing"
)]

mod common;

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use common::*;
use rusqlite::Connection;
use snipdeck_portable::{
    Error, HistoryEntry, ImportOptions, ImportReport, MAX_WARNINGS, MergeStrategy, Note, Warning,
    decode_entries, import_ditto, import_espanso, import_folder, import_phraseexpress_csv,
    import_textexpander_csv,
};
use snipdeck_store::{BoardRepo, ItemRepo, ListRepo, Store, TriggerRepo};

/// (list, title, text) of every item.
fn items(store: &Store) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for board in store.boards().unwrap() {
        for list in store.lists(board.id).unwrap() {
            for item in store.items(list.id).unwrap() {
                let formats = store.formats(item.id).unwrap();
                let snipdeck_core::Format::Text(c) = formats.primary() else {
                    panic!("not text")
                };
                let bytes = snipdeck_store::BlobStore::read(store, c).unwrap();
                out.push((
                    list.name.to_string(),
                    item.title,
                    String::from_utf8(bytes.into_owned()).unwrap(),
                ));
            }
        }
    }
    out
}

fn texts(store: &Store) -> Vec<String> {
    items(store).into_iter().map(|i| i.2).collect()
}

fn textexpander(bytes: &[u8]) -> (ImportReport, Store) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("snips.csv");
    fs::write(&path, bytes).unwrap();
    let mut s = store();
    let report = import_textexpander_csv(&mut s, &path, at(1), &ImportOptions::default()).unwrap();
    (report, s)
}

fn note(note: Note) -> Warning {
    Warning::Note(note)
}

// A1-5

#[test]
fn a_windows_1252_csv_from_excel_keeps_its_accents() {
    let (report, s) = textexpander(
        b"Abbreviation,Content,Label\r\n;caf,Caf\xe9 \x93na\xefve\x94 \x96 \x8050,M\xfcller\r\n",
    );
    assert_eq!(texts(&s), ["Café \u{201c}naïve\u{201d} \u{2013} €50"]);
    assert_eq!(items(&s)[0].1, "Müller");
    assert_eq!(
        report.warnings,
        [Warning::WindowsText {
            name: "snips.csv".to_owned()
        }]
    );
}

#[test]
fn a_windows_1252_text_file_in_a_folder_keeps_its_accents() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("note.txt"), b"d\xe9j\xe0 vu").unwrap();
    let mut s = store();
    let report = import_folder(&mut s, dir.path(), at(1), &ImportOptions::default()).unwrap();
    assert_eq!(texts(&s), ["déjà vu"]);
    assert!(matches!(
        report.warnings.as_slice(),
        [Warning::WindowsText { .. }]
    ));
}

/// Damaged UTF-8, and bytes Windows-1252 does not define (Shift-JIS uses them), are not read as
/// Windows-1252.
#[test]
fn damaged_utf8_and_other_encodings_are_not_taken_for_windows_text() {
    for bytes in [
        "Abbreviation,Content\n;a,\u{fc}ber caf\u{e9} "
            .as_bytes()
            .iter()
            .copied()
            .chain([0xff])
            .collect::<Vec<_>>(),
        b"Abbreviation,Content\n;a,\x81\x42".to_vec(),
    ] {
        let (report, _) = textexpander(&bytes);
        assert_eq!(
            report.warnings,
            [Warning::LossyText {
                name: "snips.csv".to_owned()
            }]
        );
    }
}

/// Some Windows-1252 pairs are also valid UTF-8 (German `\u{df}\u{201c}` is DF 93): one such
/// pair among other accented bytes does not spoil the file.
#[test]
fn a_windows_file_with_a_pair_that_looks_like_utf8_is_still_read() {
    let (report, s) = textexpander(b"Abbreviation,Content\n;a,\x84Gru\xdf\x93 aus M\xfcnchen\n");
    assert_eq!(texts(&s), ["\u{201e}Gru\u{df}\u{201c} aus M\u{fc}nchen"]);
    assert!(matches!(
        report.warnings.as_slice(),
        [Warning::WindowsText { .. }]
    ));
}

// A1-12

#[test]
fn an_unknown_header_row_is_imported_and_said_so() {
    let (report, s) = textexpander(b"Kode,Tekst\n;a,hello\n");
    assert_eq!(report.items_added, 2);
    assert_eq!(texts(&s), ["Tekst", "hello"]);
    assert_eq!(
        report.warnings,
        [note(Note::FirstRowImported {
            file: "snips.csv".to_owned()
        })]
    );
}

#[test]
fn headers_in_the_apps_languages_are_recognised() {
    for header in [
        "Autotext,Inhalt,Beschreibung,Ordner",
        "Abreviatura,Contenido,Descripción,Carpeta",
        "Abréviation,Contenu,Description,Dossier",
        "省略形,内容,説明,フォルダー",
        "Abreviação,Conteúdo,Descrição,Pasta",
        "缩写,内容,说明,文件夹",
    ] {
        let csv = format!("{header}\n;a,hello,Greeting,Mail\n");
        let (report, s) = textexpander(csv.as_bytes());
        assert_eq!(
            items(&s),
            [("Mail".to_owned(), "Greeting".to_owned(), "hello".to_owned())],
            "{header}"
        );
        assert_eq!(report.warnings, [], "{header}");
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.csv");
    fs::write(
        &path,
        "Beschreibung;Inhalt;Autotext;Ordner\nGreeting;hello;;Mail\n",
    )
    .unwrap();
    let mut s = store();
    let report = import_phraseexpress_csv(&mut s, &path, at(1), &ImportOptions::default()).unwrap();
    assert_eq!(report.items_added, 1);
    assert_eq!(report.warnings, []);
}

/// A file with no header row whose first snippet's text happens to be a column word in another
/// language keeps that row, and its triggers.
#[test]
fn one_local_column_word_does_not_make_a_data_row_a_header() {
    let (report, s) = textexpander(b";t,texto,Insert word\n;b,bee,B\n");
    assert_eq!(texts(&s), ["texto", "bee"]);
    assert_eq!(report.items_added, 2);
}

// A1-11

#[test]
fn an_unterminated_quote_is_named_with_its_row() {
    let (report, s) = textexpander(b"Abbreviation,Content\n;a,fine\n;b,\"never closed\n;c,lost?\n");
    assert_eq!(texts(&s), ["fine", "never closed\n;c,lost?\n"]);
    assert_eq!(
        report.warnings,
        [note(Note::UnclosedQuote {
            file: "snips.csv".to_owned(),
            row: 3
        })]
    );
}

// A1-18

#[test]
fn groups_folded_into_the_default_list_are_counted() {
    let mut csv = String::from("Abbreviation,Content,Label,Group\n");
    for n in 0..1003 {
        writeln!(csv, ",text {n},name {n},group {n}").unwrap();
    }
    // A second item of a folded group does not count it twice.
    csv.push_str(",more,more,group 1002\n");
    // Nor is an item with no group one.
    csv.push_str(",loose,loose,\n");
    let (report, _) = textexpander(csv.as_bytes());
    assert_eq!(report.items_added, 1005);
    assert_eq!(
        report.warnings,
        [note(Note::GroupsFolded {
            count: 3,
            list: "TextExpander".to_owned()
        })]
    );
}

// The cap on warnings

#[test]
fn a_cut_off_source_is_named_even_after_two_hundred_warnings() {
    let mut report = ImportReport::default();
    for n in 0..MAX_WARNINGS {
        report.warn(Warning::Empty {
            name: n.to_string(),
        });
    }
    let cut = Warning::Truncated {
        reason: "stopped".to_owned(),
    };
    report.warn(cut.clone());
    assert_eq!(report.warnings.len(), MAX_WARNINGS);
    assert_eq!(report.warnings_dropped, 1);
    // First, so the preview (which shows only a few) shows it.
    assert_eq!(report.warnings[0], cut);
}

// A2-16

#[test]
fn history_entries_that_look_like_secrets_are_left_out_and_counted() {
    let entry = |text: &str, looks_secret| HistoryEntry {
        text: text.to_owned(),
        timestamp: None,
        looks_secret,
    };
    let entries = [
        entry("hello", false),
        entry("hunter2-Xy!9", true),
        entry("another", true),
    ];
    let decoded = decode_entries(&entries, "History", at(1), &ImportOptions::default()).unwrap();
    let mut s = store();
    let report = decoded.apply(&mut s, None).unwrap();
    assert_eq!(texts(&s), ["hello"]);
    assert_eq!((report.items_added, report.items_skipped), (1, 2));
    assert_eq!(report.warnings, [note(Note::SecretsLeftOut { count: 2 })]);
}

// A1-13

fn ditto_db(path: &Path, rows: &str) -> Connection {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(
        "CREATE TABLE Main(lID INTEGER, lDate INTEGER, mText TEXT, lDontAutoDelete INTEGER,
             bIsGroup INTEGER, lParentID INTEGER);
         CREATE TABLE Data(lID INTEGER, lParentID INTEGER, strClipBoardFormat TEXT, ooData BLOB);",
    )
    .unwrap();
    conn.execute_batch(rows).unwrap();
    conn
}

#[test]
fn a_ditto_clip_with_no_date_is_dated_now_and_an_unreadable_row_is_counted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Data.db");
    drop(ditto_db(
        &path,
        "INSERT INTO Main VALUES (1, NULL, 'undated', 0, 0, -1);
         INSERT INTO Main VALUES ('junk', 5, 'no id', 0, 0, -1);",
    ));
    let mut s = store();
    let report = import_ditto(&mut s, &path, at(9), &ImportOptions::default()).unwrap();
    assert_eq!(texts(&s), ["undated"]);
    let board = s.boards().unwrap()[0].id;
    let list = s.lists(board).unwrap()[0].id;
    assert_eq!(s.items(list).unwrap()[0].created_at, at(9));
    assert_eq!(report.items_skipped, 1);
    assert_eq!(report.warnings, [note(Note::ClipsUnreadable { count: 1 })]);
}

#[test]
fn an_undated_ditto_clip_sorts_as_the_newest() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Data.db");
    drop(ditto_db(
        &path,
        "INSERT INTO Main VALUES (1, NULL, 'undated', 0, 0, -1);
         INSERT INTO Main VALUES (2, 100, 'old', 0, 0, -1);",
    ));
    let mut s = store();
    import_ditto(&mut s, &path, at(9), &ImportOptions::default()).unwrap();
    assert_eq!(texts(&s), ["undated", "old"]);
}

/// A busy database is not "not a Ditto database".
#[test]
fn a_ditto_database_in_use_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Data.db");
    let holder = ditto_db(&path, "");
    holder.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let mut s = store();
    let error = import_ditto(&mut s, &path, at(9), &ImportOptions::default()).unwrap_err();
    assert!(matches!(error, Error::Sqlite(_)), "{error:?}");
}

// A1-17

/// A name of only invisible characters in an archive does not refuse the whole file.
#[test]
fn an_archive_with_an_invisible_board_name_still_imports() {
    let mut src = store();
    let b = board(&mut src, "Visible");
    let l = list(&mut src, b.id, "L");
    text_item(&mut src, l.id, "T", "body");
    let bytes = export_bytes(&src, &snipdeck_portable::ExportOptions::default());
    let edited = edit_json(&bytes, "items.json", |doc| {
        doc["boards"][0]["name"] = serde_json::json!("\u{200b}\u{2060}");
        doc["boards"][0]["lists"][0]["name"] = serde_json::json!("\u{feff}");
    });
    let mut s = store();
    snipdeck_portable::import_archive(
        &mut s,
        std::io::Cursor::new(&edited),
        "b",
        at(1),
        &ImportOptions {
            layout: snipdeck_portable::BoardLayout::KeepBoards,
            ..ImportOptions::default()
        },
    )
    .unwrap();
    assert_eq!(s.boards().unwrap()[0].name.as_str(), "Unnamed");
    assert_eq!(texts(&s), ["body"]);
}

// Added by the hub: repeats inside one file, and YAML values that look like numbers.

fn skip_duplicates() -> ImportOptions<'static> {
    ImportOptions {
        merge: MergeStrategy::SkipDuplicates,
        ..ImportOptions::default()
    }
}

fn espanso(store: &mut Store, yaml: &str) -> ImportReport {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("base.yml");
    fs::write(&path, yaml).unwrap();
    import_espanso(store, &path, at(1), &skip_duplicates()).unwrap()
}

#[test]
fn two_items_with_the_same_text_in_one_file_both_arrive_and_a_second_import_adds_nothing() {
    let yaml = "matches:\n  - trigger: \":one\"\n    replace: \"same\"\n  - trigger: \":two\"\n    replace: \"same\"\n";
    let mut s = store();
    let first = espanso(&mut s, yaml);
    assert_eq!(texts(&s), ["same", "same"]);
    assert_eq!((first.items_added, first.duplicates_skipped), (2, 0));
    assert_eq!(s.triggers().unwrap().len(), 2);

    let again = espanso(&mut s, yaml);
    assert_eq!((again.items_added, again.duplicates_skipped), (0, 2));
    assert_eq!(texts(&s), ["same", "same"]);
}

#[test]
fn values_that_look_like_numbers_or_booleans_keep_the_text_as_written() {
    let written = [
        "+4915112345678",
        "1.50",
        "0xFF8800",
        "0o17",
        "True",
        "FALSE",
        "-0",
        "1e3",
        "+.5",
        ".inf",
        "-.Inf",
        ".NaN",
        "18446744073709551616",
        "007",
    ];
    let mut yaml = String::from("matches:\n");
    for (i, value) in written.iter().enumerate() {
        writeln!(yaml, "  - trigger: \":t{i}\"\n    replace: {value}").unwrap();
    }
    // In a flow list and behind an anchor too, with a comment after it.
    yaml.push_str("  - {trigger: \":flow\", replace: 2.50}\n");
    yaml.push_str("  - trigger: \":anchored\"\n    replace: &n 3.10 # a note\n");
    yaml.push_str("  - trigger: \":alias\"\n    label: again\n    replace: *n\n");
    let mut s = store();
    let report = espanso(&mut s, &yaml);
    let mut expected: Vec<&str> = written.to_vec();
    expected.extend(["2.50", "3.10", "3.10"]);
    assert_eq!(texts(&s), expected, "{:?}", report.warnings);
}

#[test]
fn merge_keys_and_nulls_still_work_after_the_text_is_kept() {
    let yaml = "defaults: &d\n  word: true\nmatches:\n  - <<: *d\n    trigger: \":a\"\n    replace: 12\n  - trigger: \":b\"\n    replace: ~\n";
    let mut s = store();
    let report = espanso(&mut s, yaml);
    assert_eq!(texts(&s), ["12"], "{:?}", report.warnings);
    assert_eq!(report.items_skipped, 1);
}
