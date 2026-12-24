//! [`TriggerRepo`] for [`Store`]: the typed codes that stand for items.
//!
//! One row per item in `triggers`, the code being the primary key (case counts). A row stays
//! with its item through the trash, so undoing a trash keeps the code, but only rows of live
//! items (item, list and board) count: [`triggers`] and [`trigger_holder`] leave the others
//! out, and giving a code to another item takes it from a trashed holder. A restored item
//! thus keeps its code if nobody took it meanwhile, and has none if someone did. Purging an
//! item deletes the row with it (foreign key), and turning an item Sensitive deletes it
//! ([`free_item`]). These are plain statements, not SQL triggers, so a later migration that
//! rebuilds `items` or `lists` has nothing to recreate.

use rusqlite::{Connection, OptionalExtension, params};
use snipdeck_core::{CaseMode, ItemId, Trigger, TriggerEnd, TriggerIndex, TriggerOptions};

use crate::Error;
use crate::Result;
use crate::batch::Ctx;
use crate::codec::{id_bytes, id_from, require_item};

/// Rows whose item, list and board are all live.
const LIVE: &str = "item_id IN (SELECT i.id FROM items i
       JOIN lists l ON l.id = i.list_id JOIN boards b ON b.id = l.board_id
      WHERE i.deleted_at IS NULL AND l.deleted_at IS NULL AND b.deleted_at IS NULL)";

fn stored(text: &str, fires: &str, case: &str) -> Result<Trigger> {
    // An unknown key (a newer build wrote it) reads as the default: the code still works.
    let options = TriggerOptions {
        end: TriggerEnd::from_key(fires).unwrap_or_default(),
        case: CaseMode::from_key(case).unwrap_or_default(),
    };
    Ok(Trigger::new(text)?.with_options(options))
}

/// Every trigger of a live item and its item, sorted by trigger. A row that does not read
/// back as a valid trigger is skipped (and counted: see [`take_skipped_triggers`]), not allowed to fail a whole
/// export.
pub(crate) fn triggers(conn: &Connection) -> Result<Vec<(Trigger, ItemId)>> {
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT trigger, item_id, fires, case_mode FROM triggers WHERE {LIVE} ORDER BY trigger"
    ))?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Vec<u8>>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (text, item, fires, case) = row?;
        snipdeck_core::probe::count(1);
        match (stored(&text, &fires, &case), id_from(&item)) {
            (Ok(trigger), Ok(item)) => out.push((trigger, item)),
            _ => skip_bad_row(),
        }
    }
    Ok(out)
}

/// Stored trigger rows skipped as invalid since the last [`take_skipped_triggers`].
static SKIPPED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn skip_bad_row() {
    SKIPPED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// How many stored trigger rows were skipped as invalid since this was last called. The store
/// has no log of its own: the app reads this after loading triggers and writes one line.
pub fn take_skipped_triggers() -> usize {
    SKIPPED.swap(0, std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn trigger_of(conn: &Connection, item: ItemId) -> Result<Option<Trigger>> {
    require_item(conn, item)?;
    conn.query_row(
        "SELECT trigger, fires, case_mode FROM triggers WHERE item_id = ?1",
        [id_bytes(item)],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        },
    )
    .optional()?
    .map(|(text, fires, case)| stored(&text, &fires, &case))
    .transpose()
}

pub(crate) fn trigger_holder(conn: &Connection, trigger: &Trigger) -> Result<Option<ItemId>> {
    conn.query_row(
        &format!("SELECT item_id FROM triggers WHERE trigger = ?1 AND {LIVE}"),
        [trigger.as_str()],
        |r| r.get::<_, Vec<u8>>(0),
    )
    .optional()?
    .map(|bytes| id_from(&bytes))
    .transpose()
}

/// Frees the code of one item.
pub(crate) fn free_item(conn: &Connection, item: [u8; 16]) -> Result<()> {
    conn.execute("DELETE FROM triggers WHERE item_id = ?1", [item])?;
    Ok(())
}

/// Every stored code of an item in the Trash (itself, its list or its board) that is the same
/// code as `trigger` under the case rules of the two: the ones [`set_trigger`] deletes when a
/// live item takes `trigger`.
pub(crate) fn trashed_claims(
    conn: &Connection,
    trigger: &Trigger,
) -> Result<Vec<(ItemId, Trigger)>> {
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT item_id, trigger, fires, case_mode FROM triggers WHERE NOT ({LIVE})"
    ))?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, Vec<u8>>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (item, text, fires, case) = row?;
        // A row that does not read back holds no code (see [`TriggerBook::read`]).
        if let Ok(code) = stored(&text, &fires, &case)
            && code.same_code(trigger)
        {
            out.push((id_from(&item)?, code));
        }
    }
    Ok(out)
}

