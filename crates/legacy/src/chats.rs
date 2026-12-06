//! A Bot's whole conversation history from the three places the old version kept it: the chat file, the threads file and the archive.

use std::path::Path;

use serde_json::Value;

use crate::model::{OldMessage, OldThread, Role};
use crate::state::{Bot, ChatFile, Message, Thread};

/// How long one tool line may be.
const TOOL_LINE: usize = 80;

fn read_json<T: serde::de::DeserializeOwned + Default>(p: &Path) -> T {
    std::fs::read(p)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Every message in an archive folder, in order (`<start>-<count>.json` files).
fn archive(dir: &Path) -> Vec<Message> {
    let mut parts: Vec<(usize, std::path::PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_owned();
            let (start, _) = name.strip_suffix(".json")?.split_once('-')?;
            Some((start.parse().ok()?, e.path()))
        })
        .collect();
    parts.sort();
    parts
        .into_iter()
        .flat_map(|(_, p)| read_json::<Vec<Message>>(&p))
        .collect()
}

/// The conversations of `bot`: the open one, then the earlier ones.
pub fn threads_of(folder: &Path, bot: &Bot) -> Vec<OldThread> {
    let chats = folder.join("chats");
    let file: ChatFile = read_json(&chats.join(format!("bot-{}.json", bot.id)));
    let inline = !bot.messages.is_empty() || !bot.threads.is_empty();
    let (mut current, mut earlier): (Vec<Message>, Vec<Thread>) = if inline {
        (Vec::new(), Vec::new())
    } else {
        (file.messages, file.threads)
    };
    if !inline && file.archived.unwrap_or(0) > 0 {
        let mut head = archive(&chats.join("archive").join(format!("bot-{}", bot.id)));
        head.append(&mut current);
        current = head;
    }
    let stored: Vec<Thread> =
        read_json(&chats.join("threads").join(format!("bot-{}.json", bot.id)));
    for t in stored {
        if !earlier.iter().any(|x| same(x, &t)) {
            earlier.push(t);
        }
    }
    let mut out = Vec::new();
    let mut push = |key: String, title: String, msgs: &[Message]| {
        let messages = convert(msgs);
        if !messages.is_empty() {
            out.push(OldThread {
                key,
                title,
                messages,
            });
        }
    };
    let (open_msgs, threads) = if inline {
        (&bot.messages, &bot.threads)
    } else {
        (&current, &earlier)
    };
    push(
        format!("bot:{}:open", bot.id),
        bot.chat_title.clone(),
        open_msgs,
    );
    for t in threads {
        let mut msgs = if t.2.archived > 0 && !t.2.folder.is_empty() {
            archive(&chats.join("archive").join(&t.2.folder))
        } else {
            Vec::new()
        };
        msgs.extend(t.1.iter().cloned());
        let first = msgs.first().map_or(0, |m| m.at);
        push(
            format!("bot:{}:thread:{first}:{}", bot.id, t.0),
            t.0.clone(),
            &msgs,
        );
    }
    out
}

/// The old version took two threads with the same title, length and first time as one.
fn same(a: &Thread, b: &Thread) -> bool {
    a.0 == b.0
        && a.1.len() + a.2.archived == b.1.len() + b.2.archived
        && a.1.first().map(|m| m.at) == b.1.first().map(|m| m.at)
}

/// The messages worth keeping: the person's words and the Bot's replies.
/// Tool results, summaries, notes and 「interrupted」 cards are left out; a
/// message without a time takes the one before it (FR-mig-10).
pub fn convert(msgs: &[Message]) -> Vec<OldMessage> {
    let mut out: Vec<OldMessage> = Vec::new();
    let mut last_at = msgs.iter().map(|m| m.at).find(|a| *a > 0).unwrap_or(0);
    for m in msgs {
        if m.at > 0 {
            last_at = m.at;
        }
        if m.summary || m.note || m.interrupted {
            continue;
        }
        let role = match m.role.as_str() {
            "User" => Role::User,
            "Assistant" => Role::Bot,
            _ => continue,
        };
        let tools: Vec<String> = m
            .tool_calls
            .iter()
            .map(|c| tool_line(&c.name, &c.args))
            .collect();
        if m.text.trim().is_empty() && tools.is_empty() {
            continue;
        }
        out.push(OldMessage {
            role,
            text: m.text.clone(),
            at_ms: last_at,
            tools,
        });
    }
    out
}

/// `browser: open https://…`: the tool, its action, the first other text argument.
pub fn tool_line(name: &str, args: &str) -> String {
    let v: Value = serde_json::from_str(args).unwrap_or(Value::Null);
    let mut words: Vec<String> = Vec::new();
    if let Some(a) = v.get("action").and_then(Value::as_str) {
        words.push(a.to_owned());
    }
    if let Some(o) = v.as_object()
        && let Some(s) = o
            .iter()
            .filter(|(k, _)| k.as_str() != "action")
            .find_map(|(_, x)| x.as_str())
    {
        words.push(s.to_owned());
    }
    let what: String = words
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let line = if what.is_empty() {
        name.to_owned()
    } else {
        format!("{name}: {what}")
    };
    if line.chars().count() > TOOL_LINE {
        format!("{}…", line.chars().take(TOOL_LINE - 1).collect::<String>())
    } else {
        line
    }
}

#[cfg(test)]
mod tests;
