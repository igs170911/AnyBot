//! The last time a conversation's Bot called a tool, read back from the `tool.call` events.

use rusqlite::params_from_iter;

use crate::Db;
use crate::error::Result;
use crate::threads::to_seq;

/// The newest `tool.call` of one tool in a conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastCall {
    pub name: String,
    /// The call's arguments, as the JSON text the model gave.
    pub args: String,
    pub seq: u64,
}

impl Db {
    /// For each of the tools `names` the Bot called in the conversation, its newest call (none for a tool it never called).
    pub async fn last_calls(&self, thread_id: i64, names: &[&str]) -> Result<Vec<LastCall>> {
        let names: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
        self.read(move |conn| {
            let marks = vec!["?"; names.len()].join(",");
            let mut stmt = conn.prepare(&format!(
                "SELECT n, a, seq FROM (
                   SELECT json_extract(body, '$.name') AS n, json_extract(body, '$.args') AS a, seq,
                          ROW_NUMBER() OVER (PARTITION BY json_extract(body, '$.name') ORDER BY seq DESC) AS r
                   FROM events WHERE thread_id = ? AND kind = 'tool.call' AND json_extract(body, '$.name') IN ({marks})
                 ) WHERE r = 1"
            ))?;
            let all = std::iter::once(rusqlite::types::Value::Integer(thread_id))
                .chain(names.into_iter().map(rusqlite::types::Value::Text));
            let rows = stmt.query_map(params_from_iter(all), |r| {
                let seq: i64 = r.get(2)?;
                Ok(LastCall {
                    name: r.get(0)?,
                    args: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    seq: to_seq(seq),
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use crate::test_support::temp_dir;
    use crate::{Db, NewEvent};

    fn call(thread: i64, name: &str, args: &str) -> NewEvent {
        let body = format!(r#"{{"id":"c","name":"{name}","args":{args}}}"#);
        let mut e = NewEvent::new("tool.call", "bot", body);
        e.thread_id = Some(thread);
        e
    }

    #[tokio::test]
    async fn the_newest_call_of_each_tool_of_the_conversation_is_found() {
        let db = Db::open(&temp_dir("last-calls")).unwrap();
        db.append(call(1, "browser", r#"{"action":"open"}"#))
            .await
            .unwrap();
        db.append(call(1, "computer", r#"{"action":"screenshot"}"#))
            .await
            .unwrap();
        let newest = db
            .append(call(1, "browser", r#"{"action":"read","machine":"2"}"#))
            .await
            .unwrap();
        db.append(call(2, "computer", "{}")).await.unwrap();
        db.append(call(1, "shell", "{}")).await.unwrap();
        let got = db.last_calls(1, &["browser", "computer"]).await.unwrap();
        assert_eq!(got.len(), 2);
        let browser = got.iter().find(|c| c.name == "browser").unwrap();
        assert_eq!(browser.seq, newest);
        assert!(browser.args.contains("read"));
        assert!(got.iter().any(|c| c.name == "computer"));
        assert!(db.last_calls(3, &["browser"]).await.unwrap().is_empty());
    }
}
