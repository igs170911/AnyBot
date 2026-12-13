//! Reading the model's answer and writing it into notes through the same steps as the Bot's own tools (FR-mem-26, 27).

use anybot_store::Origin;
use serde_json::{Value, json};

use super::Curation;
use crate::notes::{Edit, NoteWrite, edit_chunk, save};
use crate::tools::mine;
use crate::tools::remember::{SAME, similarity};
use crate::words;

/// Most changes taken from one answer.
const MAX_OPS: usize = 8;
/// Longest text shown in a margin note, in characters.
const SHOWN_CHARS: usize = 80;

/// What the model asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    /// A new fact: a note (made if there is none) and its text.
    Add {
        /// Title of the note.
        title: String,
        /// The text.
        content: String,
        /// Kind of a new note.
        kind: Option<String>,
    },
    /// Write a chunk again.
    Update {
        /// The chunk.
        chunk: i64,
        /// The new text.
        text: String,
    },
    /// A chunk is no longer true.
    Stale {
        /// The chunk.
        chunk: i64,
    },
    /// Something the person wants always or never: a candidate rule, not a note (09-2 FR-rule-16).
    Rule(super::rule::RuleOp),
}

/// One change that was made, as the margin note tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The note.
    pub note_id: i64,
    /// Its title.
    pub title: String,
    /// `add` (a new note), `append`, `update` or `stale`.
    pub action: &'static str,
    /// The version this change wrote.
    pub version: Option<i64>,
    /// The version before it, to go back to (`None` for a new note).
    pub before: Option<i64>,
    /// What was written, shortened.
    pub text: String,
}

impl Item {
    /// The item as the event body has it.
    pub fn to_json(&self) -> Value {
        json!({
            "note_id": self.note_id, "title": self.title, "action": self.action,
            "version": self.version, "before": self.before, "text": self.text,
        })
    }
}

