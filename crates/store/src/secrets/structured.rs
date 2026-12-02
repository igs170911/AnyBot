//! Editing and revealing logins, cards and contacts (secrets made of several fields).

use serde_json::{Value, json};

use super::records::{Kind, SecretPatch, log};
use super::{Vault, kinds, totp};
use crate::Db;
use crate::error::{Error, Result};
use crate::settings::now_ms;

/// A secret's value, for the user who typed the login password again.
#[derive(Debug, Clone)]
pub struct Revealed {
    /// A string for a service key or command key, an object of fields otherwise.
    pub value: Value,
    /// The current 6-digit code of a login with a two-step secret.
    pub totp_code: Option<String>,
    /// Seconds until that code changes.
    pub totp_left: Option<u64>,
}

/// Whether `fields` would be accepted as a new login, card or contact, without storing anything.
pub fn check_fields(kind: Kind, fields: &Value) -> Result<()> {
    kinds::prepare(kind, fields).map(|_| ())
}

impl Vault {
    /// For a login, card or contact: lay the patched fields over the stored
    /// ones and turn the patch's value into the new sealed payload. Returns
    /// the new `meta_json`. Other kinds and patches without a value are left alone.
    pub(super) async fn merge_fields(
        &self,
        db: &Db,
        id: i64,
        patch: &mut SecretPatch,
    ) -> Result<Option<String>> {
        let Some(value) = &patch.value else {
            return Ok(None);
        };
        let Some(info) = self.secret_info(db, id).await? else {
            return Ok(None);
        };
        let Some(kind) = Kind::parse(&info.kind).filter(|k| k.is_structured()) else {
            return Ok(None);
        };
        let changes: Value =
            serde_json::from_str(value).map_err(|_| Error::bad_secret("secret_fields_bad", &[]))?;
        let old = self
            .reveal_for_request(db, id)
            .await?
            .ok_or(Error::NoSuchSecret(id))?;
        let merged = kinds::merge(kind, &old, &changes)?;
        patch.value = Some(merged.payload);
        Ok(Some(merged.meta))
    }

    /// The value of secret `id` for the user (the caller has checked the
    /// login password). Written to the activity log.
    pub async fn reveal_for_user(&self, db: &Db, id: i64) -> Result<Option<Revealed>> {
        let Some(info) = self.secret_info(db, id).await? else {
            return Ok(None);
        };
        let Some(plain) = self.reveal_for_request(db, id).await? else {
            return Ok(None);
        };
        log(db, "reveal", id, &info.name, json!({})).await;
        if !Kind::parse(&info.kind).is_some_and(Kind::is_structured) {
            return Ok(Some(Revealed {
                value: Value::String(plain),
                totp_code: None,
                totp_left: None,
            }));
        }
        let value: Value = serde_json::from_str(&plain).map_err(|_| Error::SecretUnreadable(id))?;
        let secs = u64::try_from(now_ms() / 1000).unwrap_or(0);
        let code = value["totp"]
            .as_str()
            .filter(|s| !s.is_empty())
            .and_then(|s| totp::code(s, secs));
        let left = code
            .as_ref()
            .map(|_| totp::STEP_SECS - secs % totp::STEP_SECS);
        Ok(Some(Revealed {
            value,
            totp_code: code,
            totp_left: left,
        }))
    }
}
