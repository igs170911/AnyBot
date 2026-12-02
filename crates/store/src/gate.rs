//! The permission gate's rules: one list per Bot, a template for new Bots,
//! how often each rule matched, and the keys of the gate's own tables.

#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::events::insert_in;
use crate::settings::now_ms;
use crate::{Db, NewEvent};

/// The rules a Bot starts with (FR-gate-7): data, not code.
const DEFAULTS: &str = include_str!("gate/default_rules.json");

/// The template new Bots copy is stored under this Bot id.
pub const TEMPLATE: i64 = 0;

/// One rule as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateRule {
    /// Row id.
    pub id: i64,
    /// The Bot it belongs to; 0 is the template.
    pub bot_id: i64,
    /// `file`, `command`, `browser`, `screen`, `mcp`, `attachment` or `tool`.
    pub category: String,
    /// An action of the category, or `*`.
    pub action: String,
    /// Path pattern, command prefix, domain, app, `server/tool` or file name.
    pub target: String,
    /// `*` for every machine, `host`, or a machine id.
    pub machine: String,
    /// `block`, `ask` or `allow`.
    pub result: String,
    /// A note, or `@code` for one of the built-in notes.
    pub note: String,
    /// A rule that is off is kept but never matches.
    pub enabled: bool,
    /// How many times it matched.
    pub hits: i64,
    /// When it matched last.
    pub last_hit_ms: Option<i64>,
}

/// The editable part of a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewGateRule {
    /// See [`GateRule::category`].
    pub category: String,
    /// See [`GateRule::action`].
    pub action: String,
    /// See [`GateRule::target`].
    pub target: String,
    /// See [`GateRule::machine`].
    pub machine: String,
    /// See [`GateRule::result`].
    pub result: String,
    /// See [`GateRule::note`].
    pub note: String,
    /// See [`GateRule::enabled`].
    pub enabled: bool,
}

