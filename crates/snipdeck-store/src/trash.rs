//! [`TrashRepo`] for [`Store`].
//!
//! Cascade rules:
//! - `trash` sets `deleted_at` on the one record named. What is inside it (a list's items, a
//!   board's lists and their items) is hidden because its parent is, and keeps its own flag
//!   (usually none).
//! - `restore` clears the record's flag and those of its ancestors, so restoring an item inside
//!   a trashed list brings the list (and board) back. Records inside that were trashed on
//!   their own stay in the trash. [`Store::restore_reporting`] also reports what it
//!   revived.
//! - `trashed` lists one entry per deletion the user made: a record whose parents are live, or
//!   that was trashed on its own before a parent was (blind-1 M18: deleting a list must not hide
//!   the items already in the Trash). What a parent's deletion hid is inside the parent's entry.
//! - `purge` permanently deletes records trashed before the cutoff; for a list or board that
//!   includes everything inside it, whatever the inner records' own timestamps.

use rusqlite::{Connection, OptionalExtension, params};
use snipdeck_core::{BoardId, ItemId, ListId, Timestamp};

use crate::batch::Ctx;
use crate::codec::{
    blob_refs, exists, from_nanos, id_bytes, id_from, nanos, not_found, require_board,
    require_item, require_list,
};
use crate::{Error, Result, TrashEntry, Trashable};

/// One row per trash entry: kind (0 board, 1 list, 2 item), id, label, `deleted_at`, preview
/// (an item's own preview; empty for a list or board), kind key (an item's; empty otherwise),
/// sensitive flag, then how many lists and items sit inside a board or list (0 for an item),
/// trashed or not: purging the entry deletes them all.
const ENTRIES: &str = "
    SELECT 0 AS kind, id, name AS label, deleted_at, '' AS preview, '' AS item_kind, 0 AS sensitive,
           (SELECT COUNT(*) FROM lists WHERE board_id = boards.id) AS lists,
           (SELECT COUNT(*) FROM items i JOIN lists l ON l.id = i.list_id WHERE l.board_id = boards.id) AS items
      FROM boards WHERE deleted_at IS NOT NULL
    UNION ALL
    SELECT 1, l.id, l.name, l.deleted_at, '', '', 0, 0,
           (SELECT COUNT(*) FROM items i WHERE i.list_id = l.id)
      FROM lists l JOIN boards b ON b.id = l.board_id
     WHERE l.deleted_at IS NOT NULL AND (b.deleted_at IS NULL OR l.deleted_at < b.deleted_at)
    UNION ALL
    SELECT 2, i.id, CASE WHEN i.title <> '' THEN i.title ELSE i.preview END, i.deleted_at, i.preview, i.kind, i.sensitive, 0, 0
      FROM items i JOIN lists l ON l.id = i.list_id JOIN boards b ON b.id = l.board_id
     WHERE i.deleted_at IS NOT NULL
       AND (l.deleted_at IS NULL OR i.deleted_at < l.deleted_at)
       AND (b.deleted_at IS NULL OR i.deleted_at < b.deleted_at)";

pub(crate) fn trash(cx: &mut Ctx<'_>, target: Trashable, at: Timestamp) -> Result<()> {
    let at = nanos(at)?;
    let conn = cx.conn;
    let (table, id) = match target {
        Trashable::Board(id) => {
            require_board(conn, id)?;
            let live: i64 = conn.query_row(
                "SELECT COUNT(*) FROM boards WHERE deleted_at IS NULL",
                [],
                |r| r.get(0),
            )?;
            if live < 2 {
                return Err(Error::LastBoard);
            }
            // The home board: the oldest live one (ties by id). It holds the snippets the other
            // boards group, so no path (palette, import, a future command) may trash it.
            let home: Vec<u8> = conn.query_row(
                "SELECT id FROM boards WHERE deleted_at IS NULL ORDER BY created_at, id LIMIT 1",
                [],
                |r| r.get(0),
            )?;
            if home == id_bytes(id) {
                return Err(Error::HomeBoard);
            }
            ("boards", id_bytes(id))
        }
        Trashable::List(id) => {
            require_list(conn, id)?;
            ("lists", id_bytes(id))
        }
        Trashable::Item(id) => {
            require_item(conn, id)?;
            ("items", id_bytes(id))
        }
    };
    conn.execute(
        &format!("UPDATE {table} SET deleted_at = ?2 WHERE id = ?1"),
        params![id, at],
    )?;
    Ok(())
}