fn str_of(v: &Value, key: &str) -> Option<String> {
    let s = v.get(key)?.as_str()?.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

/// The changes in a model's answer, distinguishing invalid JSON (`None`) from a valid
/// empty array (`Some(vec![])`) so callers do not advance checkpoints on malformed output.
pub fn parse_checked(answer: &str) -> Option<Vec<Op>> {
    let (a, b) = (answer.find('[')?, answer.rfind(']')?);
    if a > b {
        return None;
    }
    let Value::Array(list) = serde_json::from_str::<Value>(&answer[a..=b]).ok()? else {
        return None;
    };
    Some(
        list.iter()
            .filter_map(|v| match v.get("op")?.as_str()? {
                "add" => Some(Op::Add {
                    title: str_of(v, "title")?,
                    content: str_of(v, "content")?,
                    kind: str_of(v, "kind"),
                }),
                "update" => Some(Op::Update {
                    chunk: v.get("chunk")?.as_i64()?,
                    text: str_of(v, "text")?,
                }),
                "stale" => Some(Op::Stale {
                    chunk: v.get("chunk")?.as_i64()?,
                }),
                "rule" => super::rule::RuleOp::parse(v).map(Op::Rule),
                _ => None,
            })
            .take(MAX_OPS)
            .collect(),
    )
}

/// The changes in a model's answer: the JSON array in it, if there is one; anything not understood is left out.
pub fn parse(answer: &str) -> Vec<Op> {
    parse_checked(answer).unwrap_or_default()
}

fn shown(text: &str) -> String {
    text.chars().take(SHOWN_CHARS).collect()
}

impl Curation {
    async fn latest_version(&self, note: i64) -> Option<i64> {
        let v = self.inner.db.memory_versions(note).await.ok()?;
        v.first().map(|v| v.id)
    }

    /// Write every change that is allowed; the ones that were made.
    pub(crate) async fn apply(
        &self,
        bot: i64,
        thread: i64,
        user_seq: Option<i64>,
        ops: &[Op],
    ) -> Vec<Item> {
        let from = user_seq.map(|seq| Origin {
            seq,
            thread_id: Some(thread),
            bot_id: Some(bot),
        });
        let mut done = Vec::new();
        for op in ops {
            let made = match op {
                Op::Rule(r) => self.rule(bot, r).await,
                _ => self.one(bot, from, op).await,
            };
            if let Some(item) = made {
                done.push(item);
            }
        }
        done
    }

    async fn one(&self, bot: i64, from: Option<Origin>, op: &Op) -> Option<Item> {
        let db = &self.inner.db;
        let text = match op {
            Op::Add { title, content, .. } => format!("{title}\n{content}"),
            Op::Update { text, .. } => text.clone(),
            Op::Stale { .. } | Op::Rule(_) => String::new(),
        };
        // a secret is never written (FR-mem-25, NFR-mem-10)
        if self.inner.mem.has_secret(db, &text).await {
            return None;
        }
        match op {
            Op::Rule(_) => None,
            Op::Add {
                title,
                content,
                kind,
            } => self.add(bot, from, title, content, kind.clone()).await,
            Op::Update { chunk, text } => {
                let c = self.mine_chunk(bot, *chunk).await?;
                let note = db.memory_note(c.note_id).await.ok()??;
                let before = self.latest_version(note.id).await;
                let n = edit_chunk(
                    db,
                    c.id,
                    Edit::Replace(text.clone()),
                    words::CURATE_AUTHOR,
                    from,
                )
                .await
                .ok()?;
                Some(
                    self.item(&n.id, &n.title, "update", before, shown(text))
                        .await,
                )
            }
            Op::Stale { chunk } => {
                let c = self.mine_chunk(bot, *chunk).await?;
                let note = db.memory_note(c.note_id).await.ok()??;
                let before = self.latest_version(note.id).await;
                let n = edit_chunk(db, c.id, Edit::Stale, words::CURATE_AUTHOR, from)
                    .await
                    .ok()?;
                Some(
                    self.item(&n.id, &n.title, "stale", before, shown(&c.body))
                        .await,
                )
            }
        }
    }

    /// A live chunk of a note this Bot may change.
    async fn mine_chunk(&self, bot: i64, id: i64) -> Option<anybot_store::MemChunk> {
        let db = &self.inner.db;
        let c = db.memory_chunk(id).await.ok()??;
        let note = db.memory_note(c.note_id).await.ok()??;
        (mine(&note, bot) && !c.stale).then_some(c)
    }

    async fn item(
        &self,
        note: &i64,
        title: &str,
        action: &'static str,
        before: Option<i64>,
        text: String,
    ) -> Item {
        Item {
            note_id: *note,
            title: title.to_owned(),
            action,
            version: self.latest_version(*note).await,
            before,
            text,
        }
    }

    async fn add(
        &self,
        bot: i64,
        from: Option<Origin>,
        title: &str,
        content: &str,
        kind: Option<String>,
    ) -> Option<Item> {
        let db = &self.inner.db;
        let existing = db.memory_find(title, Some(bot)).await.ok()?;
        let write = match existing.filter(|n| mine(n, bot)) {
            Some(note) => {
                let chunks = db.memory_chunks(note.id).await.ok()?;
                // already there: nothing to add
                if chunks
                    .iter()
                    .any(|c| !c.stale && similarity(&c.body, content) >= SAME)
                {
                    return None;
                }
                let before = self.latest_version(note.id).await;
                let body = format!("{}\n\n{content}", note.body.trim_end());
                let w = NoteWrite {
                    note_id: Some(note.id),
                    body,
                    author: words::CURATE_AUTHOR.into(),
                    from,
                    ..NoteWrite::default()
                };
                (w, before, "append")
            }
            None => {
                let w = NoteWrite {
                    title: Some(title.to_owned()),
                    kind: kind.filter(|k| crate::notes::KINDS.contains(&k.as_str())),
                    owner_bot: Some(bot),
                    body: content.to_owned(),
                    made_by: "bot".into(),
                    author: words::CURATE_AUTHOR.into(),
                    from,
                    ..NoteWrite::default()
                };
                (w, None, "add")
            }
        };
        let (w, before, action) = write;
        let n = save(db, w).await.ok()?;
        Some(
            self.item(&n.id, &n.title, action, before, shown(content))
                .await,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-mem-26
    #[test]
    fn the_answer_is_read_from_the_json_in_it_and_the_rest_is_left_out() {
        assert!(parse("沒有可記的").is_empty());
        assert!(parse("[]").is_empty());
        assert!(parse("[壞掉").is_empty());
        let ops = parse(
            r#"```json
[{"op":"add","title":"A","content":"x"},{"op":"add","title":"","content":"y"},
 {"op":"stale","chunk":3},{"op":"update","chunk":4},{"op":"zzz"},{"op":"update","chunk":5,"text":"z"}]
```"#,
        );
        assert_eq!(ops.len(), 3);
        let many = format!("[{}]", vec![r#"{"op":"stale","chunk":1}"#; 20].join(","));
        assert_eq!(parse(&many).len(), 8);
    }

    #[test]
    fn a_margin_note_item_is_json_the_page_can_read() {
        let i = Item {
            note_id: 3,
            title: "王".into(),
            action: "update",
            version: Some(9),
            before: None,
            text: "x".into(),
        };
        let v = i.to_json();
        assert_eq!(v["note_id"], 3);
        assert_eq!(v["before"], Value::Null);
        assert_eq!(v["action"], "update");
    }
}
