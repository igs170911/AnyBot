//! Rows nothing points to any more: the last look of a workflow deleted long ago, and the pictures of web
//! pages that are in no answer.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, params};

use super::DAY_MS;
use crate::Db;
use crate::error::Result;

/// The last look at the page of a deleted workflow is kept this long; one restored later looks anew.
pub const WATCH_KEEP_DAYS: i64 = 30;
/// A picture is kept this long after its page was read, for an answer still to come; one in an answer stays.
pub const PICTURE_KEEP_DAYS: i64 = 30;
/// What comes before the name of a picture wherever one is written.
const AT: &str = "/api/pictures/";
/// Everything a person can still open that may show a picture. What the tools handed the model is not:
/// every picture of a page read is in there.
const SHOWN: [&str; 6] = [
    "SELECT unpack_body(body) FROM events WHERE kind NOT IN ('step.prompt', 'tool.finished')
       AND (typeof(body) = 'blob' OR instr(body, '/api/pictures/') > 0)",
    "SELECT output FROM flow_steps",
    "SELECT body FROM note_versions",
    "SELECT code FROM page_versions",
    "SELECT code FROM pages",
    "SELECT text FROM drafts",
];

/// The names of the pictures written in `text`.
fn names(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(AT).skip(1).map(|rest| {
        rest.chars()
            .take_while(char::is_ascii_hexdigit)
            .collect::<String>()
    })
}

/// The pictures last seen before `before_ms`, those shown somewhere first told apart. `None` when none has been
/// waiting for a day: looking through every answer is only worth it once a day.
fn old_pictures(c: &Connection, before_ms: i64) -> Result<Option<(Vec<String>, Vec<String>)>> {
    let first: Option<i64> = c
        .query_row("SELECT MIN(seen_ms) FROM web_pictures", [], |r| r.get(0))
        .optional()?
        .flatten();
    if first.is_none_or(|t| t >= before_ms - DAY_MS) {
        return Ok(None);
    }
    let old: Vec<String> = c
        .prepare("SELECT id FROM web_pictures WHERE seen_ms < ?1")?
        .query_map([before_ms], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut shown = HashSet::new();
    for sql in SHOWN {
        let mut st = c.prepare(sql)?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            if let Some(text) = r.get::<_, Option<String>>(0)? {
                shown.extend(names(&text));
            }
        }
    }
    Ok(Some(old.into_iter().partition(|id| shown.contains(id))))
}

impl Db {
    /// Remove what is left of workflows deleted long ago and of pictures no answer shows, as of `now_ms`.
    /// How many rows went.
    pub(super) async fn drop_leftovers(&self, now_ms: i64) -> Result<usize> {
        let deleted = now_ms - WATCH_KEEP_DAYS * DAY_MS;
        let watches = self
            .write(move |c| {
                Ok(c.execute(
                    "DELETE FROM flow_watches WHERE NOT EXISTS (
                       SELECT 1 FROM flows f WHERE f.id = flow_id
                         AND (f.deleted_ms IS NULL OR f.deleted_ms >= ?1))",
                    [deleted],
                )?)
            })
            .await?;
        let before = now_ms - PICTURE_KEEP_DAYS * DAY_MS;
        let Some((shown, gone)) = self.read(move |c| old_pictures(c, before)).await? else {
            return Ok(watches);
        };
        let pictures = self
            .write(move |c| {
                let tx = c.transaction()?;
                for id in &shown {
                    // not looked for again before that time is over once more
                    tx.execute(
                        "UPDATE web_pictures SET seen_ms = ?2 WHERE id = ?1",
                        params![id, now_ms],
                    )?;
                }
                let mut n = 0;
                for id in &gone {
                    // one read again in the meantime stays
                    n += tx.execute(
                        "DELETE FROM web_pictures WHERE id = ?1 AND seen_ms < ?2",
                        params![id, before],
                    )?;
                }
                tx.commit()?;
                Ok(n)
            })
            .await?;
        Ok(watches + pictures)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::{FlowWatch, NewEvent, WebPicture};

    fn db(name: &str) -> Db {
        Db::open(&crate::test_support::temp_dir(&format!("leftovers-{name}"))).unwrap()
    }

    #[tokio::test]
    async fn the_look_of_a_workflow_deleted_long_ago_goes_and_of_a_kept_one_stays() {
        let db = db("watches");
        let mut ids = Vec::new();
        for name in ["kept", "deleted"] {
            let flow = db.create_flow(name, "{}").await.unwrap().id;
            let w = FlowWatch {
                flow_id: flow,
                ..FlowWatch::default()
            };
            db.set_flow_watch(w).await.unwrap();
            ids.push(flow);
        }
        db.delete_flow(ids[1]).await.unwrap();
        let now = crate::settings::now_ms();
        assert_eq!(db.drop_leftovers(now).await.unwrap(), 0, "may be restored");
        let later = now + (WATCH_KEEP_DAYS + 1) * DAY_MS;
        assert_eq!(db.drop_leftovers(later).await.unwrap(), 1);
        assert!(db.flow_watch(ids[0]).await.unwrap().is_some());
        assert!(db.flow_watch(ids[1]).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn a_picture_goes_only_when_it_is_old_and_in_no_answer() {
        let db = db("pictures");
        let mut ids = Vec::new();
        for name in ["said", "packed", "drafted", "unsaid"] {
            let p = WebPicture {
                url: format!("https://a.test/{name}.jpg"),
                page: "https://a.test".into(),
            };
            ids.push(db.keep_web_picture(p).await.unwrap());
        }
        let say = |kind: &str, text: String| {
            db.append(NewEvent::new(
                kind,
                "bot",
                json!({ "text": text }).to_string(),
            ))
        };
        say("text.done", format!("![a](/api/pictures/{})", ids[0]))
            .await
            .unwrap();
        // long enough to be stored compressed
        let long = format!("{}![b](/api/pictures/{})", "word ".repeat(9000), ids[1]);
        say("text.done", long).await.unwrap();
        let draft = format!("/api/pictures/{}", ids[2]);
        db.write(move |c| {
            c.execute(
                "INSERT INTO drafts (thread_id, text, updated_ms) VALUES (1, ?1, 0)",
                [draft],
            )?;
            Ok(())
        })
        .await
        .unwrap();
        // every picture of a page is in what the tool said
        say("tool.finished", format!("/api/pictures/{}", ids[3]))
            .await
            .unwrap();

        let now = crate::settings::now_ms();
        assert_eq!(db.drop_leftovers(now).await.unwrap(), 0);
        let later = now + (PICTURE_KEEP_DAYS + 2) * DAY_MS;
        assert_eq!(db.drop_leftovers(later).await.unwrap(), 1);
        for (i, id) in ids.iter().enumerate() {
            assert_eq!(db.web_picture(id).await.unwrap().is_some(), i < 3, "{i}");
        }
        // those shown are not looked for again the next hour
        let before = later - PICTURE_KEEP_DAYS * DAY_MS;
        let again = db.read(move |c| Ok(old_pictures(c, before)?.is_none()));
        assert!(again.await.unwrap());
    }

    #[test]
    fn names_are_read_wherever_they_stand() {
        let got: Vec<_> =
            names("a /api/pictures/0a1b) (/api/pictures/ff\" /api/pictures").collect();
        assert_eq!(got, ["0a1b", "ff"]);
    }
}
