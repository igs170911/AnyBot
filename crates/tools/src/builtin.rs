//! Harmless built-in tools: the time, a pause and the work notes.

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::{BoxFuture, Tool, ToolContext, ToolOutput};

/// Longest `wait`, in seconds.
const MAX_WAIT_S: u64 = 600;

/// The tools every Bot has, before any file or command tool exists (the
/// question card, which needs somewhere for answers to go, is added by
/// [`crate::Toolbox::default`]).
pub fn builtin_tools() -> Vec<Arc<dyn Tool>> {
    vec![
        Arc::new(Now),
        Arc::new(Wait),
        Arc::new(crate::notes::WorkNotes),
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
pub fn utc_text(secs: i64) -> String {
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
    fn notes(&self) -> &[crate::Note] {
        crate::words::WAIT_NOTES
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "seconds": { "type": "number", "description": crate::words::WAIT_SECONDS } },
            "required": ["seconds"],
        })
    }
    fn run(&self, args: Value, mut ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        let args = crate::args::coerce(&self.schema(), args).unwrap_or_default();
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

#[cfg(test)]
#[path = "builtin_tests.rs"]
mod tests;
