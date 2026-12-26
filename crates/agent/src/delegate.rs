//! `ask_bot`: a Bot hands a question to another Bot, which answers in a new
//! conversation of its own while the first one waits (wiki 106, FR-ask-1 to 5).
//!
//! Nothing here is a new mechanism: the asked Bot's work is an ordinary turn
//! of an ordinary thread (its models, gate, memory and activity log), started
//! the way a message from the user starts one. The thread's first message
//! carries `asked_by`, which names the Bot that asked and the chain of Bots
//! that led here; that is what the chain checks and the chat's links read.

#[cfg(test)]
mod fixed_tests;
#[cfg(test)]
mod fresh_tests;
mod handoff;
#[cfg(test)]
mod handoff_tests;
mod helper;
#[cfg(test)]
mod helper_tests;
#[cfg(test)]
mod mention_tests;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use anybot_store::{Bot, Thread};
use serde_json::{Value, json};
use tokio::sync::watch;

use crate::agent::Agent;
use crate::error::Result;
use crate::interject::thread_event;
#[cfg(test)]
use crate::projection::Item;
use crate::projection::project;
pub(crate) use helper::{MAX_HELPERS, is_helper, looks_only};

use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput};

/// Most Bots on one chain of asking: the one the user talks to and two more.
pub(crate) const MAX_CHAIN: usize = anybot_core::limits::DELEGATE_MAX_CHAIN;

/// The tool `ask_bot(bot, question)`; made for each turn, because it starts
/// another turn of the same agent.
pub(crate) struct AskBot {
    pub agent: Agent,
    /// The Bot may also ask itself: a helper on the same project ([`helper`]).
    pub helps: bool,
}

impl Tool for AskBot {
    fn name(&self) -> &str {
        "ask_bot"
    }
    fn description(&self) -> &str {
        if self.helps {
            crate::code_words::ASK_BOT_OR_HELPER
        } else {
            crate::words::ASK_BOT_DESC
        }
    }
    fn schema(&self) -> Value {
        let mut schema = json!({
            "type": "object",
            "properties": {
                "bot": { "type": "string", "description": crate::words::ASK_BOT_NAME },
                "question": { "type": "string", "description": crate::words::ASK_BOT_QUESTION },
                "fresh": { "type": "boolean", "description": crate::words::ASK_BOT_FRESH },
            },
            "required": ["bot", "question"],
        });
        if self.helps {
            helper::add_to(&mut schema["properties"]);
        }
        schema
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            match self.agent.ask_bot(&args, &ctx, self.helps).await {
                Ok(out) => out,
                Err(e) => ToolOutput::error(e.to_string()),
            }
        })
    }
}

/// A question on its way to a Bot.
struct Asked {
    /// The Bot asked.
    name: String,
    /// The conversation it answers in.
    thread: Thread,
    /// What the asker's step keeps: the link to that conversation, and how it ended.
    link: Value,
    /// Who asked, for the message in that conversation.
    by: Value,
}

impl Asked {
    fn new(bot: &Bot, thread: Thread, chain: &[i64]) -> Self {
        Self {
            name: bot.name.clone(),
            link: json!({ "kind": "asked_bot", "bot_id": bot.id, "thread_id": thread.id }),
            by: json!({ "chain": chain }),
            thread,
        }
    }
}

/// Stops the asked Bot's turn when the asking one is cut short (FR-ask-5).
struct StopWithMe {
    agent: Agent,
    thread_id: i64,
    armed: bool,
}

impl Drop for StopWithMe {
    fn drop(&mut self) {
        if self.armed {
            self.agent.stop(self.thread_id);
        }
    }
}

/// The Bot `name` names, if the chain allows asking it; else what to tell the model.
fn pick(bots: &[Bot], chain: &[i64], name: &str) -> std::result::Result<Bot, String> {
    let askable = |b: &&Bot| b.kind == "bot" && b.deleted_ms.is_none();
    let wanted = name.trim().to_lowercase();
    let Some(bot) = bots
        .iter()
        .filter(askable)
        .find(|b| b.name.to_lowercase() == wanted)
    else {
        let names: Vec<String> = bots
            .iter()
            .filter(askable)
            .filter(|b| !chain.contains(&b.id))
            .map(|b| b.name.clone())
            .collect();
        return Err(crate::words::ask_no_such_bot(name.trim(), &names));
    };
    if chain.last() == Some(&bot.id) {
        return Err(crate::words::ASK_SELF.to_owned());
    }
    if chain.contains(&bot.id) {
        return Err(crate::words::ask_in_chain(&bot.name));
    }
    if chain.len() >= MAX_CHAIN {
        return Err(crate::words::ask_too_deep(MAX_CHAIN));
    }
    Ok(bot.clone())
}

