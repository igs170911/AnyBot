//! Deciding who gets a notification: the event watcher and the fan-out to devices.

use std::collections::HashMap;

use anybot_store::{Event, NewEvent, PushKind};
use serde_json::{Value, json};
use tokio::sync::broadcast::error::RecvError;

use super::{Outcome, flow::coded, vapid};
use crate::state::AppState;

/// What a notification says.
#[derive(Debug, Clone)]
pub(crate) struct Notice {
    pub kind: PushKind,
    /// The conversation it is about: devices looking at it are not told.
    pub thread_id: Option<i64>,
    /// A later notice with the same tag replaces this one on the device.
    pub tag: String,
    /// The page a tap opens.
    pub url: String,
    pub title: String,
    /// Empty means the standard "done" line, written in each device's language.
    pub body: String,
}

impl Notice {
    /// About a Bot's conversation: tagged by the Bot, opening the conversation.
    pub(crate) fn chat(
        kind: PushKind,
        bot_id: i64,
        thread_id: i64,
        title: String,
        body: String,
    ) -> Self {
        Self {
            kind,
            thread_id: Some(thread_id),
            tag: format!("bot-{bot_id}"),
            url: format!("#/chat/{bot_id}/{thread_id}"),
            title,
            body,
        }
    }

    fn kind_name(&self) -> &'static str {
        match self.kind {
            PushKind::Done => "done",
            PushKind::Ask => "ask",
            PushKind::Approve => "approve",
        }
    }

    /// The `push.notice` event: the desktop shell's page turns it into a system notification.
    /// `body` stays as written (empty = the standard "done" line, or coded text): each page translates it.
    pub(crate) fn event(&self) -> NewEvent {
        let mut body = json!({
            "kind": self.kind_name(),
            "title": self.title,
            "body": self.body,
            "tag": self.tag,
            "url": self.url,
        });
        if let Some(t) = self.thread_id {
            body["thread_id"] = json!(t);
        }
        NewEvent::new("push.notice", "system", body.to_string())
    }

    pub(super) fn payload(&self, lang: anybot_core::Lang) -> Vec<u8> {
        let body = if self.body.is_empty() {
            anybot_core::text(lang, "push.done_body").to_owned()
        } else {
            // a workflow's notice is coded text, written in the device's language
            anybot_core::render_coded(lang, &self.body)
        };
        json!({
            "title": self.title,
            "body": body,
            "kind": self.kind_name(),
            "tag": self.tag,
            "url": self.url,
        })
        .to_string()
        .into_bytes()
    }
}

/// Send `notice` to every device that wants its kind, except those looking at the thread.
/// Returns how many the push services took.
pub(crate) async fn notify(state: &AppState, notice: &Notice) -> usize {
    // the desktop shell has no push subscription: it hears about the notice on the event stream
    let _ = state.db().append(notice.event()).await;
    let Ok(targets) = state.db().push_targets(notice.kind).await else {
        return 0;
    };
    let Ok(keys) = vapid(state.db(), state.vault()).await else {
        return 0;
    };
    let topic = notice.tag.clone();
    let mut sent = 0;
    for sub in targets {
        if let Some(t) = notice.thread_id
            && state.presence().watching(&sub.device_id, t)
        {
            continue;
        }
        let lang = crate::lang::of_device(state, &sub.device_id).await;
        let payload = notice.payload(lang);
        match state
            .pusher()
            .send(&keys, &sub, &payload, Some(&topic))
            .await
        {
            Outcome::Sent => sent += 1,
            Outcome::Gone => {
                let _ = state.db().delete_push_endpoint(&sub.endpoint).await;
            }
            Outcome::Failed => {}
        }
    }
    sent
}

/// The first line of an answer, without the Markdown marks in front of it.
pub(crate) fn first_line(text: &str) -> String {
    let line = text
        .lines()
        .map(|l| l.trim().trim_start_matches(['#', '>', '-', '*', '`', ' ']))
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let short: String = line.chars().take(100).collect();
    short.trim_end_matches(['*', '`']).to_owned()
}

