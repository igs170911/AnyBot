//! Which machine a call runs on (FR-mach-11): the one it names, or where the conversation works now.

use anybot_store::{HOST_ID, Machine, machine_ref, parse_machine_ref};
use serde_json::Value;

use super::Turn;

/// The machine `text` names: a number, a name or an alias (FR-mach-12).
fn named(all: &[Machine], text: &str) -> Option<i64> {
    let text = text.trim();
    let by_ref = parse_machine_ref(text);
    let lower = text.to_lowercase();
    all.iter()
        .find(|m| {
            Some(m.id) == by_ref
                || m.name.to_lowercase() == lower
                || (!m.alias.is_empty() && m.alias.to_lowercase() == lower)
        })
        .map(|m| m.id)
}

impl Turn<'_> {
    /// Write `args.machine` for a call of a tool that can run on another
    /// machine: what the model named, else the conversation's current
    /// machine (nothing when that is the host). The gate then judges the call
    /// with it, and the call runs there. `Err` says why the call cannot go on.
    pub(super) async fn place(&self, tool: &str, args: &mut Value) -> Result<(), String> {
        let machines = self.agent.toolbox().machines();
        if !machines.remote(tool) || !args.is_object() {
            return Ok(());
        }
        let db = self.agent.db();
        let given = args["machine"]
            .as_str()
            .map(str::trim)
            .filter(|m| !m.is_empty());
        let id = match given {
            Some(text) => {
                let all = db.list_machines().await.map_err(|e| e.to_string())?;
                named(&all, text).ok_or_else(|| {
                    let names: Vec<String> = all.iter().map(|m| m.name.clone()).collect();
                    crate::words::no_machine(text, &names)
                })?
            }
            None => db
                .machine_of_thread(self.thread.id, self.who)
                .await
                .map_err(|e| e.to_string())?,
        };
        if given.is_some() || id != HOST_ID {
            args["machine"] = Value::String(machine_ref(id));
        }
        Ok(())
    }
}

/// The hand a call is for, if `args.machine` names one.
pub(super) fn hand_of(args: &Value) -> Option<i64> {
    parse_machine_ref(args["machine"].as_str()?).filter(|id| *id != HOST_ID)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: i64, name: &str, alias: &str) -> Machine {
        Machine {
            id,
            name: name.into(),
            alias: alias.into(),
            is_host: id == HOST_ID,
            fingerprint: String::new(),
            caps_json: "{}".into(),
            version: String::new(),
            needs_update: false,
            last_seen_ms: None,
            created_ms: 0,
        }
    }

    // FR-mach-12
    #[test]
    fn a_machine_is_found_by_number_name_or_alias_without_case() {
        let all = [
            m(1, "Studio", ""),
            m(2, "nas", "家裡那台"),
            m(3, "build-box", "Build"),
        ];
        assert_eq!(named(&all, "host"), Some(1));
        assert_eq!(named(&all, "3"), Some(3));
        assert_eq!(named(&all, " NAS "), Some(2));
        assert_eq!(named(&all, "家裡那台"), Some(2));
        assert_eq!(named(&all, "build"), Some(3));
        assert_eq!(named(&all, "nope"), None);
        assert_eq!(hand_of(&serde_json::json!({"machine": "2"})), Some(2));
        assert_eq!(hand_of(&serde_json::json!({"machine": "host"})), None);
        assert_eq!(hand_of(&serde_json::json!({})), None);
    }
}
