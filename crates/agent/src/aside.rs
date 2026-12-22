//! `/btw`: a question on the side. It is answered from the conversation as it stands, beside whatever turn is
//! running: no turn is begun, nothing is queued, and no event of the thread is written, so neither the running
//! work nor any later prompt knows of it (INV-btw-1).

#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use anybot_core::Stream;
use anybot_provider::{
    ErrorKind, Event, Message, Part, ProviderError, Request, Role, Thinking, Usage,
};
use anybot_store::{BotModel, NewEvent, Thread, engine_rule};
use serde_json::json;
use tokio::sync::mpsc;

use crate::agent::Agent;
use crate::aside_words;
use crate::error::{Error, Result};
use crate::looping::render;

/// One question asked on the side before, and its answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exchange {
    pub question: String,
    pub answer: String,
}

/// Longest answer, in tokens.
const MAX_TOKENS: u32 = 8_192;
/// Longest wait for the model's next word.
const SILENCE: Duration = Duration::from_secs(120);
/// How much of one tool result, or of one call's arguments, goes along, in characters.
const RESULT_CHARS: (usize, usize) = (1_000, 500);
/// How much of the conversation goes along: its beginning (where a summary stands) and its newest part.
const TALK_CHARS: (usize, usize) = (2_000, 22_000);

/// The model calls of one side question.
struct Asking {
    agent: Agent,
    bot: i64,
    messages: Vec<Message>,
    /// The Bot's rules that fix the words of an answer.
    fix: Stream,
    /// The model said something already: another one must not start over.
    spoke: bool,
    out: mpsc::Sender<Event>,
}

/// How one model call ended.
enum Ended {
    /// With the service's own end.
    Answered(Event),
    /// Nobody reads any more.
    Left,
    Failed(ProviderError),
}

impl Agent {
    /// Answer `question` about the thread without touching it; `earlier` is what was asked on the side before it.
    /// The answer arrives as text, then `Done` or `Error`; dropping the receiver stops the model.
    pub async fn aside(
        &self,
        thread_id: i64,
        earlier: &[Exchange],
        question: &str,
    ) -> Result<mpsc::Receiver<Event>> {
        let thread = self.thread(thread_id).await?;
        let bot = self
            .db()
            .get_bot(thread.bot_id)
            .await?
            .ok_or(Error::NotFound)?;
        if bot.kind == "group" {
            return Err(Error::invalid("btw_group"));
        }
        let models = self.ready_models(self.db().get_bot_models(bot.id).await?);
        if models.is_empty() {
            return Err(Error::invalid("no_model"));
        }
        let memory = self.context().memory_pinned(bot.id).await;
        let memory = crate::words::memory_section(&memory);
        let system = aside_words::system(&bot.instructions, &memory);
        // the first question stands in the same message as the conversation it is about
        let mut ask = format!("{}\n\n", self.background(&thread).await?);
        let mut messages = vec![Message::text(Role::System, system)];
        for e in earlier {
            ask.push_str(&aside_words::question(&e.question));
            messages.push(Message::text(Role::User, std::mem::take(&mut ask)));
            messages.push(Message::text(Role::Assistant, e.answer.clone()));
        }
        ask.push_str(&aside_words::question(question));
        messages.push(Message::text(Role::User, ask));
        let rules: Vec<_> = self
            .db()
            .gate_text_rules(bot.id)
            .await?
            .iter()
            .map(engine_rule)
            .collect();
        let (out, answer) = mpsc::channel(16);
        let asking = Asking {
            agent: self.clone(),
            bot: bot.id,
            messages,
            fix: Stream::new(&rules, question),
            spoke: false,
            out,
        };
        tokio::spawn(asking.run(models));
        Ok(answer)
    }

    /// The conversation as text, with the work notes and whether the Bot is at work.
    async fn background(&self, thread: &Thread) -> Result<String> {
        let events = self.prompt_recent(thread).await?;
        let mut messages = crate::prompt::build_messages("", &events);
        for part in messages.iter_mut().flat_map(|m| &mut m.content) {
            if let Part::ToolResult { content: t, .. } | Part::ToolUse { args_json: t, .. } = part {
                *t = aside_words::without_middle(t, RESULT_CHARS.0, RESULT_CHARS.1);
            }
        }
        let talk = aside_words::without_middle(&render(&messages), TALK_CHARS.0, TALK_CHARS.1);
        let notes = self.work_notes(thread.id).await?;
        let running = self.active(thread.id).is_some();
        Ok(aside_words::background(&talk, notes.as_deref(), running))
    }
}

