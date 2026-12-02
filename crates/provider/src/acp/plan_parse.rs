//! Reading what an agent says about the subscription's remaining allowance.
//! The formats are the agents' own and have changed before: every reader
//! ignores what it does not know and leaves missing parts empty.

use anybot_core::coded;
use serde_json::Value;

use super::plan::PlanRow;

/// The rows of a Claude Code `usage_report` (`rate_limits.limits[]`).
/// `report` is the `usage_report` object.
pub(super) fn claude_rows(report: &Value) -> Vec<PlanRow> {
    let Some(limits) = report
        .pointer("/rate_limits/limits")
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut rows: Vec<PlanRow> = limits.iter().filter_map(claude_row).collect();
    rows.extend(claude_extra(report));
    rows
}

/// Pay-as-you-go use beyond the plan, a monthly amount, when it is turned on.
fn claude_extra(report: &Value) -> Option<PlanRow> {
    let extra = report.pointer("/rate_limits/extra_usage")?;
    if extra.get("is_enabled").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    Some(PlanRow {
        label: coded("plan_extra_month", &[]),
        used_percent: extra.get("utilization").and_then(Value::as_f64),
        resets_at_ms: None,
        reset_text: None,
        severity: None,
    })
}

fn claude_row(limit: &Value) -> Option<PlanRow> {
    let text = |p: &str| limit.pointer(p).and_then(Value::as_str);
    let model = text("/scope/model/display_name");
    let label = match text("/kind")? {
        "session" => coded("plan_5h", &[]),
        "weekly_all" => coded("plan_week_all", &[]),
        "weekly_scoped" => {
            let part = model
                .map(str::to_owned)
                .or(text("/group").map(str::to_owned));
            let part = part.unwrap_or_else(|| coded("plan_part", &[]));
            coded("plan_week_scoped", &[("part", &part)])
        }
        other => text("/group").unwrap_or(other).to_owned(),
    };
    Some(PlanRow {
        label,
        used_percent: limit.get("percent").and_then(Value::as_f64),
        resets_at_ms: text("/resets_at").and_then(iso_ms),
        reset_text: None,
        severity: text("/severity").map(str::to_owned),
    })
}

/// The rows of Codex's `/status` text: lines like
/// `**GPT-5 weekly:** 90% left (resets 09:00 on 8 Dec)`.
pub(super) fn codex_rows(text: &str) -> Vec<PlanRow> {
    text.lines().filter_map(codex_row).collect()
}

fn codex_row(line: &str) -> Option<PlanRow> {
    let rest = line.trim().trim_start_matches(['-', '*', ' ']).trim();
    let (name, after) = line_head(rest)?;
    let (left, tail) = after.split_once("% left")?;
    let left: f64 = left.trim().parse().ok()?;
    let reset = tail
        .trim()
        .trim_matches(|c: char| matches!(c, '(' | ')' | '·' | '-' | ' '))
        .trim();
    Some(PlanRow {
        label: codex_label(name),
        used_percent: Some((100.0 - left).clamp(0.0, 100.0)),
        resets_at_ms: None,
        reset_text: (!reset.is_empty()).then(|| zh_reset(reset)),
        severity: None,
    })
}

/// `resets 20:31` → `20:31 重置`; `resets 15:31 on Dec 9` (or `on 9 Dec`) →
/// `12月9日 15:31 重置`. Anything else is kept as it was.
fn zh_reset(text: &str) -> String {
    let Some(rest) = text.strip_prefix("resets ") else {
        return text.to_owned();
    };
    let (clock, day) = match rest.split_once(" on ") {
        Some((clock, day)) => (clock.trim(), Some(day.trim())),
        None => (rest.trim(), None),
    };
    match day.map(zh_day) {
        None => coded("plan_reset_at", &[("clock", clock)]),
        Some(Some(d)) => coded("plan_reset_on", &[("day", &d), ("clock", clock)]),
        Some(None) => text.to_owned(),
    }
}

