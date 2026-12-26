//! A model that cannot see pictures asks one of the Bot's other models to describe them (#586): the picture is
//! replaced by the description, for the task at hand, and the same picture is described once per conversation.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::Instant;

use anybot_provider::{
    ErrorKind, Event, Message, Part, ProviderError, Request, Role, Thinking, Usage,
};
use anybot_store::BotModel;
use serde_json::json;

use super::{Turn, ms};
use crate::error::Result;
use crate::prompt::{needs_reading, rejects_images, without_images};
use crate::words;

/// Most pictures described for one call, the newest first.
const MOST: usize = 4;

/// Most characters of the request and of the last call given to the describer.
const CLIP: usize = 600;

/// The messages for a model that cannot see, and how the describing went.
pub(super) struct Seeing {
    pub messages: Vec<Message>,
    /// Some picture needed describing.
    pub wanted: bool,
    /// Every picture that needed describing got a description.
    pub got: bool,
}

fn clip(s: &str) -> String {
    s.chars().take(CLIP).collect()
}

fn hash_of(data: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    data.hash(&mut h);
    h.finish()
}

/// Whether a picture part is one that should be described: any the person sent, and the tool pictures marked so.
pub(super) fn wanted(p: &Part) -> bool {
    matches!(p, Part::Image { name, .. }
        if !crate::prompt::is_from_tool(name) || needs_reading(name))
}

