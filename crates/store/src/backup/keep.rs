//! Which backups are kept: the newest of each of the last 7 days that have
//! one (every one of the newest day, so a backup made by hand is not lost to
//! the next one that day), then the newest of each of the 4 weeks before
//! them (FR-set-22).

use super::BackupInfo;

/// Days kept, one backup each.
pub const DAYS_KEPT: usize = 7;
/// Weeks kept after the days, one backup each.
pub const WEEKS_KEPT: usize = 4;

/// The week (Monday to Sunday) of a day number counted from 1970-01-01, a Thursday.
fn week_of(day: i64) -> i64 {
    (day + 3).div_euclid(7)
}

/// The backups to keep, newest first, each with whether it is kept as a
/// week's (「（週）」). `all` is newest first; `day_of` gives the local day.
pub fn kept(all: &[BackupInfo], day_of: &dyn Fn(i64) -> i64) -> Vec<(BackupInfo, bool)> {
    let mut out: Vec<(BackupInfo, bool)> = Vec::new();
    let mut days: Vec<i64> = Vec::new();
    let mut weeks: Vec<i64> = Vec::new();
    for b in all {
        let day = day_of(b.at_ms);
        if days.len() < DAYS_KEPT {
            if !days.contains(&day) {
                days.push(day);
                out.push((b.clone(), false));
            } else if days.len() == 1 {
                out.push((b.clone(), false));
            }
            continue;
        }
        let oldest_day = days.last().copied().unwrap_or(day);
        let week = week_of(day);
        let covered = weeks.contains(&week) || days.iter().any(|d| week_of(*d) == week);
        if day >= oldest_day || covered || weeks.len() >= WEEKS_KEPT {
            continue;
        }
        weeks.push(week);
        out.push((b.clone(), true));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const DAY: i64 = 86_400_000;

    fn b(day: i64, hour: i64) -> BackupInfo {
        BackupInfo {
            path: PathBuf::from(format!("{day}-{hour}.db")),
            name: format!("{day}-{hour}"),
            at_ms: day * DAY + hour * 3_600_000,
            bytes: 1,
        }
    }

    // FR-set-22
    #[test]
    fn seven_days_then_four_weeks() {
        // backups every day for 60 days, two on the newest day; day 94 is a Sunday
        let mut all: Vec<BackupInfo> = (40..=100).rev().map(|d| b(d, 4)).collect();
        all.insert(0, b(100, 9));
        let keep = kept(&all, &|ms| ms.div_euclid(DAY));
        let days: Vec<_> = keep
            .iter()
            .filter(|(_, w)| !w)
            .map(|(x, _)| x.name.clone())
            .collect();
        assert_eq!(
            days,
            [
                "100-9", "100-4", "99-4", "98-4", "97-4", "96-4", "95-4", "94-4"
            ]
        );
        let weeks: Vec<_> = keep
            .iter()
            .filter(|(_, w)| *w)
            .map(|(x, _)| x.at_ms / DAY)
            .collect();
        // the Sundays of the four weeks before the week of day 94
        assert_eq!(weeks, [87, 80, 73, 66]);
        assert_eq!(keep.len(), DAYS_KEPT + 1 + WEEKS_KEPT);
    }

    #[test]
    fn few_backups_are_all_kept() {
        let all = vec![b(10, 4), b(8, 4), b(1, 4)];
        let keep = kept(&all, &|ms| ms.div_euclid(DAY));
        assert_eq!(keep.len(), 3);
        assert!(keep.iter().all(|(_, w)| !w));
    }

    use proptest::prelude::*;

    fn newest_first(mut times: Vec<i64>) -> Vec<BackupInfo> {
        times.sort_unstable_by(|a, b| b.cmp(a));
        times
            .into_iter()
            .enumerate()
            .map(|(n, at_ms)| BackupInfo {
                path: PathBuf::from(format!("{n}.db")),
                name: format!("{n}"),
                at_ms,
                bytes: 1,
            })
            .collect()
    }

    proptest! {
        // INV-purge-1: whatever the backups are, the newest one is kept, what is kept is some
        // of them in the same order, and each of the last 7 days that has one keeps its newest.
        #[test]
        fn the_newest_backups_are_never_pruned(times in prop::collection::vec(0i64..300 * DAY, 1..80)) {
            let all = newest_first(times);
            let keep = kept(&all, &|ms| ms.div_euclid(DAY));
            prop_assert_eq!(&keep[0].0, &all[0]);
            let names: Vec<usize> = keep.iter().filter_map(|(k, _)| all.iter().position(|a| a == k)).collect();
            prop_assert_eq!(names.len(), keep.len());
            prop_assert!(names.windows(2).all(|w| w[0] < w[1]));
            let mut days: Vec<i64> = all.iter().map(|b| b.at_ms.div_euclid(DAY)).collect();
            days.dedup();
            for day in days.iter().take(DAYS_KEPT) {
                let newest = all.iter().find(|b| b.at_ms.div_euclid(DAY) == *day);
                prop_assert!(keep.iter().any(|(k, _)| Some(k) == newest), "day {day} lost its newest");
            }
        }

        // INV-purge-2: the pruned set stays small: at most one backup per older day and per week,
        // 7 days and 4 weeks (every backup of the newest day aside).
        #[test]
        fn pruning_keeps_one_per_day_and_week_and_no_more(times in prop::collection::vec(0i64..300 * DAY, 1..120)) {
            let all = newest_first(times);
            let keep = kept(&all, &|ms| ms.div_euclid(DAY));
            let newest_day = all[0].at_ms.div_euclid(DAY);
            let on_newest = keep.iter().filter(|(k, w)| !w && k.at_ms.div_euclid(DAY) == newest_day).count();
            let mut day_list: Vec<i64> = keep.iter().filter(|(_, w)| !w).map(|(k, _)| k.at_ms.div_euclid(DAY)).filter(|d| *d != newest_day).collect();
            let before = day_list.len();
            day_list.dedup();
            prop_assert_eq!(before, day_list.len(), "two backups of one older day");
            let weeks: Vec<i64> = keep.iter().filter(|(_, w)| *w).map(|(k, _)| week_of(k.at_ms.div_euclid(DAY))).collect();
            let uniq: std::collections::HashSet<_> = weeks.iter().collect();
            prop_assert_eq!(uniq.len(), weeks.len());
            prop_assert!(weeks.len() <= WEEKS_KEPT);
            prop_assert!(keep.len() <= on_newest + DAYS_KEPT - 1 + WEEKS_KEPT);
        }

        // INV-purge-3: pruning what was already pruned removes nothing more.
        #[test]
        fn pruning_twice_is_the_same_as_once(times in prop::collection::vec(0i64..300 * DAY, 1..80)) {
            let all = newest_first(times);
            let once: Vec<BackupInfo> = kept(&all, &|ms| ms.div_euclid(DAY)).into_iter().map(|(k, _)| k).collect();
            let twice: Vec<BackupInfo> = kept(&once, &|ms| ms.div_euclid(DAY)).into_iter().map(|(k, _)| k).collect();
            prop_assert_eq!(once, twice);
        }
    }
}
