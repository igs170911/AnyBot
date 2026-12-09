//! Taking an import back (FR-mig-7): everything its batch made, newest first; also what a stop in the middle left behind.

use anybot_store::NewEvent;
use serde_json::json;

use crate::state::AppState;

/// Remove one thing an import made. Gone already is fine.
async fn remove(state: &AppState, kind: &str, id: &str) -> Result<(), String> {
    let db = state.db();
    let err = |e: anybot_store::Error| e.to_string();
    let n: i64 = id.parse().unwrap_or(0);
    match kind {
        "bot" => {
            // its models go first, so the services it used can go too
            db.set_bot_models(n, Vec::new()).await.map_err(err)?;
            db.delete_bot(n).await.map_err(err)?;
        }
        "provider" => {
            db.delete_provider(n).await.map_err(err)?;
        }
        "thread" => {
            db.delete_thread(n).await.map_err(err)?;
        }
        "note" => {
            db.memory_delete(n).await.map_err(err)?;
        }
        "secret" => {
            state.vault().delete_secret(db, n).await.map_err(err)?;
        }
        // one already installed stays (the report says so); a waiting one goes
        "skill" => {
            db.pending_remove(n).await.map_err(err)?;
        }
        "mcp" => {
            db.delete_mcp_server(n).await.map_err(err)?;
            state.mcp().forget(n).await;
        }
        "page" | "file" => {
            db.delete_file(id).await.map_err(err)?;
        }
        _ => {}
    }
    Ok(())
}

/// Take back batch `batch` and mark it `end` (`undone`, or `failed` after an
/// error). Returns how many things went. Refused for a batch that is not done
/// (unless it is being taken back because it failed or was cut off).
pub(crate) async fn undo(state: &AppState, batch: i64, end: &str) -> Result<usize, String> {
    let db = state.db();
    let b = db.import_batch(batch).await.map_err(|e| e.to_string())?;
    let b = b.ok_or("import_no_batch")?;
    let allowed = match end {
        "undone" => b.state == "done",
        _ => b.state == "running",
    };
    if !allowed {
        return Err("import_not_done".into());
    }
    let items = db.import_items(batch).await.map_err(|e| e.to_string())?;
    let mut removed = 0;
    for it in items.iter().rev() {
        match remove(state, &it.kind, &it.new_id).await {
            Ok(()) => removed += 1,
            Err(e) => eprintln!(
                "import {batch}: could not take back {} {}: {e}",
                it.kind, it.new_id
            ),
        }
    }
    db.import_finish(batch, end, None)
        .await
        .map_err(|e| e.to_string())?;
    if end == "undone" {
        let body = json!({ "batch": batch, "removed": removed });
        let _ = db
            .append(NewEvent::new("import.undone", "user", body.to_string()))
            .await;
    }
    Ok(removed)
}

/// At start: an import cut off by a stop is taken back as a whole (FR-mig-5).
pub(crate) async fn boot(state: &AppState) {
    let Ok(batches) = state.db().import_batches(50).await else {
        return;
    };
    for b in batches.iter().filter(|b| b.state == "running") {
        if let Err(e) = undo(state, b.id, "failed").await {
            eprintln!("taking back the cut-off import {} failed: {e}", b.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{temp_db, vault_of};

    // FR-mig-7: only a finished import is taken back, and only once
    #[tokio::test]
    async fn only_a_finished_batch_can_be_taken_back() {
        let db = temp_db("import-undo-guard");
        let state = AppState::new(db.clone(), vault_of(&db));
        assert_eq!(
            undo(&state, 9, "undone").await.unwrap_err(),
            "import_no_batch"
        );
        let b = db.import_start("/x").await.unwrap();
        assert_eq!(
            undo(&state, b, "undone").await.unwrap_err(),
            "import_not_done"
        );
        db.import_finish(b, "done", None).await.unwrap();
        assert_eq!(undo(&state, b, "undone").await.unwrap(), 0);
        assert_eq!(
            undo(&state, b, "undone").await.unwrap_err(),
            "import_not_done"
        );
    }
}
