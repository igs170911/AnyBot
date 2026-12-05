//! Which days a rule comes round on, and the hour slots of an hourly rule,
//! counted on the local wall clock (as the old version's `day_matches`).

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike, Weekday};

use super::{Day, Freq, Nth, Rule};

fn weekday(d: Day) -> Weekday {
    match d {
        Day::Mo => Weekday::Mon,
        Day::Tu => Weekday::Tue,
        Day::We => Weekday::Wed,
        Day::Th => Weekday::Thu,
        Day::Fr => Weekday::Fri,
        Day::Sa => Weekday::Sat,
        Day::Su => Weekday::Sun,
    }
}

fn months_between(a: NaiveDate, b: NaiveDate) -> i64 {
    i64::from(b.year() - a.year()) * 12 + i64::from(b.month()) - i64::from(a.month())
}

fn last_of_month(d: NaiveDate) -> bool {
    (d + Duration::days(1)).month() != d.month()
}

fn nth_matches(d: NaiveDate, n: Nth) -> bool {
    if d.weekday() != weekday(n.day) {
        return false;
    }
    if n.week < 0 {
        return (d + Duration::days(7)).month() != d.month();
    }
    i64::from((d.day() - 1) / 7 + 1) == i64::from(n.week)
}

/// A day past the month's end runs on its last day (FR-sch-3).
fn month_day_matches(d: NaiveDate, want: u32) -> bool {
    d.day() == want || (last_of_month(d) && d.day() < want)
}

/// Whether the rule comes round on day `d`; every N counts from `first`.
pub(super) fn day_matches(r: &Rule, first: NaiveDate, d: NaiveDate) -> bool {
    let n = i64::from(r.every.max(1));
    match r.freq {
        Freq::Days => (d - first).num_days().rem_euclid(n) == 0,
        Freq::Weeks => {
            let week0 = first - Duration::days(i64::from(first.weekday().num_days_from_monday()));
            let weeks = (d - week0).num_days().div_euclid(7);
            weeks.rem_euclid(n) == 0 && r.days.iter().any(|w| weekday(*w) == d.weekday())
        }
        Freq::Months => {
            months_between(first, d).rem_euclid(n) == 0
                && match (r.nth, r.day) {
                    (Some(w), _) => nth_matches(d, w),
                    (None, day) => month_day_matches(d, day.unwrap_or(1)),
                }
        }
        Freq::Years => {
            // as the old version: 2/29 comes round in leap years only
            i64::from(d.year() - first.year()).rem_euclid(n) == 0
                && d.month() == r.month.unwrap_or(1)
                && d.day() == r.day.unwrap_or(1)
        }
        Freq::Once | Freq::Minutes | Freq::Hours => false,
    }
}

/// The local hour slots of an every-N-hours rule from the hour of `after`
/// on, counted from the hour of `anchor` (a few more than N, so one is found
/// whatever summer time does).
pub(super) fn hour_slots(
    n: i64,
    anchor: NaiveDateTime,
    after: NaiveDateTime,
) -> impl Iterator<Item = NaiveDateTime> {
    let hour = |t: NaiveDateTime| t.date().and_hms_opt(t.hour(), 0, 0).unwrap_or(t);
    let (first, start) = (hour(anchor), hour(after));
    (0..(n * 3 + 4))
        .map(move |step| start + Duration::hours(step))
        .filter(move |slot| (*slot - first).num_hours().rem_euclid(n) == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn the_last_weekday_and_a_day_past_the_month_end() {
        let last_fri = Nth {
            week: -1,
            day: Day::Fr,
        };
        assert!(nth_matches(d(2026, 11, 27), last_fri));
        assert!(!nth_matches(d(2026, 11, 20), last_fri));
        assert!(month_day_matches(d(2026, 11, 30), 31));
        assert!(!month_day_matches(d(2026, 11, 29), 31));
        assert!(month_day_matches(d(2026, 12, 31), 31));
    }

    #[test]
    fn hour_slots_keep_every_n_from_the_anchor() {
        let at = |h| d(2026, 11, 3).and_hms_opt(h, 40, 0).unwrap();
        let slots: Vec<_> = hour_slots(3, at(8), at(9))
            .take(2)
            .map(|s| s.hour())
            .collect();
        assert_eq!(slots, vec![11, 14]);
    }
}
