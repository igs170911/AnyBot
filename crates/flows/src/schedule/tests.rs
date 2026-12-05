use chrono::{TimeZone, Timelike};
use chrono_tz::{America::New_York, Asia::Taipei, Australia::Lord_Howe};

use super::*;

fn ts(y: i32, m: u32, d: u32, h: u32, mi: u32) -> i64 {
    Taipei
        .with_ymd_and_hms(y, m, d, h, mi, 0)
        .unwrap()
        .timestamp_millis()
}

fn rule(freq: Freq) -> Rule {
    Rule {
        freq,
        every: 1,
        time: "09:00".into(),
        date: None,
        days: vec![],
        day: None,
        nth: None,
        month: None,
    }
}

fn next(r: &Rule, anchor: i64, after: i64) -> Option<i64> {
    r.next_in(&Taipei, anchor, after)
}

// FR-sch-2, NFR-sch-2 (the old version's tests)
#[test]
fn hours_and_minutes_count_from_when_the_rule_was_set() {
    let mut h = rule(Freq::Hours);
    h.time = "00:15".into();
    let made = ts(2026, 11, 3, 8, 0);
    assert_eq!(
        next(&h, made, ts(2026, 11, 3, 8, 20)),
        Some(ts(2026, 11, 3, 9, 15))
    );
    h.every = 3;
    assert_eq!(
        next(&h, made, ts(2026, 11, 3, 8, 20)),
        Some(ts(2026, 11, 3, 11, 15))
    );
    let mut m = rule(Freq::Minutes);
    m.every = 30;
    assert_eq!(
        next(&m, made, ts(2026, 11, 3, 8, 31)),
        Some(ts(2026, 11, 3, 9, 0))
    );
    // seconds of the moment it was set do not shift the times
    assert_eq!(
        next(&m, made + 17_000, made + 17_000),
        Some(ts(2026, 11, 3, 8, 30))
    );
}

// FR-sch-2
#[test]
fn days_weeks_workdays_and_once() {
    let made = ts(2026, 11, 3, 8, 0); // a Tuesday
    let d = rule(Freq::Days);
    assert_eq!(next(&d, made, made), Some(ts(2026, 11, 3, 9, 0)));
    assert_eq!(
        next(&d, made, ts(2026, 11, 3, 9, 0)),
        Some(ts(2026, 11, 4, 9, 0))
    );
    let mut d2 = rule(Freq::Days);
    d2.every = 2;
    assert_eq!(
        next(&d2, made, ts(2026, 11, 3, 9, 0)),
        Some(ts(2026, 11, 5, 9, 0))
    );
    let mut w = rule(Freq::Weeks);
    w.days = vec![Day::Mo, Day::Fr];
    assert_eq!(next(&w, made, made), Some(ts(2026, 11, 6, 9, 0)));
    w.every = 2;
    assert_eq!(
        next(&w, made, ts(2026, 11, 7, 8, 0)),
        Some(ts(2026, 11, 16, 9, 0))
    );
    let mut work = rule(Freq::Weeks);
    work.days = vec![Day::Mo, Day::Tu, Day::We, Day::Th, Day::Fr];
    // Friday 09:00 → Monday 09:00
    assert_eq!(
        next(&work, made, ts(2026, 11, 6, 9, 0)),
        Some(ts(2026, 11, 9, 9, 0))
    );
    let mut once = rule(Freq::Once);
    once.date = Some("2026-11-20".into());
    assert_eq!(next(&once, made, made), Some(ts(2026, 11, 20, 9, 0)));
    assert_eq!(next(&once, made, ts(2026, 11, 20, 9, 0)), None);
    assert!(once.never(Zone::Fixed(8 * 3600), ts(2026, 11, 21, 0, 0)));
    assert!(!once.never(Zone::Fixed(8 * 3600), made));
}

// FR-sch-3, NFR-sch-2
#[test]
fn month_ends_nth_weekdays_and_leap_years() {
    let made = ts(2026, 11, 3, 8, 0);
    let mut m = rule(Freq::Months);
    m.day = Some(31);
    // November has 30 days: the 30th; then December the 31st
    assert_eq!(next(&m, made, made), Some(ts(2026, 11, 30, 9, 0)));
    assert_eq!(
        next(&m, made, ts(2026, 11, 30, 9, 0)),
        Some(ts(2026, 12, 31, 9, 0))
    );
    // February 2028 (leap) on the 29th, 2027 on the 28th
    assert_eq!(
        next(&m, made, ts(2027, 2, 1, 0, 0)),
        Some(ts(2027, 2, 28, 9, 0))
    );
    assert_eq!(
        next(&m, made, ts(2028, 2, 1, 0, 0)),
        Some(ts(2028, 2, 29, 9, 0))
    );
    m.day = None;
    m.nth = Some(Nth {
        week: -1,
        day: Day::Fr,
    });
    assert_eq!(next(&m, made, made), Some(ts(2026, 11, 27, 9, 0)));
    m.nth = Some(Nth {
        week: 2,
        day: Day::Mo,
    });
    assert_eq!(next(&m, made, made), Some(ts(2026, 11, 9, 9, 0)));
    let mut y = rule(Freq::Years);
    y.month = Some(2);
    y.day = Some(29);
    assert_eq!(next(&y, made, made), Some(ts(2028, 2, 29, 9, 0)));
}

