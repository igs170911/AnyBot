//! The scoreboard (M4-29): every run of a scenario adds one line to
//! `target/computer-eval/scoreboard.jsonl` (when, which, how many steps and how many worked, whether it
//! passed, how many times a person stepped in, the time, how many tool calls), and `scoreboard.md` is
//! written again from all of them: per scenario how often it passed, the last run and the one before,
//! and what changed. A run is either scripted (no model: the tool calls are the `computer` calls made) or driven by a
//! real model through a real agent turn (#585, `brain` is the model's name); each brain has its own row.

use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::harness::Row;

/// One run of one scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub at: String,
    pub scenario: String,
    /// What decided the steps: `scripted`, or the name of the model.
    #[serde(default = "scripted")]
    pub brain: String,
    /// Steps the Bot did (a person's are not counted).
    pub steps: usize,
    pub ok_steps: usize,
    pub passed: bool,
    /// How many times a person had to do something.
    pub person: usize,
    pub total_ms: u128,
    pub tool_calls: usize,
    pub median_ms: u128,
    /// Per phase of the tool, over the steps that have a timing: the middle and the sum, in microseconds.
    #[serde(default)]
    pub phases: Vec<Phase>,
    /// Element reads per step: the middle and the most.
    #[serde(default)]
    pub reads_median: u32,
    #[serde(default)]
    pub reads_max: u32,
}

/// One phase of the steps of a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Phase {
    pub name: String,
    pub median_us: u128,
    pub sum_us: u128,
}

/// The phases of a step's timing as the rows keep them (microseconds).
pub fn micros(t: Option<anybot_screen::Timing>) -> Vec<(String, u128)> {
    t.map_or_else(Vec::new, |t| {
        t.parts()
            .into_iter()
            .map(|(n, d)| (n.to_owned(), d.as_micros()))
            .collect()
    })
}

/// The middle and the sum of each phase over the steps that were timed, in the order the steps gave them.
fn phases_of(bot: &[&Row]) -> Vec<Phase> {
    let timed: Vec<&&Row> = bot.iter().filter(|r| !r.phases.is_empty()).collect();
    let Some(first) = timed.first() else {
        return Vec::new();
    };
    (0..first.phases.len())
        .map(|i| {
            let mut us: Vec<u128> = timed
                .iter()
                .filter_map(|r| r.phases.get(i).map(|p| p.1))
                .collect();
            us.sort_unstable();
            Phase {
                name: first.phases[i].0.clone(),
                median_us: us.get(us.len() / 2).copied().unwrap_or(0),
                sum_us: us.iter().sum(),
            }
        })
        .collect()
}

fn scripted() -> String {
    "scripted".to_owned()
}

/// The run that these rows make.
pub fn of_rows(scenario: &str, at: &str, rows: &[Row]) -> Run {
    let bot: Vec<&Row> = rows.iter().filter(|r| r.action != "person").collect();
    let mut ms: Vec<u128> = bot.iter().map(|r| r.ms).collect();
    ms.sort_unstable();
    // a step that had to look first and press again made three calls
    let mut reads: Vec<u32> = bot
        .iter()
        .filter(|r| !r.phases.is_empty())
        .map(|r| r.reads)
        .collect();
    reads.sort_unstable();
    let again = bot
        .iter()
        .filter(|r| r.note.contains("pressed again"))
        .count();
    Run {
        at: at.to_owned(),
        scenario: scenario.to_owned(),
        brain: scripted(),
        steps: bot.len(),
        ok_steps: bot.iter().filter(|r| r.ok).count(),
        passed: rows.iter().all(|r| r.ok),
        person: rows.len() - bot.len(),
        total_ms: rows.iter().map(|r| r.ms).sum(),
        tool_calls: bot.len() + 2 * again,
        median_ms: ms.get(ms.len() / 2).copied().unwrap_or(0),
        phases: phases_of(&bot),
        reads_median: reads.get(reads.len() / 2).copied().unwrap_or(0),
        reads_max: reads.last().copied().unwrap_or(0),
    }
}

fn signed(now: u128, before: u128) -> String {
    let d = i128::try_from(now).unwrap_or(0) - i128::try_from(before).unwrap_or(0);
    if d > 0 {
        format!("+{d}")
    } else {
        d.to_string()
    }
}

fn line(r: &Run) -> String {
    format!(
        "{} {}/{} steps, person {}, {} ms, {} calls, median {} ms",
        if r.passed { "pass" } else { "FAIL" },
        r.ok_steps,
        r.steps,
        r.person,
        r.total_ms,
        r.tool_calls,
        r.median_ms
    )
}

/// Where the time of the last run of each scenario went: per phase the middle and the sum of the steps (ms) and its share.
fn phase_table(runs: &[Run]) -> String {
    let mut md = String::new();
    let mut seen: Vec<(&str, &str)> = Vec::new();
    for r in runs.iter().rev().filter(|r| !r.phases.is_empty()) {
        if seen.contains(&(r.scenario.as_str(), r.brain.as_str())) {
            continue;
        }
        seen.push((r.scenario.as_str(), r.brain.as_str()));
        let all: u128 = r.phases.iter().map(|p| p.sum_us).sum::<u128>().max(1);
        md.push_str(&format!(
            "\n{} ({}), element reads per step: median {}, most {}\n\nphase | median ms | sum ms | share\n\n|---|---|---|---|\n",
            r.scenario, r.brain, r.reads_median, r.reads_max
        ));
        for p in &r.phases {
            md.push_str(&format!(
                "| {} | {:.1} | {:.1} | {}% |\n",
                p.name,
                p.median_us as f64 / 1000.0,
                p.sum_us as f64 / 1000.0,
                p.sum_us * 100 / all
            ));
        }
    }
    md
}

