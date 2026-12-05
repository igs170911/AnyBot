//! Time rules of a scheduled workflow (FR-sch-2, 3): what is wrong with a
//! rule, when it runs next, and every time it came round between two moments.
//! The sums follow the old version's `routines.rs`.

mod days;
#[cfg(test)]
mod tests;

use chrono::{Duration, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike};
use serde::{Deserialize, Serialize};

use crate::error::Invalid;
use days::{day_matches, hour_slots};

/// How far ahead the next time is looked for (FR-sch-3: five years).
const SEARCH_DAYS: i64 = 366 * 5;
/// Shortest repeat of 每 N 分鐘 (FR-sch-2).
pub const MIN_MINUTES: u32 = 5;

/// How often a rule comes round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Freq {
    /// Once, on `date` at `time`.
    Once,
    /// Every N minutes, counted from when the rule was set.
    Minutes,
    /// Every N hours, at the minute of `time`.
    Hours,
    /// Every N days.
    Days,
    /// Every N weeks, on `days` (every workday is Monday to Friday).
    Weeks,
    /// Every N months, on `day` or the `nth` weekday.
    Months,
    /// Every N years, on `month` / `day`.
    Years,
}

/// A day of the week; weeks start on Monday.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Day {
    /// Monday.
    Mo,
    /// Tuesday.
    Tu,
    /// Wednesday.
    We,
    /// Thursday.
    Th,
    /// Friday.
    Fr,
    /// Saturday.
    Sa,
    /// Sunday.
    Su,
}

/// The first … fourth, or last (-1), weekday of a month.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nth {
    /// 1 to 4, or -1 for the last one.
    pub week: i8,
    /// Which weekday.
    pub day: Day,
}

fn one() -> u32 {
    1
}

/// When a scheduled workflow runs (FR-sch-2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    /// How often.
    pub freq: Freq,
    /// Every N of them.
    #[serde(default = "one")]
    pub every: u32,
    /// The clock time, `HH:MM` (only the minute counts for hours).
    #[serde(default)]
    pub time: String,
    /// The day of a once rule, `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// The weekdays of a weekly rule.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub days: Vec<Day>,
    /// The day of the month (monthly, yearly); past the month's end it is
    /// the last day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<u32>,
    /// Instead of `day`: the nth weekday of the month.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nth: Option<Nth>,
    /// The month of a yearly rule, 1 to 12.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month: Option<u32>,
}

/// What happens to times missed while AnyBot was off (FR-sch-8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Missed {
    /// Run once after starting up (the default).
    #[default]
    Once,
    /// Skip them.
    Skip,
}

/// The times a rule came round between two moments.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Times {
    /// The first few of them.
    pub kept: Vec<i64>,
    /// How many there were.
    pub count: usize,
    /// The last one.
    pub last: Option<i64>,
}

/// The time zone clock times are read in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    /// This computer's own (summer time included).
    Here,
    /// A fixed number of seconds east of UTC (tests).
    Fixed(i32),
}

fn parse_time(s: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(s.trim(), "%H:%M").ok()
}

fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

/// A clock time on a day as a moment: a time summer time skips runs an hour
/// later, a time it doubles runs the first time (FR-sch-3).
fn moment<Z: TimeZone>(tz: &Z, local: NaiveDateTime) -> Option<i64> {
    let at = match tz.from_local_datetime(&local) {
        LocalResult::Single(at) | LocalResult::Ambiguous(at, _) => at,
        LocalResult::None => tz
            .from_local_datetime(&(local + Duration::hours(1)))
            .earliest()?,
    };
    Some(at.timestamp_millis())
}

fn local_of<Z: TimeZone>(tz: &Z, ms: i64) -> Option<NaiveDateTime> {
    tz.timestamp_millis_opt(ms)
        .single()
        .map(|t| t.naive_local())
}

impl Rule {
    /// Largest N of each kind, so the sums stay short (as the old version).
    fn most(&self) -> u32 {
        match self.freq {
            Freq::Once => 1,
            Freq::Minutes => 7 * 24 * 60,
            Freq::Hours => 31 * 24,
            Freq::Days => 366,
            Freq::Weeks => 53,
            Freq::Months => 120,
            Freq::Years => 10,
        }
    }

