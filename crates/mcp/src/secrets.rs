//! Values of a setup that are secrets: `{"secret": <id>}` instead of text, opened when the connection is made.

use anybot_store::Db;
use anybot_tools::BoxFuture;
use serde_json::Value;

use crate::error::{Error, Result};

/// Opens a secret of the vault. The vault lives in the server, so the server hands this over.
pub trait Secrets: Send + Sync {
    /// The value of secret `id`, or `None` when it is gone or cannot be opened.
    fn reveal<'a>(&'a self, db: &'a Db, id: i64) -> BoxFuture<'a, Option<String>>;

    /// Put `value` in the place of secret `id` (tokens that were renewed); `false` when it was not kept.
    fn keep<'a>(&'a self, _db: &'a Db, _id: i64, _value: String) -> BoxFuture<'a, bool> {
        Box::pin(async { false })
    }
}

/// Every `name: value` of `map` (an object) with the secrets opened.
pub(crate) async fn resolve(
    secrets: &dyn Secrets,
    db: &Db,
    map: &Value,
) -> Result<Vec<(String, String)>> {
    let mut out = Vec::new();
    let Some(object) = map.as_object() else {
        return Ok(out);
    };
    for (name, value) in object {
        let text = match value {
            Value::String(s) => s.clone(),
            Value::Object(o) => {
                let id = o.get("secret").and_then(Value::as_i64).unwrap_or(0);
                secrets.reveal(db, id).await.ok_or(Error::Secret(id))?
            }
            other => other.to_string(),
        };
        out.push((name.clone(), text));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use anybot_tools::test_support::temp_db;
    use serde_json::json;

    use super::*;

    struct Fixed;

    impl Secrets for Fixed {
        fn reveal<'a>(&'a self, _db: &'a Db, id: i64) -> BoxFuture<'a, Option<String>> {
            Box::pin(async move { (id == 4).then(|| "s3cret".to_owned()) })
        }
    }

    #[tokio::test]
    async fn text_stays_and_a_secret_reference_is_opened() {
        let db = temp_db("mcp-secrets");
        let map = json!({"A": "plain", "B": {"secret": 4}, "C": 7});
        let mut got = resolve(&Fixed, &db, &map).await.unwrap();
        got.sort();
        let want = [("A", "plain"), ("B", "s3cret"), ("C", "7")];
        assert_eq!(got, want.map(|(k, v)| (k.to_owned(), v.to_owned())));
    }

    #[tokio::test]
    async fn a_secret_that_is_gone_is_an_error_naming_it() {
        let db = temp_db("mcp-secrets-gone");
        let err = resolve(&Fixed, &db, &json!({"B": {"secret": 9}})).await;
        assert_eq!(err, Err(Error::Secret(9)));
        assert!(resolve(&Fixed, &db, &json!([])).await.unwrap().is_empty());
    }
}