/// The Markdown page of all runs, oldest first.
pub fn table(runs: &[Run]) -> String {
    let mut md = String::from(
        "# Computer evaluation scoreboard\n\nOne row per scenario: how many runs passed, the last run, the one before, and the change (time in ms, tool calls, person stepping in; negative is better).\n\n| scenario | brain | runs | passed | rate | last | before | change |\n|---|---|---|---|---|---|---|---|\n",
    );
    let mut names: Vec<(&str, &str)> = runs
        .iter()
        .map(|r| (r.scenario.as_str(), r.brain.as_str()))
        .collect();
    names.sort_unstable();
    names.dedup();
    for (name, brain) in names {
        let of: Vec<&Run> = runs
            .iter()
            .filter(|r| r.scenario == name && r.brain == brain)
            .collect();
        let passed = of.iter().filter(|r| r.passed).count();
        let last = of[of.len() - 1];
        let before = of.len().checked_sub(2).map(|i| of[i]);
        let change = before.map_or(String::new(), |b| {
            format!(
                "{} ms, {} calls, {} person",
                signed(last.total_ms, b.total_ms),
                signed(last.tool_calls as u128, b.tool_calls as u128),
                signed(last.person as u128, b.person as u128)
            )
        });
        md.push_str(&format!(
            "| {name} | {brain} | {} | {passed} | {}% | {} ({}) | {} | {change} |\n",
            of.len(),
            passed * 100 / of.len(),
            line(last),
            last.at,
            before.map_or(String::new(), |b| format!("{} ({})", line(b), b.at)),
        ));
    }
    md.push_str(&phase_table(runs));
    let passed = runs.iter().filter(|r| r.passed).count();
    md.push_str(&format!(
        "\nAll runs: {passed} of {} passed; a person stepped in {} times.\n",
        runs.len(),
        runs.iter().map(|r| r.person).sum::<usize>()
    ));
    md
}

/// Add `run` to the scoreboard in `root` and write the page again.
pub fn record(root: &Path, run: &Run) {
    let file = root.join("scoreboard.jsonl");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
        && let Ok(text) = serde_json::to_string(run)
    {
        let _ = writeln!(f, "{text}");
    }
    let runs: Vec<Run> = std::fs::read_to_string(&file)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    let _ = std::fs::write(root.join("scoreboard.md"), table(&runs));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(action: &str, ok: bool, ms: u128, note: &str) -> Row {
        Row {
            n: 1,
            label: "x".into(),
            action: action.into(),
            ok,
            ms,
            cua: Vec::new(),
            guard_ms: 0,
            press_ms: 0,
            phases: Vec::new(),
            reads: 0,
            note: note.into(),
            shot: String::new(),
        }
    }

    // M4-29.4
    #[test]
    fn a_run_counts_the_person_apart_and_two_runs_are_compared() {
        let rows = [
            row("click", true, 300, ""),
            row("type", true, 900, "looked first and pressed again"),
            row("person", true, 2000, ""),
        ];
        let first = of_rows("signup", "1205-1000", &rows);
        assert_eq!(
            (first.steps, first.person, first.tool_calls, first.total_ms),
            (2, 1, 4, 3200)
        );
        assert!(first.passed);
        let second = of_rows("signup", "1205-1100", &[row("click", false, 200, "no")]);
        let md = table(&[first, second]);
        assert!(
            md.contains("| signup | scripted | 2 | 1 | 50% | FAIL 0/1"),
            "{md}"
        );
        assert!(md.contains("-3000 ms, -3 calls, -1 person"), "{md}");
    }

    // M6-polish.1
    #[test]
    fn a_run_reports_the_middle_and_the_sum_of_each_phase() {
        let timed = |a: u128, b: u128| {
            let mut r = row("click", true, 1, "");
            r.phases = vec![("send".to_owned(), a), ("other".to_owned(), b)];
            r
        };
        let mut rows = [
            timed(100, 1),
            timed(300, 2),
            timed(200, 3),
            row("person", true, 5, ""),
        ];
        for (r, n) in rows.iter_mut().zip([2, 4, 2]) {
            r.reads = n;
        }
        let run = of_rows("x", "now", &rows);
        let got: Vec<(&str, u128, u128)> = run
            .phases
            .iter()
            .map(|p| (p.name.as_str(), p.median_us, p.sum_us))
            .collect();
        assert_eq!(got, [("send", 200, 600), ("other", 2, 6)]);
        assert_eq!((run.reads_median, run.reads_max), (2, 4));
        let md = table(&[run]);
        assert!(md.contains("| send | 0.2 | 0.6 | 99% |"), "{md}");
    }

    // M4-29.4
    #[test]
    fn the_scoreboard_files_grow_by_one_line_a_run() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/computer-eval-tests")
            .join(format!("scoreboard-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let run = of_rows("a", "now", &[row("key", true, 10, "")]);
        record(&dir, &run);
        record(&dir, &run);
        let lines = std::fs::read_to_string(dir.join("scoreboard.jsonl")).unwrap();
        assert_eq!(lines.lines().count(), 2);
        let md = std::fs::read_to_string(dir.join("scoreboard.md")).unwrap();
        assert!(md.contains("| a | scripted | 2 | 2 | 100% |"), "{md}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