impl Asking {
    /// Ask the models in turn until one answers.
    async fn run(mut self, models: Vec<BotModel>) {
        let mut failed = ProviderError::new(ErrorKind::Other);
        for m in &models {
            let began = Instant::now();
            let mut usage = Usage::default();
            let ended = self.ask(m, &mut usage).await;
            self.count(m, began, usage, &ended).await;
            match ended {
                Ended::Answered(end) => {
                    let _ = self.out.send(end).await;
                    return;
                }
                Ended::Left => return,
                Ended::Failed(e) => failed = e,
            }
            if self.spoke {
                break;
            }
        }
        let _ = self.out.send(Event::error(failed)).await;
    }

    async fn ask(&mut self, m: &BotModel, usage: &mut Usage) -> Ended {
        let req = Request {
            model: m.model.clone(),
            messages: self.messages.clone(),
            tools: Vec::new(),
            thinking: Thinking::Fast,
            max_tokens: Some(MAX_TOKENS),
            session: None,
            host: None,
            cwd: None,
        };
        let out = self.out.clone();
        let mut answer = tokio::select! {
            () = out.closed() => return Ended::Left,
            got = self.agent.inner.gateway.chat(m.provider_id, req) => match got {
                Ok(rx) => rx,
                Err(e) => return Ended::Failed(e),
            },
        };
        loop {
            let next = tokio::select! {
                () = out.closed() => return Ended::Left,
                next = tokio::time::timeout(SILENCE, answer.recv()) => next,
            };
            let shown = match next {
                Err(_) => return Ended::Failed(ProviderError::new(ErrorKind::Temporary)),
                Ok(Some(Event::TextDelta { text })) => {
                    self.spoke |= !text.trim().is_empty();
                    self.fix.feed(&text)
                }
                Ok(Some(Event::Error { kind, message })) => {
                    return Ended::Failed(ProviderError { kind, message });
                }
                Ok(Some(Event::Usage {
                    input,
                    output,
                    cache_read,
                    cache_write,
                })) => {
                    *usage = Usage {
                        input,
                        output,
                        cache_read,
                        cache_write,
                    };
                    continue;
                }
                // a service that ends without a word has not answered
                Ok(None | Some(Event::Done { .. })) if !self.spoke => {
                    return Ended::Failed(ProviderError::new(ErrorKind::Other));
                }
                Ok(Some(end @ Event::Done { .. })) => {
                    let rest = self.fix.finish();
                    self.say(rest).await;
                    return Ended::Answered(end);
                }
                Ok(None) => return Ended::Failed(ProviderError::new(ErrorKind::Unreachable)),
                Ok(Some(_)) => continue,
            };
            self.say(shown).await;
        }
    }

    async fn say(&self, text: String) {
        if !text.is_empty() {
            let _ = self.out.send(Event::TextDelta { text }).await;
        }
    }

    /// The call counts for the service and the Bot, not for the thread: it is no part of the conversation.
    async fn count(&self, m: &BotModel, began: Instant, u: Usage, ended: &Ended) {
        let error = match ended {
            Ended::Failed(e) => Some(e),
            Ended::Answered(_) | Ended::Left => None,
        };
        let body = json!({
            "provider_id": m.provider_id,
            "model": m.model,
            "input": u.input,
            "output": u.output,
            "cache_read": u.cache_read,
            "cache_write": u.cache_write,
            "duration_ms": u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX),
            "error_kind": error.map(|e| e.kind.name()),
            "error_message": error.map(|e| anybot_provider::scrub(&e.message)),
        });
        let mut e = NewEvent::new("model.call", "bot", body.to_string());
        e.bot_id = Some(self.bot);
        if let Err(e) = self.agent.db().append(e).await {
            eprintln!("database error: {e}");
        }
    }
}
