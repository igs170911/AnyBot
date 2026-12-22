//! Tests of the usage report: day cuts by time zone, the time window, prices and tool counts.

use super::HOUR_MS;
use crate::Db;
use crate::test_support::temp_dir;

const DAY_H: i64 = 24;

fn put_usage(db: &Db, hour: i64, bot: i64, provider: i64, model: &str, tokens: (i64, i64)) {
    rusqlite::Connection::open(db.path())
        .unwrap()
        .execute(
            "INSERT INTO usage_hourly (hour, bot_id, provider_id, model, calls, input, output)
             VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6)",
            rusqlite::params![hour, bot, provider, model, tokens.0, tokens.1],
        )
        .unwrap();
}

fn put_tool(db: &Db, hour: i64, bot: i64, tool: &str, n: i64) {
    rusqlite::Connection::open(db.path())
        .unwrap()
        .execute(
            "INSERT INTO tool_hourly (hour, bot_id, tool, n) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![hour, bot, tool, n],
        )
        .unwrap();
}

#[tokio::test]
async fn an_empty_database_reports_nothing() {
    let db = Db::open(&temp_dir("usage-empty")).unwrap();
    let r = db.usage_report(0, i64::MAX / 2, 0).await.unwrap();
    assert!(r.days.is_empty() && r.tools.is_empty());
    assert!(db.provider_prices().await.unwrap().is_empty());
}

#[tokio::test]
async fn days_are_cut_at_the_viewers_midnight() {
    let db = Db::open(&temp_dir("usage-tz")).unwrap();
    // 23:00 UTC on day 1 (hours 24..48 are day 1)
    put_usage(&db, DAY_H + 23, 1, 1, "m", (100, 10));
    put_usage(&db, DAY_H + 5, 1, 1, "m", (50, 5));
    let utc = db.usage_report(0, 10 * DAY_H * HOUR_MS, 0).await.unwrap();
    assert_eq!(utc.days.len(), 1);
    assert_eq!(
        (utc.days[0].day, utc.days[0].input, utc.days[0].calls),
        (1, 150, 2)
    );
    // an hour east of UTC, 23:00 UTC is already the next day
    let east = db.usage_report(0, 10 * DAY_H * HOUR_MS, 60).await.unwrap();
    let days: Vec<(i64, i64)> = east.days.iter().map(|d| (d.day, d.input)).collect();
    assert_eq!(days, [(2, 100), (1, 50)], "newest day first");
    // six hours west, 05:00 UTC is still the day before
    let west = db
        .usage_report(0, 10 * DAY_H * HOUR_MS, -360)
        .await
        .unwrap();
    let days: Vec<(i64, i64)> = west.days.iter().map(|d| (d.day, d.input)).collect();
    assert_eq!(days, [(1, 100), (0, 50)]);
}

#[tokio::test]
async fn the_window_starts_at_its_hour_and_ends_before_its_end_hour() {
    let db = Db::open(&temp_dir("usage-window")).unwrap();
    for h in [9, 10, 19, 20] {
        put_usage(&db, h, 1, 1, "m", (h, 0));
        put_tool(&db, h, 1, "shell", 1);
    }
    let r = db
        .usage_report(10 * HOUR_MS + 5, 20 * HOUR_MS, 0)
        .await
        .unwrap();
    assert_eq!(r.days.iter().map(|d| d.input).sum::<i64>(), 10 + 19);
    assert_eq!(r.tools[0].n, 2);
}

#[tokio::test]
async fn cost_follows_the_price_and_unpriced_tokens_are_flagged() {
    let db = Db::open(&temp_dir("usage-cost")).unwrap();
    put_usage(&db, 5, 1, 1, "priced", (1_000_000, 500_000));
    put_usage(&db, 5, 2, 2, "free", (1000, 1000));
    put_usage(&db, 5, 3, 3, "idle", (0, 0));
    db.set_provider_price(1, Some(3.0), Some(15.0))
        .await
        .unwrap();
    db.set_provider_price(3, None, None).await.unwrap();
    let r = db.usage_report(0, 100 * HOUR_MS, 0).await.unwrap();
    let by_bot = |b: i64| r.days.iter().find(|d| d.bot_id == b).unwrap();
    assert!((by_bot(1).cost - 10.5).abs() < 1e-9);
    assert!(!by_bot(1).unpriced);
    assert_eq!(by_bot(2).cost, 0.0);
    assert!(by_bot(2).unpriced, "tokens with no price are flagged");
    assert!(!by_bot(3).unpriced, "no tokens, nothing to price");
}

#[tokio::test]
async fn a_half_set_price_still_counts_as_unpriced() {
    let db = Db::open(&temp_dir("usage-half")).unwrap();
    put_usage(&db, 5, 1, 1, "m", (10, 10));
    db.set_provider_price(1, Some(3.0), None).await.unwrap();
    let r = db.usage_report(0, 100 * HOUR_MS, 0).await.unwrap();
    assert!(r.days[0].unpriced);
}

#[tokio::test]
async fn setting_a_price_again_replaces_it_and_none_clears_it() {
    let db = Db::open(&temp_dir("usage-prices")).unwrap();
    db.set_provider_price(7, Some(1.0), Some(2.0))
        .await
        .unwrap();
    db.set_provider_price(7, Some(4.0), Some(8.0))
        .await
        .unwrap();
    db.set_provider_price(8, Some(0.5), None).await.unwrap();
    let mut all = db.provider_prices().await.unwrap();
    all.sort_by_key(|p| p.0);
    assert_eq!(all, [(7, Some(4.0), Some(8.0)), (8, Some(0.5), None)]);
    db.set_provider_price(7, None, None).await.unwrap();
    assert!(
        db.provider_prices()
            .await
            .unwrap()
            .contains(&(7, None, None))
    );
}

