//! What an action tells the model (#538): no picture, only what was done, whether the program in front or its window
//! changed, and whether the screen changed. The picture and the numbered elements come with the next `screenshot`, read
//! meanwhile. Every action, alone or a step of a batch, says it in this one way.

use crate::backend::App;
use crate::words;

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
    /// Text an earlier `type` put in a field that the look after it did not find there (#564): the action counts as failed.
    pub missed: Option<String>,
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
            Some(true) => out.push(words::SCREEN_MOVED.to_owned()),
            Some(false) => out.push(words::SAME_SCREEN.to_owned()),
            None => {}
        }
        if let Some(n) = &self.now {
            out.push(words::front_now(&n.program, &n.title));
        }
        out.join("\n")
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
    fn an_action_says_what_was_done_what_came_to_the_front_and_whether_the_screen_changed() {
        let o = Outcome {
            what: "已經按了 ctrl+s。".into(),
            before: Some(app("writer", "a.odt")),
            now: Some(app("soffice", "Save")),
            moved: Some(true),
            missed: None,
        };
        let t = o.text();
        assert!(t.starts_with("已經按了 ctrl+s。"));
        assert!(t.contains("writer") && t.contains("soffice"));
        assert!(t.contains(words::SCREEN_MOVED));
        assert!(t.contains(&words::front_now("soffice", "Save")));
        let same = Outcome {
            now: Some(app("writer", "b.odt")),
            before: Some(app("writer", "a.odt")),
            moved: Some(false),
            ..Outcome::default()
        };
        let t = same.text();
        assert!(t.contains(&words::title_changed("b.odt")) && t.contains(words::SAME_SCREEN));
        assert_eq!(Outcome::default().text(), "");
        let missed = Outcome {
            what: "已經按了 Tab。".into(),
            missed: Some("王小明".into()),
            ..Outcome::default()
        };
        assert!(missed.failed() && missed.text().starts_with(&words::typed_missing("王小明")));
        assert!(!same.failed());
    }
}
