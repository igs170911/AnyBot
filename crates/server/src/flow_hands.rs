//! The workflow engine's [`Hands`]: a Bot card is an ordinary turn of that
//! Bot in a new conversation (FR-wf-5), a model card one question through the
//! same gateway (FR-wf-6), and an output goes into a chat or the files page.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use anybot_agent::{Agent, GatewayAsk, SendMode, TurnEnd};
use anybot_browser::{Unread, WebFetch};
use anybot_core::{Lang, render};
use anybot_flows::{Answer, BotAsk, BoxFuture, Fail, Hands, OutputAsk};
use anybot_store::{Attachment, Db, FileFilter, NewEvent, NewFile, ViewCtx, image_mime};
use serde_json::{Value, json};

use crate::auth::password::random_hex;

/// Most characters of a conversation's title.
const TITLE_CHARS: usize = 40;

fn coded(code: &str, params: &Value) -> Fail {
    Fail(format!(
        "@i18n:{}",
        json!({ "code": code, "params": params })
    ))
}

/// Today in the time zone in use (FR-set-14), as `M/D` (FR-sch-5).
async fn today(db: &Db) -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0));
    anybot_tools::zone(db).await.format(ms, "%-m/%-d")
}

/// The engine's way to Bots and models, on top of the agent.
pub(crate) struct AgentHands {
    pub db: Db,
    pub agent: Agent,
    pub ask: Arc<GatewayAsk>,
    /// Reads the pages workflows watch.
    pub pages: WebFetch,
}

/// Why a watched page could not be read, for the person.
pub(crate) fn unread(why: &Unread) -> (&'static str, Value) {
    match why {
        Unread::Status(n) => ("flow_page_status", json!({ "status": n.to_string() })),
        Unread::Moved(to) => ("flow_page_moved", json!({ "url": to })),
        Unread::Empty => ("flow_page_empty", json!({})),
        Unread::Unreachable => ("flow_page_unreachable", json!({})),
    }
}

impl AgentHands {
    async fn lang(&self) -> Lang {
        let ctx = ViewCtx {
            bot: None,
            device: None,
        };
        match self.db.get_setting("appearance.language", ctx).await {
            Ok((v, _)) => Lang::parse(v.as_str().unwrap_or("")),
            Err(_) => Lang::ZhTw,
        }
    }

    /// The files handed on, as attachments of the Bot's message.
    async fn attach(&self, ids: &[String]) -> Result<Vec<Value>, Fail> {
        let mut out = Vec::new();
        for id in ids {
            let fail = |e: &dyn std::fmt::Display| Fail(e.to_string());
            let Some(f) = self.db.get_file(id).await.map_err(|e| fail(&e))? else {
                continue;
            };
            let data = tokio::fs::read(self.db.file_path(&f))
                .await
                .map_err(|e| fail(&e))?;
            let mime = image_mime(&data);
            let a = Attachment {
                id: random_hex(16),
                name: f.name.clone(),
                bytes: data.len() as u64,
                mime: mime.unwrap_or("application/octet-stream").to_owned(),
                image: mime.is_some(),
            };
            self.db
                .add_attachment(a.clone(), data)
                .await
                .map_err(|e| fail(&e))?;
            out.push(json!({ "id": a.id, "name": a.name, "bytes": a.bytes,
                             "image": a.image, "mime": a.mime }));
        }
        Ok(out)
    }

    async fn start(&self, ask: BotAsk) -> Result<i64, Fail> {
        let alive = self.db.get_bot(ask.bot).await.ok().flatten();
        if !alive.is_some_and(|b| b.kind == "bot" && b.deleted_ms.is_none()) {
            return Err(coded("flow_bot_gone", &json!({})));
        }
        let files = self.attach(&ask.files).await?;
        let fail = |e: anybot_agent::Error| Fail(e.to_string());
        let thread = self.agent.create_thread(ask.bot).await.map_err(fail)?;
        let k = ask.step.to_string();
        let date = today(&self.db).await;
        let key = match (ask.scheduled, ask.step) {
            _ if ask.repair => "flow.repair_title",
            (false, _) => "flow.thread_title",
            (true, 0 | 1) => "flow.schedule_title",
            (true, _) => "flow.schedule_step_title",
        };
        let title: String = render(
            self.lang().await,
            key,
            &[("name", &ask.flow), ("k", &k), ("date", &date)],
        )
        .chars()
        .take(TITLE_CHARS)
        .collect();
        self.agent
            .rename_thread(thread.id, &title)
            .await
            .map_err(fail)?;
        self.agent
            .send_with(thread.id, ask.key, ask.text, SendMode::Queue, files)
            .await
            .map_err(fail)?;
        Ok(thread.id)
    }

