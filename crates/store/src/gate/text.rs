//! The part of the rules table that is about text (09-2): checking a rule about text, its
//! versions and test cases, and the list of rules the engine runs.

use anybot_core::TextRule;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use super::{COLUMNS, GateRule, NewGateRule, changed, from_row};
use crate::Db;

use crate::error::{Error, Result};

#[cfg(test)]
mod tests;

/// Most test cases a rule keeps, and the longest one.
pub const MAX_CASES: usize = 20;
const MAX_CASE: usize = 4000;

/// The statuses of a rule.
pub const STATUSES: &[&str] = &["active", "candidate", "dismissed"];

fn bad(code: &str) -> Error {
    Error::BadRule(code.to_owned())
}

/// The rule as the engine reads it.
pub fn engine_rule(r: &GateRule) -> TextRule {
    TextRule {
        id: r.id,
        phase: r.hook.phase.clone(),
        cond: r.action.clone(),
        param: r.target.clone(),
        how: r.hook.how.clone(),
        replace: r.hook.replace.clone(),
        note: r.note.clone(),
    }
}

/// Refuse a rule about text that makes no sense, or that does not catch its own test cases
/// (FR-rule-9). A candidate is only a sighting: it is not held to its cases.
pub fn check(r: &NewGateRule) -> Result<()> {
    let h = &r.hook;
    if r.category != "text" {
        return Err(bad("bad_category"));
    }
    anybot_core::check_text_rule(&h.phase, &r.action, &r.target, &h.how, &h.replace)
        .map_err(bad)?;
    if r.machine.trim().is_empty() || r.machine.len() > 100 {
        return Err(bad("bad_machine"));
    }
    if !STATUSES.contains(&h.status.as_str()) {
        return Err(bad("bad_status"));
    }
    if h.cases.len() > MAX_CASES || h.cases.iter().any(|c| c.len() > MAX_CASE) {
        return Err(bad("bad_cases"));
    }
    if h.status == "active" {
        let rule = TextRule {
            id: 0,
            phase: h.phase.clone(),
            cond: r.action.clone(),
            param: r.target.clone(),
            how: h.how.clone(),
            replace: h.replace.clone(),
            note: r.note.clone(),
        };
        let ctx = anybot_core::Ctx {
            user: "",
            unverified: true,
        };
        if h.cases
            .iter()
            .any(|c| !anybot_core::passes_case(&rule, c, &ctx))
        {
            return Err(bad("case_failed"));
        }
    }
    Ok(())
}

/// What a rule means, as JSON: what changes its version.
fn meaning(category: &str, action: &str, target: &str, result: &str, h: &super::Hook) -> String {
    json!({
        "category": category, "action": action, "target": target, "result": result,
        "phase": h.phase, "how": h.how, "replace": h.replace, "cases": h.cases,
    })
    .to_string()
}

/// The version and the previous meaning a changed rule gets.
pub fn next_version(old: &GateRule, new: &NewGateRule) -> (i64, String) {
    let was = meaning(
        &old.category,
        &old.action,
        &old.target,
        &old.result,
        &old.hook,
    );
    let now = meaning(
        &new.category,
        &new.action,
        &new.target,
        &new.result,
        &new.hook,
    );
    if was == now {
        (old.hook.version, old.hook.prev.clone())
    } else {
        (old.hook.version + 1, was)
    }
}

/// One rule by id.
pub fn get(conn: &Connection, id: i64) -> Result<Option<GateRule>> {
    Ok(conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM gate_rules WHERE id = ?1"),
            [id],
            from_row,
        )
        .optional()?)
}

/// The rule a [`meaning`] describes, with the parts that stay (machine, note, enabled).
fn restored(now: &GateRule) -> Option<NewGateRule> {
    let v: Value = serde_json::from_str(&now.hook.prev).ok()?;
    let s = |k: &str| {
        v.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let cases = v
        .get("cases")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    Some(NewGateRule {
        category: s("category"),
        action: s("action"),
        target: s("target"),
        machine: now.machine.clone(),
        result: s("result"),
        note: now.note.clone(),
        enabled: now.enabled,
        hook: super::Hook {
            phase: s("phase"),
            how: s("how"),
            replace: s("replace"),
            status: now.hook.status.clone(),
            version: now.hook.version,
            prev: String::new(),
            cases,
        },
    })
}

/// What became of a proposed rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Proposed {
    /// A new candidate: the user is asked.
    New(GateRule),
    /// The same candidate was there; the example is one more case of it.
    Added(GateRule),
    /// The same rule is already in force.
    Active(GateRule),
    /// The user turned the same rule down before: nothing is shown, the sighting is counted.
    Dismissed(GateRule),
}

