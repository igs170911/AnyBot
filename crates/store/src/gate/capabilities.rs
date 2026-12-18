//! Atomic Bot capability bundle inspection and application: updates the
//! `bot.tools.*` toggle and its matching `gate_rules` in one transaction.

use anybot_core::capabilities::{
    CapabilityId, CapabilityLevel, CapabilityState, RuleSnap, inspect, plan_for,
};
use rusqlite::{Connection, params};
use serde_json::{Value, json};

use super::{COLUMNS, Hook, NewGateRule, TEMPLATE, changed, from_row, insert, seed};
use crate::error::{Error, Result};
use crate::events::insert_in;
use crate::settings::{CHANGED, check_write, read_row, upsert_row};
use crate::{Db, GateRule, NewEvent, Target, ViewCtx};

fn setting_target(bot_id: i64) -> Target {
    if bot_id == TEMPLATE {
        Target::Default
    } else {
        Target::Bot(bot_id)
    }
}

fn read_tool_enabled(conn: &Connection, bot_id: i64, key: &str) -> Result<bool> {
    let ctx = ViewCtx {
        bot: (bot_id != TEMPLATE).then_some(bot_id),
        device: None,
    };
    let def = crate::settings::def_for(key)?;
    if let Some(id) = ctx.bot
        && let Some(v) = read_row(conn, key, &Target::Bot(id))?
    {
        return Ok(v.as_bool().unwrap_or(false));
    }
    if let Some(v) = read_row(conn, key, &Target::Default)? {
        return Ok(v.as_bool().unwrap_or(false));
    }
    Ok(def.default_value().as_bool().unwrap_or(false))
}

fn load_permission_rules(conn: &Connection, bot_id: i64) -> Result<Vec<GateRule>> {
    let mut st = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM gate_rules WHERE bot_id = ?1 AND phase = 'before' ORDER BY sort, id"
    ))?;
    let rows = st.query_map([bot_id], from_row)?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

fn inspect_all(conn: &Connection, bot_id: i64) -> Result<Vec<CapabilityState>> {
    let rules = load_permission_rules(conn, bot_id)?;
    let snaps: Vec<RuleSnap<'_>> = rules
        .iter()
        .map(|r| RuleSnap {
            category: &r.category,
            action: &r.action,
            target: &r.target,
            result: &r.result,
            note: &r.note,
            enabled: r.enabled,
        })
        .collect();
    let mut out = Vec::with_capacity(CapabilityId::ALL.len());
    for id in CapabilityId::ALL {
        let on = read_tool_enabled(conn, bot_id, id.setting_key())?;
        out.push(inspect(id, on, &snaps));
    }
    Ok(out)
}

fn apply_rules_in_tx(
    tx: &rusqlite::Transaction<'_>,
    bot_id: i64,
    plan: &anybot_core::capabilities::CapabilityPlan,
) -> Result<()> {
    for cat in plan.categories {
        for note in plan.replace_notes {
            tx.execute(
                "DELETE FROM gate_rules
                  WHERE bot_id = ?1 AND phase = 'before'
                    AND result = 'allow' AND category = ?2 AND note = ?3",
                params![bot_id, cat, note],
            )?;
        }
    }
    if let Some(disable) = plan.disable_wild_delete_ask {
        tx.execute(
            "UPDATE gate_rules SET enabled = ?2
              WHERE bot_id = ?1 AND phase = 'before'
                AND category = 'file' AND action = 'delete'
                AND result = 'ask' AND target = '**' AND note = '@unrecoverable'",
            params![bot_id, !disable],
        )?;
    }
    let base_sort: i64 = tx.query_row(
        "SELECT COALESCE(MAX(sort), 0) + 1 FROM gate_rules WHERE bot_id = ?1",
        [bot_id],
        |r| r.get(0),
    )?;
    for (sort, m) in (base_sort..).zip(&plan.rules) {
        let row = NewGateRule {
            category: m.category.into(),
            action: m.action.into(),
            target: m.target.into(),
            machine: "*".into(),
            result: m.result.into(),
            note: m.note.into(),
            enabled: true,
            hook: Hook::default(),
        };
        insert(tx, bot_id, &row, sort)?;
    }
    Ok(())
}

impl Db {
    /// Inspect every capability bundle of `bot_id` (`0` for the shared template/default).
    pub async fn gate_capabilities(&self, bot_id: i64) -> Result<Vec<CapabilityState>> {
        let dir = self.data_dir_text();
        self.write(move |conn| {
            seed(conn, bot_id, &dir)?;
            inspect_all(conn, bot_id)
        })
        .await
    }