    /// What is wrong with the rule as written, if anything (FR-sch-3).
    pub fn problem(&self) -> Option<Invalid> {
        if self.every == 0 || self.every > self.most() {
            return Some(Invalid::RuleEvery(self.most()));
        }
        if self.freq == Freq::Minutes {
            return (self.every < MIN_MINUTES).then_some(Invalid::RuleTooOften(MIN_MINUTES));
        }
        if parse_time(&self.time).is_none() {
            return Some(Invalid::RuleTime);
        }
        match self.freq {
            Freq::Once if self.date.as_deref().and_then(parse_date).is_none() => {
                Some(Invalid::RuleDate)
            }
            Freq::Weeks if self.days.is_empty() => Some(Invalid::RuleNoDays),
            Freq::Months => match (self.day, self.nth) {
                (Some(d), None) if (1..=31).contains(&d) => None,
                (None, Some(n)) if matches!(n.week, 1..=4 | -1) => None,
                _ => Some(Invalid::RuleDay),
            },
            Freq::Years => {
                let (m, d) = (self.month.unwrap_or(0), self.day.unwrap_or(0));
                // 2024 is a leap year, so 2/29 is a real day
                NaiveDate::from_ymd_opt(2024, m, d)
                    .is_none()
                    .then_some(Invalid::RuleNoSuchDate)
            }
            _ => None,
        }
    }

    /// The first time strictly after `after`; every N counts from `anchor`
    /// (when the rule was set). `None` when there is none within five years.
    pub fn next(&self, zone: Zone, anchor: i64, after: i64) -> Option<i64> {
        match zone {
            Zone::Here => self.next_in(&chrono::Local, anchor, after),
            Zone::Fixed(east) => self.next_in(&chrono::FixedOffset::east_opt(east)?, anchor, after),
        }
    }

    /// [`Rule::next`] in any time zone.
    pub fn next_in<Z: TimeZone>(&self, tz: &Z, anchor: i64, after: i64) -> Option<i64> {
        if self.problem().is_some() {
            return None;
        }
        let n = i64::from(self.every.max(1));
        match self.freq {
            Freq::Minutes => {
                let start = anchor - anchor.rem_euclid(60_000);
                let step = n * 60_000;
                let k = ((after - start).div_euclid(step) + 1).max(1);
                Some(start + k * step)
            }
            Freq::Hours => {
                let minute = i64::from(parse_time(&self.time)?.minute());
                hour_slots(n, local_of(tz, anchor)?, local_of(tz, after)?)
                    .filter_map(|slot| moment(tz, slot + Duration::minutes(minute)))
                    .find(|t| *t > after)
            }
            Freq::Once => {
                let local = parse_date(self.date.as_deref()?)?.and_time(parse_time(&self.time)?);
                moment(tz, local).filter(|t| *t > after)
            }
            _ => self.next_day(tz, anchor, after),
        }
    }

    fn next_day<Z: TimeZone>(&self, tz: &Z, anchor: i64, after: i64) -> Option<i64> {
        let time = parse_time(&self.time)?;
        let first = local_of(tz, anchor)?.date();
        let start = local_of(tz, after)?.date();
        (0..SEARCH_DAYS)
            .map(|i| start + Duration::days(i))
            .filter(|d| day_matches(self, first, *d))
            .filter_map(|d| moment(tz, d.and_time(time)))
            .find(|t| *t > after)
    }

    /// Whether the rule would never come round again after `now` (a once
    /// rule in the past): such a rule is not saved (FR-sch-3).
    pub fn never(&self, zone: Zone, now: i64) -> bool {
        self.next(zone, now, now).is_none()
    }

    /// The times after `from` up to and including `to`: the first `keep` of
    /// them, how many there were, and the last one.
    pub fn times(&self, zone: Zone, anchor: i64, from: i64, to: i64, keep: usize) -> Times {
        let (mut out, mut count, mut at) = (Vec::new(), 0, from);
        while let Some(t) = self.next(zone, anchor, at) {
            if t > to {
                break;
            }
            if out.len() < keep {
                out.push(t);
            }
            count += 1;
            at = t;
        }
        Times {
            kept: out,
            count,
            last: (count > 0).then_some(at),
        }
    }
}
