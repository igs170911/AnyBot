//! Interactive pages: standalone HTML/widget canvases created by Bots or the
//! person, with kept version history and live `page.changed` events.

#[cfg(test)]
mod tests;

use aes_gcm::aead::rand_core::{OsRng, RngCore};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use serde_json::json;

use crate::events::insert_in;
use crate::settings::now_ms;
use crate::{Db, NewEvent, Result};

/// Maximum kept versions per page.
pub const PAGE_VERSIONS_KEPT: i64 = 20;

/// Full interactive page with its source code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Short unique identifier (e.g. `p_a1b2c3d4e5f6`).
    pub id: String,
    /// Human-readable title shown in cards, drawers and the library.
    pub title: String,
    /// Optional one-line summary for cards and search.
    pub summary: String,
    /// HTML/CSS/JS/`<ab-*>` source rendered in the sandboxed widget iframe.
    pub code: String,
    /// Bot that created or last updated this page, if any.
    pub bot_id: Option<i64>,
    /// Conversation where this page was created or last updated, if any.
    pub thread_id: Option<i64>,
    /// Monotonically increasing version number, starting at 1.
    pub version: i64,
    /// Whether pinned to the top of the pages list.
    pub pinned: bool,
    /// Creation timestamp (ms).
    pub created_ms: i64,
    /// Last update timestamp (ms).
    pub updated_ms: i64,
}

/// Summary row for listing pages without fetching full `code`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageSummary {
    /// Page identifier.
    pub id: String,
    /// Title.
    pub title: String,
    /// One-line summary.
    pub summary: String,
    /// Bot id, if any.
    pub bot_id: Option<i64>,
    /// Thread id, if any.
    pub thread_id: Option<i64>,
    /// Current version number.
    pub version: i64,
    /// Whether pinned.
    pub pinned: bool,
    /// Creation timestamp (ms).
    pub created_ms: i64,
    /// Last update timestamp (ms).
    pub updated_ms: i64,
}

/// One historical version of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageVersion {
    /// Page identifier.
    pub page_id: String,
    /// Version number.
    pub version: i64,
    /// Title at that version.
    pub title: String,
    /// Source code at that version.
    pub code: String,
    /// When that version was saved (ms).
    pub created_ms: i64,
}

/// Input to create a new page or update an existing one.
#[derive(Debug, Clone)]
pub struct SavePage {
    /// Existing page id to update, or `None` to create a new page.
    pub id: Option<String>,
    /// Page title.
    pub title: String,
    /// Short summary.
    pub summary: String,
    /// HTML/widget source code.
    pub code: String,
    /// Bot id associated with this save.
    pub bot_id: Option<i64>,
    /// Thread id associated with this save.
    pub thread_id: Option<i64>,
}

/// Filter for listing pages.
#[derive(Debug, Clone, Default)]
pub struct PageFilter {
    /// Restrict to a specific Bot.
    pub bot_id: Option<i64>,
    /// Restrict to a specific conversation.
    pub thread_id: Option<i64>,
    /// Substring match against title or summary (case-insensitive).
    pub query: Option<String>,
    /// Maximum rows returned (defaults to 100).
    pub limit: Option<i64>,
}

fn new_page_id() -> String {
    let mut bytes = [0u8; 6];
    OsRng.fill_bytes(&mut bytes);
    let mut out = String::with_capacity(14);
    out.push_str("p_");
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn page_from_row(r: &Row<'_>) -> rusqlite::Result<Page> {
    Ok(Page {
        id: r.get(0)?,
        title: r.get(1)?,
        summary: r.get(2)?,
        code: r.get(3)?,
        bot_id: r.get(4)?,
        thread_id: r.get(5)?,
        version: r.get(6)?,
        pinned: r.get::<_, i64>(7)? != 0,
        created_ms: r.get(8)?,
        updated_ms: r.get(9)?,
    })
}

fn summary_from_row(r: &Row<'_>) -> rusqlite::Result<PageSummary> {
    Ok(PageSummary {
        id: r.get(0)?,
        title: r.get(1)?,
        summary: r.get(2)?,
        bot_id: r.get(3)?,
        thread_id: r.get(4)?,
        version: r.get(5)?,
        pinned: r.get::<_, i64>(6)? != 0,
        created_ms: r.get(7)?,
        updated_ms: r.get(8)?,
    })
}

fn version_from_row(r: &Row<'_>) -> rusqlite::Result<PageVersion> {
    Ok(PageVersion {
        page_id: r.get(0)?,
        version: r.get(1)?,
        title: r.get(2)?,
        code: r.get(3)?,
        created_ms: r.get(4)?,
    })
}

fn log_changed(
    tx: &Transaction<'_>,
    page_id: &str,
    title: &str,
    version: i64,
    deleted: bool,
    bot_id: Option<i64>,
    thread_id: Option<i64>,
) -> Result<u64> {
    let mut body = json!({ "page_id": page_id, "title": title, "version": version });
    if deleted {
        body["deleted"] = json!(true);
    }
    let actor = if bot_id.is_some() { "bot" } else { "user" };
    let mut ev = NewEvent::new("page.changed", actor, body.to_string());
    ev.bot_id = bot_id;
    ev.thread_id = thread_id;
    Ok(insert_in(tx, &ev)?.0)
}

fn get_page_conn(c: &Connection, id: &str) -> rusqlite::Result<Option<Page>> {
    c.query_row(
        "SELECT id, title, summary, code, bot_id, thread_id, version, pinned, created_ms, updated_ms
         FROM pages WHERE id = ?1 AND deleted_ms IS NULL",
        [id],
        page_from_row,
    )
    .optional()
}

fn keep_version(
    tx: &Transaction<'_>,
    page_id: &str,
    version: i64,
    title: &str,
    code: &str,
    at: i64,
) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO page_versions (page_id, version, title, code, created_ms)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![page_id, version, title, code, at],
    )?;
    tx.execute(
        "DELETE FROM page_versions WHERE page_id = ?1 AND version NOT IN (
             SELECT version FROM page_versions WHERE page_id = ?1
             ORDER BY version DESC LIMIT ?2
         )",
        params![page_id, PAGE_VERSIONS_KEPT],
    )?;
    Ok(())
}

