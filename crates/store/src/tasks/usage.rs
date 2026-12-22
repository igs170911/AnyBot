//! Tokens, cost and tool counts per Bot per day.

use rusqlite::params;

use super::cost;
use crate::Db;
use crate::error::Result;

const HOUR_MS: i64 = 3_600_000;

/// What one Bot used on one day.
#[derive(Debug, Clone, PartialEq)]
pub struct DayUse {
    /// Days since 1970-01-01 in the viewer's time zone.
    pub day: i64,
    /// The Bot.
    pub bot_id: i64,
    /// Model calls.
    pub calls: i64,
    /// Uncached input tokens.
    pub input: i64,
    /// Output tokens.
    pub output: i64,
    /// Input tokens served from prompt cache.
    pub cache_read: i64,
    /// Input tokens written into prompt cache.
    pub cache_write: i64,
    /// What it cost by the services' prices.
    pub cost: f64,
    /// Some of the tokens belong to a service with no price.
    pub unpriced: bool,
}

/// How often a Bot used a tool in the period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolUse {
    /// The Bot.
    pub bot_id: i64,
    /// The tool (`click` counts clicks on the screen).
    pub tool: String,
    /// How many times.
    pub n: i64,
}

/// The usage page.
#[derive(Debug, Clone, PartialEq)]
pub struct UsageReport {
    /// Per day and Bot, newest day first.
    pub days: Vec<DayUse>,
    /// Per Bot and tool, the most used first.
    pub tools: Vec<ToolUse>,
}

impl Db {
    /// Usage between two times; days are cut at the viewer's midnight
    /// (`tz_min` minutes east of UTC).
    pub async fn usage_report(&self, from_ms: i64, to_ms: i64, tz_min: i64) -> Result<UsageReport> {
        self.read(move |conn| {
            let (h0, h1) = (from_ms.div_euclid(HOUR_MS), to_ms.div_euclid(HOUR_MS));
            let mut stmt = conn.prepare_cached(&format!(
                "SELECT (u.hour * 3600000 + ?3 * 60000) / 86400000, u.bot_id, SUM(u.calls),
                        SUM(u.input), SUM(u.output), SUM(u.cache_read), SUM(u.cache_write),
                        SUM({cost}),
                        MAX((p.price_in IS NULL OR p.price_out IS NULL)
                            AND u.input + u.output + u.cache_read + u.cache_write > 0)
                 FROM usage_hourly u {join}
                 WHERE u.hour >= ?1 AND u.hour < ?2
                 GROUP BY 1, 2 ORDER BY 1 DESC, 2",
                cost = cost::sql("u", ["COALESCE(p.price_in, 0)", "COALESCE(p.price_out, 0)"]),
                join = cost::join("u"),
            ))?;
            let days = stmt
                .query_map(params![h0, h1, tz_min], |r| {
                    Ok(DayUse {
                        day: r.get(0)?,
                        bot_id: r.get(1)?,
                        calls: r.get(2)?,
                        input: r.get(3)?,
                        output: r.get(4)?,
                        cache_read: r.get(5)?,
                        cache_write: r.get(6)?,
                        cost: r.get(7)?,
                        unpriced: r.get(8)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut stmt = conn.prepare_cached(
                "SELECT bot_id, tool, SUM(n) FROM tool_hourly WHERE hour >= ?1 AND hour < ?2
                 GROUP BY 1, 2 ORDER BY 3 DESC, 2",
            )?;
            let tools = stmt
                .query_map(params![h0, h1], |r| {
                    Ok(ToolUse {
                        bot_id: r.get(0)?,
                        tool: r.get(1)?,
                        n: r.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(UsageReport { days, tools })
        })
        .await
    }

    /// Set what a service costs per million tokens; `None` clears a price.
    pub async fn set_provider_price(
        &self,
        provider_id: i64,
        price_in: Option<f64>,
        price_out: Option<f64>,
    ) -> Result<()> {
        self.write(move |conn| {
            conn.execute(
                "INSERT INTO provider_prices (provider_id, price_in, price_out) VALUES (?1, ?2, ?3)
                 ON CONFLICT (provider_id) DO UPDATE SET price_in = ?2, price_out = ?3",
                params![provider_id, price_in, price_out],
            )?;
            Ok(())
        })
        .await
    }

    /// The prices of every service that has one: `(provider, in, out)`.
    pub async fn provider_prices(&self) -> Result<Vec<(i64, Option<f64>, Option<f64>)>> {
        self.read(|conn| {
            let mut stmt = conn
                .prepare_cached("SELECT provider_id, price_in, price_out FROM provider_prices")?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }
}

#[cfg(test)]
#[path = "usage_tests.rs"]
mod tests;
