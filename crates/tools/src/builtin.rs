//! Harmless built-in tools: the time, a pause, the work notes and a reaction.

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anybot_core::Zone;

use serde_json::{Value, json};

use crate::{BoxFuture, Tool, ToolContext, ToolOutput};

/// Longest `wait` that keeps the turn waiting, in seconds; a longer one ends the turn and comes back.
const MAX_WAIT_S: u64 = 600;

/// The tools every Bot has, before any file or command tool exists (the
/// question card, which needs somewhere for answers to go, is added by
/// [`crate::Toolbox::default`]).
pub fn builtin_tools() -> Vec<Arc<dyn Tool>> {
    vec![
        Arc::new(Now),
        Arc::new(Wait),
        Arc::new(crate::notes::WorkNotes),
        Arc::new(crate::react::React),
    ]
}

/// `2026-12-07 07:30:05 Asia/Taipei (UTC+08:00)`: the time in the zone in use (FR-set-14).
fn now_text(zone: &Zone, ms: i64) -> String {
    format!(
        "{} {} ({})",
        zone.format(ms, "%Y-%m-%d %H:%M:%S"),
        zone.name(),
        zone.utc_offset(ms)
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
    fn run(&self, _args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            let ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0));
            ToolOutput::ok(now_text(&crate::zone(&ctx.db).await, ms))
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
    fn notes(&self) -> &[crate::Note] {
        crate::words::WAIT_NOTES
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "seconds": { "type": "number" } },
            "required": ["seconds"],
        })
    }
    fn run(&self, args: Value, mut ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        let args = crate::args::coerce(&self.schema(), args).unwrap_or_default();
        Box::pin(async move {
            let Some(s) = args["seconds"].as_f64().filter(|s| *s >= 0.0) else {
                return ToolOutput::error(crate::words::WAIT_BAD_SECONDS);
            };
            if (s == 0.0 || s > MAX_WAIT_S as f64)
                && let Some(out) = crate::follow::plan(&ctx, s).await
            {
                return out;
            }
            let wait = Duration::from_secs_f64(s.min(MAX_WAIT_S as f64));
            tokio::select! {
                () = tokio::time::sleep(wait) => ToolOutput::ok(crate::words::waited(s)),
                () = ctx.cancelled() => ToolOutput::error(crate::words::WAIT_STOPPED),
            }
        })
    }
}

#[cfg(test)]
#[path = "builtin_tests.rs"]
mod tests;
