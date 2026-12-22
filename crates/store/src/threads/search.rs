//! Searching what was said, in every thread that is not deleted.

use rusqlite::params;

use super::to_seq;
use crate::Db;
use crate::error::Result;

/// A message that matched a search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    /// The Bot of the thread.
    pub bot_id: i64,
    /// The thread.
    pub thread_id: i64,
    /// Title of the thread.
    pub thread_title: String,
    /// Seq of the matching event.
    pub seq: u64,
    /// A piece of the text around the match.
    pub snippet: String,
}

/// A thread whose name matched a search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleHit {
    /// The Bot of the thread.
    pub bot_id: i64,
    /// The thread.
    pub thread_id: i64,
    /// Title of the thread.
    pub thread_title: String,
}

/// Characters of context kept before and after a match.
const BEFORE: usize = 15;
const AFTER: usize = 25;

/// The `LIKE` pattern (escape `\`) of any text that holds `q` as it is written.
pub(crate) fn like_pattern(q: &str) -> String {
    let mut out = String::from("%");
    for c in q.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('%');
    out
}

/// The text around the first match of `q`, ignoring case.
pub(crate) fn snippet(text: &str, q: &str) -> String {
    let chars: Vec<char> = text
        .chars()
        .map(|c| if c == '\n' { ' ' } else { c })
        .collect();
    let lower: Vec<char> = chars
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    let needle: Vec<char> = q
        .chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect();
    let at = (!needle.is_empty())
        .then(|| lower.windows(needle.len()).position(|w| w == needle))
        .flatten()
        .unwrap_or(0);
    let start = at.saturating_sub(BEFORE);
    let end = (at + needle.len() + AFTER).min(chars.len());
    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    out.extend(&chars[start..end]);
    if end < chars.len() {
        out.push('…');
    }
    out
}

impl Db {
    /// Messages containing `q`, newest first, at most `limit`, optionally
    /// only of one Bot. Archived threads are searched; deleted ones are not.
    /// Queries of three or more characters use the trigram index; shorter
    /// ones (which it cannot match) scan with `LIKE`.
    pub async fn search_messages(
        &self,
        q: &str,
        bot_id: Option<i64>,
        limit: u32,
    ) -> Result<Vec<SearchHit>> {
        let q = q.trim().to_owned();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        self.read(move |conn| {
            let short = q.chars().count() < 3;
            let (cond, arg) = if short {
                ("chat_fts.text LIKE ?1 ESCAPE '\\'", like_pattern(&q))
            } else {
                (
                    "chat_fts MATCH ?1",
                    format!("\"{}\"", q.replace('"', "\"\"")),
                )
            };
            let mut stmt = conn.prepare(&format!(
                "SELECT t.bot_id, t.id, t.title_custom, t.title_auto, chat_fts.seq, chat_fts.text
                 FROM chat_fts JOIN threads t ON t.id = chat_fts.thread_id
                 WHERE {cond} AND t.deleted_ms IS NULL AND (?2 IS NULL OR t.bot_id = ?2)
                 ORDER BY chat_fts.seq DESC LIMIT ?3"
            ))?;
            let rows = stmt.query_map(params![arg, bot_id, limit], |r| {
                let custom: Option<String> = r.get(2)?;
                let auto: String = r.get(3)?;
                let text: String = r.get(5)?;
                Ok(SearchHit {
                    bot_id: r.get(0)?,
                    thread_id: r.get(1)?,
                    thread_title: custom.filter(|c| !c.is_empty()).unwrap_or(auto),
                    seq: to_seq(r.get(4)?),
                    snippet: snippet(&text, &q),
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Threads whose name contains `q` (ignoring case), newest activity
    /// first, at most `limit`, optionally only of one Bot. A thread is
    /// named by its own title, or by the one made from its first words.
    pub async fn search_titles(
        &self,
        q: &str,
        bot_id: Option<i64>,
        limit: u32,
    ) -> Result<Vec<TitleHit>> {
        let q = q.trim().to_owned();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        self.read(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT bot_id, id, title_custom, title_auto FROM threads
                 WHERE deleted_ms IS NULL AND (?2 IS NULL OR bot_id = ?2)
                   AND (title_custom LIKE ?1 ESCAPE '\\' OR title_auto LIKE ?1 ESCAPE '\\')
                 ORDER BY updated_ms DESC, id DESC LIMIT ?3",
            )?;
            let rows = stmt.query_map(params![like_pattern(&q), bot_id, limit], |r| {
                let custom: Option<String> = r.get(2)?;
                let auto: String = r.get(3)?;
                Ok(TitleHit {
                    bot_id: r.get(0)?,
                    thread_id: r.get(1)?,
                    thread_title: custom.filter(|c| !c.is_empty()).unwrap_or(auto),
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
