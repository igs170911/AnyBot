//! Asking a hand to check again what it can do, for 管理 › 機器's 「重試」 (FR-scr-24).

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use super::{Hub, now_ms};
use crate::{Caps, Msg, words};

/// How long a hand gets to answer: it may be downloading the driver.
const WAIT: Duration = Duration::from_secs(180);

static ASKS: AtomicU64 = AtomicU64::new(0);

impl Hub {
    /// Ask the hand `id` to check again and keep what it says as the machine's caps.
    pub async fn recheck(&self, id: i64) -> Result<Caps, String> {
        let live = self.alive(id).await?;
        let call = format!("recheck-{}", ASKS.fetch_add(1, Ordering::Relaxed));
        let mut rx = live.calls.open(&call);
        if live
            .out
            .send(Msg::Recheck { id: call.clone() })
            .await
            .is_err()
        {
            live.calls.close(&call);
            return Err(words::lost(&live.name));
        }
        let got = tokio::time::timeout(WAIT, rx.recv()).await;
        live.calls.close(&call);
        let Ok(Some(Msg::Rechecked { caps, .. })) = got else {
            return Err(words::lost(&live.name));
        };
        let machine = self.inner.db.get_machine(id).await.ok().flatten();
        let (version, needs_update) = machine.map_or_else(
            || (caps.version.clone(), false),
            |m| (m.version, m.needs_update),
        );
        self.inner
            .db
            .set_machine_caps(id, caps.to_json(), version, needs_update)
            .await
            .map_err(|e| e.to_string())?;
        let _ = self.inner.db.touch_machine(id, now_ms()).await;
        let _ = self.inner.changes.send(id);
        Ok(caps)
    }
}
