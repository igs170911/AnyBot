//! The activity search: the tasks whose message or events hold a text, one page of them,
//! read from the newest on so a word that is everywhere is as quick as one that is nowhere.

use std::collections::{BTreeSet, HashMap};

use rusqlite::types::Value as Sql;
use rusqlite::{Connection, ToSql, params, params_from_iter};

use super::list::{TaskFilter, in_json};
use crate::error::Result;
use crate::threads::like_pattern;

/// The text is in the task's message, or in any event between it and the next
/// task of the thread (the text deltas, the bulky prompts and the records without words — decisions, usage numbers, markers — are left out; results kept
/// compressed are searched through `unpack_body`). `?L` is the pattern for the message, `?B` the one
/// for the bodies ([`in_json`]).
pub(crate) const MATCH_ANY: &str = "(t.text LIKE ?L ESCAPE '\\' OR EXISTS (
    SELECT 1 FROM events e
    WHERE e.thread_id = t.thread_id AND e.seq >= t.id
      AND e.seq < COALESCE((SELECT MIN(n.id) FROM tasks n
                            WHERE n.thread_id = t.thread_id AND n.id > t.id),
                           9223372036854775807)
      AND e.kind NOT IN ('text.delta', 'step.prompt', 'gate.decided', 'model.call',
                          'tool.started', 'presentation.decided')
      AND CASE WHEN typeof(e.body) = 'blob' THEN unpack_body(e.body) ELSE e.body END
          LIKE ?B ESCAPE '\\'))";

/// The events that hold every piece (`?1`), newest first, each with its task: the one with the
/// newest start at or before it in its thread, which is what [`MATCH_ANY`] asks.
const FOUND: &str = "SELECT f.rowid, (SELECT MAX(n.id) FROM tasks n
            WHERE n.thread_id = e.thread_id AND n.id <= e.seq)
     FROM event_search f CROSS JOIN events e ON e.seq = f.rowid
     WHERE event_search MATCH ?1 ORDER BY f.rowid DESC";

/// Whether event `?1` really holds the text (`?2`, a pattern of [`in_json`]).
const HOLDS: &str = "SELECT EXISTS(SELECT 1 FROM events e WHERE e.seq = ?1
      AND e.kind NOT IN ('text.delta', 'step.prompt', 'gate.decided', 'model.call',
                          'tool.started', 'presentation.decided')
      AND CASE WHEN typeof(e.body) = 'blob' THEN unpack_body(e.body) ELSE e.body END
          LIKE ?2 ESCAPE '\\')";

/// Most pieces asked of the index: a few already leave few events to read.
const MOST_PIECES: usize = 16;
/// Finished tasks read whole before the index is asked about a text too short for it (a few in
/// the tests, so that theirs get past it).
const NEWEST: usize = if cfg!(test) { 2 } else { 300 };
/// Most different pieces a short text is looked up by.
const MOST_WORDS: usize = 2000;

/// The index query for a `LIKE` pattern (escape `\`): every three characters in a row that any
/// text it matches must hold (the parts between its wildcards), each quoted. `None` when there
/// are none, or the pattern is one the index cannot answer: then every body is read.
pub(crate) fn pieces(pattern: &str) -> Option<String> {
    let (mut parts, mut cur) = (Vec::new(), Vec::new());
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => cur.push(chars.next()?),
            '%' | '_' => parts.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    parts.push(cur);
    let mut out: Vec<String> = Vec::new();
    for w in parts.iter().flat_map(|p| p.windows(3)) {
        let piece: String = w.iter().collect();
        let quoted = quote(&piece);
        if !out.contains(&quoted) {
            out.push(quoted);
        }
    }
    out.truncate(MOST_PIECES);
    (!out.is_empty()).then(|| out.join(" AND "))
}

fn quote(piece: &str) -> String {
    format!("\"{}\"", piece.replace('"', "\"\""))
}

/// The filter's conditions on task `t` (all but the text), each with ` AND ` before it, and
/// what goes in for `?1`, `?2`….
pub(super) fn conditions(f: &TaskFilter) -> (String, Vec<Sql>) {
    let (mut sql, mut args) = (String::new(), Vec::<Sql>::new());
    let mut and = |clause: &str, v: Sql| {
        args.push(v);
        sql.push_str(&format!(" AND {clause}{}", args.len()));
    };
    if let Some(b) = f.bot_id {
        and("t.bot_id = ?", b.into());
    }
    if let Some(s) = &f.status {
        and("t.status = ?", s.clone().into());
    }
    if let Some(n) = f.from_ms {
        and("t.started_ms >= ?", n.into());
    }
    if let Some(n) = f.to_ms {
        and("t.started_ms < ?", n.into());
    }
    if let Some((rank, id)) = f.after {
        args.push(rank.into());
        args.push(id.into());
        let (r, i) = (args.len() - 1, args.len());
        sql.push_str(&format!(
            " AND (t.rank > ?{r} OR (t.rank = ?{r} AND t.id < ?{i}))"
        ));
    }
    (sql, args)
}

/// A character that is one letter whatever its case: the index keeps it as it is written.
fn caseless(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}')
}

/// The start every piece holding the short text `q` at its beginning has, when each place it is
/// written has such a piece: a body is a JSON object, so after a word of a text comes at least
/// `"}`, and after two characters of anything at least `}`.
fn start_of_piece(q: &str) -> Option<String> {
    let known = |c: char| caseless(c) || c.is_ascii_alphanumeric();
    match (q.chars().count(), q.chars().next()) {
        (1, Some(c)) if caseless(c) => Some(q.to_owned()),
        (2, _) if q.chars().all(known) => Some(q.to_ascii_lowercase()),
        _ => None,
    }
}

