//! The password hash and the logged-in devices.

#[cfg(test)]
mod tests;

use std::net::IpAddr;

use rusqlite::{OptionalExtension, Row, params};

use crate::Db;
use crate::error::Result;
use crate::settings::now_ms;

/// A device that has logged in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// Random id shown in the device list.
    pub id: String,
    /// Name the user gave it.
    pub name: String,
    /// `User-Agent` seen at login.
    pub user_agent: String,
    /// Login time, milliseconds since the Unix epoch.
    pub created_ms: i64,
    /// Last request time.
    pub last_seen_ms: i64,
    /// The address it was last used from; empty when not known.
    pub last_ip: String,
    /// When it was revoked, if it was.
    pub revoked_ms: Option<i64>,
}

const COLUMNS: &str = "id, name, user_agent, created_ms, last_seen_ms, revoked_ms, last_ip";

/// Devices seen less than this long ago are not written again.
const TOUCH_AFTER_MS: i64 = 30_000;

fn from_row(r: &Row<'_>) -> rusqlite::Result<Device> {
    Ok(Device {
        id: r.get(0)?,
        name: r.get(1)?,
        user_agent: r.get(2)?,
        created_ms: r.get(3)?,
        last_seen_ms: r.get(4)?,
        revoked_ms: r.get(5)?,
        last_ip: r.get(6)?,
    })
}

impl Db {
    /// The stored password hash (PHC string), if a password was set.
    pub async fn password_hash(&self) -> Result<Option<String>> {
        self.read(|conn| {
            Ok(conn
                .query_row("SELECT password_hash FROM auth WHERE id = 1", [], |r| {
                    r.get(0)
                })
                .optional()?)
        })
        .await
    }

    /// Store the first password hash. Returns false (and changes nothing)
    /// if a password is already set.
    pub async fn set_password_hash_if_unset(&self, hash: String) -> Result<bool> {
        self.write(move |conn| {
            let n = conn.execute(
                "INSERT OR IGNORE INTO auth (id, password_hash, set_ms) VALUES (1, ?1, ?2)",
                params![hash, now_ms()],
            )?;
            Ok(n == 1)
        })
        .await
    }

    /// Replace the password hash.
    pub async fn replace_password_hash(&self, hash: String) -> Result<()> {
        self.write(move |conn| {
            conn.execute(
                "INSERT INTO auth (id, password_hash, set_ms) VALUES (1, ?1, ?2)
                 ON CONFLICT (id) DO UPDATE SET password_hash = ?1, set_ms = ?2",
                params![hash, now_ms()],
            )?;
            Ok(())
        })
        .await
    }

    /// Register a logged-in device. `token_hash` is the sha256 hex of its token.
    pub async fn create_device(
        &self,
        id: String,
        name: String,
        user_agent: String,
        token_hash: String,
    ) -> Result<()> {
        self.write(move |conn| {
            let now = now_ms();
            conn.execute(
                "INSERT INTO devices (id, name, user_agent, token_hash, created_ms, last_seen_ms,
                                      read_floor_seq)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5, (SELECT COALESCE(MAX(seq), 0) FROM events))",
                params![id, name, user_agent, token_hash, now],
            )?;
            Ok(())
        })
        .await
    }

    /// The non-revoked device owning this token hash, asked for from `ip`. Notes when
    /// and from where it was used (at most every 30 seconds).
    pub async fn device_by_token(
        &self,
        token_hash: &str,
        ip: Option<IpAddr>,
    ) -> Result<Option<Device>> {
        let hash = token_hash.to_owned();
        let found = self
            .read(move |conn| {
                let sql = format!(
                    "SELECT {COLUMNS} FROM devices WHERE token_hash = ?1 AND revoked_ms IS NULL"
                );
                Ok(conn.query_row(&sql, [hash], from_row).optional()?)
            })
            .await?;
        let Some(mut device) = found else {
            return Ok(None);
        };
        let now = now_ms();
        let ip = ip.map_or_else(
            || device.last_ip.clone(),
            |ip| ip.to_canonical().to_string(),
        );
        // a new one has no address yet: that is written at once
        let first = device.last_ip.is_empty() && !ip.is_empty();
        if first || now - device.last_seen_ms >= TOUCH_AFTER_MS {
            device.last_ip.clone_from(&ip);
            let id = device.id.clone();
            self.write(move |conn| {
                conn.execute(
                    "UPDATE devices SET last_seen_ms = ?2, last_ip = ?3 WHERE id = ?1",
                    params![id, now, ip],
                )?;
                Ok(())
            })
            .await?;
            device.last_seen_ms = now;
        }
        Ok(Some(device))
    }

    /// All devices that are not revoked, newest login first.
    pub async fn list_devices(&self) -> Result<Vec<Device>> {
        self.read(|conn| {
            let sql = format!(
                "SELECT {COLUMNS} FROM devices WHERE revoked_ms IS NULL ORDER BY created_ms DESC, id"
            );
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map([], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Revoke every device (the password was reset): each must log in again.
    /// How many were logged in.
    pub async fn revoke_all_devices(&self) -> Result<usize> {
        self.write(|conn| {
            Ok(conn.execute(
                "UPDATE devices SET revoked_ms = ?1 WHERE revoked_ms IS NULL",
                params![now_ms()],
            )?)
        })
        .await
    }

    /// Revoke a device. Returns false if it does not exist or was already revoked.
    pub async fn revoke_device(&self, id: &str) -> Result<bool> {
        let id = id.to_owned();
        self.write(move |conn| {
            let n = conn.execute(
                "UPDATE devices SET revoked_ms = ?2 WHERE id = ?1 AND revoked_ms IS NULL",
                params![id, now_ms()],
            )?;
            Ok(n == 1)
        })
        .await
    }
}
