//! Commands (`/plan`, `/goal`, `/check`, and what the plan's and the goal's buttons send) that arrive while a turn
//! runs: each begins a turn of its own, whose kind it decides. Read by the running turn, or taken as the answer to
//! its card, it would be one more remark and do nothing.

use anybot_store::Thread;

use crate::agent::{Active, Agent, lock};
use crate::error::Result;
use crate::goal::mode::{Mode, mode_of};
use crate::projection::{QueuedItem, queue_of};

impl Agent {
    /// The command that `text` is in this thread. [`Mode::Plain`] in a group chat and by voice: neither has any.
    pub(crate) async fn command(&self, thread: &Thread, text: &str, voice: bool) -> Result<Mode> {
        let mode = mode_of(text, voice);
        if mode == Mode::Plain {
            return Ok(mode);
        }
        let chat = self.db().get_bot(thread.bot_id).await?;
        let in_group = chat.is_some_and(|b| b.kind == "group");
        Ok(if in_group { Mode::Plain } else { mode })
    }

    /// The 「立刻插話」 messages that the running turn reads itself: all but the commands.
    pub(crate) async fn remarks(&self, thread: &Thread) -> Result<Vec<QueuedItem>> {
        let events = self.db().thread_interjections(thread.id).await?;
        let mut out = Vec::new();
        for q in queue_of(&events).into_iter().filter(|q| q.now) {
            if self.command(thread, &q.text, q.voice).await? == Mode::Plain {
                out.push(q);
            }
        }
        Ok(out)
    }

    /// Whether the running turn waits at a card for the person to write something.
    pub(super) fn waits_at_card(&self, thread_id: i64, active: &Active) -> bool {
        let decision = lock(&active.decision);
        self.toolbox().questions().waits(thread_id)
            || decision.as_ref().is_some_and(|tx| !tx.is_closed())
    }
}

/// Whether giving up the plan or the goal is what was asked: the running turn is what is given up, so it does not
/// get to finish first.
pub(super) fn gives_up(command: Mode) -> bool {
    matches!(command, Mode::Abandoned | Mode::Dropped)
}
