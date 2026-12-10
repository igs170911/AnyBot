//! Property tests of the schedule invariants (docs/INVARIANTS.md, INV-sched-*):
//! the times of a rule come once each, never behind and never skipped.

use chrono::{Datelike, Duration, NaiveDate, NaiveTime, TimeZone, Weekday};
use chrono_tz::Tz;
use proptest::prelude::*;

use super::{Day, Freq, Nth, Rule};

const MIN: i64 = 60_000;
/// 2022-01-01 00:00 UTC; the anchors are within a few years of it.
const FROM_2022: i64 = 1_640_995_200_000;
const YEAR_MS: i64 = 365 * 24 * 60 * MIN;

const ZONES: [Tz; 4] = [
    Tz::UTC,
    Tz::America__New_York,
    Tz::Asia__Taipei,
    Tz::Australia__Lord_Howe,
];

fn zone() -> impl Strategy<Value = Tz> {
    prop::sample::select(ZONES.to_vec())
}

fn day() -> impl Strategy<Value = Day> {
    prop::sample::select(vec![
        Day::Mo,
        Day::Tu,
        Day::We,
        Day::Th,
        Day::Fr,
        Day::Sa,
        Day::Su,
    ])
}

fn clock() -> impl Strategy<Value = String> {
    (0u32..24, 0u32..60).prop_map(|(h, m)| format!("{h:02}:{m:02}"))
}

fn base(freq: Freq, every: u32, time: String) -> Rule {
    Rule {
        freq,
        every,
        time,
        date: None,
        days: vec![],
        day: None,
        nth: None,
        month: None,
    }
}

fn monthly() -> impl Strategy<Value = Rule> {
    let nth = (prop::sample::select(vec![1i8, 2, 3, 4, -1]), day())
        .prop_map(|(week, day)| Nth { week, day });
    (
        1u32..=12,
        clock(),
        prop_oneof![
            (1u32..=31).prop_map(|d| (Some(d), None)),
            nth.prop_map(|n| (None, Some(n)))
        ],
    )
        .prop_map(|(every, time, (day, nth))| Rule {
            day,
            nth,
            ..base(Freq::Months, every, time)
        })
}

fn yearly() -> impl Strategy<Value = Rule> {
    (1u32..=4, clock(), 1u32..=12, 1u32..=31).prop_filter_map(
        "a day of the year",
        |(every, time, month, day)| {
            NaiveDate::from_ymd_opt(2024, month, day).map(|_| Rule {
                month: Some(month),
                day: Some(day),
                ..base(Freq::Years, every, time)
            })
        },
    )
}

fn weekly() -> impl Strategy<Value = Rule> {
    (1u32..=6, clock(), prop::collection::vec(day(), 1..=7)).prop_map(|(every, time, days)| Rule {
        days,
        ..base(Freq::Weeks, every, time)
    })
}

/// Any rule the checks accept, except the ones that run once.
fn rule() -> impl Strategy<Value = Rule> {
    prop_oneof![
        (5u32..=300).prop_map(|n| base(Freq::Minutes, n, String::new())),
        (1u32..=48, clock()).prop_map(|(n, t)| base(Freq::Hours, n, t)),
        (1u32..=40, clock()).prop_map(|(n, t)| base(Freq::Days, n, t)),
        weekly(),
        monthly(),
        yearly(),
    ]
}

fn instants() -> impl Strategy<Value = (i64, i64)> {
    (0..5 * YEAR_MS, 0..2 * YEAR_MS).prop_map(|(a, gap)| (FROM_2022 + a, FROM_2022 + a + gap))
}

