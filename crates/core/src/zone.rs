//! The time zone every local date and clock time is read in (FR-set-14): one
//! type, so the Bot's "today", the journal, the timers and the backups agree.

use std::str::FromStr;

use chrono::{Datelike, Offset, TimeZone, Timelike};
use chrono_tz::Tz;

/// One IANA time zone, e.g. `Asia/Taipei`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zone(Tz);

impl Zone {
    /// Coordinated Universal Time.
    pub const UTC: Self = Self(Tz::UTC);

    /// The zone of an IANA name; `None` for a name that is not one.
    pub fn named(name: &str) -> Option<Self> {
        Tz::from_str(name).ok().map(Self)
    }

    /// The IANA name.
    pub fn name(&self) -> &'static str {
        self.0.name()
    }

    /// The zone as chrono reads it (for sums in any time zone).
    pub fn tz(&self) -> Tz {
        self.0
    }

    /// How many seconds the clock here is ahead of UTC at `ms`.
    pub fn offset_secs(&self, ms: i64) -> i64 {
        self.0
            .timestamp_millis_opt(ms)
            .single()
            .map_or(0, |t| i64::from(t.offset().fix().local_minus_utc()))
    }

    /// `ms` since the epoch as milliseconds on the clock here.
    pub fn local_ms(&self, ms: i64) -> i64 {
        ms + self.offset_secs(ms) * 1000
    }

    /// The day `ms` falls on here, counted from 1970-01-01.
    pub fn day(&self, ms: i64) -> i64 {
        self.local_ms(ms).div_euclid(86_400_000)
    }

    /// The hour of the day (0 to 23) here at `ms`.
    pub fn hour(&self, ms: i64) -> u32 {
        self.0
            .timestamp_millis_opt(ms)
            .single()
            .map_or(0, |t| t.hour())
    }

    /// `ms` written with a chrono pattern (`%Y-%m-%d %H:%M`) on the clock here.
    pub fn format(&self, ms: i64, pattern: &str) -> String {
        self.0
            .timestamp_millis_opt(ms)
            .single()
            .map(|t| t.format(pattern).to_string())
            .unwrap_or_default()
    }

    /// `YYYY-MM-DD` here.
    pub fn date(&self, ms: i64) -> String {
        self.format(ms, "%Y-%m-%d")
    }

    /// `YYYY-MM-DD HH:MM` here.
    pub fn minute(&self, ms: i64) -> String {
        self.format(ms, "%Y-%m-%d %H:%M")
    }

    /// `HH:MM` here.
    pub fn hhmm(&self, ms: i64) -> String {
        self.format(ms, "%H:%M")
    }

    /// ISO weekday number here: `1` = Monday through `7` = Sunday.
    pub fn weekday_num(&self, ms: i64) -> u8 {
        self.0.timestamp_millis_opt(ms).single().map_or(0, |t| {
            u8::try_from(t.weekday().number_from_monday()).unwrap_or(0)
        })
    }

    /// `UTC+08:00` (or `UTC-04:30`) at `ms`.
    pub fn utc_offset(&self, ms: i64) -> String {
        let s = self.offset_secs(ms);
        let sign = if s < 0 { '-' } else { '+' };
        let a = s.abs();
        format!("UTC{sign}{:02}:{:02}", a / 3600, a % 3600 / 60)
    }

    /// Every name a zone can be picked by, A to Z.
    pub fn names() -> Vec<&'static str> {
        let mut out: Vec<&'static str> = chrono_tz::TZ_VARIANTS.iter().map(|t| t.name()).collect();
        out.sort_unstable();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-06 23:30 UTC.
    const LATE: i64 = 1_796_599_800_000;

    #[test]
    fn taipei_is_already_the_next_day() {
        let tp = Zone::named("Asia/Taipei").unwrap();
        assert_eq!(tp.date(LATE), "2026-12-07");
        assert_eq!(tp.minute(LATE), "2026-12-07 07:30");
        assert_eq!(tp.hhmm(LATE), "07:30");
        assert_eq!(tp.weekday_num(LATE), 1);
        assert_eq!(Zone::UTC.date(LATE), "2026-12-06");
        assert_eq!(Zone::UTC.weekday_num(LATE), 7);
        assert_eq!(tp.day(LATE), Zone::UTC.day(LATE) + 1);
        assert_eq!(tp.hour(LATE), 7);
        assert_eq!(tp.utc_offset(LATE), "UTC+08:00");
        assert_eq!(tp.name(), "Asia/Taipei");
    }

    #[test]
    fn summer_time_and_negative_offsets() {
        let ny = Zone::named("America/New_York").unwrap();
        assert_eq!(ny.utc_offset(LATE), "UTC-05:00");
        // 2026-07-01 12:00 UTC is summer in New York
        assert_eq!(ny.utc_offset(1_782_907_200_000), "UTC-04:00");
        let kolkata = Zone::named("Asia/Kolkata").unwrap();
        assert_eq!(kolkata.utc_offset(LATE), "UTC+05:30");
        assert_eq!(kolkata.local_ms(0), 19_800_000);
    }

    #[test]
    fn a_misspelt_name_is_no_zone() {
        assert!(Zone::named("Asia/Taipe").is_none());
        assert!(Zone::named("").is_none());
        let names = Zone::names();
        assert!(names.contains(&"Asia/Taipei") && names.contains(&"UTC"));
        assert!(names.windows(2).all(|w| w[0] <= w[1]));
    }
}
