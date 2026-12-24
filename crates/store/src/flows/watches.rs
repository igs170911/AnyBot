//! What a workflow that watches a web page saw at its last look.

use rusqlite::{OptionalExtension, params};

use crate::{Db, Result};

/// The last look at a watched page.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FlowWatch {
    /// The workflow.
    pub flow_id: i64,
    /// The address looked at, as typed.
    pub url: String,
    /// The words that counted.
    pub words: String,
    /// The lines that counted; `None` until the page was read once.
    pub seen: Option<Vec<String>>,
    /// When it was last looked at.
    pub checked_ms: i64,
    /// When a change last started a run.
    pub changed_ms: Option<i64>,
    /// How many looks in a row could not read it.
    pub fails: i64,
    /// Since when it cannot be read.
    pub failing_ms: Option<i64>,
    /// Why it could not be read the last time (`@i18n:` text), else empty.
    pub why: String,
}

impl Db {
    /// The last look at the page workflow `flow` watches.
    pub async fn flow_watch(&self, flow: i64) -> Result<Option<FlowWatch>> {
        self.read(move |c| {
            Ok(c.query_row(
                "SELECT flow_id, url, words, seen, checked_ms, changed_ms, fails, failing_ms, why
                 FROM flow_watches WHERE flow_id = ?1",
                [flow],
                |r| {
                    let seen: Option<String> = r.get(3)?;
                    Ok(FlowWatch {
                        flow_id: r.get(0)?,
                        url: r.get(1)?,
                        words: r.get(2)?,
                        seen: seen.and_then(|s| serde_json::from_str(&s).ok()),
                        checked_ms: r.get(4)?,
                        changed_ms: r.get(5)?,
                        fails: r.get(6)?,
                        failing_ms: r.get(7)?,
                        why: r.get(8)?,
                    })
                },
            )
            .optional()?)
        })
        .await
    }

    /// Keep `w` as the last look of its workflow.
    pub async fn set_flow_watch(&self, w: FlowWatch) -> Result<()> {
        let seen = w.seen.map(|s| serde_json::json!(s).to_string());
        self.write(move |c| {
            c.execute(
                "INSERT OR REPLACE INTO flow_watches
                     (flow_id, url, words, seen, checked_ms, changed_ms, fails, failing_ms, why)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    w.flow_id,
                    w.url,
                    w.words,
                    seen,
                    w.checked_ms,
                    w.changed_ms,
                    w.fails,
                    w.failing_ms,
                    w.why
                ],
            )?;
            Ok(())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::FlowWatch;
    use crate::Db;
    use crate::test_support::temp_dir;

    #[tokio::test]
    async fn the_last_look_is_kept_and_replaced() {
        let db = Db::open(&temp_dir("flow-watches")).unwrap();
        assert_eq!(db.flow_watch(7).await.unwrap(), None);
        let mut w = FlowWatch {
            flow_id: 7,
            url: "https://a.com".into(),
            why: "x".into(),
            fails: 1,
            failing_ms: Some(5),
            ..FlowWatch::default()
        };
        db.set_flow_watch(w.clone()).await.unwrap();
        assert_eq!(db.flow_watch(7).await.unwrap(), Some(w.clone()));
        w.seen = Some(vec!["NT$990".into(), "\"q\"".into()]);
        w.changed_ms = Some(9);
        db.set_flow_watch(w.clone()).await.unwrap();
        assert_eq!(db.flow_watch(7).await.unwrap(), Some(w));
    }
}
