//! Property tests for the migration chain, from the oldest supported schema (version 1).
//!
//! A random library is written with plain SQL against the version-1 schema, then migrated one
//! step at a time. After every step the user's data (boards, lists, items, formats, tags, the
//! item-tag links) must read back exactly as it was, and running `migrate` again on the
//! migrated database must change nothing at all (every table and the schema text).
//!
//! 32 cases: each seeds at most 3 boards x 3 lists x 3 items and runs 17 in-memory steps, a few
//! milliseconds a case.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use proptest::prelude::*;
use rusqlite::{Connection, params};

use super::{MIGRATIONS, Migration, Outcome, SCHEMA_VERSION, migrate};

/// One item: title, body text, and which tags (by index into the library's tags) it carries.
type ItemSpec = (String, String, Vec<usize>);
/// One list: its name and items. One board: its name and lists.
type ListSpec = (String, Vec<ItemSpec>);
type BoardSpec = (String, Vec<ListSpec>);

fn name() -> impl Strategy<Value = String> {
    // Non-empty (the schema forbids empty names), non-ASCII included.
    "[A-Za-z0-9 é€]{1,8}"
}

fn library() -> impl Strategy<Value = (Vec<String>, Vec<BoardSpec>)> {
    let item = (
        name(),
        "\\PC{0,24}",
        proptest::collection::vec(0usize..3, 0..3),
    );
    let list = (name(), proptest::collection::vec(item, 0..4));
    let board = (name(), proptest::collection::vec(list, 0..4));
    (
        proptest::collection::btree_set("[a-z]{1,6}", 0..4).prop_map(|s| s.into_iter().collect()),
        proptest::collection::vec(board, 1..4),
    )
}

/// Ids are 16 bytes: a kind byte and a counter, so they are unique and stable.
fn id(kind: u8, n: usize) -> Vec<u8> {
    let mut v = vec![0u8; 16];
    v[0] = kind;
    v[1..9].copy_from_slice(&(n as u64).to_be_bytes());
    v
}

fn seed(conn: &Connection, tags: &[String], boards: &[BoardSpec]) {
    for (t, label) in tags.iter().enumerate() {
        conn.execute(
            "INSERT INTO tags (id, name, name_key) VALUES (?1, ?2, ?2)",
            params![id(4, t), label],
        )
        .unwrap();
    }
    let (mut list_n, mut item_n) = (0, 0);
    for (b, (board, lists)) in boards.iter().enumerate() {
        conn.execute(
            "INSERT INTO boards (id, name, rank, created_at, updated_at) VALUES (?1, ?2, ?3, 10, 11)",
            params![id(1, b), board, (i64::try_from(b).unwrap() + 1) * 1000],
        )
        .unwrap();
        for (l, (list, items)) in lists.iter().enumerate() {
            list_n += 1;
            conn.execute(
                "INSERT INTO lists (id, board_id, name, list_view, list_sort, rank, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, 'compact', 'manual', ?4, 20, 21)",
                params![id(2, list_n), id(1, b), list, (i64::try_from(l).unwrap() + 1) * 1000],
            )
            .unwrap();
            for (i, (title, body, item_tags)) in items.iter().enumerate() {
                item_n += 1;
                conn.execute(
                    "INSERT INTO items (id, list_id, title, kind, preview, pinned, sensitive, always_plain, \
                     use_count, rank, created_at, updated_at) \
                     VALUES (?1, ?2, ?3, 'text', ?4, ?5, 0, 0, ?6, ?7, 30, 31)",
                    params![
                        id(3, item_n),
                        id(2, list_n),
                        title,
                        body,
                        i64::from(i % 2 == 0),
                        i64::try_from(i).unwrap(),
                        (i64::try_from(i).unwrap() + 1) * 1000
                    ],
                )
                .unwrap();
                conn.execute(
                    "INSERT INTO item_formats (item_id, idx, kind, inline_bytes) VALUES (?1, 0, 'text', ?2)",
                    params![id(3, item_n), body.as_bytes()],
                )
                .unwrap();
                let mut seen = std::collections::BTreeSet::new();
                for &t in item_tags {
                    if t < tags.len() && seen.insert(t) {
                        conn.execute(
                            "INSERT INTO item_tags (item_id, tag_id) VALUES (?1, ?2)",
                            params![id(3, item_n), id(4, t)],
                        )
                        .unwrap();
                    }
                }
            }
        }
    }
}

