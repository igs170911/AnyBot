//! The 「試試看」 box (FR-gate-21): judge an action typed by hand, as if a
//! Bot had asked for it, without doing anything.

use anybot_core::Mode;
use serde_json::json;

use super::extract::{Action, Where};
use super::judge::{Call, Judgement, Why, judge_call};
use super::matcher::{Base, Judged, Outcome, judge};
use super::{PermissionGate, path};

/// What is typed into the box.
#[derive(Debug, Clone)]
pub struct TryInput {
    /// The category of the rule list: `command`, `file`, `browser`, …
    pub category: String,
    /// The action (for a file: `read`, `write`, `delete`); empty for the default.
    pub action: String,
    /// The command line, path, `url [text:words]`, app, `server/tool` or name.
    pub text: String,
}

fn action(category: &'static str, action: &'static str, target: String) -> Action {
    Action {
        category,
        action,
        target,
        words: Vec::new(),
        text: String::new(),
        title: String::new(),
        block_only: false,
        each_time: false,
        phishing: false,
        quiet: false,
    }
}

/// A screen input: `calc`, `calc text:pay` or `* title:anybot`, the way a rule's target is written.
fn screen_action(kind: &str, text: &str) -> Action {
    let (app, rest) = text.split_once(' ').unwrap_or((text, ""));
    let kind = if kind == "look" { "look" } else { "operate" };
    let mut a = action("screen", kind, app.to_lowercase());
    let rest = format!(" {rest}");
    let (before, title) = rest.split_once(" title:").unwrap_or((&rest, ""));
    a.title = title.to_lowercase();
    a.text = before
        .split_once(" text:")
        .map_or(String::new(), |(_, w)| w.to_lowercase());
    a
}

impl PermissionGate {
    /// What the rules would say to this input for this Bot (0: the template).
    pub async fn try_input(
        &self,
        bot_id: i64,
        input: &TryInput,
    ) -> Result<Judgement, anybot_store::Error> {
        let s = self.setup(bot_id, None).await?;
        let (home, work) = (self.inner.home.as_path(), s.work.as_path());
        let own = self.inner.own.as_path();
        let (at, base) = (Where { home, work, own }, Base { home, work });
        let text = input.text.trim();
        if input.category == "command" {
            let args = json!({ "command": text });
            let call = Call {
                tool: "shell",
                category: None,
                args: &args,
            };
            let mut j = judge_call(s.mode, &s.rules, &call, &at, &base);
            self.ask_if_unsandboxed(&mut j, "shell").await;
            return Ok(j);
        }
        let a = match input.category.as_str() {
            "file" => {
                let kind = ["read", "write", "delete"]
                    .into_iter()
                    .find(|k| *k == input.action)
                    .unwrap_or("read");
                action("file", kind, path::real_path(text, home, work))
            }
            "browser" => {
                let (url, words) = text.split_once(" text:").unwrap_or((text, ""));
                let kind = crate::extract::BROWSER_ACTIONS
                    .into_iter()
                    .find(|k| *k == input.action)
                    .unwrap_or("open");
                let domain = super::extract::domain_of(url);
                let mut a = action("browser", kind, domain);
                a.text = words.to_lowercase();
                a
            }
            "screen" => screen_action(&input.action, text),
            "mcp" => action("mcp", "call", text.to_owned()),
            "attachment" => action("attachment", "upload", text.to_owned()),
            "secret" => action("secret", "list", text.to_owned()),
            _ => action("tool", "run", text.to_owned()),
        };
        if super::protect::protected(&a, &at) {
            let mut j = Judgement::broken(s.mode);
            (j.outcome, j.why) = (Outcome::Block, Why::OwnData);
            let own = Judged {
                outcome: Outcome::Block,
                rule: None,
            };
            j.results = vec![(a, own)];
            return Ok(j);
        }
        let v = judge(&s.rules, &a, "host", &base);
        let (outcome, why) = match s.mode {
            Mode::AllowAll => (Outcome::Allow, Why::AllowAll),
            Mode::AskAll if v.outcome != Outcome::Block => (Outcome::Ask, Why::AskAll),
            _ if v.rule.is_some() => (v.outcome, Why::Rule),
            _ => (v.outcome, Why::NoRule),
        };
        let mut j = Judgement::broken(s.mode);
        (j.outcome, j.why, j.rule) = (outcome, why, v.rule);
        j.results = vec![(a, v)];
        Ok(j)
    }
}

#[cfg(test)]
#[path = "try_it_tests.rs"]
mod tests;
