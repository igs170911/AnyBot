//! What a model is told about the files that came with a message.

use std::collections::HashMap;

use anybot_provider::{ErrorKind, Message, Part, ProviderError};
use anybot_store::Event;
use serde_json::Value;

use crate::agent::Agent;
use crate::error::Result;
use crate::projection::attachments_of;

/// Most characters of one text file given to a model.
pub const MAX_TEXT_CHARS: usize = 20_000;

/// Bytes of the files a conversation mentions, by id.
pub(crate) type Files = HashMap<String, Vec<u8>>;

impl Agent {
    /// Read the files named by the `chat.user` events of `events`, and the newest pictures tools took.
    pub(crate) async fn load_files(&self, events: &[Event]) -> Result<Files> {
        let mut files = Files::new();
        for e in events.iter().filter(|e| e.data.kind == "chat.user") {
            let body: Value = serde_json::from_str(&e.data.body).unwrap_or(Value::Null);
            for a in attachments_of(&body) {
                let Some(id) = a.get("id").and_then(Value::as_str) else {
                    continue;
                };
                if files.contains_key(id) {
                    continue;
                }
                if let Some(bytes) = self.db().read_attachment(id).await? {
                    files.insert(id.to_owned(), bytes);
                }
            }
        }
        super::shots::load(self.db(), events, &mut files).await?;
        Ok(files)
    }
}

fn human(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// The file as text, if it is a text file.
fn read_text(data: &[u8]) -> Option<&str> {
    if data.iter().take(8000).any(|b| *b == 0) {
        return None;
    }
    std::str::from_utf8(data).ok()
}

fn clip(text: &str) -> String {
    let n = text.chars().count();
    if n <= MAX_TEXT_CHARS {
        return text.to_owned();
    }
    let head: String = text.chars().take(MAX_TEXT_CHARS).collect();
    format!("{head}\n…（後面省略 {} 個字）", n - MAX_TEXT_CHARS)
}

/// What one attachment becomes in the message: pictures go as they are,
/// text is read (clipped), anything else is only announced.
pub(crate) fn parts_for(att: &Value, files: &Files) -> Vec<Part> {
    let name = att.get("name").and_then(Value::as_str).unwrap_or("檔案");
    let bytes = att.get("bytes").and_then(Value::as_u64).unwrap_or(0);
    let image = att.get("image").and_then(Value::as_bool) == Some(true);
    let data = att
        .get("id")
        .and_then(Value::as_str)
        .and_then(|id| files.get(id));
    let size = human(bytes);
    match (image, data) {
        (true, Some(d)) => {
            let mime = att
                .get("mime")
                .and_then(Value::as_str)
                .unwrap_or("image/png");
            vec![
                Part::Text(format!("[附件圖片「{name}」，就是下面這張。]")),
                Part::Image {
                    name: name.to_owned(),
                    mime: mime.to_owned(),
                    data: d.clone(),
                },
            ]
        }
        (true, None) => vec![Part::Text(format!("[附件圖片「{name}」讀不出來。]"))],
        (false, data) => match data.and_then(|d| read_text(d)) {
            Some(t) => vec![Part::Text(format!(
                "[附件「{name}」（{size}）。]\n```\n{}\n```",
                clip(t)
            ))],
            None => vec![Part::Text(format!(
                "[附件「{name}」（{size}），這裡讀不出內容，有這個檔案，可以用工具處理。]"
            ))],
        },
    }
}

/// The messages with every picture replaced by a line saying the model
/// cannot see it (for a model that refused pictures).
pub(crate) fn without_images(messages: &[Message]) -> Vec<Message> {
    messages
        .iter()
        .map(|m| Message {
            role: m.role,
            content: m
                .content
                .iter()
                .map(|p| match p {
                    Part::Image { name, .. } => {
                        Part::Text(format!("[附件圖片「{name}」，這個模型看不到圖]"))
                    }
                    other => other.clone(),
                })
                .collect(),
        })
        .collect()
}

/// Whether a failed call looks like the model refusing the pictures in it:
/// "not supported", or a plain 400.
pub(crate) fn rejects_images(e: &ProviderError) -> bool {
    // the message is a coded string; `flat` shows its status as `status=400`
    e.kind == ErrorKind::Unsupported
        || (e.kind == ErrorKind::Other && anybot_core::flat(&e.message).contains("status=400"))
}

#[cfg(test)]
#[path = "attach_tests.rs"]
mod tests;
