//! `use_machine`: switch the machine this conversation works on (FR-mach-12).

use anybot_store::{Machine, machine_ref};
use anybot_tools::{BoxFuture, Questions, Tool, ToolContext, ToolOutput};
use serde_json::{Value, json};

use crate::{Hub, words};

/// The tool; it asks through the same cards as `ask_user` when the Bot may not use the machine yet.
pub struct UseMachine {
    questions: Questions,
    hub: Hub,
}

impl UseMachine {
    /// The tool, answering its cards through `questions`.
    pub fn new(questions: Questions, hub: Hub) -> Self {
        Self { questions, hub }
    }
}

/// The machine named by `text`: its number, name or alias.
async fn find(ctx: &ToolContext, text: &str) -> Result<Machine, String> {
    let text = text.trim();
    let all = ctx.db.list_machines().await.map_err(|e| e.to_string())?;
    let by_ref = anybot_store::parse_machine_ref(text);
    let lower = text.to_lowercase();
    let found = all.iter().find(|m| {
        Some(m.id) == by_ref
            || m.name.to_lowercase() == lower
            || (!m.alias.is_empty() && m.alias.to_lowercase() == lower)
    });
    match found {
        Some(m) => Ok(m.clone()),
        None => {
            let names: Vec<String> = all.iter().map(|m| m.name.clone()).collect();
            Err(words::no_machine(text, &names))
        }
    }
}

impl UseMachine {
    async fn switch(&self, args: &Value, ctx: ToolContext) -> Result<String, String> {
        let text = args["machine"].as_str().unwrap_or_default();
        let m = find(&ctx, text).await?;
        if !m.is_host && !self.hub.is_online(m.id) {
            return Err(words::offline(&m.name, None));
        }
        let db = &ctx.db;
        let now = db
            .machine_of_thread(ctx.thread_id, ctx.bot_id)
            .await
            .map_err(|e| e.to_string())?;
        if now == m.id {
            return Ok(words::already(&m.name));
        }
        let allowed = db
            .bot_machines(ctx.bot_id)
            .await
            .map_err(|e| e.to_string())?;
        if !m.is_host && !allowed.contains(&m.id) {
            let choices = vec![
                words::ONCE.to_owned(),
                words::ADD.to_owned(),
                words::NO.to_owned(),
            ];
            let answer = self
                .questions
                .ask_card(words::may_use(&m.name), choices, ctx.clone())
                .await?;
            if answer == words::ADD {
                db.allow_machine(ctx.bot_id, m.id)
                    .await
                    .map_err(|e| e.to_string())?;
            } else if answer != words::ONCE {
                return Err(words::not_allowed(&m.name));
            }
        }
        db.set_thread_machine(ctx.thread_id, Some(m.id))
            .await
            .map_err(|e| e.to_string())?;
        let notice =
            json!({ "text": anybot_core::coded("machine_switched", &[("name", &m.name)]) });
        let _ = ctx.emit("chat.notice", &notice).await;
        Ok(words::switched(&m.name, &machine_ref(m.id)))
    }
}

impl Tool for UseMachine {
    fn name(&self) -> &str {
        "use_machine"
    }

    fn description(&self) -> &str {
        words::DESC
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "machine": { "type": "string", "description": words::ARG },
            },
            "required": ["machine"],
        })
    }

    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            match self.switch(&args, ctx).await {
                Ok(text) => ToolOutput::ok(text),
                Err(why) => ToolOutput::error(why),
            }
        })
    }
}
