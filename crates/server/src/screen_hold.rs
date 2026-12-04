//! Who has the screen of a machine: one conversation at a time, until its turn ends or it
//! has been quiet for two minutes (FR-scr-13, FR-thr-4). The host keeps this for its own screen
//! and for the screens of the hands, so two conversations never act on the same screen.

mod held;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anybot_tools::{Curator, ToolContext};
use serde_json::Value;

pub(crate) use held::{HeldComputer, HeldMachines};

/// How long a Bot that acted last keeps the screen from another conversation.
const LEASE: Duration = Duration::from_secs(120);

/// The actions that only look: they neither take the screen nor wait for it.
const LOOKS: &[&str] = &["screenshot", "zoom"];

struct Hold {
    bot: i64,
    thread: i64,
    at: Instant,
}

/// The holds of every machine; cheap to clone, in memory only.
#[derive(Clone)]
pub(crate) struct ScreenHold {
    holds: Arc<Mutex<HashMap<i64, Hold>>>,
    lease: Duration,
}

impl Default for ScreenHold {
    fn default() -> Self {
        Self {
            holds: Arc::default(),
            lease: LEASE,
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

    fn holds(&self) -> std::sync::MutexGuard<'_, HashMap<i64, Hold>> {
        self.holds.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Take the screen of `machine` for `thread`; `Err` is the Bot that has it.
    fn claim(&self, machine: i64, bot: i64, thread: i64) -> Result<(), i64> {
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

    /// The conversation's turn ended: every screen it held is free.
    pub(crate) fn release(&self, thread: i64) {
        self.holds().retain(|_, h| h.thread != thread);
    }

    /// May the call `args` of this conversation go on the screen of `machine`? `Err` is what to tell the Bot.
    pub(crate) async fn pass(
        &self,
        machine: i64,
        args: &Value,
        ctx: &ToolContext,
    ) -> Result<(), String> {
        if only_looks(args) {
            return Ok(());
        }
        let Err(bot) = self.claim(machine, ctx.bot_id, ctx.thread_id) else {
            return Ok(());
        };
        let name = match ctx.db.get_bot(bot).await {
            Ok(Some(b)) => b.name,
            _ => bot.to_string(),
        };
        Err(anybot_screen::in_use(&name))
    }
}

impl Curator for ScreenHold {
    fn turn_ended(&self, _bot: i64, thread: i64) {
        self.release(thread);
    }
}
