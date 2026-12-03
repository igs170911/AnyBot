//! Looking at the page: read and screenshot.

use anybot_tools::{ToolContext, ToolOutput};
use serde_json::Value;

use super::arg;
use super::nav::page_of;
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
        return shot::screenshot(&page, ctx, boxes).await;
    }
    let mode = Mode::parse(arg(args, "mode"));
    Ok(ToolOutput::ok(read(&page, mode, arg(args, "query")).await?))
}
