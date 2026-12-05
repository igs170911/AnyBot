//! Telling the hands which Bots there are (#532, #554): a hand deletes the browser profiles of every
//! other Bot, logins and all. It is told when a Bot is deleted and each time it connects, so a hand
//! that was offline then forgets the deleted Bot's profiles when it is back, with nothing to remember.

use super::{Hub, lock};
use crate::Msg;

impl Hub {
    /// The Bots that exist, as the message that tells a hand; `None` when they cannot be read (then
    /// nothing is said, so no hand deletes anything by mistake).
    async fn bots_msg(&self) -> Option<Msg> {
        let bots = self.inner.db.list_bots(false).await.ok()?;
        Some(Msg::Bots {
            alive: bots.into_iter().map(|b| b.id).collect(),
        })
    }

    /// Tell every connected hand which Bots there are (a Bot was deleted).
    pub async fn send_bots(&self) {
        let Some(msg) = self.bots_msg().await else {
            return;
        };
        let outs: Vec<_> = lock(&self.inner.live)
            .values()
            .map(|l| l.out.clone())
            .collect();
        for out in outs {
            let _ = out.send(msg.clone()).await;
        }
    }

    /// Tell the hand that just connected which Bots there are.
    pub(super) async fn send_bots_to(&self, out: &tokio::sync::mpsc::Sender<Msg>) {
        if let Some(msg) = self.bots_msg().await {
            let _ = out.send(msg).await;
        }
    }
}
