//! The rule drafted from an approval card (FR-gate-14): as narrow as the
//! action allows, so 「always allow」 for `git commit -m "…"` is `git commit`
//! and not every `git`; for a command that deletes, pushes or runs code it is
//! the whole line (see `narrow`). The user edits it before it is saved.

use serde_json::{Value, json};

use super::extract::Action;

/// A rule the card offers to grow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// The category.
    pub category: &'static str,
    /// The action.
    pub action: &'static str,
    /// The narrow target.
    pub target: String,
}

impl Draft {
    /// For the card: the machine is always 「every machine」 to begin with.
    pub fn to_json(&self) -> Value {
        json!({
            "category": self.category,
            "action": self.action,
            "target": self.target,
            "machine": "*",
        })
    }
}

/// The narrow draft for one action; `None` for a word that may not be a file.
pub fn draft_of(a: &Action) -> Option<Draft> {
    if a.block_only || a.each_time {
        return None;
    }
    let target = match a.category {
        "command" if super::narrow::whole_line_only(&a.words) => {
            super::narrow::whole_line(&a.words)?
        }
        "command" => {
            let mut parts = vec![a.words.first()?.as_str()];
            parts.extend(
                a.words
                    .iter()
                    .skip(1)
                    .find(|w| !w.starts_with('-'))
                    .map(String::as_str),
            );
            parts.join(" ")
        }
        // 「always allow this app」: the program, not the button that was asked about
        "browser" if !a.text.is_empty() && matches!(a.action, "click" | "type") => {
            format!("{} text:{}", a.target, a.text)
        }
        _ => a.target.clone(),
    };
    Some(Draft {
        category: a.category,
        action: a.action,
        target,
    })
}

/// The drafts of the actions that need a decision, without repeats.
pub fn drafts<'a>(actions: impl Iterator<Item = &'a Action>) -> Vec<Draft> {
    let mut out: Vec<Draft> = Vec::new();
    for d in actions.filter_map(draft_of) {
        if !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::json;

    use super::*;
    use crate::extract::{Where, extract};

    fn from(tool: &str, cat: Option<&str>, args: &Value) -> Vec<Draft> {
        let at = Where {
            home: Path::new("/h"),
            work: Path::new("/h/w"),
            own: Path::new("/h/data"),
        };
        let e = extract(tool, cat, args, &at);
        drafts(e.actions.iter())
    }

    // FR-gate-14
    #[test]
    fn a_command_draft_is_the_program_and_its_first_word() {
        let d = from("shell", None, &json!({"command": "git commit -m 'x y'"}));
        assert_eq!(d[0].target, "git commit");
        let d = from("shell", None, &json!({"command": "make test"}));
        assert_eq!(d[0].target, "make test");
        // a command that deletes: the whole line, never a prefix
        let d = from("shell", None, &json!({"command": "rm -rf build"}));
        assert_eq!(d[0].target, "rm -rf build");
        let d = from("shell", None, &json!({"command": "make"}));
        assert_eq!(d[0].target, "make");
    }

    #[test]
    fn other_drafts_are_exact() {
        let d = from(
            "edit_file",
            Some("files"),
            &json!({"path": "/usr/etc/x.conf"}),
        );
        assert_eq!(
            (d[0].category, d[0].action, d[0].target.as_str()),
            ("file", "write", "/usr/etc/x.conf")
        );
        let d = from(
            "see",
            Some("browser"),
            &json!({"url": "https://a.com/x", "action": "click", "text": "Next"}),
        );
        assert_eq!(d[0].target, "a.com text:next");
        let d = from("mcp__gh__issue", None, &json!({}));
        assert_eq!(d[0].target, "gh/issue");
    }

    #[test]
    fn repeats_and_maybe_files_are_left_out() {
        let d = from(
            "shell",
            None,
            &json!({"command": "ls /usr/share && ls /usr/share"}),
        );
        let targets: Vec<&str> = d.iter().map(|d| d.target.as_str()).collect();
        assert_eq!(targets, ["ls /usr/share", "/usr/share"]);
    }
}