/// Items that are in the Trash, on their own or inside a trashed list or board (not sensitive
/// ones, whose content is never read).
const TRASHED_ITEMS: &str = "
    FROM items i JOIN lists l ON l.id = i.list_id JOIN boards b ON b.id = l.board_id
   WHERE i.sensitive = 0
     AND (i.deleted_at IS NOT NULL OR l.deleted_at IS NOT NULL OR b.deleted_at IS NOT NULL)";

pub(crate) fn trashed_formats(conn: &Connection, id: ItemId) -> Result<snipdeck_core::Formats> {
    let listed: bool = conn.query_row(
        &format!("SELECT EXISTS(SELECT 1 {TRASHED_ITEMS} AND i.id = ?1)"),
        [id_bytes(id)],
        |r| r.get(0),
    )?;
    if !listed {
        return Err(not_found(id));
    }
    crate::items::load_formats(conn, id_bytes(id))
}

pub(crate) fn trashed_items(conn: &Connection) -> Result<Vec<ItemId>> {
    let mut stmt = conn.prepare_cached(&format!("SELECT i.id {TRASHED_ITEMS} ORDER BY i.id"))?;
    let ids = stmt.query_map([], |r| r.get::<_, Vec<u8>>(0))?;
    ids.map(|id| id_from::<ItemId>(&id?)).collect()
}

pub(crate) fn trashed(conn: &Connection) -> Result<Vec<TrashEntry>> {
    let mut stmt = conn.prepare_cached(&format!("{ENTRIES} ORDER BY deleted_at DESC, kind, id"))?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, Vec<u8>>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, bool>(6)?,
            (r.get::<_, i64>(7)?, r.get::<_, i64>(8)?),
        ))
    })?;
    rows.map(|row| {
        let (kind, id, label, deleted_at, preview, item_kind, sensitive, (lists, items)) = row?;
        let target = match kind {
            0 => Trashable::Board(id_from::<BoardId>(&id)?),
            1 => Trashable::List(id_from::<ListId>(&id)?),
            _ => Trashable::Item(id_from::<ItemId>(&id)?),
        };
        Ok(TrashEntry {
            target,
            label,
            preview,
            // A kind this build does not know (a newer version's item) reads as unknown; it must not fail the list.
            kind: if kind == 2 {
                item_kind.parse().ok()
            } else {
                None
            },
            sensitive,
            lists: usize::try_from(lists).unwrap_or(0),
            items: usize::try_from(items).unwrap_or(0),
            deleted_at: from_nanos(deleted_at)?,
        })
    })
    .collect()
}

pub(crate) fn purge(cx: &mut Ctx<'_>, cutoff: Timestamp) -> Result<usize> {
    let cutoff = nanos(cutoff)?;
    let conn = cx.conn;
    let entries: i64 = conn.query_row(
        &format!("SELECT count(*) FROM ({ENTRIES}) WHERE deleted_at < ?1"),
        [cutoff],
        |r| r.get(0),
    )?;

    // Blobs of everything about to disappear: the items trashed themselves, and those in
    // lists or boards trashed before the cutoff. They are deleted after the commit if nothing
    // else uses them.
    let doomed = "SELECT id FROM items WHERE deleted_at < ?1 OR list_id IN
                    (SELECT id FROM lists WHERE deleted_at < ?1 OR board_id IN
                      (SELECT id FROM boards WHERE deleted_at < ?1))";
    let candidates = blob_refs(
        conn,
        &format!(
            "SELECT blob_hash FROM item_formats WHERE blob_hash IS NOT NULL AND item_id IN ({doomed})
             UNION SELECT blob_hash FROM item_files WHERE blob_hash IS NOT NULL AND item_id IN ({doomed})"
        ),
        [cutoff],
    )?;

    // Foreign keys cascade from boards to lists to items to their content, and the
    // `items_fts_delete` trigger drops the search rows.
    conn.execute("DELETE FROM items WHERE deleted_at < ?1", [cutoff])?;
    conn.execute("DELETE FROM lists WHERE deleted_at < ?1", [cutoff])?;
    conn.execute("DELETE FROM boards WHERE deleted_at < ?1", [cutoff])?;
    crate::groups::prune(conn)?;
    // Purged items may have held plaintext of sensitive items: after the commit, scrub their
    // blobs, then fold the WAL so their page images do not outlive them (review H1). Both are
    // best effort once the change is committed (review M4).
    cx.post.release_scrubbed(candidates);
    if entries > 0 {
        cx.post.checkpoint();
    }
    usize::try_from(entries).map_err(|_| Error::Corrupt("negative count".to_owned()))
}