proptest! {
    // INV-sched-1: the next time of a rule is strictly after the moment asked from,
    // so a time that has fired is never handed out again.
    #[test]
    fn the_next_time_is_always_in_the_future(r in rule(), tz in zone(), (anchor, after) in instants()) {
        prop_assert!(r.problem().is_none());
        if let Some(t) = r.next_in(&tz, anchor, after) {
            prop_assert!(t > after, "next {t} is not after {after}");
        }
    }

    // INV-sched-2: no time between two moments is skipped: asked from any moment
    // between two consecutive times, the answer is the later one (so a restart or a late
    // wake-up, which asks again from where it is, finds exactly what is due).
    #[test]
    fn asking_from_between_two_times_gives_the_later_one(
        r in rule(), tz in zone(), (anchor, from) in instants(), cut in 0u32..1000,
    ) {
        let Some(a) = r.next_in(&tz, anchor, from) else { return Ok(()); };
        let Some(b) = r.next_in(&tz, anchor, a) else { return Ok(()); };
        prop_assert!(a < b);
        let x = a + i64::from(cut) * (b - a) / 1000;
        prop_assert_eq!(r.next_in(&tz, anchor, x), Some(b), "from {} between {} and {}", x, a, b);
        prop_assert_eq!(r.next_in(&tz, anchor, b - 1), Some(b));
    }

    // INV-sched-3: the times of a span add up: cutting it anywhere (a restart in
    // the middle) gives every time once, none twice and none lost.
    #[test]
    fn cutting_a_span_loses_and_repeats_nothing(
        r in rule(), (anchor, from) in instants(), len in 0i64..40 * 24 * 60, cut in 0i64..=1000,
    ) {
        let zone = anybot_core::Zone::UTC;
        let to = from + len * MIN;
        let mid = from + (to - from) * cut / 1000;
        let all = r.times(zone, anchor, from, to, usize::MAX);
        let (left, right) = (
            r.times(zone, anchor, from, mid, usize::MAX),
            r.times(zone, anchor, mid, to, usize::MAX),
        );
        prop_assert_eq!(all.count, all.kept.len());
        prop_assert_eq!(all.count, left.count + right.count);
        let joined = [left.kept, right.kept].concat();
        prop_assert!(joined == all.kept);
        prop_assert!(all.kept.windows(2).all(|w| w[0] < w[1]));
        prop_assert!(all.kept.iter().all(|t| *t > from && *t <= to));
    }

    // INV-sched-4: every N minutes or hours means exactly N apart, counted from the anchor.
    #[test]
    fn minutes_and_hours_are_spaced_exactly(
        n in 5u32..=300, h in 1u32..=48, minute in 0u32..60, (anchor, after) in instants(),
    ) {
        let m = base(Freq::Minutes, n, String::new());
        let a = m.next_in(&Tz::UTC, anchor, after);
        let a = a.ok_or_else(|| TestCaseError::fail("no minutes time"))?;
        let b = m.next_in(&Tz::UTC, anchor, a).ok_or_else(|| TestCaseError::fail("no second"))?;
        prop_assert_eq!(b - a, i64::from(n) * MIN);
        prop_assert_eq!((a - anchor.div_euclid(MIN) * MIN).rem_euclid(i64::from(n) * MIN), 0);
        let hr = base(Freq::Hours, h, format!("00:{minute:02}"));
        let a = hr.next_in(&Tz::UTC, anchor, after).ok_or_else(|| TestCaseError::fail("no hours time"))?;
        let b = hr.next_in(&Tz::UTC, anchor, a).ok_or_else(|| TestCaseError::fail("no second"))?;
        prop_assert_eq!(b - a, i64::from(h) * 60 * MIN);
    }
}

// ---- the same rules worked out the long way, to compare (days, weeks, months, years) ----

fn weekday(d: Day) -> Weekday {
    [
        Weekday::Mon,
        Weekday::Tue,
        Weekday::Wed,
        Weekday::Thu,
        Weekday::Fri,
        Weekday::Sat,
        Weekday::Sun,
    ][d as usize]
}