    /// Apply `(cap, level)` atomically: updates `bot.tools.<cap>` and replaces
    /// only this bundle's managed allow rules while preserving hard red-lines
    /// and user-added custom rules.
    pub async fn gate_apply_capability(
        &self,
        bot_id: i64,
        cap: CapabilityId,
        level: CapabilityLevel,
        actor: &str,
    ) -> Result<Vec<CapabilityState>> {
        let plan = plan_for(cap, level).ok_or_else(|| Error::BadRule("bad_capability".into()))?;
        let target = setting_target(bot_id);
        let value = Value::Bool(plan.tool_enabled);
        check_write(plan.setting_key, &target, Some(&value))?;
        let dir = self.data_dir_text();
        let actor = actor.to_owned();
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let tx = conn.transaction()?;
            seed(&tx, bot_id, &dir)?;
            let before = read_row(&tx, plan.setting_key, &target)?;
            upsert_row(&tx, plan.setting_key, &target, &value)?;
            let (scope, owner) = target.parts();
            let body = json!({
                "key": plan.setting_key,
                "scope": scope,
                "owner": owner,
                "before": before,
                "after": value,
            });
            let mut ev = NewEvent::new(CHANGED, actor, body.to_string());
            if let Target::Bot(id) = &target {
                ev.bot_id = Some(*id);
            }
            let (mut last_seq, _) = insert_in(&tx, &ev)?;
            apply_rules_in_tx(&tx, bot_id, &plan)?;
            last_seq = changed(&tx, bot_id)?.max(last_seq);
            let states = inspect_all(&tx, bot_id)?;
            tx.commit()?;
            let _ = notify.send(last_seq);
            Ok(states)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_dir;

    #[tokio::test]
    async fn capability_bundle_applies_tool_switch_and_rules_atomically_and_keeps_red_lines() {
        let db = Db::open(&temp_dir("gate-capabilities")).unwrap();
        let bot_id = 55;
        db.gate_add_rule(
            bot_id,
            NewGateRule {
                category: "file".into(),
                action: "read".into(),
                target: "/docs/**".into(),
                machine: "*".into(),
                result: "allow".into(),
                note: String::new(),
                enabled: true,
                hook: Hook::default(),
            },
        )
        .await
        .unwrap();

        let states = db
            .gate_apply_capability(
                bot_id,
                CapabilityId::Files,
                CapabilityLevel::Develop,
                "test",
            )
            .await
            .unwrap();
        let files = states
            .iter()
            .find(|s| s.id == CapabilityId::Files)
            .expect("files capability present");
        assert_eq!(files.level, CapabilityLevel::Develop);
        assert!(files.tool_enabled);
        assert!(files.aligned);
        let (v, _) = db
            .get_setting(
                "bot.tools.files",
                ViewCtx {
                    bot: Some(bot_id),
                    device: None,
                },
            )
            .await
            .unwrap();
        assert_eq!(v, json!(true));

        let rules = db.gate_rules(bot_id).await.unwrap();
        assert!(rules.iter().any(|r| {
            r.enabled && r.category == "file" && r.action == "delete" && r.target == "{workdir}/**"
        }));
        assert!(rules.iter().any(|r| {
            r.enabled && r.category == "command" && r.action == "run" && r.target == "cargo"
        }));
        assert!(rules.iter().any(|r| {
            !r.enabled
                && r.category == "file"
                && r.action == "delete"
                && r.result == "ask"
                && r.target == "**"
        }));
        assert!(rules.iter().any(|r| r.enabled && r.note == "@private"));
        assert!(rules.iter().any(|r| r.enabled && r.note == "@datadir"));
        assert!(rules.iter().any(|r| r.enabled && r.target == "/docs/**"));

        let states = db
            .gate_apply_capability(bot_id, CapabilityId::Files, CapabilityLevel::Off, "test")
            .await
            .unwrap();
        let files = states
            .iter()
            .find(|s| s.id == CapabilityId::Files)
            .expect("files capability present");
        assert_eq!(files.level, CapabilityLevel::Off);
        assert!(!files.tool_enabled);
        let rules = db.gate_rules(bot_id).await.unwrap();
        assert!(rules.iter().any(|r| {
            r.enabled
                && r.category == "file"
                && r.action == "delete"
                && r.result == "ask"
                && r.target == "**"
        }));
        assert!(rules.iter().any(|r| r.enabled && r.target == "/docs/**"));
    }
}
