//! Looking at the page: read and screenshot.

use anybot_tools::{ToolContext, ToolOutput};
use serde_json::Value;

use super::nav::page_of;
use super::{arg, int};
use crate::error::Result;
use crate::pool::Browser;
use crate::read::{Mode, read};
use crate::shot;

/// Run read or screenshot.
pub async fn run(
    browser: &Browser,
    action: &str,
    args: &Value,
    ctx: &ToolContext,
) -> Result<ToolOutput> {
    let page = page_of(browser, args, ctx).await?;
    if action == "screenshot" {
        let boxes = args.get("boxes").and_then(Value::as_bool) != Some(false);
        let shown = args.get("show").and_then(Value::as_bool) == Some(true);
        return shot::screenshot(&page, ctx, boxes, shown).await;
    }
    let mode = Mode::parse(arg(args, "mode"));
    let from = int(args, "from").unwrap_or(0);
    Ok(ToolOutput::ok(
        read(&page, mode, arg(args, "query"), from).await?,
    ))
}