fn days_in_month(y: i32, m: u32) -> u32 {
    let first = NaiveDate::from_ymd_opt(y, m, 1).unwrap_or_default();
    let next = if m == 12 {
        NaiveDate::from_ymd_opt(y + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(y, m + 1, 1)
    };
    u32::try_from((next.unwrap_or_default() - first).num_days()).unwrap_or(0)
}

/// The days of a month that fall on `wd`, in order.
fn weekdays_of(y: i32, m: u32, wd: Weekday) -> Vec<u32> {
    (1..=days_in_month(y, m))
        .filter(|d| NaiveDate::from_ymd_opt(y, m, *d).is_some_and(|x| x.weekday() == wd))
        .collect()
}

fn model_matches(r: &Rule, first: NaiveDate, d: NaiveDate) -> bool {
    let n = i64::from(r.every);
    let months =
        i64::from(d.year() - first.year()) * 12 + i64::from(d.month()) - i64::from(first.month());
    match r.freq {
        Freq::Days => (d - first).num_days() % n == 0,
        Freq::Weeks => {
            let monday =
                |x: NaiveDate| x - Duration::days(i64::from(x.weekday().num_days_from_monday()));
            ((monday(d) - monday(first)).num_days() / 7) % n == 0
                && r.days.iter().any(|w| weekday(*w) == d.weekday())
        }
        Freq::Months if months % n != 0 => false,
        Freq::Months => match r.nth {
            Some(nth) => {
                let list = weekdays_of(d.year(), d.month(), weekday(nth.day));
                let want = if nth.week == -1 {
                    list.last().copied()
                } else {
                    list.get(usize::try_from(nth.week - 1).unwrap_or(9))
                        .copied()
                };
                Some(d.day()) == want
            }
            None => d.day() == r.day.unwrap_or(1).min(days_in_month(d.year(), d.month())),
        },
        Freq::Years => {
            i64::from(d.year() - first.year()) % n == 0
                && Some(d.month()) == r.month
                && Some(d.day()) == r.day
        }
        _ => false,
    }
}

/// The first matching day at the rule's time, in UTC, strictly after `after`.
fn model_next(r: &Rule, anchor: i64, after: i64) -> Option<i64> {
    let date = |ms: i64| {
        chrono::Utc
            .timestamp_millis_opt(ms)
            .single()
            .map(|t| t.date_naive())
    };
    let (first, start) = (date(anchor)?, date(after)?);
    let time = NaiveTime::parse_from_str(&r.time, "%H:%M").ok()?;
    (0..366 * 5)
        .map(|i| start + Duration::days(i))
        .filter(|d| model_matches(r, first, *d))
        .map(|d| d.and_time(time).and_utc().timestamp_millis())
        .find(|t| *t > after)
}

fn dated_rule() -> impl Strategy<Value = Rule> {
    prop_oneof![
        (1u32..=40, clock()).prop_map(|(n, t)| base(Freq::Days, n, t)),
        weekly(),
        monthly(),
        yearly(),
    ]
}

proptest! {
    // INV-sched-5: a rule comes round exactly on the days its words say: every N days
    // or weeks from the anchor, the same day of every Nth month (the last one when
    // the month is shorter), the first to fourth or last weekday of a month.
    #[test]
    fn the_next_time_is_the_first_day_the_rule_names(r in dated_rule(), (anchor, after) in instants()) {
        prop_assert_eq!(r.next_in(&Tz::UTC, anchor, after), model_next(&r, anchor, after));
    }
}

proptest! {
    // INV-sched-6: a rule saved as text and read back is the same rule (so the job table's
    // copy of a rule always means what the workflow's does), and a rule the checks
    // accepted is still accepted after the round trip.
    #[test]
    fn a_rule_survives_being_saved_as_text(r in rule(), (anchor, after) in instants()) {
        let text = serde_json::to_string(&r).map_err(|e| TestCaseError::fail(e.to_string()))?;
        let back: Rule = serde_json::from_str(&text).map_err(|e| TestCaseError::fail(e.to_string()))?;
        prop_assert!(back == r);
        prop_assert_eq!(back.next_in(&Tz::UTC, anchor, after), r.next_in(&Tz::UTC, anchor, after));
    }
}