fn upsert_in(tx: &Transaction<'_>, input: SavePage, now: i64) -> Result<(Page, u64)> {
    if let Some(id) = input.id.as_deref().filter(|s| !s.is_empty())
        && let Some(prev) = get_page_conn(tx, id)?
    {
        let next_v = prev.version + 1;
        let title = match input.title.trim() {
            "" => prev.title,
            t => t.to_string(),
        };
        let summary = match input.summary.trim() {
            "" => prev.summary,
            s => s.to_string(),
        };
        let bot_id = input.bot_id.or(prev.bot_id);
        let thread_id = input.thread_id.or(prev.thread_id);
        tx.execute(
            "UPDATE pages
             SET title = ?2, summary = ?3, code = ?4, bot_id = ?5, thread_id = ?6,
                 version = ?7, updated_ms = ?8
             WHERE id = ?1",
            params![
                id,
                &title,
                &summary,
                &input.code,
                bot_id,
                thread_id,
                next_v,
                now
            ],
        )?;
        keep_version(tx, id, next_v, &title, &input.code, now)?;
        let seq = log_changed(tx, id, &title, next_v, false, bot_id, thread_id)?;
        let page = Page {
            id: id.to_string(),
            title,
            summary,
            code: input.code,
            bot_id,
            thread_id,
            version: next_v,
            pinned: prev.pinned,
            created_ms: prev.created_ms,
            updated_ms: now,
        };
        return Ok((page, seq));
    }
    let id = new_page_id();
    let title = input.title.trim().to_string();
    let summary = input.summary.trim().to_string();
    tx.execute(
        "INSERT INTO pages
         (id, title, summary, code, bot_id, thread_id, version, pinned, created_ms, updated_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, 0, ?7, ?7)",
        params![
            &id,
            &title,
            &summary,
            &input.code,
            input.bot_id,
            input.thread_id,
            now
        ],
    )?;
    keep_version(tx, &id, 1, &title, &input.code, now)?;
    let seq = log_changed(tx, &id, &title, 1, false, input.bot_id, input.thread_id)?;
    let page = Page {
        id,
        title,
        summary,
        code: input.code,
        bot_id: input.bot_id,
        thread_id: input.thread_id,
        version: 1,
        pinned: false,
        created_ms: now,
        updated_ms: now,
    };
    Ok((page, seq))
}

impl Db {
    /// Create a new page or update an existing one; returns the saved page.
    pub async fn save_page(&self, input: SavePage) -> Result<Page> {
        let now = now_ms();
        let notify = self.inner.notify.clone();
        self.write(move |c| {
            let tx = c.transaction()?;
            let (page, seq) = upsert_in(&tx, input, now)?;
            tx.commit()?;
            let _ = notify.send(seq);
            Ok(page)
        })
        .await
    }

    /// Fetch a single active page by id.
    pub async fn get_page(&self, id: &str) -> Result<Option<Page>> {
        let id = id.to_string();
        self.read(move |c| Ok(get_page_conn(c, &id)?)).await
    }

