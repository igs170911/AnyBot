//! The person's own hold on the browser of a conversation while they show the Bot a job: its tabs outlive the
//! turn they were opened in, and one is opened when there is none (the Bot answered, so its tabs are closed).

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex as StdMutex, MutexGuard, PoisonError};
use std::time::Duration;

use anybot_tools::{Permit, ToolContext};
use serde_json::json;

use super::{Browser, Owner};
use crate::error::{Error, Result};
use crate::guard;
use crate::page::Page;

/// The turn of a tab that belongs to no turn: the person's own.
const NO_TURN: i64 = 0;
/// How long the page the person comes back to is waited for: the live view shows the rest as it loads.
const LOAD_WAIT: Duration = Duration::from_millis(300);
/// How long a page that is about to close is asked where it is.
const ASK_WAIT: Duration = Duration::from_secs(1);

/// The conversations whose browser the person holds, and the page each one's Bot was on when its turn ended.
#[derive(Default)]
pub(crate) struct Own {
    held: StdMutex<HashSet<i64>>,
    left: StdMutex<HashMap<i64, String>>,
}

impl Own {
    fn held(&self) -> MutexGuard<'_, HashSet<i64>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn left(&self) -> MutexGuard<'_, HashMap<i64, String>> {
        self.left.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Page {
    /// Whether the tab is the person's own: what it opens is their act, not a step of the Bot's.
    pub(crate) fn is_persons(&self) -> bool {
        self.state().caller().is_some_and(|c| c.turn_id == NO_TURN)
    }

    /// Whether a rule keeps the person's own tab from `url`. Nobody is asked: the person is who typed it.
    pub(crate) async fn ruled_out(&self, url: &str) -> bool {
        let args = json!({ "action": "open", "url": url });
        match guard::call_of(self, "browser", Some("browser"), args) {
            Some(call) => self.gate.would_block(&call).await,
            None => true,
        }
    }
}

impl Browser {
    /// Whether the person holds the browser of `thread` ([`Browser::hold`]).
    pub fn is_held(&self, thread: i64) -> bool {
        self.taken().own.held().contains(&thread)
    }

    /// Take the browser of `thread` into the person's hands until [`Browser::let_go`], whatever the Bot's turns do:
    /// the tab that is open, else one of their own on the page the Bot was on last.
    pub async fn hold(&self, bot: i64, thread: i64) -> Result<()> {
        self.taken().own.held().insert(thread);
        self.set_taken(thread, true);
        let done = self.tab_for_person(bot, thread).await;
        if done.is_err() {
            self.taken().own.held().remove(&thread);
            self.set_taken(thread, false);
        }
        done
    }

    async fn tab_for_person(&self, bot: i64, thread: i64) -> Result<()> {
        if self.page_of_thread(thread).await.is_some() {
            return Ok(());
        }
        if self.executable().is_none() {
            return Err(Error::NoBrowser);
        }
        let (_never, stop) = tokio::sync::watch::channel(false);
        let ctx = ToolContext {
            db: self.db().clone(),
            bot_id: bot,
            thread_id: thread,
            turn_id: NO_TURN,
            step: 0,
            call_id: "show".to_owned(),
            stop,
            // no tool runs on this: there is nothing the gate has signed
            permit: Permit::signed(String::new()),
            sees: false,
            more: None,
        };
        let profile = self.profile_for(&ctx, None).await?;
        let page = self.new_page(&ctx, &profile).await?;
        let left = self.taken().own.left().get(&thread).cloned();
        if let Some(url) = left {
            // a page that does not come back leaves an empty tab, with the address bar over it
            let _ = page.navigate(&url, LOAD_WAIT).await;
        }
        Ok(())
    }

    /// The person is done with the browser of `thread`: their own tabs close, and the Bot may go on.
    pub async fn let_go(&self, bot: i64, thread: i64) {
        if self.taken().own.held().remove(&thread) {
            self.close_tabs(Owner {
                bot_id: bot,
                thread_id: thread,
                turn_id: NO_TURN,
            })
            .await;
        }
        self.set_taken(thread, false);
    }

    /// The turn of `owner` ended while the person holds the browser: its tabs are theirs from now on.
    pub(super) async fn keep_for_person(&self, owner: Owner) {
        let mut all = self.inner.running.lock().await;
        for e in all.values_mut().flat_map(|r| r.tabs.iter_mut()) {
            if e.owner == owner {
                e.owner.turn_id = NO_TURN;
                e.page.state().leave_turn(NO_TURN);
            }
        }
    }

    /// Remember the page the Bot is on in `thread`, for the person to come back to.
    pub(super) async fn note_left(&self, thread: i64) {
        let Some(page) = self.page_of_thread(thread).await else {
            return;
        };
        let at = tokio::time::timeout(ASK_WAIT, page.url_title()).await;
        if let Ok((url, _)) = at
            && url.starts_with("http")
        {
            self.taken().own.left().insert(thread, url);
        }
    }
}
