//! `hand_over_computer` (#562, after the old AnyBot's tool of that name): the Bot asks the person
//! to do one step (a login, a code, a payment, something that cannot be taken back) through the
//! same question card as `ask_user`. The step is in the Bot's own browser tab or on a machine's
//! screen (#670): the card opens that picture for the person. The Bot need not wait for a button:
//! when it said what shows once the step is done, that place is watched and the card closes by
//! itself the moment it shows; the Bot gets the page or the screen as it is now.

use std::sync::Arc;
use std::time::Duration;

use anybot_tools::{
    BoxFuture, BrowserPage, PermitCheck, Questions, Tool, ToolContext, ToolOutput, clip,
};
use serde_json::{Value, json};

use crate::batch::shows;
use crate::report::report;
use crate::screen::Screen;
use crate::words;

mod place;

use place::{Place, on_page, ways};

/// How often the place is looked at while the person works.
const WATCH_EVERY: Duration = Duration::from_millis(1500);

struct HandOver {
    screen: Screen,
    questions: Questions,
    page: Arc<dyn BrowserPage>,
}

impl Screen {
    /// The tool that hands one step to the person, asking through `questions`; `page` is the Bot's
    /// own browser, for a step on its tab.
    pub fn hand_over_tools(
        &self,
        questions: Questions,
        page: Arc<dyn BrowserPage>,
        check: &Arc<dyn PermitCheck>,
    ) -> Vec<Arc<dyn Tool>> {
        let tool: Arc<dyn Tool> = Arc::new(HandOver {
            screen: self.clone(),
            questions,
            page,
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
    /// Look at the place until `want` is there. A screen is only watched on this computer: on another
    /// machine the person's button is the only way.
    async fn watch(&self, ctx: ToolContext, at: Place, want: Option<String>) -> String {
        let watched = match at {
            Place::Browser => true,
            Place::Screen(m) => m == anybot_store::HOST_ID,
        };
        let Some(want) = want.filter(|_| watched) else {
            return std::future::pending().await;
        };
        let ways = ways(&want);
        loop {
            tokio::time::sleep(WATCH_EVERY).await;
            let seen = match at {
                Place::Browser => self
                    .page
                    .text(ctx.thread_id)
                    .await
                    .and_then(|t| on_page(&t, &ways).cloned()),
                Place::Screen(_) => match self.screen.shot().await {
                    Ok(shot) => ways.iter().find(|w| shows(&shot, w)).cloned(),
                    Err(_) => None,
                },
            };
            if let Some(seen) = seen {
                return seen;
            }
        }
    }

    async fn hand(&self, args: &Value, ctx: ToolContext) -> ToolOutput {
        let Some(instruction) = text(args, "instruction") else {
            return ToolOutput::error(words::HAND_INSTRUCTION);
        };
        let at = place::place(args, &ctx).await;
        let want = text(args, "done_when").map(str::to_owned);
        let choices = vec![words::HAND_DONE.to_owned(), words::HAND_SKIP.to_owned()];
        let watch = self.watch(ctx.clone(), at, want);
        // on a Mac the tab's window is put in sight for as long as the person works on it
        let tab = at == Place::Browser;
        if tab {
            self.page.in_view(ctx.thread_id, true).await;
        }
        let got = self
            .questions
            .ask_card_until(
                instruction.to_owned(),
                choices,
                Some(at.show()),
                ctx.clone(),
                watch,
            )
            .await;
        if tab {
            self.page.in_view(ctx.thread_id, false).await;
        }
        let line = match got {
            Err(why) => return ToolOutput::error(why),
            Ok((seen, true)) => words::hand_seen(&seen),
            Ok((t, false)) if t == words::HAND_SKIP => return ToolOutput::ok(words::HAND_SKIPPED),
            Ok((t, false)) if t == words::HAND_DONE => words::HAND_PRESSED.to_owned(),
            Ok((t, false)) => words::hand_said(&t),
        };
        // the page or the screen as it is now goes with it, so the Bot goes on without another look
        if tab {
            return match self.page.text(ctx.thread_id).await {
                Some(page) => ToolOutput::ok(format!("{line}\n\n{}", clip(&page))),
                None => ToolOutput::ok(line),
            };
        }
        match self.screen.look(&ctx).await {
            Ok(seen) => {
                let cursor = self.screen.backend.cursor();
                report(&self.screen, &ctx, &seen, &[line], false, cursor, false).await
            }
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
    fn one_at_a_time(&self) -> bool {
        true
    }
    fn category(&self) -> Option<&str> {
        Some("screen")
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "instruction": { "type": "string", "description": words::HAND_INSTRUCTION },
                "where": {
                    "type": "string",
                    "enum": ["browser", "screen"],
                    "description": words::HAND_WHERE,
                },
                "done_when": { "type": "string", "description": words::HAND_DONE_WHEN },
            },
            "required": ["instruction"],
        })
    }

    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move { self.hand(&args, ctx).await })
    }
}
