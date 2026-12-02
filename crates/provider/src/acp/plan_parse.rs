//! Reading what an agent says about the subscription's remaining allowance.
//! The formats are the agents' own and have changed before: every reader
//! ignores what it does not know and leaves missing parts empty.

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
    limits.iter().filter_map(claude_row).collect()
}

fn claude_row(limit: &Value) -> Option<PlanRow> {
    let text = |p: &str| limit.pointer(p).and_then(Value::as_str);
    let model = text("/scope/model/display_name");
    let label = match text("/kind")? {
        "session" => "5 小時".to_owned(),
        "weekly_all" => "本週（全部）".to_owned(),
        "weekly_scoped" => format!("本週 · {}", model.or(text("/group")).unwrap_or("部分")),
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
        reset_text: (!reset.is_empty()).then(|| reset.to_owned()),
        severity: None,
    })
}

/// `**name:** rest` gives (name, rest); the bold marks are optional.
fn line_head(rest: &str) -> Option<(&str, &str)> {
    let (name, after) = rest.split_once(':')?;
    Some((
        name.trim().trim_matches('*').trim(),
        after.trim_start_matches('*'),
    ))
}

/// `5h` and `weekly` become Chinese; a leading model name is kept after it.
fn codex_label(name: &str) -> String {
    let name = name.strip_suffix(" limit").unwrap_or(name);
    let (head, window) = match name.rsplit_once(' ') {
        Some((head, window)) => (Some(head.trim()), window),
        None => (None, name),
    };
    let window = match window.to_ascii_lowercase().as_str() {
        "5h" => "5 小時".to_owned(),
        "weekly" => "本週".to_owned(),
        _ => window.to_owned(),
    };
    match head.filter(|h| !h.is_empty()) {
        Some(h) => format!("{window} · {h}"),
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
        let labels: Vec<_> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["5 小時", "本週（全部）", "本週 · Opus"]);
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
            .map(|r| (r.label.as_str(), r.used_percent, r.reset_text.as_deref()))
            .collect();
        assert_eq!(
            got,
            [
                ("5 小時", Some(32.0), Some("resets 14:30")),
                ("本週", Some(10.0), None),
                ("本週 · GPT-5", Some(90.0), Some("resets 09:00 on 8 Dec")),
            ]
        );
        assert!(codex_rows("nothing useful here").is_empty());
    }

    #[test]
    fn iso_times_are_milliseconds() {
        assert_eq!(iso_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(iso_ms("2030-01-01T08:00:00+08:00"), Some(1_893_456_000_000));
        assert_eq!(iso_ms("2030-01-01T00:00:00.500Z"), Some(1_893_456_000_500));
        assert_eq!(iso_ms("soon"), None);
    }
}
