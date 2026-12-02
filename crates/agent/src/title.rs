//! Naming a thread after its first answer.

#[cfg(test)]
mod tests;

use std::time::Duration;

use anybot_provider::{Event, Message, Request, Role, Thinking};
use anybot_store::{Event as Stored, Thread, ViewCtx};
use serde_json::Value;

use crate::agent::{Agent, lock};
use crate::error::Result;

/// Longest title asked of the model, in characters.
const TITLE_CHARS: usize = 20;
/// How much of the first message is used when the model fails.
const FALLBACK_CHARS: usize = 24;
/// How much of each side of the conversation is shown to the model.
const EXCERPT_CHARS: usize = 600;
/// Answer length allowed for the title request.
pub(crate) const TITLE_MAX_TOKENS: u32 = 200;
/// How long the model gets to answer.
const WAIT: Duration = Duration::from_secs(30);

const ASK: &str =
    "請用不超過 20 個字，替下面這段對話取一個標題。只回標題本身，不要引號、句號或說明。";

fn text_of(e: &Stored) -> Option<String> {
    let v: Value = serde_json::from_str(&e.data.body).ok()?;
    v.get("text")?.as_str().map(str::to_owned)
}

fn first_text(events: &[Stored], kind: &str) -> Option<String> {
    events
        .iter()
        .filter(|e| e.data.kind == kind)
        .find_map(text_of)
        .filter(|t| !t.trim().is_empty())
}

fn excerpt(s: &str) -> String {
    s.chars().take(EXCERPT_CHARS).collect()
}

/// One line of at most `max` characters.
fn one_line(s: &str, max: usize) -> String {
    let line = s.lines().map(str::trim).find(|l| !l.is_empty());
    line.unwrap_or_default().chars().take(max).collect()
}

/// A model's answer cleaned up into a title.
fn clean(answer: &str) -> String {
    let t = one_line(answer, 200);
    let quote = |c: char| {
        matches!(
            c,
            '"' | '\'' | '「' | '」' | '『' | '』' | '“' | '”' | '《' | '》'
        ) || c.is_whitespace()
    };
    let t = t.trim_start_matches(quote);
    let t = t.trim_end_matches(|c: char| quote(c) || matches!(c, '。' | '.' | '！' | '!'));
    t.chars().take(TITLE_CHARS).collect()
}

impl Agent {
    /// After a turn: give the thread an automatic title if it has none and
    /// has answered once. Runs in the background; only one at a time per
    /// thread.
    pub(crate) fn start_title(&self, thread: &Thread) {
        let id = thread.id;
        if !lock(&self.inner.titling).insert(id) {
            return;
        }
        let agent = self.clone();
        tokio::spawn(async move {
            if let Err(e) = agent.make_title(id).await {
                eprintln!("取標題失敗：{e}");
            }
            lock(&agent.inner.titling).remove(&id);
        });
    }

    async fn make_title(&self, thread_id: i64) -> Result<()> {
        let Some(thread) = self.db().get_thread(thread_id).await? else {
            return Ok(());
        };
        if !thread.title_auto.is_empty() || thread.deleted_ms.is_some() {
            return Ok(());
        }
        let history = self.prompt_history(&thread).await?;
        let (Some(question), Some(answer)) = (
            first_text(&history, "chat.user"),
            first_text(&history, "text.done"),
        ) else {
            return Ok(());
        };
        let title = match self.ask_title(&thread, &question, &answer).await {
            Some(t) if !t.is_empty() => t,
            _ => one_line(&question, FALLBACK_CHARS),
        };
        self.db().set_auto_title(thread_id, &title).await?;
        Ok(())
    }

    /// Ask the summary model for a title; when none is set, the Bot's own
    /// main model. `None` if anything goes wrong (the title is then the
    /// first words).
    async fn ask_title(&self, thread: &Thread, question: &str, answer: &str) -> Option<String> {
        let db = self.db();
        // A group chat has no model: its first member's is used.
        let titler = match db.get_bot(thread.bot_id).await.ok()? {
            Some(b) if b.kind == "group" => *db.group_members(b.id).await.ok()?.first()?,
            _ => thread.bot_id,
        };
        let main = db.get_bot_models(titler).await.ok()?.into_iter().next()?;
        let ctx = ViewCtx {
            bot: Some(titler),
            device: None,
        };
        let (setting, _) = db.get_setting("bot.summary_model", ctx).await.ok()?;
        // Empty means the Bot's own model (FR-loop-20).
        let chosen = setting
            .as_str()
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .unwrap_or(&main.model);
        let req = Request {
            model: chosen.to_owned(),
            messages: vec![
                Message::text(Role::System, ASK),
                Message::text(
                    Role::User,
                    format!("使用者：{}\n\n回答：{}", excerpt(question), excerpt(answer)),
                ),
            ],
            tools: Vec::new(),
            thinking: Thinking::Fast,
            max_tokens: Some(TITLE_MAX_TOKENS),
            session: None,
            host: None,
        };
        let mut rx = self.inner.gateway.chat(main.provider_id, req).await.ok()?;
        let mut text = String::new();
        let read = async {
            while let Some(ev) = rx.recv().await {
                match ev {
                    Event::TextDelta { text: t } => text.push_str(&t),
                    Event::Done { .. } => return true,
                    Event::Error { .. } => return false,
                    _ => {}
                }
            }
            !text.is_empty()
        };
        let ok = tokio::time::timeout(WAIT, read).await.unwrap_or(false);
        ok.then(|| clean(&text))
    }
}
