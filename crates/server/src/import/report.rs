//! The import report (FR-mig-8): how many of each, what was skipped, what the person still has to do; shown on the page and kept as a file.

use std::collections::BTreeMap;

use anybot_core::{Lang, render};
use anybot_legacy::{Old, Skipped};
use serde_json::{Value, json};

/// What an import did.
#[derive(Debug, Clone, Default)]
pub(crate) struct Report {
    /// Made, by kind (`providers`, `keys`, `bots`, `threads`, `messages`, `memories`, `skills`, `secrets`, `pages`, `mcp`, `other`).
    pub counts: BTreeMap<&'static str, usize>,
    /// Already brought by an earlier import, by kind.
    pub already: BTreeMap<&'static str, usize>,
    /// Services whose key has to be typed again.
    pub keys_locked: Vec<String>,
    /// Services that were already here (their key was not changed).
    pub reused: Vec<String>,
    /// Old services the new version has no counterpart for.
    pub unknown_services: Vec<String>,
    /// Skills waiting for the person's yes: (pending id, name).
    pub skills_pending: Vec<(i64, String)>,
    /// Skills the check refused: (name, code).
    pub skills_refused: Vec<(String, String)>,
    /// Vault items the new version refused: (title, code).
    pub secrets_refused: Vec<(String, String)>,
    /// Old permission rules (not carried over).
    pub rules: usize,
    /// Old permission switches that were on.
    pub switches: Vec<String>,
    /// The old browser had sign-ins: sites have to be signed in again.
    pub relogin: bool,
    /// ChatGPT sign-in left behind.
    pub chatgpt: bool,
    /// Groups whose members were not carried over.
    pub groups: usize,
    /// Left behind.
    pub left: Vec<Skipped>,
    /// Files made: (id, name).
    pub files: Vec<(String, String)>,
}

/// Things an import of `old` goes through, for the progress line.
pub(crate) fn total(old: &Old) -> usize {
    old.providers.len()
        + old.bots.len()
        + old.bots.iter().map(|b| b.threads.len()).sum::<usize>()
        + old.memories.len().min(1)
        + old.skills.len()
        + old.vault.len()
        + old.pages.len()
        + old.mcp.len().min(1)
        + old.other.len()
}

impl Report {
    /// Count one more `kind`.
    pub fn add(&mut self, kind: &'static str, n: usize) {
        *self.counts.entry(kind).or_default() += n;
    }

    /// Count one more `kind` brought earlier.
    pub fn again(&mut self, kind: &'static str) {
        *self.already.entry(kind).or_default() += 1;
    }

    /// What the report starts with, before anything is written.
    pub fn from_old(old: &Old) -> Self {
        Self {
            keys_locked: old
                .providers
                .iter()
                .filter(|p| p.key_locked)
                .map(|p| p.key.clone())
                .collect(),
            rules: old.bots.iter().map(|b| b.allow_rules.len()).sum(),
            switches: old.permission_switches.clone(),
            relogin: old.skipped.iter().any(|s| s.why == "browser_keys"),
            chatgpt: old.chatgpt,
            groups: old.bots.iter().filter(|b| b.group).count(),
            left: old.skipped.clone(),
            ..Self::default()
        }
    }

    /// The JSON the page shows and the batch keeps.
    pub fn to_json(&self) -> Value {
        json!({
            "counts": self.counts,
            "already": self.already,
            "keys_locked": self.keys_locked,
            "reused": self.reused,
            "unknown_services": self.unknown_services,
            "skills_pending": self.skills_pending.iter().map(|(id, n)| json!({ "id": id, "name": n })).collect::<Vec<_>>(),
            "skills_refused": self.skills_refused.iter().map(|(n, c)| json!({ "name": n, "code": c })).collect::<Vec<_>>(),
            "secrets_refused": self.secrets_refused.iter().map(|(n, c)| json!({ "name": n, "code": c })).collect::<Vec<_>>(),
            "rules": self.rules,
            "switches": self.switches,
            "relogin": self.relogin,
            "chatgpt": self.chatgpt,
            "groups": self.groups,
            "left": self.left,
            "files": self.files.iter().map(|(id, n)| json!({ "id": id, "name": n })).collect::<Vec<_>>(),
        })
    }

    /// The report as a Markdown file, in `lang`.
    pub fn markdown(&self, lang: Lang, folder: &str) -> String {
        let t = |k: &str, p: &[(&str, &str)]| render(lang, &format!("import.{k}"), p);
        let mut out = format!(
            "# {}\n\n{}\n\n## {}\n\n",
            t("report_title", &[]),
            t("report_folder", &[("folder", folder)]),
            t("report_made", &[])
        );
        for (kind, n) in &self.counts {
            out.push_str(&format!("- {}: {n}\n", t(&format!("kind_{kind}"), &[])));
        }
        if !self.already.is_empty() {
            let n: usize = self.already.values().sum();
            out.push_str(&format!(
                "\n{}\n",
                t("report_already", &[("n", &n.to_string())])
            ));
        }
        out.push_str(&format!("\n## {}\n\n", t("report_todo", &[])));
        let mut todo: Vec<String> = Vec::new();
        for k in &self.keys_locked {
            todo.push(t("todo_key", &[("service", k)]));
        }
        if self.relogin {
            todo.push(t("todo_relogin", &[]));
        }
        if self.rules > 0 || !self.switches.is_empty() {
            todo.push(t("todo_rules", &[("n", &self.rules.to_string())]));
        }
        for (_, name) in &self.skills_pending {
            todo.push(t("todo_skill", &[("name", name)]));
        }
        for (name, code) in self.skills_refused.iter().chain(&self.secrets_refused) {
            todo.push(t("todo_refused", &[("name", name), ("code", code)]));
        }
        if todo.is_empty() {
            todo.push(t("todo_none", &[]));
        }
        for line in todo {
            out.push_str(&format!("- {line}\n"));
        }
        out.push_str(&format!("\n## {}\n\n", t("report_left", &[])));
        for s in &self.left {
            out.push_str(&format!(
                "- {}: {}\n",
                s.name,
                t(&format!("left_{}", s.why), &[])
            ));
        }
        if self.chatgpt {
            out.push_str(&format!("- ChatGPT: {}\n", t("left_chatgpt", &[])));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_already_go_into_the_json() {
        let mut r = Report::default();
        r.add("bots", 1);
        r.add("bots", 2);
        r.again("threads");
        r.skills_pending.push((7, "s".into()));
        let v = r.to_json();
        assert_eq!(v["counts"]["bots"], 3);
        assert_eq!(v["already"]["threads"], 1);
        assert_eq!(v["skills_pending"][0], json!({ "id": 7, "name": "s" }));
        assert_eq!(total(&Old::default()), 0);
    }
}
