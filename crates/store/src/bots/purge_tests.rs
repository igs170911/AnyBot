//! Tests of the 30-day purge of deleted Bots, with the clock passed in.

use super::{DAY_MS, KEEP_DELETED_DAYS};
use crate::test_support::temp_dir;
use crate::{Db, NewBot};

fn new_bot(name: &str) -> NewBot {
    NewBot {
        name: name.into(),
        description: String::new(),
        instructions: String::new(),
        face: anybot_core::face_from_name(name),
        pinned: true,
        sort: None,
        group_id: None,
    }
}

async fn deleted_at(db: &Db, id: i64, at: i64) {
    db.write(move |c| {
        c.execute("UPDATE bots SET deleted_ms = ?1 WHERE id = ?2", [at, id])?;
        Ok(())
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn a_bot_deleted_over_30_days_ago_goes_for_good_but_its_events_stay() {
    let db = Db::open(&temp_dir("bot-purge")).unwrap();
    let old = db.create_bot(new_bot("Old")).await.unwrap();
    let fresh = db.create_bot(new_bot("Fresh")).await.unwrap();
    let live = db.create_bot(new_bot("Live")).await.unwrap();
    assert!(db.delete_bot(old.id).await.unwrap());
    assert!(db.delete_bot(fresh.id).await.unwrap());
    let now = 1_800_000_000_000_i64;
    deleted_at(&db, old.id, now - (KEEP_DELETED_DAYS + 1) * DAY_MS).await;
    deleted_at(&db, fresh.id, now - (KEEP_DELETED_DAYS - 1) * DAY_MS).await;
    let oid = old.id;
    db.write(move |c| {
        c.execute(
            "INSERT INTO gate_rules (bot_id, category, action, target, machine, result, note, enabled, sort, created_ms)
             VALUES (?1, 'tool', 'run', 'x', '*', 'allow', '', 1, 0, 0)",
            [oid],
        )?;
        Ok(())
    })
    .await
    .unwrap();

    assert_eq!(db.purge_deleted_bots(now).await.unwrap(), 1);

    let gone = db.list_bots(true).await.unwrap();
    assert_eq!(gone.iter().map(|b| b.id).collect::<Vec<_>>(), [fresh.id]);
    assert_eq!(db.list_bots(false).await.unwrap()[0].id, live.id);
    let (rules, events): (i64, i64) = db
        .read(move |c| {
            Ok((
                c.query_row(
                    "SELECT COUNT(*) FROM gate_rules WHERE bot_id = ?1",
                    [oid],
                    |r| r.get(0),
                )?,
                c.query_row(
                    "SELECT COUNT(*) FROM events WHERE kind = 'bot.deleted'",
                    [],
                    |r| r.get(0),
                )?,
            ))
        })
        .await
        .unwrap();
    assert_eq!(rules, 0);
    assert_eq!(events, 2);
    // a second run finds nothing, and a day later the fresh one goes too
    assert_eq!(db.purge_deleted_bots(now).await.unwrap(), 0);
    assert_eq!(db.purge_deleted_bots(now + 2 * DAY_MS).await.unwrap(), 1);
}
