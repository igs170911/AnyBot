//! The subscription allowance of an external agent, kept per service, and
//! what AnyBot itself recorded of each model's use.

use rusqlite::{OptionalExtension, params};
use serde_json::{Map, Value, json};

use crate::error::Result;
use crate::events::insert_in;
use crate::settings::now_ms;
use crate::{Db, NewEvent};

/// One reading of a limit.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanReading {
    /// The limit's kind, e.g. `five_hour`, `seven_day`.
    pub kind: String,
    /// Percent used, 0 to 100.
    pub percent: Option<f64>,
    /// When the allowance resets, milliseconds since the Unix epoch.
    pub resets_at_ms: Option<i64>,
    /// `allowed`, `allowed_warning` or `rejected`.
    pub status: String,
}

/// What AnyBot recorded of one model's calls in a period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelUse {
    /// The model id.
    pub model: String,
    /// How many calls.
    pub calls: u64,
    /// Input tokens.
    pub input: u64,
    /// Output tokens.
    pub output: u64,
}

impl Db {
    /// Keep the allowance the service reported when asked: `rows` is a JSON
    /// array, `text` the agent's own words if no row could be read. Stored as
    /// `{rows, text, at_ms}`; logs `provider.plan` so open pages refresh.
    /// Returns false when the service does not exist.
    pub async fn set_plan(
        &self,
        provider_id: i64,
        rows: Value,
        text: Option<String>,
    ) -> Result<bool> {
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let tx = conn.transaction()?;
            let plan = json!({ "rows": rows, "text": text, "at_ms": now_ms() });
            let n = tx.execute(
                "UPDATE providers SET plan_json = ?1 WHERE id = ?2",
                params![plan.to_string(), provider_id],
            )?;
            if n == 0 {
                return Ok(false);
            }
            let body = json!({ "provider_id": provider_id });
            let (seq, _) = insert_in(
                &tx,
                &NewEvent::new("provider.plan", "bot", body.to_string()),
            )?;
            tx.commit()?;
            let _ = notify.send(seq);
            Ok(true)
        })
        .await
    }

    /// Per model, the calls of this service logged at or after `since_ms`
    /// (`model.call` events), the most called first.
    pub async fn model_use_since(&self, provider_id: i64, since_ms: i64) -> Result<Vec<ModelUse>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT json_extract(body, '$.model'), COUNT(*),
                        COALESCE(SUM(json_extract(body, '$.input')), 0),
                        COALESCE(SUM(json_extract(body, '$.output')), 0)
                 FROM events
                 WHERE kind = 'model.call' AND at_ms >= ?1
                   AND json_extract(body, '$.provider_id') = ?2
                 GROUP BY 1 ORDER BY 2 DESC, 1",
            )?;
            let rows = stmt.query_map(params![since_ms, provider_id], |r| {
                let n = |i: usize| r.get::<_, i64>(i).map(|v| u64::try_from(v).unwrap_or(0));
                Ok(ModelUse {
                    model: r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    calls: n(1)?,
                    input: n(2)?,
                    output: n(3)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Merge one reading into the service's allowance (a newer reading of the
    /// same kind replaces the old one) and log `provider.plan` so open pages
    /// refresh. Returns false when the service does not exist.
    pub async fn record_plan_usage(&self, provider_id: i64, r: PlanReading) -> Result<bool> {
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let tx = conn.transaction()?;
            let old: Option<Option<String>> = tx
                .query_row(
                    "SELECT plan_json FROM providers WHERE id = ?1",
                    [provider_id],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(old) = old else {
                return Ok(false);
            };
            // A result asked for on demand is better than a chat's side note.
            let asked = old
                .as_deref()
                .and_then(|t| serde_json::from_str::<Value>(t).ok())
                .is_some_and(|v| v.get("rows").is_some());
            if asked {
                return Ok(true);
            }
            let mut plan: Map<String, Value> = old
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_default();
            plan.insert(
                r.kind.clone(),
                json!({
                    "percent": r.percent,
                    "resets_at_ms": r.resets_at_ms,
                    "status": r.status,
                    "at_ms": now_ms(),
                }),
            );
            tx.execute(
                "UPDATE providers SET plan_json = ?1 WHERE id = ?2",
                params![Value::Object(plan).to_string(), provider_id],
            )?;
            let body = json!({ "provider_id": provider_id, "kind": r.kind });
            let (seq, _) = insert_in(
                &tx,
                &NewEvent::new("provider.plan", "bot", body.to_string()),
            )?;
            tx.commit()?;
            let _ = notify.send(seq);
            Ok(true)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::PlanReading;
    use crate::test_support::temp_dir;
    use crate::{Db, NewEvent, NewProvider};

    fn reading(kind: &str, percent: f64) -> PlanReading {
        PlanReading {
            kind: kind.into(),
            percent: Some(percent),
            resets_at_ms: Some(5),
            status: "allowed".into(),
        }
    }

    #[tokio::test]
    async fn plan_merges_by_kind_and_the_newer_reading_wins() {
        let db = Db::open(&temp_dir("plan_usage")).unwrap();
        let p = db
            .add_provider(NewProvider::api("p", "openai", "http://x"))
            .await
            .unwrap();
        assert_eq!(p.plan, None);
        assert!(
            db.record_plan_usage(p.id, reading("five_hour", 10.0))
                .await
                .unwrap()
        );
        assert!(
            db.record_plan_usage(p.id, reading("seven_day", 18.0))
                .await
                .unwrap()
        );
        assert!(
            db.record_plan_usage(p.id, reading("five_hour", 32.0))
                .await
                .unwrap()
        );
        let plan = db.get_provider(p.id).await.unwrap().unwrap().plan.unwrap();
        assert_eq!(plan["five_hour"]["percent"], 32.0);
        assert_eq!(plan["seven_day"]["percent"], 18.0);
        assert_eq!(plan["five_hour"]["resets_at_ms"], 5);
        assert!(
            !db.record_plan_usage(999, reading("five_hour", 1.0))
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn asked_plan_is_stored_and_passive_readings_no_longer_change_it() {
        let db = Db::open(&temp_dir("plan_set")).unwrap();
        let p = db
            .add_provider(NewProvider::api("p", "openai", "http://x"))
            .await
            .unwrap();
        assert!(
            db.record_plan_usage(p.id, reading("five_hour", 10.0))
                .await
                .unwrap()
        );
        let rows = serde_json::json!([{ "label": "5 小時", "used_percent": 32.0 }]);
        assert!(db.set_plan(p.id, rows, None).await.unwrap());
        assert!(
            db.record_plan_usage(p.id, reading("five_hour", 99.0))
                .await
                .unwrap()
        );
        let plan = db.get_provider(p.id).await.unwrap().unwrap().plan.unwrap();
        assert_eq!(plan["rows"][0]["used_percent"], 32.0);
        assert!(plan["at_ms"].as_i64().unwrap() > 0);
        assert_eq!(plan["text"], serde_json::Value::Null);
        assert!(plan.get("five_hour").is_none());
        assert!(!db.set_plan(999, serde_json::json!([]), None).await.unwrap());
    }

    #[tokio::test]
    async fn model_use_counts_only_this_service_and_period() {
        let db = Db::open(&temp_dir("plan_week")).unwrap();
        let call = |provider: i64, model: &str, input: u64, output: u64| {
            let body = serde_json::json!({ "provider_id": provider, "model": model,
                "input": input, "output": output });
            NewEvent::new("model.call", "bot", body.to_string())
        };
        let old = db.append(call(1, "a", 1000, 1000)).await.unwrap();
        db.append(call(1, "a", 10, 5)).await.unwrap();
        db.append(call(1, "a", 20, 6)).await.unwrap();
        db.append(call(1, "b", 7, 1)).await.unwrap();
        db.append(call(2, "a", 99, 99)).await.unwrap();
        db.append(NewEvent::new("test", "bot", r#"{"text":""}"#))
            .await
            .unwrap();
        db.write(move |conn| {
            let seq = i64::try_from(old).unwrap_or(0);
            conn.execute("UPDATE events SET at_ms = 1 WHERE seq = ?1", [seq])?;
            Ok(())
        })
        .await
        .unwrap();
        let got = db.model_use_since(1, 1000).await.unwrap();
        let got: Vec<_> = got
            .iter()
            .map(|m| (m.model.as_str(), m.calls, m.input, m.output))
            .collect();
        assert_eq!(got, [("a", 2, 30, 11), ("b", 1, 7, 1)]);
        assert_eq!(db.model_use_since(1, 0).await.unwrap().len(), 2);
        assert!(db.model_use_since(3, 0).await.unwrap().is_empty());
    }
}
