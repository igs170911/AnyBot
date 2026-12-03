//! The daily journal (FR-mem-8): one note per Bot per day, written from what was new that day.

use anybot_tools::utc_text;
use serde_json::Value;

use super::{Curation, conversation};
use crate::notes::{NoteWrite, save};
use crate::tools::mine;
use crate::words;

/// Most events of one Bot read in one night.
const NIGHTLY_EVENTS: u32 = 5000;
const DAY_MS: i64 = 86_400_000;
const KINDS: [&str; 3] = ["chat.user", "text.done", "memory.noted"];

/// Titles of the notes a `memory.noted` event tells about.
fn noted_titles(body: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    v.get("items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|i| i.get("title")?.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

impl Curation {
    /// Write the journal of every Bot from the events that came after the last journal and up to
    /// `upto`; a day without events gets none. How many journal notes were written or added to.
    pub async fn journal(&self, upto: u64) -> crate::notes::Result<usize> {
        let db = &self.inner.db;
        let mut written = 0;
        for bot in db.list_bots(false).await? {
            if bot.kind == "group" {
                continue;
            }
            written += self.journal_of(bot.id, upto).await?;
        }
        Ok(written)
    }

    async fn journal_of(&self, bot: i64, upto: u64) -> crate::notes::Result<usize> {
        let db = &self.inner.db;
        let name = format!("journal:{bot}");
        let from = db.memory_cursor(&name).await?;
        let kinds = KINDS.iter().map(|k| (*k).to_owned()).collect();
        let events = db
            .bot_events_between(bot, from, upto, kinds, NIGHTLY_EVENTS)
            .await?;
        self.journal_events(bot, from, &events).await
    }

    /// Write the journals of the days `events` (of `bot`, in order) fall on; `from` is where the cursor stands.
    pub(crate) async fn journal_events(
        &self,
        bot: i64,
        from: u64,
        events: &[anybot_store::Event],
    ) -> crate::notes::Result<usize> {
        let db = &self.inner.db;
        let name = format!("journal:{bot}");
        let mut written = 0;
        let mut rest = events;
        while let Some(first) = rest.first() {
            let day = self.local_ms(first.at_ms).div_euclid(DAY_MS);
            let n = rest.partition_point(|e| self.local_ms(e.at_ms).div_euclid(DAY_MS) == day);
            let (today, later) = rest.split_at(n);
            rest = later;
            let touched: Vec<String> = today
                .iter()
                .filter(|e| e.data.kind == "memory.noted")
                .flat_map(|e| noted_titles(&e.data.body))
                .collect();
            let talk = conversation(today);
            let last = today.last().map_or(from, |e| e.seq);
            if talk.is_empty() {
                db.memory_set_cursor(&name, last).await?;
                continue;
            }
            let date = utc_text(day * 86_400);
            let date = &date[..10];
            let input = words::journal_input(date, &talk, &touched);
            // no model, or it failed: this day and the later ones wait for the next night
            let Some(text) = self
                .inner
                .ask
                .ask(bot, words::JOURNAL_SYSTEM, &input)
                .await
                .ok()
            else {
                return Ok(written);
            };
            if self.write_journal(bot, date, text.trim()).await? {
                written += 1;
            }
            db.memory_set_cursor(&name, last).await?;
        }
        Ok(written)
    }

    /// Put `text` in the journal note of `date`, made if there is none.
    async fn write_journal(&self, bot: i64, date: &str, text: &str) -> crate::notes::Result<bool> {
        let db = &self.inner.db;
        if self.inner.mem.has_secret(db, text).await {
            return Ok(false);
        }
        let title = words::journal_title(date);
        let existing = db
            .memory_find(&title, Some(bot))
            .await?
            .filter(|n| mine(n, bot));
        let w = match existing {
            Some(n) => NoteWrite {
                note_id: Some(n.id),
                body: format!("{}\n\n{text}", n.body.trim_end()),
                author: words::CURATE_AUTHOR.into(),
                ..NoteWrite::default()
            },
            None => NoteWrite {
                title: Some(title),
                kind: Some("journal".into()),
                owner_bot: Some(bot),
                body: text.to_owned(),
                made_by: "bot".into(),
                author: words::CURATE_AUTHOR.into(),
                ..NoteWrite::default()
            },
        };
        save(db, w).await?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::noted_titles;

    #[test]
    fn the_titles_of_a_margin_note_event_are_read() {
        let body = r#"{"items":[{"title":"王小明"},{"title":"茶"},{"note_id":1}]}"#;
        assert_eq!(noted_titles(body), vec!["王小明", "茶"]);
        assert!(noted_titles("壞掉").is_empty());
    }
}
