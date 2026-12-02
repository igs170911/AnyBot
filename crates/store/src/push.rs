//! Web Push: the VAPID public key and each device's subscription with its notification kinds.

use rusqlite::{OptionalExtension, params};

use crate::Db;
use crate::error::Result;
use crate::settings::now_ms;

/// What a device wants to hear about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushKind {
    /// A Bot finished something.
    Done,
    /// A Bot asks the user a question.
    Ask,
    /// A Bot waits for the user's approval.
    Approve,
}

impl PushKind {
    fn column(self) -> &'static str {
        match self {
            Self::Done => "kind_done",
            Self::Ask => "kind_ask",
            Self::Approve => "kind_approve",
        }
    }
}

/// One device's push subscription as the browser gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushSub {
    /// The device it belongs to.
    pub device_id: String,
    /// The push service URL.
    pub endpoint: String,
    /// The browser's public key (base64url).
    pub p256dh: String,
    /// The browser's auth secret (base64url).
    pub auth: String,
    /// Tell when a Bot finished.
    pub done: bool,
    /// Tell when a Bot asks a question.
    pub ask: bool,
    /// Tell when a Bot waits for approval.
    pub approve: bool,
}

const COLUMNS: &str = "device_id, endpoint, p256dh, auth, kind_done, kind_ask, kind_approve";

fn sub_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<PushSub> {
    Ok(PushSub {
        device_id: r.get(0)?,
        endpoint: r.get(1)?,
        p256dh: r.get(2)?,
        auth: r.get(3)?,
        done: r.get(4)?,
        ask: r.get(5)?,
        approve: r.get(6)?,
    })
}

impl Db {
    /// The VAPID public key (base64url) and the id of the secret holding the private key.
    pub async fn get_vapid(&self) -> Result<Option<(String, i64)>> {
        self.read(|c| {
            Ok(c.query_row(
                "SELECT public_key, secret_id FROM push_vapid WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
        })
        .await
    }

    /// Keep the VAPID key pair; false if one was stored in the meantime (the caller's loses).
    pub async fn put_vapid(&self, public_key: &str, secret_id: i64) -> Result<bool> {
        let public_key = public_key.to_owned();
        self.write(move |conn| {
            let n = conn.execute(
                "INSERT OR IGNORE INTO push_vapid (id, public_key, secret_id) VALUES (1, ?1, ?2)",
                params![public_key, secret_id],
            )?;
            Ok(n == 1)
        })
        .await
    }

    /// Store the device's subscription (kinds keep their old values when it had one).
    pub async fn put_push_sub(&self, sub: PushSub) -> Result<()> {
        self.write(move |conn| {
            conn.execute(
                "INSERT INTO push_subscriptions
                   (device_id, endpoint, p256dh, auth, kind_done, kind_ask, kind_approve, updated_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT (device_id) DO UPDATE SET endpoint = ?2, p256dh = ?3, auth = ?4,
                   kind_done = ?5, kind_ask = ?6, kind_approve = ?7, updated_ms = ?8",
                params![
                    sub.device_id,
                    sub.endpoint,
                    sub.p256dh,
                    sub.auth,
                    sub.done,
                    sub.ask,
                    sub.approve,
                    now_ms()
                ],
            )?;
            Ok(())
        })
        .await
    }

    /// The device's subscription.
    pub async fn get_push_sub(&self, device: &str) -> Result<Option<PushSub>> {
        let device = device.to_owned();
        self.read(move |c| {
            Ok(c.query_row(
                &format!("SELECT {COLUMNS} FROM push_subscriptions WHERE device_id = ?1"),
                [device],
                sub_row,
            )
            .optional()?)
        })
        .await
    }

    /// Forget the device's subscription; false if it had none.
    pub async fn delete_push_sub(&self, device: &str) -> Result<bool> {
        let device = device.to_owned();
        self.write(move |c| {
            Ok(c.execute(
                "DELETE FROM push_subscriptions WHERE device_id = ?1",
                [device],
            )? > 0)
        })
        .await
    }

    /// Forget every subscription with this endpoint (the push service said it is gone).
    pub async fn delete_push_endpoint(&self, endpoint: &str) -> Result<()> {
        let endpoint = endpoint.to_owned();
        self.write(move |c| {
            c.execute(
                "DELETE FROM push_subscriptions WHERE endpoint = ?1",
                [endpoint],
            )?;
            Ok(())
        })
        .await
    }

    /// Subscriptions of devices that are not revoked and want `kind`.
    pub async fn push_targets(&self, kind: PushKind) -> Result<Vec<PushSub>> {
        self.read(move |c| {
            let mut st = c.prepare(&format!(
                "SELECT {COLUMNS} FROM push_subscriptions s
                 WHERE s.{} = 1
                   AND EXISTS (SELECT 1 FROM devices d WHERE d.id = s.device_id AND d.revoked_ms IS NULL)",
                kind.column()
            ))?;
            let rows = st.query_map([], sub_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }
}

#[cfg(test)]
#[path = "push_tests.rs"]
mod tests;