    /// List active pages matching `filter`, pinned first then newest first.
    pub async fn list_pages(&self, filter: PageFilter) -> Result<Vec<PageSummary>> {
        let limit = filter.limit.unwrap_or(100).clamp(1, 500);
        let q = filter
            .query
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{}%", s.to_lowercase()));
        self.read(move |c| {
            let mut stmt = c.prepare(
                "SELECT id, title, summary, bot_id, thread_id, version, pinned, created_ms, updated_ms
                 FROM pages
                 WHERE deleted_ms IS NULL
                   AND (?1 IS NULL OR bot_id = ?1)
                   AND (?2 IS NULL OR thread_id = ?2)
                   AND (?3 IS NULL OR lower(title) LIKE ?3 OR lower(summary) LIKE ?3)
                 ORDER BY pinned DESC, updated_ms DESC
                 LIMIT ?4",
            )?;
            let rows = stmt.query_map(
                params![filter.bot_id, filter.thread_id, q, limit],
                summary_from_row,
            )?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(Into::into)
        })
        .await
    }

    /// List kept versions of a page, newest first.
    pub async fn list_page_versions(&self, page_id: &str) -> Result<Vec<PageVersion>> {
        let page_id = page_id.to_string();
        self.read(move |c| {
            let mut stmt = c.prepare(
                "SELECT page_id, version, title, code, created_ms
                 FROM page_versions
                 WHERE page_id = ?1
                 ORDER BY version DESC",
            )?;
            let rows = stmt.query_map([&page_id], version_from_row)?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(Into::into)
        })
        .await
    }

    /// Rename and/or pin/unpin a page. Returns the updated page if found.
    pub async fn update_page_meta(
        &self,
        id: &str,
        title: Option<String>,
        pinned: Option<bool>,
    ) -> Result<Option<Page>> {
        let id = id.to_string();
        let now = now_ms();
        let notify = self.inner.notify.clone();
        self.write(move |c| {
            let tx = c.transaction()?;
            let Some(mut p) = get_page_conn(&tx, &id)? else {
                return Ok(None);
            };
            if let Some(t) = title
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
            {
                p.title = t;
            }
            if let Some(pin) = pinned {
                p.pinned = pin;
            }
            p.updated_ms = now;
            tx.execute(
                "UPDATE pages SET title = ?2, pinned = ?3, updated_ms = ?4 WHERE id = ?1",
                params![&id, &p.title, i64::from(p.pinned), now],
            )?;
            let seq = log_changed(&tx, &id, &p.title, p.version, false, p.bot_id, p.thread_id)?;
            tx.commit()?;
            let _ = notify.send(seq);
            Ok(Some(p))
        })
        .await
    }

    /// Restore an earlier version as a new latest version; returns the updated page.
    pub async fn restore_page_version(&self, id: &str, version: i64) -> Result<Option<Page>> {
        let id = id.to_string();
        let now = now_ms();
        let notify = self.inner.notify.clone();
        self.write(move |c| {
            let tx = c.transaction()?;
            let Some(prev) = get_page_conn(&tx, &id)? else {
                return Ok(None);
            };
            let target: Option<PageVersion> = tx
                .query_row(
                    "SELECT page_id, version, title, code, created_ms
                     FROM page_versions WHERE page_id = ?1 AND version = ?2",
                    params![&id, version],
                    version_from_row,
                )
                .optional()?;
            let Some(target) = target else {
                return Ok(None);
            };
            let next_v = prev.version + 1;
            tx.execute(
                "UPDATE pages SET title = ?2, code = ?3, version = ?4, updated_ms = ?5 WHERE id = ?1",
                params![&id, &target.title, &target.code, next_v, now],
            )?;
            keep_version(&tx, &id, next_v, &target.title, &target.code, now)?;
            let seq = log_changed(
                &tx,
                &id,
                &target.title,
                next_v,
                false,
                prev.bot_id,
                prev.thread_id,
            )?;
            tx.commit()?;
            let _ = notify.send(seq);
            Ok(Some(Page {
                id,
                title: target.title,
                summary: prev.summary,
                code: target.code,
                bot_id: prev.bot_id,
                thread_id: prev.thread_id,
                version: next_v,
                pinned: prev.pinned,
                created_ms: prev.created_ms,
                updated_ms: now,
            }))
        })
        .await
    }

    /// Soft-delete a page. Returns `true` if an active page was deleted.
    pub async fn delete_page(&self, id: &str) -> Result<bool> {
        let id = id.to_string();
        let now = now_ms();
        let notify = self.inner.notify.clone();
        self.write(move |c| {
            let tx = c.transaction()?;
            let Some(prev) = get_page_conn(&tx, &id)? else {
                return Ok(false);
            };
            tx.execute(
                "UPDATE pages SET deleted_ms = ?2, updated_ms = ?2 WHERE id = ?1",
                params![&id, now],
            )?;
            let seq = log_changed(
                &tx,
                &id,
                &prev.title,
                prev.version,
                true,
                prev.bot_id,
                prev.thread_id,
            )?;
            tx.commit()?;
            let _ = notify.send(seq);
            Ok(true)
        })
        .await
    }
}
