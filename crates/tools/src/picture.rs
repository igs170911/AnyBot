//! Put a picture (a screenshot) into the chat as a file of the calling thread.

use std::path::PathBuf;

use anybot_store::NewFile;
use serde_json::{Value, json};

use crate::ToolContext;

/// Store `bytes` as a file named `name` of this call's thread and return the detail the chat draws
/// (`{kind: "file", file: {...}}`). A picture only for the model to look at is temporary (removed after a week);
/// with `shown` it stays like a `send_file` file and the detail says `shown`, so the chat draws it in the answer.
pub async fn save_picture(
    ctx: &ToolContext,
    bytes: &[u8],
    name: String,
    shown: bool,
) -> Result<Value, String> {
    let dir = ctx.db.files_folder();
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| e.to_string())?;
    let tmp: PathBuf = dir.join(format!(
        "tmp-pic-{}-{}-{}",
        ctx.thread_id,
        ctx.call_id.replace('/', "_"),
        name.replace('/', "_")
    ));
    tokio::fs::write(&tmp, bytes)
        .await
        .map_err(|e| e.to_string())?;
    let new = NewFile {
        name,
        bot_id: ctx.bot_id,
        thread_id: Some(ctx.thread_id),
        machine: "host".to_owned(),
    };
    let row = if shown {
        ctx.db.import_file(tmp, new, true).await
    } else {
        ctx.db.import_temp_file(tmp, new, true).await
    }
    .map_err(|e| e.to_string())?;
    let mut detail = json!({ "kind": "file", "file": {
        "id": row.id, "name": row.name, "bytes": row.bytes, "mime": row.mime,
        "kind": row.kind, "sha256": row.sha256,
    } });
    if shown {
        detail["shown"] = json!(true);
    }
    Ok(detail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::setup;

    #[tokio::test]
    async fn a_shown_picture_is_marked_and_a_plain_one_is_not() {
        let s = setup("picture-save", 1).await;
        let (ctx, _stop) = s.ctx("c/1");
        let plain = save_picture(&ctx, b"one", "a.png".to_owned(), false).await;
        let plain = plain.unwrap_or_default();
        assert_eq!(plain["kind"], "file");
        assert!(plain.get("shown").is_none());
        let shown = save_picture(&ctx, b"two", "b.png".to_owned(), true).await;
        let shown = shown.unwrap_or_default();
        assert_eq!(shown["shown"], true);
        assert_eq!(shown["file"]["name"], "b.png");
    }
}
