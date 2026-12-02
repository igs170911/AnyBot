//! A round of a group chat: members answer one after another, by @name or in order.

#[cfg(test)]
mod tests;

use std::collections::VecDeque;

use anybot_store::{Bot, NewEvent, Thread};
use serde_json::{Value, json};

use crate::agent::{Active, Agent};
use crate::error::Result;
use crate::projection::{Item, project};
use crate::turn::{self, Outcome};

/// Most hand-offs one message can cause.
const MAX_HANDOFFS: usize = 8;

/// The line left in the chat when the hand-off limit stops a round.
const LIMIT_NOTICE: &str = "交棒太多次，先停在這裡";

/// One member about to answer.
pub(crate) struct Voice {
    /// The member.
    pub member: Bot,
    /// The group's name.
    pub group_name: String,
    /// Every member as `(id, name)`, in speaking order.
    pub names: Vec<(i64, String)>,
    /// Which answer of the round this is (from 1) and how many are planned now.
    pub nth: usize,
    pub total: usize,
}

impl Voice {
    /// The member's own instructions plus what the group chat adds.
    pub fn instructions(&self) -> String {
        let all: Vec<&str> = self.names.iter().map(|(_, n)| n.as_str()).collect();
        let note = format!(
            "你在群組聊天「{}」裡，成員有：{}。你是 {}。\n\
             對話裡標【使用者】的是真人使用者說的話，標【成員名字】的是其他成員的回答。\
             你要回答的是使用者；不要把其他成員當成提問的人，也不要替別人說話。\n\
             一般回答不要寫 @。只有真的要請另一位成員接手時，才在回答最後另起一行，用「@名字」開頭寫交給他做什麼。",
            self.group_name,
            all.join("、"),
            self.member.name
        );
        let own = self.member.instructions.trim();
        if own.is_empty() {
            note
        } else {
            format!("{own}\n\n{note}")
        }
    }
}

/// Ids of the members `@`-named in `text`, in order of appearance, once each.
pub(crate) fn mentions(text: &str, members: &[(i64, String)]) -> Vec<i64> {
    let mut found: Vec<(usize, i64)> = Vec::new();
    for (at, _) in text.match_indices('@') {
        let rest = &text[at + 1..];
        let best = members
            .iter()
            .filter(|(_, n)| !n.is_empty() && rest.to_lowercase().starts_with(&n.to_lowercase()))
            .max_by_key(|(_, n)| n.chars().count());
        if let Some((id, _)) = best
            && !found.iter().any(|(_, f)| f == id)
        {
            found.push((at, *id));
        }
    }
    found.into_iter().map(|(_, id)| id).collect()
}

fn last_user_text(history: &[anybot_store::Event]) -> String {
    history
        .iter()
        .rev()
        .find(|e| e.data.kind == "chat.user")
        .and_then(|e| serde_json::from_str::<Value>(&e.data.body).ok())
        .and_then(|v| v.get("text").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_default()
}

/// Run what the thread's next turn is: one answer for a Bot, a round of
/// answers for a group chat.
pub(crate) async fn run(agent: &Agent, thread: &Thread, active: &Active) -> Result<()> {
    let Some(chat) = agent.db().get_bot(thread.bot_id).await? else {
        return Ok(());
    };
    if chat.kind != "group" {
        turn::run(agent, thread, active, None).await?;
        return Ok(());
    }
    round(agent, thread, active, &chat).await
}

async fn round(agent: &Agent, thread: &Thread, active: &Active, chat: &Bot) -> Result<()> {
    let db = agent.db();
    let mut members = Vec::new();
    for id in db.group_members(chat.id).await? {
        members.extend(db.get_bot(id).await?.filter(|b| b.deleted_ms.is_none()));
    }
    let names: Vec<(i64, String)> = members.iter().map(|b| (b.id, b.name.clone())).collect();
    let redoing = *crate::agent::lock(&active.regen);
    if let Some(old) = redoing {
        return redo(agent, thread, active, chat, &members, old).await;
    }
    let history = agent.prompt_history(thread).await?;
    let named = mentions(&last_user_text(&history), &names);
    let mut queue: VecDeque<i64> = if named.is_empty() {
        names.iter().map(|(id, _)| *id).collect()
    } else {
        named.into()
    };
    let mut handoffs = 0;
    let mut nth = 0;
    while let Some(next) = queue.pop_front() {
        if *active.stop.borrow() {
            return Ok(());
        }
        let Some(member) = members.iter().find(|b| b.id == next) else {
            continue;
        };
        nth += 1;
        let voice = Voice {
            member: member.clone(),
            group_name: chat.name.clone(),
            names: names.clone(),
            nth,
            total: nth + queue.len(),
        };
        let out = turn::run(agent, thread, active, Some(&voice)).await?;
        if out.stopped {
            return Ok(());
        }
        if !hand_off(&out, next, &names, &mut queue, &mut handoffs) {
            notice(agent, thread).await?;
            return Ok(());
        }
        if !queue.is_empty() {
            let l = agent.lock_of(thread.id);
            let _g = l.lock().await;
            let first = Agent::take_first(active);
            agent.drain_queue(thread, &first).await?;
        }
    }
    Ok(())
}

/// Answer again as the member who gave turn `old` (the last answer of the
/// last round): the other members' answers stay and nobody is handed over to.
async fn redo(
    agent: &Agent,
    thread: &Thread,
    active: &Active,
    chat: &Bot,
    members: &[Bot],
    old: i64,
) -> Result<()> {
    let events = agent.db().thread_history(thread.id).await?;
    let place = project(&events).into_iter().find_map(|i| match i {
        Item::Bot {
            turn_id,
            speaker: Some(who),
            nth,
            total,
            ..
        } if turn_id == old => Some((who, nth, total)),
        _ => None,
    });
    let Some((who, nth, total)) = place else {
        return Ok(());
    };
    let Some(member) = members.iter().find(|b| b.id == who) else {
        return Ok(());
    };
    let voice = Voice {
        member: member.clone(),
        group_name: chat.name.clone(),
        names: members.iter().map(|b| (b.id, b.name.clone())).collect(),
        nth: nth.map_or(1, |n| n as usize),
        total: total.map_or(1, |n| n as usize),
    };
    turn::run(agent, thread, active, Some(&voice)).await?;
    Ok(())
}

/// The line that hands over: the answer's last non-empty line, only when it
/// starts with `@`. An `@` anywhere else (a greeting, a mention in passing)
/// is not a hand-off.
pub(crate) fn handoff_line(text: &str) -> &str {
    let last = text
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim_start();
    if last.starts_with('@') { last } else { "" }
}

/// Queue the members `out` hands over to. `false` if that goes over the limit.
fn hand_off(
    out: &Outcome,
    me: i64,
    names: &[(i64, String)],
    queue: &mut VecDeque<i64>,
    handoffs: &mut usize,
) -> bool {
    if !out.done {
        return true;
    }
    for id in mentions(handoff_line(&out.text), names) {
        if id == me || queue.contains(&id) {
            continue;
        }
        if *handoffs >= MAX_HANDOFFS {
            return false;
        }
        *handoffs += 1;
        queue.push_back(id);
    }
    true
}

async fn notice(agent: &Agent, thread: &Thread) -> Result<()> {
    let body = json!({ "text": LIMIT_NOTICE }).to_string();
    let mut e = NewEvent::new("chat.notice", "bot", body);
    e.bot_id = Some(thread.bot_id);
    e.thread_id = Some(thread.id);
    agent.db().append(e).await?;
    Ok(())
}