    async fn answer(&self, thread_id: i64) -> Result<Answer, Fail> {
        let end = self
            .agent
            .turn_end(thread_id)
            .await
            .map_err(|e| Fail(e.to_string()))?;
        let text = match end {
            TurnEnd::Done(t) if !t.trim().is_empty() => t,
            TurnEnd::Done(_) => return Err(coded("flow_bot_no_answer", &json!({}))),
            TurnEnd::Unverified(_) => return Err(coded("flow_bot_unverified", &json!({}))),
            TurnEnd::Stopped => return Err(coded("flow_bot_stopped", &json!({}))),
            TurnEnd::Failed(why) => return Err(coded("flow_bot_failed", &json!({ "why": why }))),
        };
        let filter = FileFilter {
            thread_id: Some(thread_id),
            dir: Some("out".into()),
            ..FileFilter::default()
        };
        let files = self
            .db
            .list_files(filter, 50)
            .await
            .map_err(|e| Fail(e.to_string()))?;
        Ok(Answer {
            text,
            files: files.into_iter().rev().map(|f| f.id).collect(),
        })
    }

    async fn put(&self, out: OutputAsk) -> Result<(), Fail> {
        let fail = |e: anybot_store::Error| Fail(e.to_string());
        if let Some(bot) = out.bot {
            // a conversation of its own each time, titled after the workflow (#128, user 12-05)
            let alive = self.db.get_bot(bot).await.map_err(fail)?;
            if !alive.is_some_and(|b| b.kind == "bot" && b.deleted_ms.is_none()) {
                return Err(coded("flow_bot_gone", &json!({})));
            }
            let thread = self
                .agent
                .create_thread(bot)
                .await
                .map_err(|e| Fail(e.to_string()))?;
            let title: String = render(
                self.lang().await,
                "flow.output_title",
                &[("name", &out.flow)],
            )
            .chars()
            .take(TITLE_CHARS)
            .collect();
            self.agent
                .rename_thread(thread.id, &title)
                .await
                .map_err(|e| Fail(e.to_string()))?;
            let mut e = NewEvent::new(
                "chat.notice",
                "flow",
                json!({ "text": out.result }).to_string(),
            );
            e.bot_id = Some(bot);
            e.thread_id = Some(thread.id);
            self.db.append(e).await.map_err(fail)?;
            self.db.touch_thread(thread.id).await.map_err(fail)?;
        }
        if let Some(owner) = out.save_as {
            let dir = self.db.files_folder();
            tokio::fs::create_dir_all(&dir)
                .await
                .map_err(|e| Fail(e.to_string()))?;
            let src = dir.join(format!(".flow-{}.md", random_hex(8)));
            tokio::fs::write(&src, out.result.as_bytes())
                .await
                .map_err(|e| Fail(e.to_string()))?;
            let name: String = out.flow.chars().take(60).collect();
            let f = NewFile {
                name: format!("{name}.md"),
                bot_id: owner,
                thread_id: None,
                machine: "host".into(),
            };
            self.db.import_file(src, f, true).await.map_err(fail)?;
        }
        if out.notify {
            // the push watcher tells the devices (FR-wf-9, #133)
            let body = json!({ "flow_id": out.flow_id, "text": out.text });
            let e = NewEvent::new("flow.notice", "flow", body.to_string());
            self.db.append(e).await.map_err(fail)?;
        }
        Ok(())
    }
}

impl Hands for AgentHands {
    fn start_bot(&self, ask: BotAsk) -> BoxFuture<'_, Result<i64, Fail>> {
        Box::pin(self.start(ask))
    }

    fn bot_answer(&self, thread_id: i64) -> BoxFuture<'_, Result<Answer, Fail>> {
        Box::pin(self.answer(thread_id))
    }

    fn stop_bot(&self, thread_id: i64) {
        self.agent.stop(thread_id);
    }

    fn ask_model(
        &self,
        provider_id: i64,
        model: String,
        system: String,
        prompt: String,
    ) -> BoxFuture<'_, Result<String, Fail>> {
        Box::pin(async move {
            self.ask
                .ask_model(provider_id, &model, &system, &prompt)
                .await
                .map_err(|why| coded("flow_model_failed", &json!({ "why": why })))
        })
    }

    fn read_page(&self, url: String) -> BoxFuture<'_, Result<String, Fail>> {
        Box::pin(async move {
            self.pages.look(&url).await.map_err(|why| {
                let (code, params) = unread(&why);
                coded(code, &params)
            })
        })
    }

    fn output(&self, out: OutputAsk) -> BoxFuture<'_, Result<(), Fail>> {
        Box::pin(self.put(out))
    }
}
