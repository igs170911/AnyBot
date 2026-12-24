//! What starts a workflow, set by a Bot: a time rule, a page to watch, or
//! only the run button. A page to watch goes past the gate like reading it.

use std::sync::Arc;

use anybot_tools::{Gate, GateCall, ToolContext, Verdict};
use serde_json::{Value, json};

use crate::graph::{Graph, Kind, NodeId, On, Watch};
use crate::schedule::Rule;
use crate::tool_words as w;

/// The page the call wants watched: a new one, or new words for the one there.
fn wanted(v: &Value, old: Option<&Watch>) -> Result<Option<Watch>, String> {
    if !v["watch"].is_object() {
        return Ok(None);
    }
    let field = |k: &str, was: Option<&String>| {
        v["watch"][k]
            .as_str()
            .map(|s| s.trim().to_owned())
            .or_else(|| was.cloned())
            .unwrap_or_default()
    };
    let new = Watch {
        url: field("url", old.map(|o| &o.url)),
        words: field("words", old.map(|o| &o.words)),
    };
    if new.address().is_none() {
        return Err(w::WATCH_URL.to_owned());
    }
    Ok(Some(new))
}

/// Refuse a page this Bot may not read (its rules for `web_fetch` decide).
pub(super) async fn may_watch(
    gate: Option<&Arc<dyn Gate>>,
    v: &Value,
    ctx: &ToolContext,
) -> Result<(), String> {
    if v["watch"]["url"].as_str().is_none() {
        return Ok(());
    }
    let url = wanted(v, None)?.and_then(|p| p.address());
    let gate = gate.ok_or_else(|| w::NOT_READY.to_owned())?;
    let call = GateCall {
        bot_id: ctx.bot_id,
        thread_id: ctx.thread_id,
        turn_id: ctx.turn_id,
        step: ctx.step,
        call_id: format!("{}~watch", ctx.call_id),
        tool: "web_fetch".to_owned(),
        category: Some("browser".to_owned()),
        args: json!({ "action": "open", "url": url }),
        stop: ctx.stop.clone(),
    };
    match gate.check(&call).await {
        Verdict::Allow(_) => Ok(()),
        Verdict::Deny(why) => Err(why),
    }
}

fn hourly() -> Result<Rule, String> {
    serde_json::from_value(json!({ "freq": "minutes", "every": 60 })).map_err(|e| e.to_string())
}

/// Set the trigger from `watch`, `schedule` or `manual_only`.
pub(super) fn trigger(
    g: &mut Graph,
    v: &Value,
    touched: &mut Vec<NodeId>,
    said: &mut Vec<String>,
) -> Result<(), String> {
    let Some(t) = g
        .nodes
        .iter_mut()
        .find(|n| matches!(n.kind, Kind::Trigger { .. }))
    else {
        return Ok(());
    };
    let Kind::Trigger { on, rule, watch } = &mut t.kind else {
        return Ok(());
    };
    let new_rule: Option<Rule> = if v["schedule"].is_object() {
        let r: Rule = serde_json::from_value(v["schedule"].clone())
            .map_err(|e| w::bad_schedule(&e.to_string()))?;
        if let Some(p) = r.problem() {
            return Err(w::bad_schedule(&p.to_string()));
        }
        Some(r)
    } else {
        None
    };
    if let Some(page) = wanted(v, watch.as_ref())? {
        let kept = rule.take().filter(|_| *on == On::Watch);
        let often = match new_rule.or(kept) {
            Some(r) => r,
            None => hourly()?,
        };
        said.push(w::watching(&page, &often));
        (*on, *rule, *watch) = (On::Watch, Some(often), Some(page));
    } else if let Some(r) = new_rule {
        said.push(w::said::scheduled(&w::rule(&r)));
        (*on, *rule, *watch) = (On::Schedule, Some(r), None);
    } else if v["manual_only"].as_bool() == Some(true) {
        said.push(w::said::MANUAL.to_owned());
        (*on, *rule, *watch) = (On::Manual, None, None);
    } else {
        return Ok(());
    }
    touched.push(t.id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use anybot_tools::BoxFuture;
    use anybot_tools::test_support::{AllowAll, setup};

    use super::*;

    struct DenyAll;

    impl Gate for DenyAll {
        fn check<'a>(&'a self, call: &'a GateCall) -> BoxFuture<'a, Verdict> {
            Box::pin(async move { Verdict::Deny(call.args["url"].to_string()) })
        }
    }

    fn set(g: &mut Graph, v: &Value) -> Result<Vec<String>, String> {
        let mut said = Vec::new();
        trigger(g, v, &mut Vec::new(), &mut said).map(|()| said)
    }

    #[test]
    fn a_bot_sets_a_page_to_watch_and_changes_only_what_it_names() {
        let mut g = Graph::new();
        let said = set(&mut g, &json!({ "watch": { "url": "shop.example/lamp" } })).unwrap();
        assert!(
            said[0].contains("shop.example/lamp") && said[0].contains("60"),
            "{said:?}"
        );
        set(&mut g, &json!({ "watch": { "words": "NT$" } })).unwrap();
        set(
            &mut g,
            &json!({ "watch": {}, "schedule": { "freq": "days", "time": "09:00" } }),
        )
        .unwrap();
        let (p, r) = g.watch().unwrap();
        assert_eq!(
            (p.url.as_str(), p.words.as_str()),
            ("shop.example/lamp", "NT$")
        );
        assert_eq!(r.time, "09:00");
        // a schedule alone is a schedule again
        set(
            &mut g,
            &json!({ "schedule": { "freq": "days", "time": "08:00" } }),
        )
        .unwrap();
        assert!(g.watch().is_none() && g.schedule().is_some());
        assert!(set(&mut g, &json!({ "watch": { "url": "ftp://x" } })).is_err());
    }

    #[tokio::test]
    async fn a_page_the_bot_may_not_read_is_not_watched() {
        let s = setup("watch-gate", 0).await;
        let (ctx, _stop) = s.ctx("c1");
        let v = json!({ "watch": { "url": "https://a.com" } });
        let yes: Arc<dyn Gate> = Arc::new(AllowAll);
        let no: Arc<dyn Gate> = Arc::new(DenyAll);
        assert!(may_watch(Some(&yes), &v, &ctx).await.is_ok());
        let why = may_watch(Some(&no), &v, &ctx).await;
        assert_eq!(why, Err("\"https://a.com\"".into()));
        assert!(may_watch(None, &v, &ctx).await.is_err());
        assert!(may_watch(None, &json!({}), &ctx).await.is_ok());
    }
}
