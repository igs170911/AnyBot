//! Deciding who gets a notification: the event watcher and the fan-out to devices.

use std::collections::HashMap;

use anybot_store::{Event, PushKind};
use serde_json::{Value, json};
use tokio::sync::broadcast::error::RecvError;

use super::{Outcome, vapid};
use crate::state::AppState;

/// What a notification says.
#[derive(Debug, Clone)]
pub(crate) struct Notice {
    pub kind: PushKind,
    pub bot_id: i64,
    pub thread_id: i64,
    pub title: String,
    /// Empty means the standard "done" line, written in each device's language.
    pub body: String,
}

impl Notice {
    fn payload(&self, lang: anybot_core::Lang) -> Vec<u8> {
        let body = if self.body.is_empty() {
            anybot_core::text(lang, "push.done_body")
        } else {
            &self.body
        };
        json!({
            "title": self.title,
            "body": body,
            "kind": match self.kind {
                PushKind::Done => "done",
                PushKind::Ask => "ask",
                PushKind::Approve => "approve",
            },
            "tag": format!("bot-{}", self.bot_id),
            "url": format!("#/chat/{}/{}", self.bot_id, self.thread_id),
        })
        .to_string()
        .into_bytes()
    }
}

/// Send `notice` to every device that wants its kind, except those looking at the thread.
/// Returns how many the push services took.
pub(crate) async fn notify(state: &AppState, notice: &Notice) -> usize {
    let Ok(targets) = state.db().push_targets(notice.kind).await else {
        return 0;
    };
    let Ok(keys) = vapid(state.db(), state.vault()).await else {
        return 0;
    };
    let topic = format!("bot-{}", notice.bot_id);
    let mut sent = 0;
    for sub in targets {
        if state.presence().watching(&sub.device_id, notice.thread_id) {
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
    let (Some(bot_id), Some(thread_id), Some(turn)) =
        (e.data.bot_id, e.data.thread_id, e.data.turn_id)
    else {
        return;
    };
    let body: Value = serde_json::from_str(&e.data.body).unwrap_or(Value::Null);
    match e.data.kind.as_str() {
        "text.done" => {
            if let Some(t) = body["text"].as_str() {
                texts.insert((thread_id, turn), t.to_owned());
            }
        }
        "turn.ended" => {
            let text = texts.remove(&(thread_id, turn)).unwrap_or_default();
            if body["reason"] != "done" {
                return;
            }
            let name = match state.db().get_bot(bot_id).await {
                Ok(Some(b)) => b.name,
                _ => "AnyBot".to_owned(),
            };
            let line = first_line(&text);
            let body = line;
            let notice = Notice {
                kind: PushKind::Done,
                bot_id,
                thread_id,
                title: name,
                body,
            };
            notify(state, &notice).await;
        }
        // an approval card appeared: the user is needed (#248, FR-gate-12)
        "gate.asked" => {
            let shown = body["shown"].as_str().unwrap_or("");
            waiting(state, PushKind::Approve, bot_id, thread_id, shown).await;
        }
        // the Bot asks a question (FR-chat-16)
        "loop.paused" if body["kind"] == "ask" => {
            let question = body["question"].as_str().unwrap_or("");
            waiting(state, PushKind::Ask, bot_id, thread_id, question).await;
        }
        _ => {}
    }
}

/// A card waits for the user: tell the devices that want `kind`, with the
/// start of `text` (the command or the question).
async fn waiting(state: &AppState, kind: PushKind, bot_id: i64, thread_id: i64, text: &str) {
    let name = match state.db().get_bot(bot_id).await {
        Ok(Some(b)) => b.name,
        _ => "AnyBot".to_owned(),
    };
    let notice = Notice {
        kind,
        bot_id,
        thread_id,
        title: name,
        body: text.chars().take(100).collect(),
    };
    notify(state, &notice).await;
}

#[cfg(test)]
#[path = "notify_tests.rs"]
mod tests;
