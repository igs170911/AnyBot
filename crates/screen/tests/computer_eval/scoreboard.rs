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
