//! Running the last answer again, and answering a last message that got no reply.

#[cfg(test)]
mod tests;

use crate::agent::Agent;
use crate::error::{Error, Result};
use crate::projection::{Item, Status, project};

impl Agent {
    /// Write the last answer again. The old one stays as a version. Only
    /// when the thread is idle and the last thing in it is a finished (or
    /// failed) answer of a single Bot.
    pub async fn regenerate(&self, thread_id: i64) -> Result<()> {
        let thread = self.thread(thread_id).await?;
        let l = self.lock_of(thread_id);
        let _g = l.lock().await;
        self.ready_to_rerun(&thread).await?;
        let is_group = self
            .db()
            .get_bot(thread.bot_id)
            .await?
            .is_some_and(|b| b.kind == "group");
        if is_group {
            return Err(Error::Invalid("群組聊天還不能重新產生".into()));
        }
        match self.last_item(&thread).await? {
            Some(Item::Bot {
                turn_id, status, ..
            }) if status != Status::Running => {
                self.start_with(&thread, Some(turn_id)).await;
                Ok(())
            }
            _ => Err(Error::Invalid("只有最後一則回答可以重新產生".into())),
        }
    }

    /// Answer the last message again when it got no reply. Nothing new is
    /// stored for the message itself.
    pub async fn resend(&self, thread_id: i64) -> Result<()> {
        let thread = self.thread(thread_id).await?;
        let l = self.lock_of(thread_id);
        let _g = l.lock().await;
        self.ready_to_rerun(&thread).await?;
        match self.last_item(&thread).await? {
            Some(Item::User { .. }) => {
                self.start_with(&thread, None).await;
                Ok(())
            }
            _ => Err(Error::Invalid("最後一則訊息已經有回覆了".into())),
        }
    }

    /// The thread must be idle; a turn left open by a crash is closed.
    async fn ready_to_rerun(&self, thread: &anybot_store::Thread) -> Result<()> {
        if self.active(thread.id).is_some() {
            return Err(Error::Busy);
        }
        self.recover(thread).await
    }

    /// The last message or answer, not counting lines of the chat itself.
    async fn last_item(&self, thread: &anybot_store::Thread) -> Result<Option<Item>> {
        let events = self.db().thread_history(thread.id).await?;
        Ok(project(&events)
            .into_iter()
            .rfind(|i| !matches!(i, Item::Notice { .. })))
    }
}
