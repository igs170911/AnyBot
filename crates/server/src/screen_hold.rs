//! Who has the screen of a machine: one conversation at a time, until its turn ends or it
//! has been quiet for two minutes (FR-scr-13, FR-thr-4). The host keeps this for its own screen
//! and for the screens of the hands, so two conversations never act on the same screen: another
//! conversation's action waits in line until the screen is free (or, on Linux, gets a desktop of
//! its own, see `held`).

mod held;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anybot_tools::{Curator, ToolContext};
use serde_json::Value;
use tokio::sync::Notify;

pub(crate) use held::{HeldComputer, HeldMachines};

/// How long a Bot that acted last keeps the screen from another conversation.
const LEASE: Duration = Duration::from_secs(120);

/// The actions that only look: they neither take the screen nor wait for it.
const LOOKS: &[&str] = &["screenshot", "zoom"];

/// The longest an action waits in line for another conversation to free the screen.
const WAIT_MAX: Duration = Duration::from_secs(600);

struct Hold {
    bot: i64,
    thread: i64,
    at: Instant,
}

/// What a call finds when it asks to act on a screen.
pub(crate) enum Pass {
    /// The screen is free for this conversation.
    Go,
    /// Not now; this is what to tell the Bot.
    Refused(String),
    /// Another conversation (of this Bot) has it, and the caller said it would rather go elsewhere than wait.
    Busy(i64),
    /// The person drove the screen while the call waited: it is not done, the Bot must look again.
    GaveBack,
}

/// The holds of every machine, and the machines whose screen the person drives; cheap to clone, in memory only.
#[derive(Clone)]
pub(crate) struct ScreenHold {
    holds: Arc<Mutex<HashMap<i64, Hold>>>,
    taken: Arc<Mutex<HashSet<i64>>>,
    released: Arc<Notify>,
    lease: Duration,
    wait_max: Duration,
}

impl Default for ScreenHold {
    fn default() -> Self {
        Self {
            holds: Arc::default(),
            taken: Arc::default(),
            released: Arc::default(),
            lease: LEASE,
            wait_max: WAIT_MAX,
        }
    }
}

impl std::fmt::Debug for ScreenHold {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ScreenHold")
    }
}

/// Whether `args` is an action that only looks at the screen.
fn only_looks(args: &Value) -> bool {
    args["action"].as_str().is_some_and(|a| LOOKS.contains(&a))
}

impl ScreenHold {
    /// Wait this long, not two minutes, before another conversation may take the screen (tests).
    #[cfg(test)]
    pub(crate) fn with_lease(mut self, lease: Duration) -> Self {
        self.lease = lease;
        self
    }

    /// Wait in line at most this long, not ten minutes (tests).
    #[cfg(test)]
    pub(crate) fn with_wait_max(mut self, wait: Duration) -> Self {
        self.wait_max = wait;
        self
    }

    fn holds(&self) -> std::sync::MutexGuard<'_, HashMap<i64, Hold>> {
        self.holds.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Take the screen of `machine` for `thread`; `Err` is the Bot that has it.
    pub(crate) fn claim(&self, machine: i64, bot: i64, thread: i64) -> Result<(), i64> {
        let mut holds = self.holds();
        let busy = holds
            .get(&machine)
            .filter(|h| h.thread != thread && h.at.elapsed() < self.lease)
            .map(|h| h.bot);
        if busy.is_none() {
            holds.insert(
                machine,
                Hold {
                    bot,
                    thread,
                    at: Instant::now(),
                },
            );
        }
        busy.map_or(Ok(()), Err)
    }

    /// Who has the screen of `machine` now: the Bot and the conversation.
    pub(crate) fn holder(&self, machine: i64) -> Option<(i64, i64)> {
        let holds = self.holds();
        holds
            .get(&machine)
            .filter(|h| h.at.elapsed() < self.lease)
            .map(|h| (h.bot, h.thread))
    }

    /// The conversation's turn ended: every screen it held is free.
    pub(crate) fn release(&self, thread: i64) {
        self.holds().retain(|_, h| h.thread != thread);
        // whoever waits in line looks again
        self.released.notify_waiters();
    }

    /// How long until the lease of whoever holds `machine` runs out (nothing when nobody does).
    fn lease_left(&self, machine: i64) -> Duration {
        self.holds().get(&machine).map_or(Duration::ZERO, |h| {
            self.lease.saturating_sub(h.at.elapsed())
        })
    }

