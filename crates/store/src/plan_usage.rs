//! The subscription allowance an external agent reported, kept per service.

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

impl Db {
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
    use crate::{Db, NewProvider};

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
}