/// `Dec 9` or `9 Dec` → `12月9日`.
fn zh_day(day: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let mut parts = day.split_whitespace();
    let (a, b) = (parts.next()?, parts.next()?);
    let (name, num) = if a.parse::<u8>().is_ok() {
        (b, a)
    } else {
        (a, b)
    };
    let key = name.get(..3)?.to_ascii_lowercase();
    let month = MONTHS.iter().position(|m| *m == key)? + 1;
    Some(coded(
        "plan_month_day",
        &[
            ("month", &month.to_string()),
            ("day", &num.parse::<u8>().ok()?.to_string()),
        ],
    ))
}

/// `**name:** rest` gives (name, rest); the bold marks are optional.
fn line_head(rest: &str) -> Option<(&str, &str)> {
    let (name, after) = rest.split_once(':')?;
    Some((
        name.trim().trim_matches('*').trim(),
        after.trim_start_matches('*'),
    ))
}

/// `5h`, `weekly` and `monthly` become Chinese; a leading model name is kept
/// after it, but not the agent's own name (`codex 5h limit` is just `5 小時`).
fn codex_label(name: &str) -> String {
    let name = name.strip_suffix(" limit").unwrap_or(name);
    let name = match name.split_once(' ') {
        Some((who, rest)) if who.eq_ignore_ascii_case("codex") => rest,
        _ => name,
    };
    let (head, window) = match name.rsplit_once(' ') {
        Some((head, window)) => (Some(head.trim()), window),
        None => (None, name),
    };
    let window = match window.to_ascii_lowercase().as_str() {
        "5h" => coded("plan_5h", &[]),
        "weekly" => coded("plan_week", &[]),
        "monthly" => coded("plan_month", &[]),
        _ => window.to_owned(),
    };
    match head.filter(|h| !h.is_empty()) {
        Some(h) => coded("plan_window_of", &[("window", &window), ("head", h)]),
        None => window,
    }
}

/// `2030-01-01T00:00:00Z` (or with a fraction or `+08:00`) as milliseconds
/// since the Unix epoch.
pub(super) fn iso_ms(s: &str) -> Option<i64> {
    let (date, time) = s.trim().split_once(['T', ' '])?;
    let mut d = date.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let split = time.find(['Z', 'z', '+', '-']);
    let (clock, zone) = match split {
        Some(i) => time.split_at(i),
        None => (time, ""),
    };
    let mut t = clock.split(':');
    let h: i64 = t.next()?.parse().ok()?;
    let mi: i64 = t.next()?.parse().ok()?;
    let sec: f64 = t.next().unwrap_or("0").parse().ok()?;
    let offset = match zone.chars().next() {
        Some(sign @ ('+' | '-')) => {
            let (zh, zm) = zone[1..].split_once(':').unwrap_or((&zone[1..], "0"));
            let secs = zh.parse::<i64>().ok()? * 3600 + zm.parse::<i64>().ok()? * 60;
            if sign == '+' { secs } else { -secs }
        }
        _ => 0,
    };
    let days = days_from_civil(y, m, day);
    let whole = (days * 86_400 + h * 3600 + mi * 60 - offset) * 1000;
    Some(whole + (sec * 1000.0).round() as i64)
}

