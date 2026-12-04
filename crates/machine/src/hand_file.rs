//! The hand's side of `send_file`: the file the tool stored on the hand goes to the host in pieces (FR-out-1).

use anybot_store::Db;
use base64::Engine;
use serde_json::Value;
use tokio::io::AsyncReadExt;
use tokio::sync::mpsc;

use crate::{BLOB_BYTES, Msg};

/// Send the file `detail` names (the result of a good `send_file`) as pieces of call `id`, then drop the hand's copy. `false` when it could not be read.
pub(crate) async fn stream(db: &Db, detail: &Value, id: &str, out: &mpsc::Sender<Msg>) -> bool {
    let Some(file_id) = detail["file"]["id"].as_str() else {
        return false;
    };
    let Ok(Some(row)) = db.get_file(file_id).await else {
        return false;
    };
    let path = db.file_path(&row);
    let Ok(mut file) = tokio::fs::File::open(&path).await else {
        return false;
    };
    let mut buf = vec![0u8; BLOB_BYTES];
    let mut seq = 0u32;
    loop {
        let Ok(n) = file.read(&mut buf).await else {
            return false;
        };
        let last = n == 0;
        let data = base64::engine::general_purpose::STANDARD.encode(&buf[..n]);
        let piece = Msg::Blob {
            id: id.to_owned(),
            seq,
            data,
            last,
        };
        if out.send(piece).await.is_err() {
            return false;
        }
        if last {
            break;
        }
        seq += 1;
    }
    let _ = tokio::fs::remove_file(path).await;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_missing_file_is_not_streamed() {
        let s = anybot_tools::test_support::setup("machine-stream", 0).await;
        let (tx, mut rx) = mpsc::channel(4);
        let detail = serde_json::json!({"file": {"id": "nope"}});
        assert!(!stream(&s.db, &detail, "c1", &tx).await);
        assert!(!stream(&s.db, &serde_json::json!({}), "c1", &tx).await);
        assert!(rx.try_recv().is_err());
    }
}