    /// The person takes the screen of `machine` into their hands (`true`) or hands it back (`false`).
    pub(crate) fn set_taken(&self, machine: i64, taken: bool) {
        let mut set = self.taken.lock().unwrap_or_else(PoisonError::into_inner);
        if taken {
            set.insert(machine);
        } else {
            set.remove(&machine);
            self.released.notify_waiters();
        }
    }

    /// Whether the person drives the screen of `machine`.
    pub(crate) fn is_taken(&self, machine: i64) -> bool {
        let set = self.taken.lock().unwrap_or_else(PoisonError::into_inner);
        set.contains(&machine)
    }

    /// Wait while the person drives `machine`.
    pub(crate) async fn given_back(&self, machine: i64) {
        loop {
            let wake = self.released.notified();
            tokio::pin!(wake);
            // register before looking, so a hand-back between the two is not missed
            wake.as_mut().enable();
            if !self.is_taken(machine) {
                return;
            }
            wake.await;
        }
    }

    /// Wait while the person drives `machine`; `false` when the user stopped the turn first.
    async fn wait_released(&self, machine: i64, ctx: &ToolContext) -> bool {
        let mut ctx = ctx.clone();
        tokio::select! {
            () = self.given_back(machine) => true,
            () = ctx.cancelled() => false,
        }
    }

    /// May the call `args` of this conversation act on the screen of `machine`? When another conversation has it,
    /// the call waits in line (FR-scr-13) — unless `elsewhere`, when it is told who has it ([`Pass::Busy`]) to go elsewhere.
    pub(crate) async fn pass(
        &self,
        machine: i64,
        args: &Value,
        ctx: &ToolContext,
        elsewhere: bool,
    ) -> Pass {
        if only_looks(args) {
            return Pass::Go;
        }
        if self.is_taken(machine) {
            return if self.wait_released(machine, ctx).await {
                Pass::GaveBack
            } else {
                Pass::Refused(anybot_screen::stopped())
            };
        }
        match self.claim(machine, ctx.bot_id, ctx.thread_id) {
            Ok(()) => Pass::Go,
            Err(bot) if elsewhere => Pass::Busy(bot),
            Err(_) => self.queue(machine, ctx).await,
        }
    }

    /// Wait in line for the screen of `machine`: woken when a turn ends or the person hands a screen back, and when
    /// the holder's lease runs out; the person sees who it waits for under the step. Gives up when the user stops
    /// the turn, and after [`WAIT_MAX`].
    async fn queue(&self, machine: i64, ctx: &ToolContext) -> Pass {
        let mut stop = ctx.clone();
        let deadline = Instant::now() + self.wait_max;
        let mut told: Option<(i64, String)> = None;
        loop {
            let wake = self.released.notified();
            tokio::pin!(wake);
            // register before looking, so a release between the two is not missed
            wake.as_mut().enable();
            let bot = match self.claim(machine, ctx.bot_id, ctx.thread_id) {
                Ok(()) => return Pass::Go,
                Err(bot) => bot,
            };
            if told.as_ref().is_none_or(|(b, _)| *b != bot) {
                let name = bot_name(ctx, bot).await;
                let line = anybot_core::coded("screen_queue", &[("bot", &name)]);
                ctx.progress(&line).await;
                told = Some((bot, name));
            }
            let now = Instant::now();
            if now >= deadline {
                let name = told.map(|(_, n)| n).unwrap_or_default();
                let minutes = self.wait_max.as_secs().div_ceil(60);
                return Pass::Refused(anybot_screen::queue_gave_up(&name, minutes));
            }
            // a lease that ran out frees the screen without anyone saying so
            let nap = self
                .lease_left(machine)
                .max(Duration::from_millis(10))
                .min(deadline - now);
            tokio::select! {
                () = &mut wake => {}
                () = tokio::time::sleep(nap) => {}
                () = stop.cancelled() => return Pass::Refused(anybot_screen::queue_stopped()),
            }
        }
    }
}

/// The name of Bot `bot`, or its number when it cannot be read.
pub(crate) async fn bot_name(ctx: &ToolContext, bot: i64) -> String {
    match ctx.db.get_bot(bot).await {
        Ok(Some(b)) => b.name,
        _ => bot.to_string(),
    }
}

impl Curator for ScreenHold {
    fn turn_ended(&self, _bot: i64, thread: i64) {
        self.release(thread);
    }
}
