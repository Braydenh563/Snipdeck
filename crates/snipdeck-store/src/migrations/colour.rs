//! Version 20 (any colour): a version-19 library with rows in every table keeps all of them, the
//! five colour columns take a name or `#rrggbb` and nothing else, and a step that fails leaves
//! the file as it was.

use std::{collections::BTreeMap, path::Path};

use rusqlite::{Connection, types::Value};

use super::{MIGRATIONS, Migration, Outcome, migrate};

/// The five colour columns.
const COLUMNS: [(&str, &str); 5] = [
    ("boards", "accent"),
    ("lists", "accent"),
    ("item_groups", "colour"),
    ("tags", "colour"),
    ("items", "label"),
];

/// A version-19 library with a row in every table, colours included.
fn library(path: &Path) -> Connection {
    let mut conn = Connection::open(path).unwrap();
    migrate(&mut conn, &MIGRATIONS[..19], path, false).unwrap();
    conn.execute_batch(
        "INSERT INTO boards (id, name, rank, created_at, updated_at, accent, icon)
             VALUES (x'01010101010101010101010101010101', 'Work', 1, 1, 2, 'rose', 'star'),
                    (x'02020202020202020202020202020202', 'Home', 2, 1, 2, NULL, NULL);
         INSERT INTO lists (id, board_id, name, accent, list_view, list_sort, rank, created_at, updated_at, icon)
             VALUES (x'03030303030303030303030303030303', x'01010101010101010101010101010101',
                     'Replies', 'teal', 'palette', 'manual', 1, 3, 4, 'flag');
         INSERT INTO item_groups (id, list_id, name, collapsed, colour)
             VALUES (x'04040404040404040404040404040404', x'03030303030303030303030303030303', 'Outer', 1, 'violet');
         INSERT INTO item_groups (id, list_id, name, collapsed, parent)
             VALUES (x'05050505050505050505050505050505', x'03030303030303030303030303030303', 'Inner', 0,
                     x'04040404040404040404040404040404');
         INSERT INTO items (seq, id, list_id, title, kind, preview, pinned, sensitive, always_plain,
                            use_count, rank, created_at, updated_at, label, group_id)
             VALUES (7, x'06060606060606060606060606060606', x'03030303030303030303030303030303',
                     'Thanks', 'text', 'Thanks all', 1, 0, 0, 3, 1, 5, 6, 'amber',
                     x'05050505050505050505050505050505');
         INSERT INTO item_fts (rowid, title, body) VALUES (7, 'thanks', 'thanks all');
         INSERT INTO item_formats (item_id, idx, kind) VALUES (x'06060606060606060606060606060606', 0, 'files');
         INSERT INTO item_formats (item_id, idx, kind, inline_bytes)
             VALUES (x'06060606060606060606060606060606', 1, 'text', x'61');
         INSERT INTO item_files (item_id, idx, name, inline_bytes)
             VALUES (x'06060606060606060606060606060606', 0, 'a.txt', x'62');
         INSERT INTO tags (id, name, name_key, colour)
             VALUES (x'07070707070707070707070707070707', 'Mail', 'mail', 'green');
         INSERT INTO item_tags (item_id, tag_id)
             VALUES (x'06060606060606060606060606060606', x'07070707070707070707070707070707');
         INSERT INTO triggers (trigger, item_id) VALUES (';ty', x'06060606060606060606060606060606');
         INSERT INTO recent_entries (hash, text, copied_at) VALUES (zeroblob(32), x'63', 9);
         INSERT INTO list_kept_items (list_id, item_id, kept_in, position)
             VALUES (x'03030303030303030303030303030303', x'06060606060606060606060606060606',
                     x'03030303030303030303030303030303', 0);
         INSERT INTO key_ring (id, record) VALUES (1, CAST('SNKEY1x' AS BLOB));",
    )
    .unwrap();
    conn
}

fn tables(conn: &Connection) -> Vec<String> {
    conn.prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
         AND name NOT LIKE 'item_fts%' ORDER BY name",
    )
    .unwrap()
    .query_map([], |r| r.get(0))
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

/// Every row of every table as column name to value, so column order does not matter.
fn rows(conn: &Connection) -> BTreeMap<String, Vec<String>> {
    tables(conn)
        .into_iter()
        .map(|table| {
            let mut stmt = conn.prepare(&format!("SELECT * FROM \"{table}\"")).unwrap();
            let names: Vec<String> = stmt.column_names().into_iter().map(str::to_owned).collect();
            let mut rows: Vec<String> = stmt
                .query_map([], |r| {
                    let mut row = BTreeMap::new();
                    for (i, name) in names.iter().enumerate() {
                        row.insert(name.clone(), r.get::<_, Value>(i)?);
                    }
                    Ok(format!("{row:?}"))
                })
                .unwrap()
                .map(Result::unwrap)
                .collect();
            rows.sort();
            (table, rows)
        })
        .collect()
}

