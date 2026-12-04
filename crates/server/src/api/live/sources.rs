//! The list of pictures a conversation has: its browser tab and the screen of each machine the Bot
//! may use, with the reason for each one that cannot be looked at (the page translates the code).

use anybot_store::HOST_ID;
use serde_json::{Value, json};

use crate::api::screen::live::readiness;
use crate::error::ApiError;
use crate::state::AppState;

fn machine_json(m: &anybot_store::Machine) -> Value {
    let name = if m.alias.is_empty() {
        &m.name
    } else {
        &m.alias
    };
    json!({ "id": m.id, "name": name, "is_host": m.is_host })
}

/// One screen: ok, or the code why not (`offline`, `no_screen`, or the screen tool's own code).
async fn screen_source(state: &AppState, m: &anybot_store::Machine) -> Value {
    let id = format!("screen:{}", m.id);
    let base = |ok: bool, reason: &str, params: Value| {
        json!({ "id": id, "kind": "screen", "machine": machine_json(m), "ok": ok,
                "reason": if ok { Value::Null } else { json!(reason) }, "params": params })
    };
    if !m.is_host && !state.hub().is_online(m.id) {
        return base(false, "offline", Value::Null);
    }
    let r = readiness(state, m).await;
    if !r.screen {
        return base(false, "no_screen", Value::Null);
    }
    if !r.ready {
        return base(false, &r.code, r.params);
    }
    base(true, "", Value::Null)
}

/// The browser (one tab per conversation, whichever Bot works in it), then the host and the Bot's
/// hands; `used` is a machine the Bot used its screen on, kept in the list even if not on the Bot's list.
pub(super) async fn sources(
    state: &AppState,
    thread: i64,
    opened_browser: bool,
    used: Option<i64>,
) -> Result<Vec<Value>, ApiError> {
    let bot = state.db().get_thread(thread).await?.map(|t| t.bot_id);
    let mut ids = vec![HOST_ID];
    if let Some(bot) = bot {
        ids.extend(state.db().bot_machines(bot).await?);
    }
    ids.extend(used);
    let mut out = vec![json!({
        "id": "browser", "kind": "browser", "ok": opened_browser,
        "reason": if opened_browser { Value::Null } else { json!("no_browser") },
    })];
    let mut done = Vec::new();
    for id in ids {
        if done.contains(&id) {
            continue;
        }
        done.push(id);
        if let Some(m) = state.db().get_machine(id).await? {
            out.push(screen_source(state, &m).await);
        }
    }
    Ok(out)
}