// FR-act-16
#[tokio::test]
async fn tools_are_summed_per_bot_most_used_first_then_by_name() {
    let db = Db::open(&temp_dir("usage-tools")).unwrap();
    put_tool(&db, 1, 1, "shell", 2);
    put_tool(&db, 2, 1, "shell", 3);
    put_tool(&db, 1, 1, "read", 5);
    put_tool(&db, 1, 1, "alpha", 5);
    put_tool(&db, 1, 2, "shell", 1);
    let r = db.usage_report(0, 100 * HOUR_MS, 0).await.unwrap();
    let got: Vec<(i64, &str, i64)> = r
        .tools
        .iter()
        .map(|t| (t.bot_id, t.tool.as_str(), t.n))
        .collect();
    assert_eq!(
        got,
        [
            (1, "alpha", 5),
            (1, "read", 5),
            (1, "shell", 5),
            (2, "shell", 1)
        ]
    );
}

#[tokio::test]
async fn cache_read_and_write_are_tracked_and_rebuilt_from_model_calls() {
    let db = Db::open(&temp_dir("usage-cache")).unwrap();
    let mut user = crate::NewEvent::new("chat.user", "user", r#"{"text":"hi"}"#);
    user.bot_id = Some(1);
    user.thread_id = Some(10);
    db.append(user).await.unwrap();
    for (input, output, cr, cw) in [(200, 50, 800, 100), (100, 30, 900, 0)] {
        let mut call = crate::NewEvent::new(
            "model.call",
            "bot",
            serde_json::json!({
                "provider_id": 1,
                "model": "gpt-5",
                "input": input,
                "output": output,
                "cache_read": cr,
                "cache_write": cw,
            })
            .to_string(),
        );
        call.bot_id = Some(1);
        call.thread_id = Some(10);
        call.turn_id = Some(1);
        db.append(call).await.unwrap();
    }
    let before = db.usage_report(0, i64::MAX / 2, 0).await.unwrap();
    assert_eq!(before.days.len(), 1);
    assert_eq!(
        (
            before.days[0].input,
            before.days[0].output,
            before.days[0].cache_read,
            before.days[0].cache_write,
        ),
        (300, 80, 1700, 100)
    );
    db.rebuild_derived().await.unwrap();
    let after = db.usage_report(0, i64::MAX / 2, 0).await.unwrap();
    assert_eq!(after.days, before.days);
}

#[tokio::test]
async fn migration_0083_backfills_cache_columns_from_historical_model_calls() {
    let dir = temp_dir("usage-cache-mig");
    let at = crate::MIGRATIONS
        .iter()
        .position(|m| m.name == "0083_usage_cache");
    let prev = &crate::MIGRATIONS[..at.unwrap()];
    let old = Db::open_with(&dir, prev).unwrap();
    let db_path = old.path().to_path_buf();
    drop(old);
    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        let at_ms = 5 * HOUR_MS + 1000;
        let body = serde_json::json!({
            "provider_id": 2,
            "model": "gpt-5",
            "input": 250,
            "output": 40,
            "cache_read": 750,
            "cache_write": 50,
        })
        .to_string();
        conn.execute(
            "INSERT INTO events (at_ms, bot_id, thread_id, turn_id, step, kind, actor, body, v)
             VALUES (?1, 1, 10, 1, 1, 'model.call', 'bot', ?2, 1)",
            rusqlite::params![at_ms, body],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO usage_hourly (hour, bot_id, provider_id, model, calls, input, output)
             VALUES (5, 1, 2, 'gpt-5', 1, 250, 40)",
            [],
        )
        .unwrap();
    }
    let db = Db::open(&dir).unwrap();
    let r = db.usage_report(0, 100 * HOUR_MS, 0).await.unwrap();
    assert_eq!(r.days.len(), 1);
    assert_eq!(
        (
            r.days[0].input,
            r.days[0].output,
            r.days[0].cache_read,
            r.days[0].cache_write
        ),
        (250, 40, 750, 50)
    );
}

// INV-usage-3
#[tokio::test]
async fn older_calls_outside_a_conversation_are_counted_like_new_ones() {
    let dir = temp_dir("usage-outside-mig");
    let at = crate::MIGRATIONS
        .iter()
        .position(|m| m.name == "0085_usage_outside");
    let old = Db::open_with(&dir, &crate::MIGRATIONS[..at.unwrap()]).unwrap();
    let path = old.path().to_path_buf();
    drop(old);
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        let call = |thread: Option<i64>, bot: Option<i64>, input: i64| {
            let body = serde_json::json!({ "provider_id": 2, "model": "m", "input": input, "output": 1, "cache_read": 3 });
            conn.execute(
                "INSERT INTO events (at_ms, bot_id, thread_id, kind, actor, body, v)
                 VALUES (1, ?1, ?2, 'model.call', 'bot', ?3, 1)",
                rusqlite::params![bot, thread, body.to_string()],
            )
            .unwrap();
        };
        call(Some(10), Some(1), 100);
        call(None, Some(1), 20);
        call(None, Some(1), 5);
        call(None, None, 7);
        conn.execute(
            "INSERT INTO usage_hourly (hour, bot_id, provider_id, model, calls, input, output, cache_read)
             VALUES (0, 1, 2, 'm', 1, 100, 1, 3)",
            [],
        )
        .unwrap();
    }
    let db = Db::open(&dir).unwrap();
    let r = db.usage_report(0, 100 * HOUR_MS, 0).await.unwrap();
    let seen: Vec<_> = r
        .days
        .iter()
        .map(|d| (d.bot_id, d.calls, d.input, d.output, d.cache_read))
        .collect();
    assert_eq!(seen, vec![(0, 1, 7, 1, 3), (1, 3, 125, 3, 9)]);
}
