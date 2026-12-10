//! The post log: what each browser profile sent and where (FR-br-17, FR-br-21, FR-br-22).

use rusqlite::{Row, params};

use crate::Db;
use crate::error::Result;
use crate::settings::now_ms;

/// The `profile_id` of a post sent on the desktop through the `computer` tool: no browser profile has this id, so the
/// Bot (one Bot per account) stands for the account (#685).
pub const DESKTOP_PROFILE: i64 = 0;

const DAY_MS: i64 = 24 * 3600 * 1000;

/// One thing a profile sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserPost {
    /// Row id.
    pub id: i64,
    /// The profile it was sent from.
    pub profile_id: i64,
    /// The Bot that sent it.
    pub bot_id: i64,
    /// The thread it was sent in.
    pub thread_id: i64,
    /// The site (host name).
    pub site: String,
    /// The article it answers.
    pub post_url: String,
    /// The address of what was sent, when the page showed it.
    pub sent_url: String,
    /// The start of the words.
    pub text: String,
    /// When, milliseconds since the Unix epoch.
    pub created_ms: i64,
}

/// A post to write down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBrowserPost {
    /// The profile it was sent from.
    pub profile_id: i64,
    /// The Bot that sent it.
    pub bot_id: i64,
    /// The thread it was sent in.
    pub thread_id: i64,
    /// The site (host name).
    pub site: String,
    /// The article it answers.
    pub post_url: String,
    /// The address of what was sent, when the page showed it.
    pub sent_url: String,
    /// The start of the words.
    pub text: String,
}

/// What to look up in the log; empty fields match everything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PostFilter {
    /// Only this profile.
    pub profile_id: Option<i64>,
    /// Only this Bot.
    pub bot_id: Option<i64>,
    /// Only this site.
    pub site: Option<String>,
    /// Not before this time (ms).
    pub from_ms: Option<i64>,
    /// Before this time (ms).
    pub to_ms: Option<i64>,
    /// At most this many, newest first (default 100).
    pub limit: Option<i64>,
}

fn post_of(r: &Row<'_>) -> rusqlite::Result<BrowserPost> {
    Ok(BrowserPost {
        id: r.get(0)?,
        profile_id: r.get(1)?,
        bot_id: r.get(2)?,
        thread_id: r.get(3)?,
        site: r.get(4)?,
        post_url: r.get(5)?,
        sent_url: r.get(6)?,
        text: r.get(7)?,
        created_ms: r.get(8)?,
    })
}

const COLUMNS: &str =
    "id, profile_id, bot_id, thread_id, site, post_url, sent_url, text, created_ms";

impl Db {
    /// Write a post down. Posts older than `keep_days` are dropped at the same time.
    pub async fn record_browser_post(&self, p: NewBrowserPost, keep_days: i64) -> Result<i64> {
        let now = now_ms();
        let oldest = now - keep_days.max(1) * DAY_MS;
        self.write(move |c| {
            c.execute("DELETE FROM browser_posts WHERE created_ms < ?1", [oldest])?;
            c.execute(
                "INSERT INTO browser_posts
                 (profile_id, bot_id, thread_id, site, post_url, sent_url, text, created_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    p.profile_id,
                    p.bot_id,
                    p.thread_id,
                    p.site,
                    p.post_url,
                    p.sent_url,
                    p.text,
                    now
                ],
            )?;
            Ok(c.last_insert_rowid())
        })
        .await
    }

    /// The newest post `profile_id` sent to `post_url` within `keep_days`.
    pub async fn recent_browser_post(
        &self,
        profile_id: i64,
        post_url: &str,
        keep_days: i64,
    ) -> Result<Option<BrowserPost>> {
        let since = now_ms() - keep_days.max(1) * DAY_MS;
        let url = post_url.to_owned();
        self.read(move |c| {
            let sql = format!(
                "SELECT {COLUMNS} FROM browser_posts
                 WHERE profile_id = ?1 AND post_url = ?2 AND created_ms >= ?3
                 ORDER BY created_ms DESC LIMIT 1"
            );
            let mut st = c.prepare(&sql)?;
            let mut rows = st.query_map(params![profile_id, url, since], post_of)?;
            Ok(rows.next().transpose()?)
        })
        .await
    }

    /// The newest post `bot_id` sent from the desktop to `post_url` within `keep_days`; with `same_text`, only one
    /// that sent those words (for a page known by its title, which many pages share).
    pub async fn recent_desktop_post(
        &self,
        bot_id: i64,
        post_url: &str,
        same_text: Option<&str>,
        keep_days: i64,
    ) -> Result<Option<BrowserPost>> {
        let since = now_ms() - keep_days.max(1) * DAY_MS;
        let url = post_url.to_owned();
        let text = same_text.map(str::to_owned);
        self.read(move |c| {
            let sql = format!(
                "SELECT {COLUMNS} FROM browser_posts
                 WHERE profile_id = ?1 AND bot_id = ?2 AND post_url = ?3 AND created_ms >= ?4
                   AND (?5 IS NULL OR text = ?5)
                 ORDER BY created_ms DESC LIMIT 1"
            );
            let mut st = c.prepare(&sql)?;
            let mut rows =
                st.query_map(params![DESKTOP_PROFILE, bot_id, url, since, text], post_of)?;
            Ok(rows.next().transpose()?)
        })
        .await
    }

    /// Posts matching `f`, newest first.
    pub async fn browser_posts(&self, f: PostFilter) -> Result<Vec<BrowserPost>> {
        self.read(move |c| {
            let sql = format!(
                "SELECT {COLUMNS} FROM browser_posts
                 WHERE (?1 IS NULL OR profile_id = ?1) AND (?2 IS NULL OR bot_id = ?2)
                   AND (?3 IS NULL OR site = ?3) AND (?4 IS NULL OR created_ms >= ?4)
                   AND (?5 IS NULL OR created_ms < ?5)
                 ORDER BY created_ms DESC, id DESC LIMIT ?6"
            );
            let mut st = c.prepare(&sql)?;
            let rows = st.query_map(
                params![
                    f.profile_id,
                    f.bot_id,
                    f.site,
                    f.from_ms,
                    f.to_ms,
                    f.limit.unwrap_or(100).clamp(1, 1000)
                ],
                post_of,
            )?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }
}

#[cfg(test)]
#[path = "browser_posts_tests.rs"]
mod tests;
