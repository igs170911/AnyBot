//! `activity_search`: a Bot looks up what it did itself (never another Bot's).

use anybot_store::TaskFilter;
use serde_json::{Value, json};

use super::{object, words};
use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput};

const DAY_MS: i64 = 86_400_000;
const DEFAULT_DAYS: i64 = 7;
const DEFAULT_LIMIT: i64 = 10;
const MAX_LIMIT: i64 = 30;
/// Steps listed under each task.
const STEPS_PER_TASK: usize = 6;

pub(super) struct ActivitySearch;

fn int_arg(args: &Value, key: &str, default: i64, max: i64) -> i64 {
    args.get(key)
        .and_then(Value::as_i64)
        .unwrap_or(default)
        .clamp(1, max)
}

impl Tool for ActivitySearch {
    fn name(&self) -> &str {
        "activity_search"
    }
    fn kind(&self) -> Option<&'static str> {
        Some("read")
    }
    fn description(&self) -> &str {
        words::ACTIVITY_SEARCH
    }
    fn notes(&self) -> &[anybot_tools::Note] {
        words::ACTIVITY_SEARCH_NOTES
    }
    fn schema(&self) -> Value {
        object(
            &json!({
                "query": { "type": "string", "description": "text to look for in the request" },
                "days": { "type": "integer", "description": "how many days back (default 7)" },
                "limit": { "type": "integer", "description": "most tasks to list (default 10)" },
            }),
            &[],
        )
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            match search(&args, &ctx).await {
                Ok(t) => ToolOutput::ok(t),
                Err(e) => ToolOutput::error(e),
            }
        })
    }
}

async fn search(args: &Value, ctx: &ToolContext) -> Result<String, String> {
    let now = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis()),
    )
    .unwrap_or(0);
    let days = int_arg(args, "days", DEFAULT_DAYS, 3650);
    let filter = TaskFilter {
        bot_id: Some(ctx.bot_id),
        from_ms: Some(now - days * DAY_MS),
        query: args.get("query").and_then(Value::as_str).map(str::to_owned),
        ..TaskFilter::default()
    };
    let limit = int_arg(args, "limit", DEFAULT_LIMIT, MAX_LIMIT);
    let rows = ctx
        .db
        .list_tasks(filter, u32::try_from(limit).unwrap_or(10))
        .await
        .map_err(|e| e.to_string())?;
    if rows.is_empty() {
        return Ok(words::NO_ACTIVITY.to_owned());
    }
    let zone = anybot_tools::zone(&ctx.db).await;
    let mut out = String::new();
    for r in rows {
        let when = zone.minute(r.started_ms);
        out.push_str(&words::task_line(r.id, &when, &r.status, &r.text));
        out.push('\n');
        out.push_str(&words::task_counts(
            r.reads,
            r.writes,
            r.runs,
            r.sends,
            r.failed,
            r.input + r.output,
        ));
        out.push('\n');
        let detail = ctx.db.task_detail(r.id).await.map_err(|e| e.to_string())?;
        for s in detail
            .iter()
            .flat_map(|d| d.steps.iter())
            .take(STEPS_PER_TASK)
        {
            let kind = s.kind.as_deref().unwrap_or("-");
            out.push_str(&format!(
                "    {kind} {} {} ({})\n",
                s.name, s.target, s.outcome
            ));
        }
    }
    Ok(out)
}

#[cfg(test)]
#[path = "activity_tests.rs"]
mod tests;
