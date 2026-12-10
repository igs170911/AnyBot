//! What the work notes say about a goal: the 「目標：」 item, and the plan's 「計畫目標：」 item that the person's
//! approval turns into it. The notes are the model's own Markdown checklist (`- [ ] …`, `- [x] …`).

use crate::goal_words::{CRITERION_PREFIX, GOAL_PREFIX, PLAN_GOAL_PREFIX, SKIP_PREFIX};
use crate::verify_words::VERIFIED_MARK;

/// One line of the notes as an item: whether it is a checkbox, whether it is ticked, and its words.
struct Line<'a> {
    checkbox: bool,
    ticked: bool,
    text: &'a str,
}

fn line(raw: &str) -> Line<'_> {
    let t = raw.trim();
    let t = t
        .strip_prefix("- ")
        .or_else(|| t.strip_prefix("* "))
        .map_or(t, str::trim_start);
    for (mark, ticked) in [("[ ]", false), ("[x]", true), ("[X]", true)] {
        if let Some(rest) = t.strip_prefix(mark) {
            return Line {
                checkbox: true,
                ticked,
                text: rest.trim(),
            };
        }
    }
    Line {
        checkbox: false,
        ticked: false,
        text: t,
    }
}

fn after<'a>(text: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    prefixes
        .iter()
        .find_map(|p| text.strip_prefix(p))
        .map(str::trim)
}

/// The goal of the notes: its words and whether it is ticked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Goal {
    pub text: String,
    pub ticked: bool,
    /// The check passed it (the engine marked it so).
    pub verified: bool,
}

/// The first checkbox item that starts with 「目標：」.
pub(crate) fn goal(notes: &str) -> Option<Goal> {
    notes.lines().map(line).find_map(|l| {
        let text = after(l.text, &GOAL_PREFIX).filter(|_| l.checkbox)?;
        let verified = text.ends_with(VERIFIED_MARK);
        let text = text.trim_end_matches(VERIFIED_MARK).trim_end();
        Some(Goal {
            text: text.to_owned(),
            ticked: l.ticked,
            verified,
        })
    })
}

/// What the notes say about the work to the goal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Sheet {
    pub goal: Option<Goal>,
    /// 「驗收：…」: what must be seen as proof.
    pub criteria: Vec<String>,
    /// 「不做：…」: what is not part of the work.
    pub skip: Vec<String>,
    /// The steps not ticked yet (other than the goal and the criteria), in order.
    pub open: Vec<String>,
}

/// Read the notes.
pub(crate) fn sheet(notes: &str) -> Sheet {
    let mut out = Sheet {
        goal: goal(notes),
        ..Sheet::default()
    };
    for l in notes.lines().map(line).filter(|l| !l.text.is_empty()) {
        if let Some(c) = after(l.text, &CRITERION_PREFIX) {
            out.criteria.push(c.to_owned());
        } else if let Some(s) = after(l.text, &SKIP_PREFIX) {
            out.skip.push(s.to_owned());
        } else if l.checkbox && !l.ticked && after(l.text, &GOAL_PREFIX).is_none() {
            out.open.push(l.text.to_owned());
        }
    }
    out
}

/// The notes with the goal item ticked or not, and marked as passed by the check or not; `None` when there is
/// no goal item or it already is so.
pub(crate) fn set_goal(notes: &str, ticked: bool, verified: bool) -> Option<String> {
    let mut done = false;
    let mut changed = false;
    let out: Vec<String> = notes
        .lines()
        .map(|raw| {
            let l = line(raw);
            let Some(text) = after(l.text, &GOAL_PREFIX).filter(|_| l.checkbox && !done) else {
                return raw.to_owned();
            };
            done = true;
            let text = text.trim_end_matches(VERIFIED_MARK).trim_end();
            let indent = &raw[..raw.len() - raw.trim_start().len()];
            let mark = if ticked { "x" } else { " " };
            let tail = if verified { VERIFIED_MARK } else { "" };
            let new = format!("{indent}- [{mark}] {}{text}{tail}", GOAL_PREFIX[0]);
            changed |= new != raw;
            new
        })
        .collect();
    changed.then(|| out.join("\n"))
}

/// The notes with the plan's 「計畫目標：」 turned into 「目標：」, or `None` when the notes hold no plan goal.
pub(crate) fn approve_plan(notes: &str) -> Option<String> {
    let mut changed = false;
    let out: Vec<String> = notes
        .lines()
        .map(|raw| {
            let l = line(raw);
            match PLAN_GOAL_PREFIX.iter().find(|p| l.text.starts_with(*p)) {
                Some(p) if l.checkbox => {
                    changed = true;
                    raw.replacen(p, GOAL_PREFIX[0], 1)
                }
                _ => raw.to_owned(),
            }
        })
        .collect();
    changed.then(|| out.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_goal_is_the_first_checkbox_that_starts_with_the_goal_word() {
        let g = goal("- [x] 先看\n- [ ] 目標：IG 改好\n- [ ] 目標：別的").unwrap();
        assert_eq!((g.text.as_str(), g.ticked), ("IG 改好", false));
        assert!(goal("* [X] 目標: 做完").unwrap().ticked);
        assert!(goal("目標：沒有勾選框").is_none());
        assert!(goal("- [ ] 找目標：x").is_none());
    }

    #[test]
    fn the_sheet_parts_the_criteria_what_is_not_done_and_the_open_steps() {
        let notes = "- [ ] 目標：簡介改好\n- [ ] 驗收：IG 頁面截圖上是新簡介\n- [x] 驗收條件：FB 也是\n不做：不改頭像\n- [x] 打開 IG\n- [ ] 改 FB\n- [ ] 截圖";
        let s = sheet(notes);
        assert_eq!(s.goal.unwrap().text, "簡介改好");
        assert_eq!(s.criteria, ["IG 頁面截圖上是新簡介", "FB 也是"]);
        assert_eq!(s.skip, ["不改頭像"]);
        assert_eq!(s.open, ["改 FB", "截圖"]);
    }

    #[test]
    fn the_engine_ticks_unticks_and_marks_the_goal() {
        let notes = "- [ ] 先看\n  - [x] 目標：簡介改好\n- [ ] 目標：第二個";
        let open = set_goal(notes, false, false).unwrap();
        assert_eq!(
            open,
            "- [ ] 先看\n  - [ ] 目標：簡介改好\n- [ ] 目標：第二個"
        );
        let passed = set_goal(&open, true, true).unwrap();
        let g = goal(&passed).unwrap();
        assert!(g.ticked && g.verified && g.text == "簡介改好", "{passed}");
        assert!(set_goal(&passed, true, true).is_none(), "nothing to change");
        assert!(set_goal("- [ ] 沒有目標", true, false).is_none());
    }

    #[test]
    fn approving_turns_the_plan_goal_into_the_goal() {
        let notes = "- [ ] 計畫目標：官網改版\n- [ ] 驗收：首頁有新標題";
        let got = approve_plan(notes).unwrap();
        assert!(got.starts_with("- [ ] 目標：官網改版"), "{got}");
        assert_eq!(goal(&got).unwrap().text, "官網改版");
        assert!(approve_plan("- [ ] 目標：已經是目標").is_none());
    }
}
