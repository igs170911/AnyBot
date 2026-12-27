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
/// How often, and how many times, a popup that shows no address yet is looked at again.
const ARRIVE_EVERY: Duration = Duration::from_millis(100);
const ARRIVES: u32 = 20;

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
            "Target.targetCreated" if cdp.is_persons() => {
                self.popup_in_persons(profile, cdp, &ev.params).await;
            }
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

    /// In the person's browser no page is held at its start (theirs would be too): a page that a page of the Bot's
    /// opened is attached to when it is seen, which is told as any other popup is.
    async fn popup_in_persons(&self, profile: i64, cdp: &Cdp, params: &Value) {
        let (Some(opener), Some(target)) = (
            text(params, "/targetInfo/openerId"),
            text(params, "/targetInfo/targetId"),
        ) else {
            return;
        };
        let ours = {
            let all = self.inner.running.lock().await;
            all.get(&profile)
                .is_some_and(|r| r.tabs.iter().any(|e| e.page.tab.target_id == opener))
        };
        if ours {
            let to = json!({ "targetId": target, "flatten": true });
            let _ = cdp.call("Target.attachToTarget", to, None).await;
        }
    }

    /// A popup in the person's browser was on its way before its guard stood: the address it went to is asked about
    /// now, and it is closed when the answer is no.
    async fn let_popup_stay(&self, parent: &Page, page: &Page) -> bool {
        if !page.cdp.is_persons() {
            return true;
        }
        let mut url = String::new();
        for _ in 0..ARRIVES {
            url = page.url_title().await.0;
            // the guard stood in time and has asked already
            if page.state().asked() {
                return true;
            }
            if !url.is_empty() && url != "about:blank" {
                break;
            }
            tokio::time::sleep(ARRIVE_EVERY).await;
        }
        if url.is_empty() {
            return true;
        }
        let Err(why) = page.check_nav(&url).await else {
            return true;
        };
        parent.state().note_blocked(why);
        let gone = json!({ "targetId": page.tab.target_id });
        let _ = page.cdp.call("Target.closeTarget", gone, None).await;
        false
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
        if !self.let_popup_stay(&parent, &page).await {
            return;
        }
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