/// Days since 1970-01-01 of a calendar date.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use anybot_core::flat;
    use serde_json::json;

    use super::*;

    #[test]
    fn claude_limits_become_labelled_rows() {
        let report = json!({"rate_limits": {"limits": [
            {"kind": "session", "percent": 32, "resets_at": "2030-01-01T00:00:00Z", "severity": "normal"},
            {"kind": "weekly_all", "percent": 18.5},
            {"kind": "weekly_scoped", "percent": 40, "severity": "warning",
             "scope": {"model": {"display_name": "Opus"}}, "extra": [1]},
            {"nothing": true},
        ]}});
        let rows = claude_rows(&report);
        let labels: Vec<_> = rows.iter().map(|r| flat(&r.label)).collect();
        assert_eq!(
            labels,
            ["plan_5h", "plan_week_all", "plan_week_scoped(part=Opus)"]
        );
        assert_eq!(rows[0].used_percent, Some(32.0));
        assert_eq!(rows[0].resets_at_ms, Some(1_893_456_000_000));
        assert_eq!(rows[1].resets_at_ms, None);
        assert_eq!(rows[2].severity.as_deref(), Some("warning"));
        assert!(claude_rows(&json!({"rate_limits": 3})).is_empty());
    }

    #[test]
    fn codex_status_lines_become_used_percent() {
        let text = "Rate limits\n**5h:** 68% left (resets 14:30)\n\
                    **weekly:** 90% left\n**GPT-5 weekly:** 10% left (resets 09:00 on 8 Dec)\nnoise";
        let rows = codex_rows(text);
        let got: Vec<_> = rows
            .iter()
            .map(|r| {
                (
                    flat(&r.label),
                    r.used_percent,
                    r.reset_text.as_deref().map(flat),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                (
                    "plan_5h".to_owned(),
                    Some(32.0),
                    Some("plan_reset_at(clock=14:30)".to_owned())
                ),
                ("plan_week".to_owned(), Some(10.0), None),
                (
                    "plan_window_of(head=GPT-5, window=plan_week)".to_owned(),
                    Some(90.0),
                    Some(
                        "plan_reset_on(clock=09:00, day=plan_month_day(day=8, month=12))"
                            .to_owned()
                    ),
                ),
            ]
        );
        assert!(codex_rows("nothing useful here").is_empty());
    }

    /// Real `/status` output from Codex 0.160 (codex-acp 2.12.1), 2026-12-02.
    #[test]
    fn real_codex_status() {
        let rows = codex_rows(include_str!("fixtures/codex_status.md"));
        let got: Vec<_> = rows
            .iter()
            .map(|r| {
                (
                    flat(&r.label),
                    r.used_percent,
                    r.reset_text.as_deref().map(flat),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                (
                    "plan_5h".to_owned(),
                    Some(0.0),
                    Some("plan_reset_at(clock=20:31)".to_owned())
                ),
                (
                    "plan_week".to_owned(),
                    Some(0.0),
                    Some(
                        "plan_reset_on(clock=15:31, day=plan_month_day(day=9, month=12))"
                            .to_owned()
                    ),
                ),
            ]
        );
    }

    /// Real `usage_report` from Claude Code (claude-agent-acp 0.113.0), 2026-12-02.
    #[test]
    fn real_claude_usage_report() {
        let report: Value = serde_json::from_str(include_str!("fixtures/claude_usage_report.json"))
            .unwrap_or_default();
        let rows = claude_rows(&report);
        let got: Vec<_> = rows
            .iter()
            .map(|r| (flat(&r.label), r.used_percent))
            .collect();
        assert_eq!(
            got,
            [
                ("plan_5h".to_owned(), Some(3.0)),
                ("plan_week_all".to_owned(), Some(24.0)),
                ("plan_week_scoped(part=Fable)".to_owned(), Some(0.0))
            ]
        );
        assert_eq!(rows[1].resets_at_ms, iso_ms("2026-12-03T12:00:00.475823Z"));
    }

    #[test]
    fn claude_extra_usage_shows_only_when_on() {
        let on = json!({"rate_limits": {"limits": [],
            "extra_usage": {"is_enabled": true, "utilization": 12.5}}});
        let rows = claude_rows(&on);
        assert_eq!(
            (flat(&rows[0].label), rows[0].used_percent),
            ("plan_extra_month".to_owned(), Some(12.5))
        );
    }

    #[test]
    fn iso_times_are_milliseconds() {
        assert_eq!(iso_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(iso_ms("2030-01-01T08:00:00+08:00"), Some(1_893_456_000_000));
        assert_eq!(iso_ms("2030-01-01T00:00:00.500Z"), Some(1_893_456_000_500));
        assert_eq!(iso_ms("soon"), None);
    }
}
