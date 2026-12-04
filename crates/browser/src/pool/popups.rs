//! Pages the Bot's pages open (`window.open`, `target=_blank`, sign-in popups): they join the tabs of
//! the turn that opened them, so the live view and the `tabs` action see them, and they leave with them.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::cdp::{Cdp, Event};
use crate::instance::Tab;
use crate::page::Page;

use super::{Browser, Entry, Inner};

const CHECK_EVERY: Duration = Duration::from_secs(5);

fn text<'a>(v: &'a Value, pointer: &str) -> Option<&'a str> {
    v.pointer(pointer)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

impl Browser {
    /// Follow the targets of one running browser until it is gone.
    pub(super) fn watch_popups(&self, profile: i64, cdp: Cdp, pgid: Option<i32>) {
        let weak = Arc::downgrade(&self.inner);
        let mut events = cdp.subscribe();
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(CHECK_EVERY);
            loop {
                tokio::select! {
                    got = events.recv() => match got {
                        Ok(ev) => {
                            let Some(inner) = weak.upgrade() else { break };
                            Browser { inner }.on_target_event(profile, &cdp, ev).await;
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                        Err(_) => break,
                    },
                    _ = tick.tick() => {
                        let Some(inner) = weak.upgrade() else { break };
                        if !still_running(&inner, profile, pgid).await {
                            break;
                        }
                    }
                }
            }
        });
    }

    async fn on_target_event(&self, profile: i64, cdp: &Cdp, ev: Event) {
        match ev.method.as_str() {
            "Target.attachedToTarget" => self.popup_opened(profile, cdp, &ev.params).await,
            "Target.targetDestroyed" => {
                if let Some(id) = text(&ev.params, "/targetId") {
                    let mut all = self.inner.running.lock().await;
                    if let Some(run) = all.get_mut(&profile) {
                        run.tabs.retain(|e| e.page.tab.target_id != id);
                    }
                }
            }
            _ => {}
        }
    }

    async fn popup_opened(&self, profile: i64, cdp: &Cdp, params: &Value) {
        // a tab made by `open_tab` has no opener: it sets itself up
        let (Some(opener), Some(target_id), Some(session)) = (
            text(params, "/targetInfo/openerId"),
            text(params, "/targetInfo/targetId"),
            text(params, "/sessionId"),
        ) else {
            return;
        };
        let parent = {
            let all = self.inner.running.lock().await;
            all.get(&profile).and_then(|r| {
                r.tabs
                    .iter()
                    .find(|e| e.page.tab.target_id == opener)
                    .map(|e| (e.page.clone(), e.owner))
            })
        };
        let Some((parent, owner)) = parent else {
            // somebody else's page: do not leave it held
            let _ = cdp
                .call("Runtime.runIfWaitingForDebugger", json!({}), Some(session))
                .await;
            return;
        };
        let tab = Tab {
            target_id: target_id.to_owned(),
            session: session.to_owned(),
        };
        let Ok(page) =
            Page::attach_from(cdp.clone(), tab, self.inner.gate.clone(), Some(&parent)).await
        else {
            return;
        };
        let mut all = self.inner.running.lock().await;
        if let Some(run) = all.get_mut(&profile) {
            run.tabs.push(Entry {
                page,
                owner,
                last_used: Instant::now(),
            });
        }
    }
}

async fn still_running(inner: &Arc<Inner>, profile: i64, pgid: Option<i32>) -> bool {
    let mut all = inner.running.lock().await;
    all.get_mut(&profile)
        .is_some_and(|r| r.inst.alive() && r.inst.pgid() == pgid)
}
