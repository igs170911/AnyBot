//! The activity search's index (migration 0075) is left out of backups and built again when a
//! restored copy is opened: it can always be made from the events, and carried in every backup
//! it made the seven of them half again as big (#692).

use rusqlite::Connection;

use crate::Result;

/// The migration that makes the table, its triggers and fills it from the bodies kept as text.
const MAKE: &str = "0075_event_search";
/// The migration that puts the two triggers of a changed body into one (run after `MAKE`).
const FIX: &str = "0079_search_one_update";
/// The migration that leaves four kinds of events out of the index (run after `FIX`).
const LEAN: &str = "0082_search_lean";
/// The kinds of events the activity search does not look into (migration 0082 and the two
/// queries of `tasks/find.rs` have the same list).
pub(crate) const NOT_SEARCHED: &str = "'text.delta', 'step.prompt', 'gate.decided', 'model.call', 'tool.started', 'presentation.decided'";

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
         DROP TRIGGER IF EXISTS event_search_update;
         DROP TABLE event_search;
         VACUUM;",
    )?;
    Ok(())
}

/// Build the index again when a database at `version` should have it and does not (a restored
/// backup); whether it was built. Compressed bodies go in through `unpack_body`, as
/// `pack::index_packed` puts them in when they are written.
pub(crate) fn rebuild_if_missing(conn: &mut Connection, version: u32) -> Result<bool> {
    let Some((at, make)) = migration(MAKE) else {
        return Ok(false);
    };
    if (version as usize) <= at || has_index(conn)? {
        return Ok(false);
    }
    let tx = conn.transaction()?;
    tx.execute_batch(make.sql)?;
    tx.execute(
        &format!(
            "INSERT INTO event_search (rowid, body)
             SELECT seq, unpack_body(body) FROM events
             WHERE thread_id IS NOT NULL AND kind NOT IN ({NOT_SEARCHED})
               AND typeof(body) = 'blob' AND unpack_body(body) IS NOT NULL"
        ),
        [],
    )?;
    for name in [FIX, LEAN] {
        if let Some((_, m)) = migration(name).filter(|(at, _)| (version as usize) > *at) {
            tx.execute_batch(m.sql)?;
        }
    }
    tx.commit()?;
    Ok(true)
}

/// Where the migration `name` is in the list, and the migration.
fn migration(name: &str) -> Option<(usize, &'static crate::db::Migration)> {
    crate::db::MIGRATIONS
        .iter()
        .enumerate()
        .find(|(_, m)| m.name == name)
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