impl Turn<'_> {
    /// What the model is doing: the person's latest words and the last tool call.
    fn task_now(&self) -> String {
        let request = self
            .messages
            .iter()
            .rev()
            .filter(|m| m.role == Role::User)
            .find_map(|m| {
                let said: Vec<&str> = m
                    .content
                    .iter()
                    .filter_map(|p| match p {
                        Part::Text(t) if !t.starts_with(words::ENV_LINE) && !t.starts_with('[') => {
                            Some(t.as_str())
                        }
                        _ => None,
                    })
                    .collect();
                (!said.is_empty()).then(|| said.join(" "))
            })
            .unwrap_or_default();
        let call = self
            .messages
            .iter()
            .rev()
            .flat_map(|m| m.content.iter().rev())
            .find_map(|p| match p {
                Part::ToolUse {
                    name, args_json, ..
                } => Some(format!("{name} {args_json}")),
                _ => None,
            })
            .unwrap_or_default();
        words::describe_task(&clip(&request), &clip(&call))
    }

    /// The other models of the Bot that are not known to be blind.
    async fn describers(&self, m: &BotModel) -> Result<Vec<BotModel>> {
        let mut out = Vec::new();
        for c in &self.models {
            let same = c.provider_id == m.provider_id && c.model == m.model;
            if !same
                && !self
                    .agent
                    .db()
                    .is_no_vision(c.provider_id, &c.model)
                    .await?
            {
                out.push(c.clone());
            }
        }
        Ok(out)
    }

    /// The messages without pictures for `m`, which cannot see: pictures that matter are described by another model.
    pub(super) async fn seeing_messages(&mut self, m: &BotModel) -> Result<Seeing> {
        let mut messages = self.messages.clone();
        let mut places = Vec::new();
        for (i, msg) in messages.iter().enumerate() {
            for (j, p) in msg.content.iter().enumerate() {
                if wanted(p) {
                    places.push((i, j));
                }
            }
        }
        places.reverse();
        places.truncate(MOST);
        let wanted = !places.is_empty();
        let mut got = wanted;
        let task = self.task_now();
        for (i, j) in places {
            let Part::Image {
                name, mime, data, ..
            } = messages[i].content[j].clone()
            else {
                continue;
            };
            match self.describe(m, &task, &name, &mime, &data).await? {
                Some(text) => messages[i].content[j] = Part::Text(words::described(&name, &text)),
                None => got = false,
            }
        }
        Ok(Seeing {
            messages: without_images(&messages),
            wanted,
            got,
        })
    }

    /// The description of one picture, from the cache or from the first model that can see and answers.
    async fn describe(
        &mut self,
        m: &BotModel,
        task: &str,
        name: &str,
        mime: &str,
        data: &[u8],
    ) -> Result<Option<String>> {
        let key = (self.thread.id, hash_of(data));
        if let Some(t) = crate::agent::lock(&self.agent.inner.described).get(&key) {
            return Ok(Some(t.clone()));
        }
        for c in self.describers(m).await? {
            let Some(text) = self.ask_to_describe(&c, task, name, mime, data).await? else {
                continue;
            };
            crate::agent::lock(&self.agent.inner.described).insert(key, text.clone());
            return Ok(Some(text));
        }
        Ok(None)
    }

    /// Ask one model for the description; logs the call like any other. A model that refuses pictures is remembered.
    async fn ask_to_describe(
        &mut self,
        c: &BotModel,
        task: &str,
        name: &str,
        mime: &str,
        data: &[u8],
    ) -> Result<Option<String>> {
        let began = Instant::now();
        let req = Request {
            model: c.model.clone(),
            messages: vec![Message {
                role: Role::User,
                content: vec![
                    Part::Text(words::describe_ask(task)),
                    Part::Image {
                        name: name.to_owned(),
                        mime: mime.to_owned(),
                        data: data.to_vec(),
                    },
                ],
            }],
            tools: Vec::new(),
            thinking: Thinking::Fast,
            max_tokens: None,
            session: None,
            host: None,
            cwd: None,
            command: None,
        };
        let (text, usage, mut failed) = self.read_answer(c.provider_id, req).await;
        if text.trim().is_empty() && failed.is_none() {
            failed = Some(ProviderError::new(ErrorKind::Other));
        }
        let said = failed.as_ref().map(|e| anybot_provider::scrub(&e.message));
        let kind = failed.as_ref().map(|e| e.kind.name());
        let body = json!({
            "provider_id": c.provider_id,
            "model": c.model,
            "input": usage.input,
            "output": usage.output,
            "cache_read": usage.cache_read,
            "cache_write": usage.cache_write,
            "est_input": 0,
            "duration_ms": ms(began),
            "error_kind": kind,
            "error_message": said,
            "purpose": "describe_image",
        });
        self.emit_step("model.call", body).await?;
        self.total.input += usage.input;
        self.total.output += usage.output;
        self.total.cache_read += usage.cache_read;
        self.total.cache_write += usage.cache_write;
        if let Some(e) = &failed
            && rejects_images(e)
        {
            self.agent
                .db()
                .mark_no_vision(c.provider_id, &c.model)
                .await?;
        }
        Ok(failed.is_none().then(|| text.trim().to_owned()))
    }

    /// Read a model's whole answer: its words, its counts, and how it failed.
    async fn read_answer(
        &self,
        provider_id: i64,
        req: Request,
    ) -> (String, Usage, Option<ProviderError>) {
        let gateway = self.agent.inner.gateway.clone();
        let mut usage = Usage::default();
        let mut text = String::new();
        let mut failed: Option<ProviderError> = None;
        let mut stop = self.stop.clone();
        let started = tokio::select! {
            biased;
            _ = stop.wait_for(|v| *v) => Err(ProviderError::new(ErrorKind::Other)),
            r = gateway.chat(provider_id, req) => r,
        };
        match started {
            Err(e) => failed = Some(e),
            Ok(mut rx) => loop {
                let ev = tokio::select! {
                    biased;
                    _ = stop.wait_for(|v| *v) => {
                        failed = Some(ProviderError::new(ErrorKind::Other));
                        break;
                    }
                    ev = rx.recv() => ev,
                };
                match ev {
                    Some(Event::TextDelta { text: t }) => text.push_str(&t),
                    Some(Event::Usage {
                        input,
                        output,
                        cache_read,
                        cache_write,
                    }) => {
                        usage = Usage {
                            input,
                            output,
                            cache_read,
                            cache_write,
                        };
                    }
                    Some(Event::Error { kind, message }) => {
                        failed = Some(ProviderError { kind, message });
                        break;
                    }
                    Some(Event::Done { .. }) | None => break,
                    Some(_) => {}
                }
            },
        }
        (text, usage, failed)
    }
}