/// The user's data, as plain text rows per table, with ids shown as hex.
fn data(conn: &Connection) -> BTreeMap<&'static str, Vec<String>> {
    const QUERIES: [(&str, &str); 6] = [
        (
            "boards",
            "SELECT hex(id)||'|'||name||'|'||rank||'|'||created_at||'|'||updated_at||'|'||ifnull(deleted_at,'-') FROM boards ORDER BY rank",
        ),
        (
            "lists",
            "SELECT hex(id)||'|'||hex(board_id)||'|'||name||'|'||rank FROM lists ORDER BY hex(id)",
        ),
        (
            "items",
            "SELECT hex(id)||'|'||hex(list_id)||'|'||title||'|'||kind||'|'||preview||'|'||pinned||'|'||use_count||'|'||rank||'|'||created_at||'|'||ifnull(deleted_at,'-') FROM items ORDER BY hex(id)",
        ),
        (
            "formats",
            "SELECT hex(item_id)||'|'||idx||'|'||kind||'|'||hex(inline_bytes) FROM item_formats ORDER BY hex(item_id), idx",
        ),
        (
            "tags",
            "SELECT hex(id)||'|'||name FROM tags ORDER BY hex(id)",
        ),
        (
            "item_tags",
            "SELECT hex(item_id)||'|'||hex(tag_id) FROM item_tags ORDER BY 1",
        ),
    ];
    QUERIES
        .into_iter()
        .map(|(table, sql)| {
            let mut stmt = conn.prepare(sql).unwrap();
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            (table, rows)
        })
        .collect()
}

/// Every table's every row, plus the schema text and the version: "nothing changed" means equal.
fn everything(conn: &Connection) -> Vec<String> {
    let mut out = vec![format!(
        "version {}",
        conn.pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
            .unwrap()
    )];
    let mut stmt = conn
        .prepare("SELECT type, name, ifnull(sql, '') FROM sqlite_master ORDER BY type, name")
        .unwrap();
    let schema: Vec<(String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    for (kind, name, sql) in &schema {
        out.push(format!("{kind} {name}: {sql}"));
        // Shadow tables of the full-text index are covered by the index; dump real tables only.
        if kind == "table" && !name.starts_with("item_fts_") && !name.starts_with("sqlite_") {
            let q = format!("SELECT * FROM \"{name}\"");
            let Ok(mut s) = conn.prepare(&q) else {
                continue;
            };
            let cols = s.column_count();
            let mut rows: Vec<String> = s
                .query_map([], |r| {
                    let mut line = String::new();
                    for c in 0..cols {
                        let v: rusqlite::types::Value = r.get(c)?;
                        write!(line, "{v:?},").unwrap();
                    }
                    Ok(line)
                })
                .unwrap()
                .map(Result::unwrap)
                .collect();
            rows.sort();
            out.extend(rows.into_iter().map(|row| format!("  {name}: {row}")));
        }
    }
    out
}

fn step(conn: &mut Connection, upto: usize) {
    let steps: &[Migration] = &MIGRATIONS[..upto];
    migrate(conn, steps, Path::new(":memory:"), false).unwrap();
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 32, ..ProptestConfig::default() })]

    /// Version 1 data survives every step of the chain unchanged.
    #[test]
    fn data_is_preserved_across_every_migration_step((tags, boards) in library()) {
        let mut conn = Connection::open_in_memory().unwrap();
        step(&mut conn, 1);
        seed(&conn, &tags, &boards);
        let expected = data(&conn);
        for upto in 2..=MIGRATIONS.len() {
            step(&mut conn, upto);
            prop_assert_eq!(&data(&conn), &expected, "after step {}", upto);
        }
    }

    /// Migrating a migrated database again changes nothing, whatever version the data began at.
    #[test]
    fn migrating_twice_is_a_no_op((tags, boards) in library(), start in 1usize..=MIGRATIONS.len()) {
        let mut conn = Connection::open_in_memory().unwrap();
        step(&mut conn, 1);
        seed(&conn, &tags, &boards);
        step(&mut conn, start);
        migrate(&mut conn, MIGRATIONS, Path::new(":memory:"), false).unwrap();
        let before = everything(&conn);
        let again = migrate(&mut conn, MIGRATIONS, Path::new(":memory:"), false).unwrap();
        prop_assert_eq!(again, Outcome { from: SCHEMA_VERSION, to: SCHEMA_VERSION });
        prop_assert_eq!(everything(&conn), before);
    }
}