fn text(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The default list as rules, one per target.
fn default_rules() -> Result<Vec<NewGateRule>> {
    let rows: Vec<Value> = serde_json::from_str(DEFAULTS)?;
    let mut out = Vec::new();
    for d in rows {
        let targets = d.get("targets").and_then(Value::as_array);
        for target in targets.into_iter().flatten().filter_map(Value::as_str) {
            out.push(NewGateRule {
                category: text(&d, "category"),
                action: text(&d, "action"),
                target: target.to_owned(),
                machine: "*".into(),
                result: text(&d, "result"),
                note: text(&d, "note"),
                enabled: true,
            });
        }
    }
    Ok(out)
}

const COLUMNS: &str =
    "id, bot_id, category, action, target, machine, result, note, enabled, hits, last_hit_ms";

fn from_row(r: &Row<'_>) -> rusqlite::Result<GateRule> {
    Ok(GateRule {
        id: r.get(0)?,
        bot_id: r.get(1)?,
        category: r.get(2)?,
        action: r.get(3)?,
        target: r.get(4)?,
        machine: r.get(5)?,
        result: r.get(6)?,
        note: r.get(7)?,
        enabled: r.get::<_, i64>(8)? != 0,
        hits: r.get(9)?,
        last_hit_ms: r.get(10)?,
    })
}

fn check(r: &NewGateRule) -> Result<()> {
    anybot_core::check_rule(&r.category, &r.action, &r.target, &r.machine, &r.result)
        .map_err(|code| Error::BadRule(code.to_owned()))
}

fn insert(conn: &Connection, bot_id: i64, r: &NewGateRule, sort: i64) -> Result<i64> {
    conn.execute(
        "INSERT INTO gate_rules
           (bot_id, category, action, target, machine, result, note, enabled, sort, created_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            bot_id,
            r.category,
            r.action,
            r.target,
            r.machine,
            r.result,
            r.note,
            r.enabled,
            sort,
            now_ms()
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// The template's rows, then a Bot's copy, each made once.
fn seed(conn: &Connection, bot_id: i64, data_dir: &str) -> Result<()> {
    let seeded = |id: i64| -> Result<bool> {
        Ok(conn
            .query_row("SELECT 1 FROM gate_seeded WHERE bot_id = ?1", [id], |_| {
                Ok(())
            })
            .optional()?
            .is_some())
    };
    if !seeded(TEMPLATE)? {
        let mut sort = 0;
        for rule in default_rules()? {
            insert(conn, TEMPLATE, &rule, sort)?;
            sort += 1;
        }
        // the folder this server really keeps its data in
        let own = NewGateRule {
            category: "file".into(),
            action: "*".into(),
            target: format!("{data_dir}/**"),
            machine: "*".into(),
            result: "block".into(),
            note: "@datadir".into(),
            enabled: true,
        };
        insert(conn, TEMPLATE, &own, sort)?;
        conn.execute("INSERT INTO gate_seeded (bot_id) VALUES (?1)", [TEMPLATE])?;
    }
    if bot_id != TEMPLATE && !seeded(bot_id)? {
        conn.execute(
            "INSERT INTO gate_rules
               (bot_id, category, action, target, machine, result, note, enabled, sort, created_ms)
             SELECT ?1, category, action, target, machine, result, note, enabled, sort, ?2
               FROM gate_rules WHERE bot_id = ?3 ORDER BY sort, id",
            params![bot_id, now_ms(), TEMPLATE],
        )?;
        conn.execute("INSERT INTO gate_seeded (bot_id) VALUES (?1)", [bot_id])?;
    }
    Ok(())
}

/// Tell the pages that a Bot's rules changed (the Bot is in the event).
fn changed(tx: &rusqlite::Transaction<'_>, bot_id: i64) -> Result<()> {
    let mut e = NewEvent::new("gate.rules_changed", "user", "{}");
    e.bot_id = Some(bot_id);
    insert_in(tx, &e)?;
    Ok(())
}

impl Db {
    fn data_dir_text(&self) -> String {
        self.path()
            .parent()
            .map_or_else(String::new, |p| p.to_string_lossy().into_owned())
    }

    /// The rules of a Bot (0 for the template), oldest first; a Bot that has
    /// none yet gets a copy of the template.
    pub async fn gate_rules(&self, bot_id: i64) -> Result<Vec<GateRule>> {
        let dir = self.data_dir_text();
        self.write(move |conn| {
            seed(conn, bot_id, &dir)?;
            let mut st = conn.prepare(&format!(
                "SELECT {COLUMNS} FROM gate_rules WHERE bot_id = ?1 ORDER BY sort, id"
            ))?;
            let rows = st.query_map([bot_id], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Add a rule at the end of the list.
    pub async fn gate_add_rule(&self, bot_id: i64, rule: NewGateRule) -> Result<GateRule> {
        check(&rule)?;
        let dir = self.data_dir_text();
        self.write(move |conn| {
            let tx = conn.transaction()?;
            seed(&tx, bot_id, &dir)?;
            let sort: i64 = tx.query_row(
                "SELECT COALESCE(MAX(sort), 0) + 1 FROM gate_rules WHERE bot_id = ?1",
                [bot_id],
                |r| r.get(0),
            )?;
            let id = insert(&tx, bot_id, &rule, sort)?;
            changed(&tx, bot_id)?;
            let made = tx.query_row(
                &format!("SELECT {COLUMNS} FROM gate_rules WHERE id = ?1"),
                [id],
                from_row,
            )?;
            tx.commit()?;
            Ok(made)
        })
        .await
    }

    /// Change a rule; `None` if it does not exist.
    pub async fn gate_update_rule(&self, id: i64, rule: NewGateRule) -> Result<Option<GateRule>> {
        check(&rule)?;
        self.write(move |conn| {
            let tx = conn.transaction()?;
            let n = tx.execute(
                "UPDATE gate_rules SET category = ?2, action = ?3, target = ?4, machine = ?5,
                   result = ?6, note = ?7, enabled = ?8 WHERE id = ?1",
                params![
                    id,
                    rule.category,
                    rule.action,
                    rule.target,
                    rule.machine,
                    rule.result,
                    rule.note,
                    rule.enabled
                ],
            )?;
            if n == 0 {
                return Ok(None);
            }
            let made = tx
                .query_row(
                    &format!("SELECT {COLUMNS} FROM gate_rules WHERE id = ?1"),
                    [id],
                    from_row,
                )
                .optional()?;
            if let Some(r) = &made {
                changed(&tx, r.bot_id)?;
            }
            tx.commit()?;
            Ok(made)
        })
        .await
    }

    /// Delete a rule; whether it existed.
    pub async fn gate_delete_rule(&self, id: i64) -> Result<bool> {
        self.write(move |conn| {
            let tx = conn.transaction()?;
            let owner: Option<i64> = tx
                .query_row("SELECT bot_id FROM gate_rules WHERE id = ?1", [id], |r| {
                    r.get(0)
                })
                .optional()?;
            let Some(owner) = owner else { return Ok(false) };
            tx.execute("DELETE FROM gate_rules WHERE id = ?1", [id])?;
            changed(&tx, owner)?;
            tx.commit()?;
            Ok(true)
        })
        .await
    }

    /// The Bot a rule belongs to.
    pub async fn gate_rule_owner(&self, id: i64) -> Result<Option<i64>> {
        self.read(move |conn| {
            Ok(conn
                .query_row("SELECT bot_id FROM gate_rules WHERE id = ?1", [id], |r| {
                    r.get(0)
                })
                .optional()?)
        })
        .await
    }

    /// Count a match on each of these rules (FR-gate-20).
    pub async fn gate_note_hits(&self, ids: Vec<i64>) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        self.write(move |conn| {
            let now = now_ms();
            for id in ids {
                conn.execute(
                    "UPDATE gate_rules SET hits = hits + 1, last_hit_ms = ?2 WHERE id = ?1",
                    params![id, now],
                )?;
            }
            Ok(())
        })
        .await
    }

    /// Replace a Bot's rules with those of another list (FR-gate-6: apply
    /// this list to other Bots).
    pub async fn gate_copy_rules(&self, from: i64, to: i64) -> Result<usize> {
        let dir = self.data_dir_text();
        self.write(move |conn| {
            let tx = conn.transaction()?;
            seed(&tx, from, &dir)?;
            seed(&tx, to, &dir)?;
            tx.execute("DELETE FROM gate_rules WHERE bot_id = ?1", [to])?;
            let n = tx.execute(
                "INSERT INTO gate_rules
                   (bot_id, category, action, target, machine, result, note, enabled, sort, created_ms)
                 SELECT ?1, category, action, target, machine, result, note, enabled, sort, ?2
                   FROM gate_rules WHERE bot_id = ?3 ORDER BY sort, id",
                params![to, now_ms(), from],
            )?;
            changed(&tx, to)?;
            tx.commit()?;
            Ok(n)
        })
        .await
    }
}
