//! The activity search's index (migration 0075) is left out of backups and built again when a
//! restored copy is opened: it can always be made from the events, and carried in every backup
//! it made the seven of them half again as big (#692).

use rusqlite::Connection;

use crate::Result;

/// The migration that makes the table, its triggers and fills it from the bodies kept as text.
const MAKE: &str = "0075_event_search";

/// Take the index out of the backup copy `conn` (its triggers too, or writing an event would
/// fail), and give the space back.
pub(crate) fn drop_from(conn: &Connection) -> Result<()> {
    if !has_index(conn)? {
        return Ok(());
    }
    conn.execute_batch(
        "DROP TRIGGER IF EXISTS event_search_add;
         DROP TRIGGER IF EXISTS event_search_change;
         DROP TRIGGER IF EXISTS event_search_changed;
         DROP TRIGGER IF EXISTS event_search_gone;
         DROP TABLE event_search;
         VACUUM;",
    )?;
    Ok(())
}

/// Build the index again when a database at `version` should have it and does not (a restored
/// backup); whether it was built. Compressed bodies go in through `unpack_body`, as
/// `pack::index_packed` puts them in when they are written.
pub(crate) fn rebuild_if_missing(conn: &mut Connection, version: u32) -> Result<bool> {
    let found = crate::db::MIGRATIONS
        .iter()
        .enumerate()
        .find(|(_, m)| m.name == MAKE);
    let Some((at, make)) = found else {
        return Ok(false);
    };
    if (version as usize) <= at || has_index(conn)? {
        return Ok(false);
    }
    let tx = conn.transaction()?;
    tx.execute_batch(make.sql)?;
    tx.execute(
        "INSERT INTO event_search (rowid, body)
         SELECT seq, unpack_body(body) FROM events
         WHERE thread_id IS NOT NULL AND kind NOT IN ('text.delta', 'step.prompt')
           AND typeof(body) = 'blob' AND unpack_body(body) IS NOT NULL",
        [],
    )?;
    tx.commit()?;
    Ok(true)
}

fn has_index(conn: &Connection) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT count(*) > 0 FROM sqlite_master WHERE name = 'event_search'",
        [],
        |r| r.get(0),
    )?)
}

#[cfg(test)]
#[path = "search_index_tests.rs"]
mod tests;