/// Watch the event log from now on and notify when a Bot finishes an answer.
pub(crate) async fn run(state: AppState) {
    let mut wake = state.db().subscribe();
    let Ok(mut last) = state.db().tail_seq().await else {
        return;
    };
    let stop = state.shutting_down();
    tokio::pin!(stop);
    // The text of each turn's answer, until its turn ends.
    let mut texts: HashMap<(i64, i64), String> = HashMap::new();
    loop {
        tokio::select! {
            () = &mut stop => return,
            got = wake.recv() => match got {
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return,
            },
        }
        while let Ok(page) = state.db().read_since(last, 200).await {
            if page.is_empty() {
                break;
            }
            for e in page {
                last = e.seq;
                handle(&state, &e, &mut texts).await;
            }
        }
    }
}

async fn handle(state: &AppState, e: &Event, texts: &mut HashMap<(i64, i64), String>) {
    if e.data.kind.starts_with("flow.") {
        return super::flow::handle(state, e).await;
    }
    let (Some(bot_id), Some(thread_id)) = (e.data.bot_id, e.data.thread_id) else {
        return;
    };
    let body: Value = serde_json::from_str(&e.data.body).unwrap_or(Value::Null);
    // a turn failed and nothing more is tried by itself (INV-follow-2); a workflow says so for its cards
    if e.data.kind == "follow.gave_up" {
        if !state.db().thread_in_flow(thread_id).await.unwrap_or(false) {
            let why = body["message"].as_str().unwrap_or("");
            let text = coded("push_gave_up", &json!({ "why": why }));
            waiting(state, PushKind::Ask, bot_id, thread_id, text).await;
        }
        return;
    }
    let Some(turn) = e.data.turn_id else {
        return;
    };
    match e.data.kind.as_str() {
        "text.done" => {
            if let Some(t) = body["text"].as_str() {
                texts.insert((thread_id, turn), t.to_owned());
            }
        }
        "turn.ended" => {
            let text = texts.remove(&(thread_id, turn)).unwrap_or_default();
            // a workflow's card says so once for the whole run (#133, FR-sch-17)
            if body["reason"] != "done"
                || state.db().thread_in_flow(thread_id).await.unwrap_or(false)
            {
                return;
            }
            let name = match state.db().get_bot(bot_id).await {
                Ok(Some(b)) => b.name,
                _ => "AnyBot".to_owned(),
            };
            let notice = Notice::chat(PushKind::Done, bot_id, thread_id, name, first_line(&text));
            notify(state, &notice).await;
        }
        // an approval card appeared: the user is needed (#248, FR-gate-12)
        "gate.asked" => {
            let shown = clip(&body["shown"]);
            waiting(state, PushKind::Approve, bot_id, thread_id, shown).await;
        }
        // the Bot asks a question (FR-chat-16)
        "loop.paused" if body["kind"] == "ask" => {
            let question = clip(&body["question"]);
            waiting(state, PushKind::Ask, bot_id, thread_id, question).await;
        }
        "loop.paused" if body["kind"] == "limit" => {
            let n = body["steps"].to_string();
            let text = coded("push_limit", &json!({ "n": n }));
            waiting(state, PushKind::Ask, bot_id, thread_id, text).await;
        }
        // it is stuck and its own way out did not help
        "loop.paused" => {
            // cut coded text could not be read any more
            let why = match body["summary"].as_str() {
                Some(s) if anybot_core::decode(s).is_some() => s.to_owned(),
                _ => clip(&body["summary"]),
            };
            let text = coded("push_stuck", &json!({ "why": why }));
            waiting(state, PushKind::Ask, bot_id, thread_id, text).await;
        }
        _ => {}
    }
}

/// The start of a card's words (the command or the question).
fn clip(text: &Value) -> String {
    text.as_str().unwrap_or("").chars().take(100).collect()
}

/// The Bot waits for the user: tell the devices that want `kind`, with `body`.
async fn waiting(state: &AppState, kind: PushKind, bot_id: i64, thread_id: i64, body: String) {
    let name = match state.db().get_bot(bot_id).await {
        Ok(Some(b)) => b.name,
        _ => "AnyBot".to_owned(),
    };
    notify(state, &Notice::chat(kind, bot_id, thread_id, name, body)).await;
}

#[cfg(test)]
#[path = "notify_tests.rs"]
mod tests;
