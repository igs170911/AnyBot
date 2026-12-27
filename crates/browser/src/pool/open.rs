//! Opening a page for a turn: which browser it is in, and how many a turn may have (FR-br-2, FR-br-3).

use std::collections::HashMap;
use std::collections::hash_map::Entry as Slot;
use std::time::Instant;

use anybot_store::BrowserProfile;
use anybot_tools::ToolContext;

use super::{Browser, Entry, Owner, Running};
use crate::error::{Error, Result};
use crate::instance::Instance;
use crate::page::Page;

impl Browser {
    /// Open a new tab for `ctx`'s turn in `profile`, starting the browser if
    /// it is not running; the oldest unused tab of the turn is closed when
    /// the turn would go over the limit (FR-br-3).
    pub async fn new_page(&self, ctx: &ToolContext, profile: &BrowserProfile) -> Result<Page> {
        self.watch_turns();
        let mut all = self.inner.running.lock().await;
        if all.get_mut(&profile.id).is_some_and(|r| !r.inst.alive()) {
            all.remove(&profile.id);
        }
        if let Slot::Vacant(slot) = all.entry(profile.id) {
            let exe = self.ensure_executable(ctx).await?;
            let inst = match Instance::start(&exe, &self.profile_dir(profile.id)).await {
                Ok(inst) => {
                    self.note_started(inst.display());
                    inst
                }
                Err(err) => {
                    self.note_start_error(&err);
                    return Err(err);
                }
            };
            self.watch_over(&inst);
            self.watch_popups(profile.id, inst.cdp().clone(), inst.pgid());
            slot.insert(Running {
                inst,
                tabs: Vec::new(),
            });
        }
        self.tab_in(&mut all, profile.id, ctx, profile).await
    }

    /// One more tab for `ctx`'s turn in the running browser `key`.
    pub(super) async fn tab_in(
        &self,
        all: &mut HashMap<i64, Running>,
        key: i64,
        ctx: &ToolContext,
        profile: &BrowserProfile,
    ) -> Result<Page> {
        let max =
            usize::try_from(self.int_setting("browser.max_tabs", 6).await.max(1)).unwrap_or(6);
        let owner = Owner::of(ctx);
        let Some(run) = all.get_mut(&key) else {
            return Err(Error::Closed);
        };
        while run.tabs.iter().filter(|e| e.owner == owner).count() >= max {
            let oldest = run
                .tabs
                .iter()
                .enumerate()
                .filter(|(_, e)| e.owner == owner)
                .min_by_key(|(_, e)| e.last_used)
                .map(|(i, _)| i);
            let Some(i) = oldest else { break };
            let gone = run.tabs.remove(i);
            run.inst.close_tab(&gone.page.tab.target_id).await;
        }
        let tab = run.inst.open_tab().await?;
        let page = Page::attach(run.inst.cdp().clone(), tab, self.inner.gate.clone()).await?;
        page.set_caller(ctx);
        page.state.set_profile(profile.id);
        run.tabs.push(Entry {
            page: page.clone(),
            owner,
            last_used: Instant::now(),
        });
        Ok(page)
    }
}