fn ids_of(v: &Value) -> Vec<i64> {
    v.as_array()
        .map(|a| a.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default()
}

/// How the asked Bot's last turn ended, as the result the asking Bot gets.
#[cfg(test)]
fn result_of(name: &str, items: &[Item]) -> ToolOutput {
    let mut link = json!({});
    handoff::summarize(name, &[], items, &mut link)
}

impl Agent {
    /// The Bots on the chain that ends at `bot_id`'s turn in `thread_id`:
    /// whoever asked the Bot for this turn (read from the message that began
    /// it), then the Bot itself.
    pub(crate) async fn chain_of(&self, thread_id: i64, bot_id: i64) -> Result<Vec<i64>> {
        let last = self.db().last_user_body(thread_id).await?;
        let mut chain = last
            .map(|b| ids_of(&b["asked_by"]["chain"]))
            .unwrap_or_default();
        chain.push(bot_id);
        Ok(chain)
    }

    /// The arguments of the `ask_bot` calls the thread's last message stands
    /// for: one per other Bot it `@`-names, with the message as the question.
    /// Nothing if the message was itself a Bot's question.
    pub(crate) async fn mention_asks(&self, thread_id: i64, who: i64) -> Result<Vec<Value>> {
        let Some(body) = self.db().last_user_body(thread_id).await? else {
            return Ok(Vec::new());
        };
        let text = body["text"].as_str().unwrap_or_default().trim().to_owned();
        if text.is_empty() || !body["asked_by"].is_null() {
            return Ok(Vec::new());
        }
        let names: Vec<(i64, String)> = self
            .db()
            .list_bots(false)
            .await?
            .into_iter()
            .filter(|b| b.kind == "bot" && b.id != who)
            .map(|b| (b.id, b.name))
            .collect();
        Ok(crate::group::mentions(&text, &names)
            .into_iter()
            .filter_map(|id| names.iter().find(|(i, _)| *i == id))
            .map(|(_, name)| json!({ "bot": name, "question": text }))
            .collect())
    }

    async fn ask_bot(&self, args: &Value, ctx: &ToolContext, helps: bool) -> Result<ToolOutput> {
        let text = |k: &str| args[k].as_str().unwrap_or_default().trim().to_owned();
        let (name, question) = (text("bot"), text("question"));
        if name.is_empty() || question.is_empty() {
            return Ok(ToolOutput::error(crate::words::ASK_BOT_NEEDS));
        }
        let bots = self.db().list_bots(false).await?;
        let chain = self.chain_of(ctx.thread_id, ctx.bot_id).await?;
        if let Some(me) = helper::named(&bots, ctx.bot_id, &name).filter(|_| helps) {
            return self.help(me, &question, args, &chain, ctx).await;
        }
        let target = match pick(&bots, &chain, &name) {
            Ok(b) => b,
            Err(why) => return Ok(ToolOutput::error(why)),
        };
        let me = bots.iter().find(|b| b.id == ctx.bot_id);
        let asker_name = me.map_or("?", |b| b.name.as_str());
        let fresh = args.get("fresh").and_then(Value::as_bool).unwrap_or(false);
        let thread = if fresh {
            let first_line = question.lines().next().unwrap_or("").trim();
            let title: String = format!("@{asker_name}：{first_line}")
                .chars()
                .take(40)
                .collect();
            self.db()
                .create_titled_thread(target.id, title)
                .await?
                .ok_or(crate::error::Error::NotFound)?
        } else {
            let title: String = format!("@{asker_name}").chars().take(40).collect();
            self.db()
                .asked_thread(target.id, ctx.bot_id, title)
                .await?
                .ok_or(crate::error::Error::NotFound)?
        };
        let mut asked = Asked::new(&target, thread, &chain);
        if fresh {
            asked.link["fresh"] = json!(true);
            asked.by["fresh"] = json!(true);
        }
        let out = self
            .put_and_wait(&mut asked, asker_name, &question, ctx)
            .await?;
        Ok(out.with_detail(asked.link))
    }

    /// Put `question` to the Bot in its conversation and wait for its answer.
    async fn put_and_wait(
        &self,
        asked: &mut Asked,
        asker_name: &str,
        question: &str,
        ctx: &ToolContext,
    ) -> Result<ToolOutput> {
        let Asked {
            name,
            thread,
            link,
            by: asked_by,
        } = asked;
        // the link is there while the Bot works, so the user can open its conversation
        let live = json!({ "id": ctx.call_id, "text": "", "detail": link });
        let call_seq = ctx.emit("tool.progress", &live).await?;
        asked_by["bot_id"] = json!(ctx.bot_id);
        asked_by["name"] = json!(asker_name);
        asked_by["thread_id"] = json!(ctx.thread_id);
        asked_by["turn_id"] = json!(ctx.turn_id);
        asked_by["seq"] = json!(call_seq);
        let (ended, mut stop, asked_seq) = self
            .start_asked(thread, question, asked_by, &ctx.call_id)
            .await?;
        // the question's place in the conversation, for the link from the answer
        link["seq"] = json!(asked_seq);
        handoff::wait_and_relay(self.db(), thread.id, name, asked_seq, ended, link, ctx).await;
        stop.armed = false;
        let history = self.db().thread_history(thread.id).await?;
        let turn_events: Vec<_> = history
            .iter()
            .filter(|e| e.seq >= asked_seq)
            .cloned()
            .collect();
        let items = project(&history);
        Ok(handoff::summarize(name, &turn_events, &items, link))
    }

    /// Put the question into the new thread as its first message and start
    /// the Bot's turn (in line behind its other threads, like any). Returns
    /// what tells that it ended, and the guard that stops it with the asker.
    async fn start_asked(
        &self,
        thread: &Thread,
        question: &str,
        asked_by: &Value,
        call_id: &str,
    ) -> Result<(watch::Receiver<bool>, StopWithMe, u64)> {
        // the thread is the one these two Bots always use: wait while it is busy
        let l = self.lock_of(thread.id);
        let _g = loop {
            let g = l.clone().lock_owned().await;
            let Some(busy) = self.active(thread.id) else {
                break g;
            };
            drop(g);
            let _ = busy.ended.subscribe().wait_for(|over| *over).await;
        };
        let body = json!({ "text": question, "asked_by": asked_by });
        let mut e = thread_event(thread, "chat.user", &body);
        e.client_id = Some(format!(
            "ask-{}-{}-{call_id}",
            asked_by["thread_id"], asked_by["turn_id"]
        ));
        let asked_seq = self.db().append(e).await?;
        self.db().touch_thread(thread.id).await?;
        if asked_by["helper"].is_string() {
            self.start_helper(thread);
        } else {
            self.start(thread);
        }
        let ended = self
            .active(thread.id)
            .map_or_else(|| watch::channel(true).1, |a| a.ended.subscribe());
        let stop = StopWithMe {
            agent: self.clone(),
            thread_id: thread.id,
            armed: true,
        };
        Ok((ended, stop, asked_seq))
    }

    /// The Bots `who` may ask, one line each (`name: description`, or just the
    /// name), for the prompt: those a rule blocks are left out (FR-ask-6).
    pub(crate) async fn askable_list(&self, who: i64) -> Result<String> {
        let gate = self.toolbox().gate();
        let mut lines = Vec::new();
        for b in self.db().list_bots(false).await? {
            if b.kind != "bot" || b.id == who {
                continue;
            }
            let call = anybot_tools::GateCall {
                bot_id: who,
                thread_id: 0,
                turn_id: 0,
                step: 0,
                call_id: String::new(),
                tool: "ask_bot".into(),
                category: None,
                args: json!({ "bot": b.name }),
                stop: watch::channel(false).1,
            };
            if gate.would_block(&call).await {
                continue;
            }
            let about = b.description.trim();
            lines.push(if about.is_empty() {
                b.name
            } else {
                format!("{}: {about}", b.name)
            });
        }
        Ok(lines.join("\n"))
    }

    /// `ask_bot` for the turn of `who` in `thread`, unless there is no other Bot to ask (and no
    /// helper to have) or a rule hides it (the gate was refreshed when the tools were listed).
    pub(crate) async fn ask_bot_offer(
        &self,
        who: i64,
        thread: &Thread,
    ) -> Result<Option<Arc<dyn Tool>>> {
        if self.toolbox().gate().hides(who, "ask_bot") {
            return Ok(None);
        }
        let others = self.db().list_bots(false).await?;
        let any = others.iter().any(|b| b.kind == "bot" && b.id != who);
        let helps = self.may_have_helpers(who, thread).await?;
        let tool: Arc<dyn Tool> = Arc::new(AskBot {
            agent: self.clone(),
            helps,
        });
        Ok((any || helps).then_some(tool))
    }
}
