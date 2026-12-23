//! Running the last answer again, and answering a last message that got no reply.

#[cfg(test)]
mod tests;

use crate::agent::Agent;
use crate::error::{Error, Result};
use crate::projection::{Item, Status, project};

impl Agent {
    /// Write the last answer again. The old one stays as a version. Only
    /// when the thread is idle and the last thing in it is a finished (or
    /// failed) answer. In a group chat that is the last member's answer of
    /// the last round: only that member answers again.
    pub async fn regenerate(&self, thread_id: i64) -> Result<()> {
        self.ensure_writable()?;
        let thread = self.thread(thread_id).await?;
        self.settle(thread_id).await;
        let l = self.lock_of(thread_id);
        let _g = l.lock().await;
        self.ready_to_rerun(&thread).await?;
        match self.last_item(&thread).await? {
            Some(Item::Bot {
                turn_id, status, ..
            }) if status != Status::Running => {
                self.start_with(&thread, Some(turn_id));
                Ok(())
            }
            _ => Err(Error::invalid("regenerate_not_last")),
        }
    }

    /// Answer the last message again when it got no reply. Nothing new is
    /// stored for the message itself.
    pub async fn resend(&self, thread_id: i64) -> Result<()> {
        let thread = self.thread(thread_id).await?;
        self.settle(thread_id).await;
        let l = self.lock_of(thread_id);
        let _g = l.lock().await;
        self.ready_to_rerun(&thread).await?;
        match self.last_item(&thread).await? {
            Some(Item::User { .. }) => {
                self.start_with(&thread, None);
                Ok(())
            }
            _ => Err(Error::invalid("resend_already_answered")),
        }
    }

    /// Let the Bot's main model rest, so the next run starts with its first
    /// fallback (the error card's 「用備用模型」). Nothing happens when the
    /// Bot has no model of its own (a group chat).
    pub async fn rest_main_model(&self, thread_id: i64) -> Result<()> {
        let thread = self.thread(thread_id).await?;
        let models = self.db().get_bot_models(thread.bot_id).await?;
        if let Some(main) = models.iter().find(|m| m.rank == 0) {
            self.inner.cooldown.put(main.provider_id, &main.model);
        }
        Ok(())
    }

    /// A turn that just stored `turn.ended` still holds the thread for a moment
    /// (it checks the queue under the thread's lock before letting go). A
    /// press that follows the end right away waits for that instead of being
    /// told the thread is busy. Called before taking the lock.
    async fn settle(&self, thread_id: i64) {
        for _ in 0..25 {
            if self.active(thread_id).is_none() {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    }

    /// The thread must be idle; a turn left open by a crash is closed.
    async fn ready_to_rerun(&self, thread: &anybot_store::Thread) -> Result<()> {
        if self.active(thread.id).is_some() {
            return Err(Error::Busy);
        }
        self.recover(thread).await
    }

    /// The last message or answer, not counting lines of the chat itself nor what the person
    /// said while the turn worked: that turn read it, so its answer is still the last one.
    async fn last_item(&self, thread: &anybot_store::Thread) -> Result<Option<Item>> {
        let events = self.db().thread_history(thread.id).await?;
        Ok(project(&events).into_iter().rfind(|i| {
            !matches!(
                i,
                Item::Notice { .. }
                    | Item::Margin { .. }
                    | Item::User {
                        interjected: true,
                        ..
                    }
            )
        }))
    }
}
