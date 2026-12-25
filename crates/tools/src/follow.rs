//! Coming back later (`wait` with more seconds than a turn waits): the time is kept as a `follow.set` event, the turn
//! ends, and the engine starts one for the conversation when it comes. Nothing is asked of a model in between.

use std::time::{SystemTime, UNIX_EPOCH};

use anybot_core::limits::{FOLLOW_MAX_CHECKS, FOLLOW_MAX_SECS};
use serde_json::json;

use crate::{ToolContext, ToolOutput, words};

/// Plan to come back in `secs` (0: do not come back any more). `None` when this conversation cannot: someone waits
/// for its answer now, or there was nothing to call off, so the wait is an ordinary one.
pub(crate) async fn plan(ctx: &ToolContext, secs: f64) -> Option<ToolOutput> {
    Some(match set(ctx, secs).await {
        Ok(said) => ToolOutput::ok(said?),
        Err(Refused::TooMany) => ToolOutput::error(words::follow_too_many(FOLLOW_MAX_CHECKS)),
        Err(Refused::Store(e)) => ToolOutput::error(words::follow_not_set(&e.to_string())),
    })
}

enum Refused {
    TooMany,
    Store(anybot_store::Error),
}

impl From<anybot_store::Error> for Refused {
    fn from(e: anybot_store::Error) -> Self {
        Self::Store(e)
    }
}

async fn set(ctx: &ToolContext, secs: f64) -> Result<Option<String>, Refused> {
    let (db, id) = (&ctx.db, ctx.thread_id);
    if secs == 0.0 {
        let open = db.pending_follows().await?;
        if !open.iter().any(|f| f.thread_id == id && f.why == "check") {
            return Ok(None);
        }
        ctx.emit("follow.ended", &json!({ "why": "check", "by": "bot" }))
            .await?;
        return Ok(Some(words::FOLLOW_OFF.to_owned()));
    }
    if db.answers_another(id).await? {
        return Ok(None);
    }
    let said = db.last_user_seq(id).await?.unwrap_or(0);
    if db.follows_set(id, "check", said).await? >= FOLLOW_MAX_CHECKS {
        return Err(Refused::TooMany);
    }
    let secs = secs.min(FOLLOW_MAX_SECS as f64) as i64;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0));
    let due = now + secs * 1000;
    ctx.emit("follow.set", &json!({ "why": "check", "due_ms": due }))
        .await?;
    let at = crate::zone(db).await.format(due, "%m-%d %H:%M");
    Ok(Some(words::follow_set(&at)))
}