/// [`TrashRepo::purge_entry`](crate::TrashRepo::purge_entry).
pub(crate) fn purge_entry(cx: &mut Ctx<'_>, target: Trashable) -> Result<()> {
    let conn = cx.conn;
    // The table, the id, the entry kind of `ENTRIES`, and the items that go with the record.
    let (table, id, kind, doomed) = match target {
        Trashable::Board(id) => (
            "boards",
            id_bytes(id),
            0_i64,
            "SELECT i.id FROM items i JOIN lists l ON l.id = i.list_id WHERE l.board_id = ?1",
        ),
        Trashable::List(id) => (
            "lists",
            id_bytes(id),
            1,
            "SELECT id FROM items WHERE list_id = ?1",
        ),
        Trashable::Item(id) => (
            "items",
            id_bytes(id),
            2,
            "SELECT id FROM items WHERE id = ?1",
        ),
    };
    // Only what the Trash lists: a live record, or one inside a trashed parent, is not
    // deletable here.
    let listed: i64 = conn.query_row(
        &format!("SELECT count(*) FROM ({ENTRIES}) WHERE kind = ?2 AND id = ?1"),
        params![id, kind],
        |r| r.get(0),
    )?;
    if listed == 0 {
        return Err(match target {
            Trashable::Board(id) => not_found(id),
            Trashable::List(id) => not_found(id),
            Trashable::Item(id) => not_found(id),
        });
    }
    let candidates = blob_refs(
        conn,
        &format!(
            "SELECT blob_hash FROM item_formats WHERE blob_hash IS NOT NULL AND item_id IN ({doomed})
             UNION SELECT blob_hash FROM item_files WHERE blob_hash IS NOT NULL AND item_id IN ({doomed})"
        ),
        [&id],
    )?;
    // Foreign keys cascade down to the content; the `items_fts_delete` trigger drops the
    // search rows.
    conn.execute(&format!("DELETE FROM {table} WHERE id = ?1"), [&id])?;
    crate::groups::prune(conn)?;
    cx.post.release_scrubbed(candidates);
    cx.post.checkpoint();
    Ok(())
}

/// [`TrashRepo::is_stored`](crate::TrashRepo::is_stored).
pub(crate) fn is_stored(conn: &rusqlite::Connection, target: Trashable) -> Result<bool> {
    match target {
        Trashable::Item(id) => exists(conn, "items", id_bytes(id)),
        Trashable::List(id) => exists(conn, "lists", id_bytes(id)),
        Trashable::Board(id) => exists(conn, "boards", id_bytes(id)),
    }
}

/// [`TrashRepo::holds_trashed`](crate::TrashRepo::holds_trashed).
pub(crate) fn holds_trashed(conn: &rusqlite::Connection, target: Trashable) -> Result<bool> {
    let (sql, id) = match target {
        Trashable::Item(_) => return Ok(false),
        Trashable::List(id) => (
            "SELECT EXISTS (SELECT 1 FROM items WHERE list_id = ?1 AND deleted_at IS NOT NULL)",
            id_bytes(id),
        ),
        Trashable::Board(id) => (
            "SELECT EXISTS (SELECT 1 FROM lists WHERE board_id = ?1 AND deleted_at IS NOT NULL)
                 OR EXISTS (SELECT 1 FROM items i JOIN lists l ON l.id = i.list_id
                             WHERE l.board_id = ?1 AND i.deleted_at IS NOT NULL)",
            id_bytes(id),
        ),
    };
    Ok(conn.query_row(sql, [id], |r| r.get(0))?)
}

