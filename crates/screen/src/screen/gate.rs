//! Permission-gate checks for screen operations, file reads and secret fills.

use std::sync::atomic::Ordering;

use anybot_tools::{GateCall, ToolContext, Verdict};
use serde_json::json;

use crate::words;

use super::Screen;

/// What the gate is told about an action on the screen (FR-scr-10).
pub(crate) struct Facts {
    /// The program, not the window title.
    pub app: String,
    pub title: String,
    /// The text on the button or field.
    pub text: String,
}

impl Screen {
    async fn check_gate(
        &self,
        ctx: &ToolContext,
        tool: &str,
        category: Option<&str>,
        args: serde_json::Value,
    ) -> Result<(), String> {
        let _lap = self.lap(crate::clock::Phase::Gate);
        let n = self.shared.asks.fetch_add(1, Ordering::Relaxed);
        let call = GateCall {
            bot_id: ctx.bot_id,
            thread_id: ctx.thread_id,
            turn_id: ctx.turn_id,
            step: ctx.step,
            call_id: format!("{}~scr{n}", ctx.call_id),
            tool: tool.to_owned(),
            category: category.map(str::to_owned),
            args,
            stop: ctx.stop.clone(),
        };
        match self.gate.check(&call).await {
            Verdict::Allow(_) => Ok(()),
            Verdict::Deny(why) => Err(why),
        }
    }

    /// Ask the gate whether the Bot may read the file `path`, the way the read tool is asked.
    pub(crate) async fn ask_read(&self, ctx: &ToolContext, path: &str) -> Result<(), String> {
        self.check_gate(ctx, "read_file", None, json!({ "path": path }))
            .await
            .map_err(|why| words::blocked(&why))
    }

    /// Ask the permission gate about one action on the screen, `kind` being `look` or `operate`.
    pub(crate) async fn ask(&self, ctx: &ToolContext, kind: &str, f: &Facts) -> Result<(), String> {
        let args = json!({
            "action": kind, "judged": true,
            "app": f.app, "title": f.title, "text": f.text,
        });
        self.check_gate(ctx, "computer", Some("screen"), args)
            .await
            .map_err(|why| words::blocked(&why))
    }

    /// Ask the permission gate whether the Bot may look at what is currently in front.
    pub(crate) async fn ask_look(&self, ctx: &ToolContext) -> Result<(), String> {
        let front = self.front().await?;
        let f = Facts {
            app: front.program,
            title: front.title,
            text: String::new(),
        };
        self.ask(ctx, "look", &f).await
    }

    /// Ask the gate whether secret `id` of `kind` may be typed where the screen shows `address` (empty when it
    /// cannot be read); `listed` is whether a login lists that site (FR-sec-13 to FR-sec-15).
    pub(crate) async fn ask_fill(
        &self,
        ctx: &ToolContext,
        id: i64,
        kind: &str,
        listed: bool,
        address: &str,
    ) -> Result<(), String> {
        let args = json!({ "action": "fill", "url": address, "secret": id, "kind": kind, "listed": listed });
        self.check_gate(ctx, "computer", Some("secret"), args)
            .await
            .map_err(|why| words::fill_refused(&why))
    }
}
