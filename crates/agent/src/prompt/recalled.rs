//! The memory told with each user message (FR-mem-19): what was found for it when it was sent, less what the model still sees with an earlier one.

use std::collections::{HashMap, HashSet};

use anybot_store::Event;
use anybot_tools::{Piece, join_pieces};
use serde_json::Value;

use super::steps::Summary;

/// What one `memory.carried` event holds.
enum Found {
    Pieces(Vec<Piece>),
    /// From before the pieces were kept apart: told whole.
    Text(String),
}

/// What was found for each message, told in the order the messages are read.
///
/// What a message is told depends only on the messages before it that are still in the prompt,
/// so later events do not change it and the prompt can be cached; when a summary takes the
/// message that told a piece away, the next one that found it tells it.
pub(super) struct Recalled {
    found: HashMap<u64, Found>,
    told: HashSet<(String, String)>,
}

impl Recalled {
    pub fn new(events: &[Event]) -> Self {
        let found = events
            .iter()
            .filter(|e| e.data.kind == "memory.carried")
            .filter_map(|e| {
                let mut v: Value = serde_json::from_str(&e.data.body).ok()?;
                let seq = v.get("seq")?.as_u64()?;
                let found = match v.get_mut("pieces") {
                    Some(p) => Found::Pieces(serde_json::from_value(p.take()).ok()?),
                    None => Found::Text(v.get("text")?.as_str()?.to_owned()),
                };
                Some((seq, found))
            })
            .collect();
        Self {
            found,
            told: HashSet::new(),
        }
    }

    /// What the message at `seq` tells; the messages before it that are in the prompt were asked first.
    pub fn with(&mut self, seq: u64) -> Option<String> {
        let text = match self.found.remove(&seq)? {
            Found::Text(t) => t,
            Found::Pieces(mut all) => {
                all.retain(|p| self.told.insert((p.id.clone(), p.body.clone())));
                join_pieces(&all)
            }
        };
        (!text.trim().is_empty()).then_some(text)
    }
}

/// What the message at `seq` tells in the prompt built from `events`.
pub(crate) fn memory_told(events: &[Event], seq: u64) -> String {
    let from = Summary::latest(events).map_or(0, |s| s.keep_from);
    let mut recalled = Recalled::new(events);
    let mut told = None;
    for e in events
        .iter()
        .filter(|e| e.data.kind == "chat.user" && (from..=seq).contains(&e.seq))
    {
        told = recalled.with(e.seq);
    }
    told.unwrap_or_default()
}

#[cfg(test)]
#[path = "recalled_tests.rs"]
mod tests;
