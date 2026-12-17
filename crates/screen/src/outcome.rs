//! What an action tells the model (#538, #585): what was done, whether the program in front or its window changed, and
//! what came, went and changed on the screen, with the numbers to use next; the whole list when the window or the page
//! changed. Every action, alone or a step of a batch, says it in this one way; a model that sees gets the picture after
//! it too (`observe`, #697).

use crate::backend::App;
use crate::frame::Frame;
use crate::report::{change_lines, element_lines};
use crate::screen::Seen;
use crate::words;

/// More elements than this coming and going at once is a new page: the whole list is given.
const NEW_PAGE: usize = 10;

/// The result of one action.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    /// What was done, as the model reads it (`已經…。`).
    pub what: String,
    /// The program in front when the Bot last saw the screen, and now.
    pub before: Option<App>,
    pub now: Option<App>,
    /// Whether the screen looks different than just before the action; `None` when that cannot be told.
    pub moved: Option<bool>,
    /// Text the action typed into a field that the look after it did not find there (#564): the action counts as failed.
    pub missed: Option<String>,
    /// What came, went and changed, with numbers, and what else the look found to say (a code to hand over).
    pub changes: Vec<String>,
    /// The whole numbered list, when the window or the page changed.
    pub list: Option<String>,
}

/// The outcome of an action from the look after it: `before` is the screen just before it.
pub(crate) fn of(
    what: String,
    front_before: Option<App>,
    before: Option<&Frame>,
    missed: Option<String>,
    seen: &Seen,
) -> Outcome {
    let now = seen.shot.front.clone();
    let d = &seen.delta;
    let new_window = d.first
        || front_before
            .as_ref()
            .is_some_and(|b| b.program != now.program || b.title != now.title);
    let new_page = d.added.len() + d.gone.len() > NEW_PAGE;
    Outcome {
        what,
        before: front_before,
        moved: before.map(|b| !b.nearly(&seen.shot.frame) || !d.same),
        now: Some(now),
        missed,
        changes: change_lines(seen),
        list: (new_window || new_page).then(|| element_lines(seen)),
    }
}

impl Outcome {
    /// The lines the model reads.
    pub fn text(&self) -> String {
        let mut out = Vec::new();
        if let Some(m) = &self.missed {
            out.push(words::typed_missing(m));
        }
        out.push(self.what.clone());
        if let (Some(b), Some(n)) = (&self.before, &self.now) {
            if b.program != n.program {
                out.push(words::front_changed(&b.program, &n.program));
            } else if b.title != n.title {
                out.push(words::title_changed(&n.title));
            }
        }
        match self.moved {
            Some(false) => out.push(words::SAME_SCREEN.to_owned()),
            Some(true) if self.changes.is_empty() && self.list.is_none() => {
                out.push(words::ONLY_PIXELS.to_owned());
            }
            _ => {}
        }
        out.extend(self.changes.iter().cloned());
        if let Some(n) = &self.now {
            out.push(words::front_now(&n.program, &n.title));
        }
        out.extend(self.list.iter().cloned());
        out.join("\n")
    }

    /// Whether the action was one that should show on the screen and the screen did not change at all.
    pub fn idle(&self) -> bool {
        self.moved == Some(false)
    }

    /// Whether the model is told this as a failure.
    pub fn failed(&self) -> bool {
        self.missed.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(program: &str, title: &str) -> App {
        App {
            program: program.into(),
            title: title.into(),
        }
    }

    // FR-scr-5
    #[test]
    fn an_action_says_what_was_done_what_came_to_the_front_and_what_changed_with_numbers() {
        let o = Outcome {
            what: "已經按了 ctrl+s。".into(),
            before: Some(app("writer", "a.odt")),
            now: Some(app("soffice", "Save")),
            moved: Some(true),
            changes: vec![words::list_added(&["[7] 檔名".to_owned()])],
            list: Some("LIST".into()),
            missed: None,
        };
        let t = o.text();
        assert!(t.starts_with("已經按了 ctrl+s。"));
        assert!(t.contains("writer") && t.contains("soffice"));
        assert!(t.contains("[7] 檔名") && t.ends_with("LIST"));
        assert!(t.contains(&words::front_now("soffice", "Save")));
        let same = Outcome {
            now: Some(app("writer", "b.odt")),
            before: Some(app("writer", "a.odt")),
            moved: Some(false),
            ..Outcome::default()
        };
        let t = same.text();
        assert!(t.contains(&words::title_changed("b.odt")) && t.contains(words::SAME_SCREEN));
        let pixels = Outcome {
            moved: Some(true),
            ..Outcome::default()
        };
        assert_eq!(pixels.text(), format!("\n{}", words::ONLY_PIXELS));
        let missed = Outcome {
            what: "已經按了 Tab。".into(),
            missed: Some("王小明".into()),
            ..Outcome::default()
        };
        assert!(missed.failed() && missed.text().starts_with(&words::typed_missing("王小明")));
        assert!(!same.failed());
    }
}