// FR-sch-3, NFR-sch-2: summer time and time zones
#[test]
fn summer_time_skips_run_an_hour_later_and_doubles_run_once() {
    let ny = |y, m, d, h, mi| {
        New_York
            .with_ymd_and_hms(y, m, d, h, mi, 0)
            .unwrap()
            .timestamp_millis()
    };
    let mut r = rule(Freq::Days);
    r.time = "02:30".into();
    // 2026-03-08 02:30 does not exist in New York: 03:30 EDT
    let made = ny(2026, 3, 1, 12, 0);
    let t = r.next_in(&New_York, made, ny(2026, 3, 8, 0, 0)).unwrap();
    let local = New_York.timestamp_millis_opt(t).unwrap();
    assert_eq!((local.hour(), local.minute()), (3, 30));
    // 2026-11-01 01:30 happens twice: only the first (EDT)
    r.time = "01:30".into();
    let first = r.next_in(&New_York, made, ny(2026, 11, 1, 0, 0)).unwrap();
    let again = r.next_in(&New_York, made, first).unwrap();
    assert_eq!(
        again - first,
        24 * 3_600_000 + 3_600_000,
        "the next day, not an hour later"
    );
    // hourly stays on the local minute across summer time, half-hour shifts too
    let mut h = rule(Freq::Hours);
    h.every = 2;
    h.time = "00:15".into();
    for tz in [New_York, Lord_Howe] {
        let jan = tz
            .with_ymd_and_hms(2026, 1, 10, 8, 0, 0)
            .unwrap()
            .timestamp_millis();
        let jul = tz
            .with_ymd_and_hms(2026, 7, 10, 8, 20, 0)
            .unwrap()
            .timestamp_millis();
        let t = h.next_in(&tz, jan, jul).unwrap();
        assert_eq!(tz.timestamp_millis_opt(t).unwrap().minute(), 15);
    }
    // the same rule in two zones is eight hours apart
    let d = rule(Freq::Days);
    let utc = d.next(Zone::Fixed(0), 0, 0).unwrap();
    let taipei = d.next(Zone::Fixed(8 * 3600), 0, 0).unwrap();
    assert_eq!(utc - taipei, 8 * 3_600_000);
}

// FR-sch-3: a wrong rule is refused with the reason, never saved to never run
#[test]
fn wrong_rules_are_refused_with_the_reason() {
    let mut w = rule(Freq::Weeks);
    assert_eq!(w.problem(), Some(Invalid::RuleNoDays));
    w.days = vec![Day::Mo];
    assert_eq!(w.problem(), None);
    w.time = "noon".into();
    assert_eq!(w.problem(), Some(Invalid::RuleTime));
    w.time = "7:30".into();
    assert_eq!(w.problem(), None);
    let mut m = rule(Freq::Minutes);
    m.every = 2;
    assert_eq!(m.problem(), Some(Invalid::RuleTooOften(5)));
    m.every = 5;
    assert_eq!(m.problem(), None);
    let mut d = rule(Freq::Days);
    d.every = 0;
    assert_eq!(d.problem(), Some(Invalid::RuleEvery(366)));
    let mut once = rule(Freq::Once);
    assert_eq!(once.problem(), Some(Invalid::RuleDate));
    once.date = Some("2026-02-30".into());
    assert_eq!(once.problem(), Some(Invalid::RuleDate));
    let mut mo = rule(Freq::Months);
    assert_eq!(mo.problem(), Some(Invalid::RuleDay));
    mo.day = Some(32);
    assert_eq!(mo.problem(), Some(Invalid::RuleDay));
    mo.day = None;
    mo.nth = Some(Nth {
        week: 5,
        day: Day::Mo,
    });
    assert_eq!(mo.problem(), Some(Invalid::RuleDay));
    let mut y = rule(Freq::Years);
    y.month = Some(2);
    y.day = Some(31);
    assert_eq!(y.problem(), Some(Invalid::RuleNoSuchDate));
    assert_eq!(next(&y, 0, 0), None);
}

// FR-sch-8: the times between two moments, kept and counted
#[test]
fn times_between_are_kept_up_to_a_number_and_all_counted() {
    let mut m = rule(Freq::Minutes);
    m.every = 5;
    let made = ts(2026, 11, 3, 8, 0);
    let Times { kept, count, last } =
        m.times(Zone::Fixed(8 * 3600), made, made, made + 3 * 86_400_000, 10);
    assert_eq!(count, 3 * 24 * 12);
    assert_eq!(kept.len(), 10);
    assert_eq!(kept[0], made + 300_000);
    assert_eq!(last, Some(made + 3 * 86_400_000));
}

#[test]
fn rules_read_and_write_as_json() {
    let r: Rule =
        serde_json::from_str(r#"{"freq":"weeks","time":"09:00","days":["mo","th"]}"#).unwrap();
    assert_eq!(r.every, 1);
    assert_eq!(r.days, vec![Day::Mo, Day::Th]);
    let back = serde_json::to_value(&r).unwrap();
    assert_eq!(back["freq"], "weeks");
    assert!(back.get("date").is_none());
    let m: Missed = serde_json::from_str(r#""skip""#).unwrap();
    assert_eq!(m, Missed::Skip);
}