/// Gives `item`, wherever it is, the code it had before another item took it. Nothing happens
/// when it is gone, sensitive or has a code, or when any item, live or not, holds this one.
pub(crate) fn give_back(cx: &mut Ctx<'_>, item: ItemId, trigger: &Trigger) -> Result<()> {
    let conn = cx.conn;
    let id = id_bytes(item);
    let free: Option<bool> = conn
        .query_row(
            "SELECT sensitive = 0 AND NOT EXISTS (SELECT 1 FROM triggers WHERE item_id = ?1)
             FROM items WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    let book = TriggerBook::read(conn)?;
    if free != Some(true)
        || book.live.holder(trigger, None).is_some()
        || book.trashed.holder(trigger, None).is_some()
    {
        return Ok(());
    }
    insert(conn, id, trigger)
}

fn insert(conn: &Connection, item: [u8; 16], trigger: &Trigger) -> Result<()> {
    let options = trigger.options();
    conn.execute(
        "INSERT INTO triggers (trigger, item_id, fires, case_mode) VALUES (?1, ?2, ?3, ?4)",
        params![
            trigger.as_str(),
            item,
            options.end.key(),
            options.case.key()
        ],
    )?;
    Ok(())
}

/// The codes in use, read once, for a run of [`Batch::set_trigger_in`](crate::Batch::set_trigger_in) calls that would otherwise
/// each read every stored code again (audit 2026-12-20, A3-1: an import of n codes cost n²).
///
/// It mirrors the `triggers` table as it was when it was read and is kept up to date by its own
/// writes only. So it is good for one stretch of work in which every change to a code goes
/// through it and nothing is trashed, restored or turned Sensitive; then it is dropped.
#[derive(Debug)]
pub struct TriggerBook {
    /// The codes of live items.
    live: TriggerIndex<ItemId>,
    /// The stored text of every other row (its item, list or board is in the trash), by code:
    /// such a claim gives way to a live item that asks for the code.
    trashed: TriggerIndex<usize>,
    trashed_text: Vec<String>,
}

impl TriggerBook {
    pub(crate) fn read(conn: &Connection) -> Result<Self> {
        let live = triggers(conn)?.into_iter().collect();
        let mut stmt = conn.prepare_cached(&format!(
            "SELECT trigger, fires, case_mode FROM triggers WHERE NOT ({LIVE})"
        ))?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        let mut trashed = TriggerIndex::new();
        let mut trashed_text = Vec::new();
        for row in rows {
            let (text, fires, case) = row?;
            snipdeck_core::probe::count(1);
            // Read with its own options: two codes are the same under the case rules of the two.
            if let Ok(code) = stored(&text, &fires, &case) {
                trashed.insert(trashed_text.len(), code);
                trashed_text.push(text);
            }
        }
        Ok(Self {
            live,
            trashed,
            trashed_text,
        })
    }

    /// The live item that holds this code under the case rules of the two, if any.
    #[must_use]
    pub fn holder(&self, trigger: &Trigger) -> Option<ItemId> {
        self.live.holder(trigger, None).map(|(_, item)| item)
    }

    /// How many live items have a code.
    #[must_use]
    pub fn len(&self) -> usize {
        self.live.len()
    }

    /// Whether no live item has a code.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.live.is_empty()
    }

    /// [`set_trigger`], against the codes in this book.
    pub(crate) fn set(
        &mut self,
        cx: &mut Ctx<'_>,
        item: ItemId,
        trigger: Option<&Trigger>,
    ) -> Result<Vec<Trigger>> {
        let conn = cx.conn;
        require_item(conn, item)?;
        let id = id_bytes(item);
        let Some(trigger) = trigger else {
            free_item(conn, id)?;
            self.live.remove(item);
            return Ok(Vec::new());
        };
        let sensitive: bool =
            conn.query_row("SELECT sensitive FROM items WHERE id = ?1", [id], |r| {
                r.get(0)
            })?;
        if sensitive {
            return Err(Error::SensitiveTrigger);
        }
        // Checked before anything is written, so a refused change keeps the old trigger.
        if let Some((other, _)) = self.live.holder(trigger, Some(item)) {
            return Err(Error::TriggerTaken(other.as_str().to_owned()));
        }
        free_item(conn, id)?;
        // A trashed item's claim to the code gives way.
        while let Some((_, row)) = self.trashed.holder(trigger, None) {
            self.trashed.remove(row);
            if let Some(text) = self.trashed_text.get(row) {
                conn.execute("DELETE FROM triggers WHERE trigger = ?1", [text])?;
            }
        }
        insert(conn, id, trigger)?;
        let overlaps = self.live.overlaps(trigger, Some(item));
        self.live.insert(item, trigger.clone());
        Ok(overlaps)
    }
}

/// Sets or clears the item's code. Returns the codes of other live items that this one shadows
/// or is shadowed by: typing the longer one fires the shorter first (when that fires without a
/// delimiter), so the longer one can never be reached.
///
/// A code another live item has under the case rules of the two (`;Sig` against `;sig` when one
/// of them ignores case) is refused as taken; a trashed holder's claim gives way.
pub(crate) fn set_trigger(
    cx: &mut Ctx<'_>,
    item: ItemId,
    trigger: Option<&Trigger>,
) -> Result<Vec<Trigger>> {
    TriggerBook::read(cx.conn)?.set(cx, item, trigger)
}
