//! Harmless built-in tools: the time, a pause, and re-reading a collapsed result.

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use super::{BoxFuture, Tool, ToolContext, ToolOutput};

/// Longest `wait`, in seconds.
const MAX_WAIT_S: u64 = 600;

/// The tools every Bot has, before any file or command tool exists.
pub fn builtin_tools() -> Vec<Arc<dyn Tool>> {
    vec![
        Arc::new(Now),
        Arc::new(Wait),
        Arc::new(ReadResult),
        Arc::new(crate::files::ActivitySearch),
    ]
}

/// Days since 1970-01-01 to a calendar date (proleptic Gregorian).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// `secs` since the Unix epoch as `YYYY-MM-DD HH:MM:SS` (UTC).
pub(crate) fn utc_text(secs: i64) -> String {
    let (y, m, d) = civil(secs.div_euclid(86_400));
    let t = secs.rem_euclid(86_400);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}",
        t / 3600,
        t % 3600 / 60,
        t % 60
    )
}

struct Now;

impl Tool for Now {
    fn name(&self) -> &str {
        "now"
    }
    fn description(&self) -> &str {
        crate::words::NOW_DESC
    }
    fn schema(&self) -> Value {
        json!({ "type": "object", "properties": {} })
    }
    fn run(&self, _args: Value, _ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async {
            let secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
            ToolOutput::ok(format!("{} UTC", utc_text(secs)))
        })
    }
}

struct Wait;

impl Tool for Wait {
    fn name(&self) -> &str {
        "wait"
    }
    fn description(&self) -> &str {
        crate::words::WAIT_DESC
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "seconds": { "type": "number", "description": crate::words::WAIT_SECONDS } },
            "required": ["seconds"],
        })
    }
    fn run(&self, args: Value, mut ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            let Some(s) = args["seconds"].as_f64().filter(|s| *s >= 0.0) else {
                return ToolOutput::error(crate::words::WAIT_BAD_SECONDS);
            };
            let wait = Duration::from_secs_f64(s.min(MAX_WAIT_S as f64));
            tokio::select! {
                () = tokio::time::sleep(wait) => ToolOutput::ok(crate::words::waited(s)),
                () = ctx.cancelled() => ToolOutput::error(crate::words::WAIT_STOPPED),
            }
        })
    }
}

struct ReadResult;

impl Tool for ReadResult {
    fn name(&self) -> &str {
        "read_result"
    }
    fn description(&self) -> &str {
        crate::words::READ_RESULT_DESC
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "id": { "type": "integer", "description": crate::words::READ_RESULT_ID },
                "offset": { "type": "integer", "description": "first character to read, for long output" },
            },
            "required": ["id"],
        })
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            let Some(id) = args["id"].as_u64() else {
                return ToolOutput::error(crate::words::READ_RESULT_BAD_ID);
            };
            let offset = args["offset"]
                .as_u64()
                .map_or(0, |n| usize::try_from(n).unwrap_or(0));
            if let Some(t) = crate::files::read_stored(&ctx.db, id, offset) {
                return ToolOutput::ok(t);
            }
            let events = ctx
                .db
                .thread_events_of_kind(ctx.thread_id, "tool.finished", id, id)
                .await;
            let text = events
                .ok()
                .and_then(|v| v.into_iter().next())
                .and_then(|e| {
                    let b: Value = serde_json::from_str(&e.data.body).ok()?;
                    Some(b.get("text")?.as_str()?.to_owned())
                });
            match text {
                Some(t) => ToolOutput::ok(t),
                None => ToolOutput::error(crate::words::result_not_found(id)),
            }
        })
    }
}
