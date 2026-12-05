//! `hand_over_computer` (#562, after the old AnyBot's tool of that name): the Bot asks the person
//! to do one step on the screen (a login, a code, a payment, something that cannot be taken back)
//! through the same question card as `ask_user`, which opens the live view. The Bot need not wait
//! for a button: when it said what the screen shows once the step is done, the screen is watched
//! and the card closes by itself the moment that shows; the Bot gets the screen as it is now.

use std::sync::Arc;
use std::time::Duration;

use anybot_tools::{BoxFuture, PermitCheck, Questions, Tool, ToolContext, ToolOutput};
use serde_json::{Value, json};

use crate::batch::shows;
use crate::report::report;
use crate::screen::Screen;
use crate::words;

/// How often the screen is looked at while the person works.
const WATCH_EVERY: Duration = Duration::from_millis(1500);

struct HandOver {
    screen: Screen,
    questions: Questions,
}

impl Screen {
    /// The tool that hands one step to the person, asking through `questions`.
    pub fn hand_over_tools(
        &self,
        questions: Questions,
        check: &Arc<dyn PermitCheck>,
    ) -> Vec<Arc<dyn Tool>> {
        let tool: Arc<dyn Tool> = Arc::new(HandOver {
            screen: self.clone(),
            questions,
        });
        anybot_tools::guarded(vec![tool], check)
    }
}

fn text<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

impl HandOver {
    /// Look at this computer's screen until `want` is on it. Only the host's screen is watched: on
    /// another machine the person's button is the only way.
    async fn watch(&self, ctx: ToolContext, want: Option<String>) -> String {
        let here = ctx
            .db
            .machine_of_thread(ctx.thread_id, ctx.bot_id)
            .await
            .is_ok_and(|m| m == anybot_store::HOST_ID);
        let Some(want) = want.filter(|_| here) else {
            return std::future::pending().await;
        };
        // a model often writes a few ways it could look ("註冊完成或成功訊息"): any one of them is enough
        let ways: Vec<String> = std::iter::once(want.clone())
            .chain(
                want.split(words::DONE_WHEN_OR)
                    .map(str::trim)
                    .filter(|w| !w.is_empty())
                    .map(str::to_owned),
            )
            .collect();
        loop {
            tokio::time::sleep(WATCH_EVERY).await;
            if let Ok(shot) = self.screen.shot().await
                && let Some(seen) = ways.iter().find(|w| shows(&shot, w))
            {
                return seen.clone();
            }
        }
    }

    async fn hand(&self, args: &Value, ctx: ToolContext) -> ToolOutput {
        let Some(instruction) = text(args, "instruction") else {
            return ToolOutput::error(words::HAND_INSTRUCTION);
        };
        let want = text(args, "done_when").map(str::to_owned);
        let choices = vec![words::HAND_DONE.to_owned(), words::HAND_SKIP.to_owned()];
        let watch = self.watch(ctx.clone(), want);
        let got = self
            .questions
            .ask_card_until(instruction.to_owned(), choices, ctx.clone(), watch)
            .await;
        let line = match got {
            Err(why) => return ToolOutput::error(why),
            Ok((seen, true)) => words::hand_seen(&seen),
            Ok((t, false)) if t == words::HAND_SKIP => return ToolOutput::ok(words::HAND_SKIPPED),
            Ok((t, false)) if t == words::HAND_DONE => words::HAND_PRESSED.to_owned(),
            Ok((t, false)) => words::hand_said(&t),
        };
        // the screen as it is now goes with it, so the Bot goes on without another look
        match self.screen.look(&ctx).await {
            Ok(seen) => report(&ctx, &seen, &[line], false).await,
            Err(_) => ToolOutput::ok(line),
        }
    }
}

impl Tool for HandOver {
    fn name(&self) -> &str {
        "hand_over_computer"
    }

    fn description(&self) -> &str {
        words::HAND_DESC
    }

    /// The screen's category: the gate leaves it to the tool, which presses nothing.
    fn category(&self) -> Option<&str> {
        Some("screen")
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "instruction": { "type": "string", "description": words::HAND_INSTRUCTION },
                "done_when": { "type": "string", "description": words::HAND_DONE_WHEN },
            },
            "required": ["instruction"],
        })
    }

    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move { self.hand(&args, ctx).await })
    }
}