/// The index query for a text too short to be a piece: any of the pieces that begin with it.
/// `Some("")` when there is no such piece (no event holds it), `None` when the index cannot tell.
fn short_pieces(conn: &Connection, q: &str) -> Result<Option<String>> {
    let Some(start) = start_of_piece(q) else {
        return Ok(None);
    };
    conn.execute_batch(
        "CREATE VIRTUAL TABLE IF NOT EXISTS temp.event_words USING fts5vocab(main, event_search, row)",
    )?;
    let mut stmt = conn.prepare_cached(
        "SELECT term FROM temp.event_words WHERE term >= ?1 AND term <= ?2 LIMIT ?3",
    )?;
    let words = stmt
        .query_map(
            params![start, format!("{start}\u{10ffff}"), MOST_WORDS + 1],
            |r| r.get::<_, String>(0),
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if words.len() > MOST_WORDS {
        return Ok(None);
    }
    let quoted: Vec<String> = words.iter().map(|w| quote(w)).collect();
    Ok(Some(quoted.join(" OR ")))
}

struct Search<'a> {
    conn: &'a Connection,
    cond: String,
    args: Vec<Sql>,
    /// The patterns for the message and for the bodies.
    text: String,
    body: String,
}

impl Search<'_> {
    /// Ids of the tasks `t` of `from` for which `matching` holds, at most `n`, as the list has them.
    fn tasks(&self, from: &str, matching: &str, n: usize) -> Result<Vec<i64>> {
        let at = self.args.len();
        let sql = format!(
            "SELECT t.id FROM {from} WHERE {matching} ORDER BY t.rank, t.id DESC LIMIT ?{}",
            at + 3
        )
        .replace("?C", &self.cond)
        .replace("?L", &format!("?{}", at + 1))
        .replace("?B", &format!("?{}", at + 2));
        let own: [Sql; 3] = [
            self.text.clone().into(),
            self.body.clone().into(),
            i64::try_from(n).unwrap_or(i64::MAX).into(),
        ];
        let mut stmt = self.conn.prepare_cached(&sql)?;
        let args = self.args.iter().chain(&own);
        let rows = stmt.query_map(params_from_iter(args), |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The newest `n` finished tasks with the text in their message or in an event that has the
    /// pieces `index`. The events are read from the newest on; a task starts at or before each of
    /// its events, so once the events are older than the `n`-th task nothing newer can come.
    fn finished(&self, index: &str, n: usize) -> Result<Vec<i64>> {
        let said = self.tasks("tasks t", "t.rank = 2?C AND t.text LIKE ?L ESCAPE '\\'", n)?;
        let mut best: BTreeSet<i64> = said.into_iter().collect();
        if index.is_empty() {
            return Ok(best.into_iter().rev().collect());
        }
        let mut wanted = self.conn.prepare_cached(&format!(
            "SELECT EXISTS(SELECT 1 FROM tasks t WHERE t.rank = 2{} AND t.id = ?{})",
            self.cond,
            self.args.len() + 1
        ))?;
        let mut holds = self.conn.prepare_cached(HOLDS)?;
        let mut found = self.conn.prepare_cached(FOUND)?;
        let mut rows = found.query([index])?;
        let mut shown: HashMap<i64, bool> = HashMap::new();
        while let Some(r) = rows.next()? {
            let (seq, task): (i64, Option<i64>) = (r.get(0)?, r.get(1)?);
            if best.len() >= n && best.first().is_some_and(|last| seq < *last) {
                break;
            }
            let Some(task) = task.filter(|t| !best.contains(t)) else {
                continue;
            };
            if best.len() >= n && best.first().is_some_and(|last| task < *last) {
                continue;
            }
            let ok = match shown.get(&task) {
                Some(ok) => *ok,
                None => {
                    let id: Sql = task.into();
                    let args = self.args.iter().chain([&id]).map(|a| a as &dyn ToSql);
                    let ok = wanted.query_row(params_from_iter(args), |r| r.get(0))?;
                    shown.insert(task, ok);
                    ok
                }
            };
            if ok && holds.query_row(params![seq, self.body], |r| r.get(0))? {
                best.insert(task);
                if best.len() > n {
                    best.pop_first();
                }
            }
        }
        Ok(best.into_iter().rev().collect())
    }
}

/// The tasks of the list that hold `q`, in the order of the list, at most `n`.
pub(super) fn ids(conn: &Connection, f: &TaskFilter, q: &str, n: usize) -> Result<Vec<i64>> {
    // the steps below see one state of the database
    let tx = conn.unchecked_transaction()?;
    let (cond, args) = conditions(f);
    let s = Search {
        conn: &tx,
        cond,
        args,
        text: like_pattern(q),
        body: in_json(q),
    };
    // the ones waiting and running are few and come first
    let mut out = s.tasks("tasks t", &format!("t.rank < 2?C AND {MATCH_ANY}"), n)?;
    let left = n - out.len();
    if left == 0 {
        return Ok(out);
    }
    let mut index = pieces(&s.body);
    if index.is_none() {
        let newest = format!(
            "(SELECT * FROM tasks t WHERE t.rank = 2?C ORDER BY t.id DESC LIMIT {NEWEST}) t"
        );
        let some = s.tasks(&newest, MATCH_ANY, left)?;
        if some.len() == left {
            out.extend(some);
            return Ok(out);
        }
        index = short_pieces(&tx, q)?;
    }
    out.extend(match index {
        Some(index) => s.finished(&index, left)?,
        None => s.tasks("tasks t", &format!("t.rank = 2?C AND {MATCH_ANY}"), left)?,
    });
    Ok(out)
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
