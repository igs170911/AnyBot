//! A step's prompt in the activity log: a message of [`BLOB_MIN`] bytes or
//! more (the system prompt, a long tool result) is kept as a blob named by
//! its SHA-256 and the event holds `{role, blob}` (FR-act-3): the system
//! prompt that every turn repeats is stored once. Reading puts it back, or
//! marks it expired after 30 days (FR-act-6).

use anybot_store::{BLOB_MIN, Db};
use serde_json::{Value, json};

/// Replace each large message of `messages` (a JSON array) with a blob
/// reference. A message that cannot be stored stays as it is.
pub(crate) async fn offload(db: &Db, messages: &mut Value) {
    let Some(list) = messages.as_array_mut() else {
        return;
    };
    for m in list.iter_mut() {
        let text = m.to_string();
        if text.len() < BLOB_MIN {
            continue;
        }
        if let Ok(hash) = db.put_blob(text.into_bytes()).await {
            *m = json!({ "role": m.get("role").cloned().unwrap_or(Value::Null), "blob": hash });
        }
    }
}

/// Put the blob references of `messages` back; one whose blob is gone
/// becomes a message with one `{"type": "expired"}` part.
pub(crate) async fn resolve(db: &Db, messages: Vec<Value>) -> Vec<Value> {
    let mut out = Vec::with_capacity(messages.len());
    for m in messages {
        let Some(hash) = m.get("blob").and_then(Value::as_str) else {
            out.push(m);
            continue;
        };
        let back = db
            .get_blob(hash)
            .await
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        out.push(back.unwrap_or_else(|| {
            json!({ "role": m.get("role").cloned().unwrap_or(Value::Null), "parts": [{ "type": "expired" }] })
        }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db(name: &str) -> Db {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/agent-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Db::open(&dir).unwrap()
    }

    // FR-act-3
    #[tokio::test]
    async fn large_messages_go_to_blobs_once_and_come_back() {
        let db = temp_db("prompt-blobs");
        let big = json!({ "role": "system", "parts": [{ "type": "text", "text": "x".repeat(BLOB_MIN) }] });
        let small = json!({ "role": "user", "parts": [{ "type": "text", "text": "hi" }] });
        let mut a = json!([big.clone(), small.clone()]);
        let mut b = json!([big.clone()]);
        offload(&db, &mut a).await;
        offload(&db, &mut b).await;
        assert_eq!(a[0]["role"], "system");
        assert!(a[0]["blob"].is_string());
        assert_eq!(a[0], b[0], "the same content has one blob");
        assert_eq!(a[1], small);
        let back = resolve(&db, a.as_array().unwrap().clone()).await;
        assert_eq!(back, vec![big, small]);
    }

    #[tokio::test]
    async fn a_missing_blob_reads_as_expired() {
        let db = temp_db("prompt-expired");
        let gone = json!({ "role": "tool", "blob": "0".repeat(64) });
        let back = resolve(&db, vec![gone]).await;
        assert_eq!(back[0]["role"], "tool");
        assert_eq!(back[0]["parts"][0]["type"], "expired");
    }
}