/// [`TrashRepo::keep_list_items`](crate::TrashRepo::keep_list_items).
pub(crate) fn keep_list_items(
    cx: &mut Ctx<'_>,
    list: ListId,
    kept_in: ListId,
    items: &[ItemId],
) -> Result<()> {
    let conn = cx.conn;
    conn.execute(
        "DELETE FROM list_kept_items WHERE list_id = ?1",
        [id_bytes(list)],
    )?;
    for (position, item) in items.iter().enumerate() {
        conn.execute(
            "INSERT INTO list_kept_items (list_id, item_id, kept_in, position) VALUES (?1, ?2, ?3, ?4)",
            params![
                id_bytes(list),
                id_bytes(*item),
                id_bytes(kept_in),
                i64::try_from(position).map_err(|_| Error::Corrupt("position".to_owned()))?
            ],
        )?;
    }
    Ok(())
}

/// [`TrashRepo::list_kept_items`](crate::TrashRepo::list_kept_items).
pub(crate) fn list_kept_items(conn: &Connection, list: ListId) -> Result<Vec<(ItemId, ListId)>> {
    let mut stmt = conn.prepare_cached(
        "SELECT item_id, kept_in FROM list_kept_items WHERE list_id = ?1 ORDER BY position",
    )?;
    let rows = stmt.query_map([id_bytes(list)], |r| {
        Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Vec<u8>>(1)?))
    })?;
    rows.map(|row| {
        let (item, kept_in) = row?;
        Ok((id_from::<ItemId>(&item)?, id_from::<ListId>(&kept_in)?))
    })
    .collect()
}

/// [`Store::restore_reporting`](crate::Store::restore_reporting).
pub(crate) fn restore_reporting(cx: &mut Ctx<'_>, target: Trashable) -> Result<Vec<Trashable>> {
    let tx = cx.conn;
    let mut revived = Vec::new();
    let board = match target {
        Trashable::Item(id) => {
            let (deleted, list): (Option<i64>, Vec<u8>) = tx
                .query_row(
                    "SELECT deleted_at, list_id FROM items WHERE id = ?1",
                    [id_bytes(id)],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?
                .ok_or_else(|| not_found(id))?;
            if deleted.is_some() {
                revived.push(target);
            }
            list_and_board(tx, id_from(&list)?, &mut revived)?
        }
        Trashable::List(id) => {
            if !exists(tx, "lists", id_bytes(id))? {
                return Err(not_found(id));
            }
            list_and_board(tx, id, &mut revived)?
        }
        Trashable::Board(id) => {
            if !exists(tx, "boards", id_bytes(id))? {
                return Err(not_found(id));
            }
            id
        }
    };
    let board_trashed: bool = tx.query_row(
        "SELECT deleted_at IS NOT NULL FROM boards WHERE id = ?1",
        [id_bytes(board)],
        |r| r.get(0),
    )?;
    if board_trashed {
        revived.push(Trashable::Board(board));
    }
    for record in &revived {
        let (table, id) = match *record {
            Trashable::Board(id) => ("boards", id_bytes(id)),
            Trashable::List(id) => ("lists", id_bytes(id)),
            Trashable::Item(id) => ("items", id_bytes(id)),
        };
        tx.execute(
            &format!("UPDATE {table} SET deleted_at = NULL WHERE id = ?1"),
            [id],
        )?;
        if let Trashable::Item(_) = record {
            crate::groups::heal_restored(tx, id)?;
        }
    }
    Ok(revived)
}

/// Notes the list as revived if it is trashed, and returns its board.
fn list_and_board(
    conn: &rusqlite::Connection,
    list: ListId,
    revived: &mut Vec<Trashable>,
) -> Result<BoardId> {
    let (deleted, board): (Option<i64>, Vec<u8>) = conn.query_row(
        "SELECT deleted_at, board_id FROM lists WHERE id = ?1",
        [id_bytes(list)],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if deleted.is_some() {
        revived.push(Trashable::List(list));
    }
    id_from(&board)
}
