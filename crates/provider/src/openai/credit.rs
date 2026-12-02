//! OpenRouter's remaining credit (FR-prov-24): `GET {base}/credits`, or when
//! that is refused (it needs a management key) `GET {base}/key`, which any
//! key may read.

use serde_json::Value;
use tokio::time::timeout;

use super::OpenAi;
use crate::error::{ErrorKind, ProviderError};
use crate::http::{http_failure, transport};

/// Dollars bought (or the key's limit) and spent so far.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Credit {
    /// Credits bought, or the spending limit of the key.
    pub total: f64,
    /// Credits used.
    pub used: f64,
}

impl Credit {
    /// What is left, never below zero.
    pub fn left(&self) -> f64 {
        (self.total - self.used).max(0.0)
    }
}

fn number(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64)
}

/// `/credits`: `{ "data": { "total_credits", "total_usage" } }`.
fn from_credits(body: &Value) -> Option<Credit> {
    let d = body.get("data")?;
    Some(Credit {
        total: number(d, "total_credits")?,
        used: number(d, "total_usage")?,
    })
}

/// `/key`: `{ "data": { "limit", "limit_remaining", "usage" } }`; a key with
/// no limit has nothing to show.
fn from_key(body: &Value) -> Option<Credit> {
    let d = body.get("data")?;
    let total = number(d, "limit")?;
    let used = number(d, "usage").or_else(|| Some(total - number(d, "limit_remaining")?))?;
    Some(Credit { total, used })
}

impl OpenAi {
    async fn get_json(&self, path: &str) -> Result<Value, ProviderError> {
        let rb = self.with_auth(self.http.get(format!("{}{path}", self.base)));
        let resp = match timeout(self.timeouts.first_token, rb.send()).await {
            Err(_) => return Err(ProviderError::new(ErrorKind::Temporary)),
            Ok(Err(e)) => return Err(transport(&e)),
            Ok(Ok(r)) => r,
        };
        if !resp.status().is_success() {
            return Err(http_failure(resp).await.err);
        }
        resp.json()
            .await
            .map_err(|_| ProviderError::new(ErrorKind::Other))
    }

    /// The credit left on an OpenRouter account or key.
    pub async fn credit(&self) -> Result<Credit, ProviderError> {
        if let Ok(body) = self.get_json("/credits").await
            && let Some(c) = from_credits(&body)
        {
            return Ok(c);
        }
        let body = self.get_json("/key").await?;
        from_key(&body).ok_or_else(|| ProviderError::new(ErrorKind::Unsupported))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use std::time::Duration;

    use super::{Credit, from_credits, from_key};
    use crate::test_support::{Fake, Reply};
    use crate::{Backoff, OpenAi, Timeouts};

    fn client(base: &str) -> OpenAi {
        let t = Timeouts {
            connect: Duration::from_secs(2),
            first_token: Duration::from_secs(5),
            idle: Duration::from_secs(5),
        };
        OpenAi::new(base, Some("sk-or-test".into()), t, Backoff::instant()).unwrap()
    }

    #[tokio::test]
    async fn the_credits_answer_is_used_with_the_key_sent() {
        let body = br#"{"data":{"total_credits":25.0,"total_usage":5.5}}"#;
        let fake = Fake::start(vec![Reply::ok("application/json", body)]).await;
        let c = client(&fake.base).credit().await.unwrap();
        assert_eq!(c.left(), 19.5);
        let log = fake.requests.lock().unwrap().clone();
        assert!(log[0].starts_with("GET /credits "), "{}", log[0]);
        assert!(
            log[0]
                .to_lowercase()
                .contains("authorization: bearer sk-or-test")
        );
    }

    #[tokio::test]
    async fn a_refused_credits_call_falls_back_to_the_key_endpoint() {
        let key = br#"{"data":{"limit":10.0,"limit_remaining":7.5,"usage":2.5}}"#;
        let fake = Fake::start(vec![
            Reply::status(403, r#"{"error":{"message":"management key needed"}}"#),
            Reply::ok("application/json", key),
        ])
        .await;
        let c = client(&fake.base).credit().await.unwrap();
        assert_eq!((c.total, c.left()), (10.0, 7.5));
        assert!(fake.requests.lock().unwrap()[1].starts_with("GET /key "));
    }

    #[tokio::test]
    async fn a_key_without_a_limit_has_no_credit_to_show() {
        let fake = Fake::start(vec![
            Reply::status(403, "{}"),
            Reply::ok(
                "application/json",
                br#"{"data":{"limit":null,"usage":1.0}}"#,
            ),
        ])
        .await;
        assert!(client(&fake.base).credit().await.is_err());
    }

    #[test]
    fn credits_and_key_answers_are_read() {
        let c = from_credits(&json!({ "data": { "total_credits": 100.5, "total_usage": 40.25 } }));
        assert_eq!(
            c,
            Some(Credit {
                total: 100.5,
                used: 40.25
            })
        );
        assert_eq!(c.map(|c| c.left()), Some(60.25));
        let k =
            from_key(&json!({ "data": { "limit": 10.0, "limit_remaining": 7.5, "usage": 2.5 } }));
        assert_eq!(
            k,
            Some(Credit {
                total: 10.0,
                used: 2.5
            })
        );
        let by_left = from_key(&json!({ "data": { "limit": 10.0, "limit_remaining": 4.0 } }));
        assert_eq!(by_left.map(|c| c.left()), Some(4.0));
        assert_eq!(
            from_key(&json!({ "data": { "limit": null, "usage": 3.0 } })),
            None
        );
        assert_eq!(from_credits(&json!({})), None);
        let over = Credit {
            total: 1.0,
            used: 3.0,
        };
        assert_eq!(over.left(), 0.0);
    }
}
