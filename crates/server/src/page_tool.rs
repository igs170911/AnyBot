//! `page`: create, update, read and list standalone interactive pages (canvas)
//! that open beside the chat and stay in the pages library without bloating
//! conversation context.

use anybot_store::{PageFilter, SavePage};
use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput};
use serde_json::{Value, json};

const MAX_CODE_BYTES: usize = 512 * 1024;

/// Built-in tool for standalone interactive HTML/widget pages.
#[derive(Debug, Default)]
pub struct PageTool;

impl PageTool {
    async fn call(&self, args: Value, ctx: &ToolContext) -> Result<ToolOutput, String> {
        let action = args
            .get("action")
            .and_then(Value::as_str)
            .unwrap_or("write");
        match action {
            "write" => write_page(&args, ctx).await,
            "read" => read_page(&args, ctx).await,
            "list" => list_pages(&args, ctx).await,
            other => Err(format!("unknown action `{other}` (use write, read, list)")),
        }
    }
}

async fn write_page(args: &Value, ctx: &ToolContext) -> Result<ToolOutput, String> {
    let code = args
        .get("code")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or("missing `code`")?;
    if code.len() > MAX_CODE_BYTES {
        return Err("page code exceeds 512 KiB".into());
    }
    let id = args
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let title = args
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if id.is_none() && title.is_empty() {
        return Err("missing `title` for new page".into());
    }
    let summary = args
        .get("summary")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let page = ctx
        .db
        .save_page(SavePage {
            id,
            title: title.to_string(),
            summary,
            code: code.to_string(),
            bot_id: Some(ctx.bot_id),
            thread_id: Some(ctx.thread_id),
        })
        .await
        .map_err(|e| e.to_string())?;
    let text = format!(
        "Page saved: id={} v{} title=\"{}\" (opened beside the chat; refer to it instead of pasting the HTML again)",
        page.id, page.version, page.title
    );
    Ok(ToolOutput::ok(text))
}

async fn read_page(args: &Value, ctx: &ToolContext) -> Result<ToolOutput, String> {
    let id = args
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or("missing `id`")?;
    let Some(page) = ctx.db.get_page(id).await.map_err(|e| e.to_string())? else {
        return Err(format!("page `{id}` not found"));
    };
    let text = format!(
        "Page {} v{} — {}\n\n{}",
        page.id, page.version, page.title, page.code
    );
    Ok(ToolOutput::ok(text))
}

async fn list_pages(args: &Value, ctx: &ToolContext) -> Result<ToolOutput, String> {
    let all = args.get("all").and_then(Value::as_bool).unwrap_or(false);
    let pages = ctx
        .db
        .list_pages(PageFilter {
            bot_id: if all { None } else { Some(ctx.bot_id) },
            thread_id: None,
            query: None,
            limit: Some(30),
        })
        .await
        .map_err(|e| e.to_string())?;
    if pages.is_empty() {
        return Ok(ToolOutput::ok("No pages yet."));
    }
    let lines: Vec<String> = pages
        .iter()
        .map(|p| format!("- {} (v{}): {}", p.id, p.version, p.title))
        .collect();
    Ok(ToolOutput::ok(lines.join("\n")))
}

impl Tool for PageTool {
    fn name(&self) -> &str {
        "page"
    }

    fn description(&self) -> &str {
        "Create, update, read or list standalone interactive Pages (HTML/CSS/JS + <ab-*> components) opened beside the chat. Use for dashboards, reports, docs or tools bigger than a short reply."
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "action": { "type": "string", "enum": ["write", "read", "list"] },
                "id": { "type": "string", "description": "Existing page id to update or read" },
                "title": { "type": "string" },
                "summary": { "type": "string" },
                "code": { "type": "string", "description": "HTML/CSS/JS/<ab-*> source for write" }
            },
            "required": ["action"]
        })
    }

    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            match self.call(args, &ctx).await {
                Ok(out) => out,
                Err(why) => ToolOutput::error(why),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use anybot_store::{Db, NewBot};
    use anybot_tools::{Permit, Tool, ToolContext};
    use serde_json::json;

    use super::PageTool;
    use crate::test_support::temp_db;

    fn ctx(db: Db, bot_id: i64, thread_id: i64) -> ToolContext {
        ToolContext {
            db,
            bot_id,
            thread_id,
            turn_id: 1,
            step: 1,
            call_id: "p1".into(),
            stop: tokio::sync::watch::channel(false).1,
            permit: Permit::unchecked(),
            sees: Default::default(),
        }
    }

    #[tokio::test]
    async fn page_tool_writes_updates_reads_and_lists() {
        let db = temp_db("server-page-tool");
        let bot = db
            .create_bot(NewBot {
                name: "Writer".into(),
                description: String::new(),
                instructions: String::new(),
                face: anybot_core::face_from_name("Writer"),
                pinned: false,
                sort: None,
                group_id: None,
            })
            .await
            .unwrap();
        let thread = db.create_thread(bot.id).await.unwrap().unwrap();
        let tool = PageTool;

        let out = tool
            .run(
                json!({
                    "action": "write",
                    "title": "KPI Board",
                    "code": "<ab-stat label=\"Users\" value=\"42\"></ab-stat>"
                }),
                ctx(db.clone(), bot.id, thread.id),
            )
            .await;
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("Page saved: id=p_"));
        let id = out
            .text
            .split("id=")
            .nth(1)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .to_string();

        let listed = tool
            .run(
                json!({ "action": "list" }),
                ctx(db.clone(), bot.id, thread.id),
            )
            .await;
        assert!(!listed.is_error);
        assert!(listed.text.contains(&id));

        let read = tool
            .run(
                json!({ "action": "read", "id": id }),
                ctx(db, bot.id, thread.id),
            )
            .await;
        assert!(!read.is_error);
        assert!(read.text.contains("KPI Board"));
        assert!(read.text.contains("ab-stat"));
    }
}