/// Indexes and triggers, by name and text.
fn indexes_and_triggers(conn: &Connection) -> Vec<(String, String)> {
    conn.prepare(
        "SELECT name, ifnull(sql, '') FROM sqlite_master WHERE type IN ('index', 'trigger')
         ORDER BY name",
    )
    .unwrap()
    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

fn found(conn: &Connection) -> Vec<i64> {
    conn.prepare("SELECT rowid FROM item_fts WHERE item_fts MATCH 'thanks'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn version(conn: &Connection) -> u32 {
    conn.pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap()
}

#[test]
fn version_20_keeps_every_row_index_trigger_and_the_search_index() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("snipdeck.db");
    let mut conn = library(&path);
    let before = rows(&conn);
    for (table, contents) in &before {
        assert!(!contents.is_empty(), "{table} has no row to keep");
    }
    let schema = indexes_and_triggers(&conn);

    let outcome = migrate(&mut conn, &MIGRATIONS[..20], &path, true).unwrap();

    assert_eq!(outcome, Outcome { from: 19, to: 20 });
    assert_eq!(rows(&conn), before);
    assert_eq!(indexes_and_triggers(&conn), schema);
    assert_eq!(found(&conn), [7]);
    let check: String = conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(check, "ok");
    assert!(dir.path().join("snipdeck.db.pre-v19.bak").is_file());

    // The delete trigger and the cascades still reach everything that hangs off an item.
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    conn.execute("DELETE FROM items", []).unwrap();
    assert!(found(&conn).is_empty());
    for table in ["item_formats", "item_files", "item_tags", "triggers"] {
        assert!(rows(&conn)[table].is_empty(), "{table}");
    }
}

#[test]
fn each_colour_column_takes_the_names_and_lower_case_hex_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("snipdeck.db");
    let mut conn = library(&path);
    migrate(&mut conn, &MIGRATIONS[..20], &path, false).unwrap();
    for (table, column) in COLUMNS {
        let set = |value: &str| conn.execute(&format!("UPDATE {table} SET {column} = ?1"), [value]);
        for colour in snipdeck_core::Colour::NAMED {
            set(&colour.key()).unwrap();
        }
        for good in ["#000000", "#ffffff", "#3a7bd5"] {
            set(good).unwrap();
        }
        for junk in [
            "",
            "pink",
            "Blue",
            "#FFFFFF",
            "#3A7bd5",
            "#fff",
            "#3a7bd",
            "#3a7bd55",
            "#3a7bd5ff",
            "3a7bd5",
            "#3a7bdg",
            "#3a7bd5 ",
            "x#3a7bd5",
            "#3a7bd5\n",
        ] {
            assert!(set(junk).is_err(), "{table}.{column} took {junk:?}");
        }
        conn.execute(&format!("UPDATE {table} SET {column} = NULL"), [])
            .unwrap();
    }
}

#[test]
fn a_version_20_that_fails_part_way_leaves_the_file_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("snipdeck.db");
    let mut conn = library(&path);
    let before = (rows(&conn), indexes_and_triggers(&conn));
    let broken = Migration {
        sql: Box::leak(format!("{} THIS IS NOT SQL;", MIGRATIONS[19].sql).into_boxed_str()),
        ..MIGRATIONS[19]
    };
    let mut steps = MIGRATIONS[..19].to_vec();
    steps.push(broken);

    migrate(&mut conn, &steps, &path, true).unwrap_err();

    drop(conn);
    let conn = Connection::open(&path).unwrap();
    assert_eq!(version(&conn), 19);
    assert_eq!((rows(&conn), indexes_and_triggers(&conn)), before);
    assert!(
        conn.execute("UPDATE lists SET accent = '#3a7bd5'", [])
            .is_err(),
        "the old check is still there"
    );
}

#[test]
fn the_custom_colours_in_use_come_most_used_first_and_trash_does_not_count() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("snipdeck.db");
    let mut conn = library(&path);
    migrate(&mut conn, MIGRATIONS, &path, true).unwrap();
    conn.execute_batch(
        "UPDATE boards SET accent = '#0000bb';
         UPDATE lists SET accent = '#0000aa';
         UPDATE tags SET colour = '#0000aa';
         UPDATE items SET label = '#0000cc', deleted_at = 1;",
    )
    .unwrap();
    let colours = |limit| {
        crate::items::custom_colours(&conn, limit)
            .unwrap()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(colours(8), ["#0000aa", "#0000bb"]);
    assert_eq!(colours(1), ["#0000aa"]);
}