/// A rule as it would be written new (everything the user can edit).
fn editable(r: &GateRule) -> NewGateRule {
    NewGateRule {
        category: r.category.clone(),
        action: r.action.clone(),
        target: r.target.clone(),
        machine: r.machine.clone(),
        result: r.result.clone(),
        note: r.note.clone(),
        enabled: r.enabled,
        hook: super::Hook {
            version: r.hook.version,
            prev: String::new(),
            ..r.hook.clone()
        },
    }
}

fn same(r: &GateRule, n: &NewGateRule) -> bool {
    r.category == n.category
        && r.action == n.action
        && r.target == n.target
        && r.hook.phase == n.hook.phase
        && r.hook.how == n.hook.how
        && r.hook.replace == n.hook.replace
}

impl Db {
    /// A Bot proposes a rule (or the tidying finds one): it becomes a candidate with `case` (the
    /// text that was wrong) as its first test case, unless the same rule is there already.
    /// Rules that exist are never changed, only given the case (FR-rule-8, 16).
    pub async fn gate_propose(
        &self,
        bot_id: i64,
        mut rule: NewGateRule,
        case: Option<String>,
    ) -> Result<Proposed> {
        rule.hook.status = "candidate".into();
        rule.hook.cases = case.clone().into_iter().collect();
        check(&rule)?;
        let found = self
            .gate_all_rules(bot_id)
            .await?
            .into_iter()
            .find(|r| same(r, &rule));
        let Some(old) = found else {
            return Ok(Proposed::New(self.gate_add_rule(bot_id, rule).await?));
        };
        if old.hook.status == "active" {
            return Ok(Proposed::Active(old));
        }
        let mut now = old.clone();
        if let Some(c) = case {
            now = self.gate_add_case(old.id, c).await?.unwrap_or(old);
        }
        if now.hook.status == "dismissed" {
            self.gate_note_hits(vec![now.id]).await?;
            now.hits += 1;
            return Ok(Proposed::Dismissed(now));
        }
        Ok(Proposed::Added(now))
    }

    /// The user says yes: the candidate is in force, if it catches its test cases.
    pub async fn gate_accept_rule(&self, id: i64) -> Result<Option<GateRule>> {
        self.set_status(id, "active").await
    }

    /// The user says no: the rule is kept but never proposed again.
    pub async fn gate_dismiss_rule(&self, id: i64) -> Result<Option<GateRule>> {
        self.set_status(id, "dismissed").await
    }

    async fn set_status(&self, id: i64, status: &str) -> Result<Option<GateRule>> {
        let Some(owner) = self.gate_rule_owner(id).await? else {
            return Ok(None);
        };
        let Some(r) = self
            .gate_all_rules(owner)
            .await?
            .into_iter()
            .find(|r| r.id == id)
        else {
            return Ok(None);
        };
        let mut n = editable(&r);
        n.hook.status = status.to_owned();
        self.gate_update_rule(id, n).await
    }

    /// The rules about text that are in force for a Bot, in the order they run.
    pub async fn gate_text_rules(&self, bot_id: i64) -> Result<Vec<GateRule>> {
        Ok(self
            .gate_all_rules(bot_id)
            .await?
            .into_iter()
            .filter(|r| r.hook.is_text() && r.enabled && r.hook.status == "active")
            .collect())
    }

    /// Put a rule back to what it meant before its last change; that is a change itself, so
    /// restoring twice goes forward again. `None` if it has no earlier version.
    pub async fn gate_restore_rule(&self, id: i64) -> Result<Option<GateRule>> {
        let Some(owner) = self.gate_rule_owner(id).await? else {
            return Ok(None);
        };
        let now = self
            .gate_all_rules(owner)
            .await?
            .into_iter()
            .find(|r| r.id == id);
        let Some(rule) = now.as_ref().and_then(restored) else {
            return Ok(None);
        };
        self.gate_update_rule(id, rule).await
    }

    /// Add a test case to a rule (a text the rule must catch); the same text twice is one.
    /// `None` if the rule does not exist.
    pub async fn gate_add_case(&self, id: i64, case: String) -> Result<Option<GateRule>> {
        self.write(move |conn| {
            let tx = conn.transaction()?;
            let Some(r) = get(&tx, id)? else {
                return Ok(None);
            };
            let mut cases = r.hook.cases.clone();
            if !cases.contains(&case) {
                cases.push(case);
                if cases.len() > MAX_CASES {
                    cases.remove(0);
                }
            }
            tx.execute(
                "UPDATE gate_rules SET cases = ?2 WHERE id = ?1",
                params![id, serde_json::to_string(&cases)?],
            )?;
            changed(&tx, r.bot_id)?;
            let made = get(&tx, id)?;
            tx.commit()?;
            Ok(made)
        })
        .await
    }
}
