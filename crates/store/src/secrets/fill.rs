//! A login, card or contact opened for a Bot that fills it into a web page (FR-sec-5, FR-sec-13).

use serde_json::Value;

use super::records::{Kind, Use};
use super::{Vault, totp};
use crate::Db;
use crate::error::{Error, Result};
use crate::settings::now_ms;

/// The fields of one secret, for the code about to type them into a page.
pub struct Fill {
    /// What it is.
    pub kind: Kind,
    /// Its name.
    pub name: String,
    fields: Value,
    totp_code: Option<String>,
}

impl std::fmt::Debug for Fill {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Fill")
            .field("kind", &self.kind)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl Fill {
    /// The text of field `name` (`username`, `password`, `number`, `phone`…);
    /// `otp` is the current 6-digit code of the login's two-step secret.
    /// `None` when the secret has no such field or it is empty.
    pub fn value(&self, name: &str) -> Option<String> {
        if name == "otp" {
            return self.totp_code.clone();
        }
        self.fields
            .get(name)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    }

    /// The names of the fields that have a value, in the order a person reads them.
    pub fn names(&self) -> Vec<&'static str> {
        let all: &[&'static str] = match self.kind {
            Kind::Login => &["username", "password", "otp"],
            Kind::Card => &["number", "expiry", "cvv", "holder"],
            _ => &["name", "phone", "email", "address"],
        };
        all.iter()
            .copied()
            .filter(|n| self.value(n).is_some())
            .collect()
    }
}

impl Vault {
    /// Open a login, card or contact for a Bot that is about to type it into
    /// a page: checks the kind, records the use (last-used columns and an
    /// activity event without the value) and returns the fields. The caller
    /// has already asked the permission gate.
    pub async fn reveal_fields_for_bot(&self, db: &Db, id: i64, using: Use<'_>) -> Result<Fill> {
        let info = self
            .secret_info(db, id)
            .await?
            .ok_or(Error::NoSuchSecret(id))?;
        let kind = Kind::parse(&info.kind)
            .filter(|k| k.is_structured())
            .ok_or_else(|| Error::bad_secret("secret_not_fillable", &[("name", &info.name)]))?;
        let plain = self
            .reveal_for_request(db, id)
            .await?
            .ok_or(Error::NoSuchSecret(id))?;
        let fields: Value =
            serde_json::from_str(&plain).map_err(|_| Error::SecretUnreadable(id))?;
        let secs = u64::try_from(now_ms() / 1000).unwrap_or(0);
        let totp_code = fields["totp"]
            .as_str()
            .filter(|s| !s.is_empty())
            .and_then(|s| totp::code(s, secs));
        self.record_use(db, id, &info.name, using).await?;
        Ok(Fill {
            kind,
            name: info.name,
            fields,
            totp_code,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use super::*;
    use crate::secrets::NewSecret;
    use crate::secrets::tests::Memory;
    use crate::test_support::temp_dir;

    fn new(kind: Kind, name: &str, fields: &Value) -> NewSecret {
        NewSecret {
            kind,
            name: name.to_owned(),
            env_name: None,
            hint: String::new(),
            bots: Vec::new(),
            value: fields.to_string(),
        }
    }

    fn using() -> Use<'static> {
        Use {
            bot_id: 0,
            purpose: "browser fill threads.net",
            approved_by: "user",
        }
    }

    // FR-sec-5
    #[tokio::test]
    async fn a_login_gives_user_password_and_a_six_digit_code_and_the_use_is_logged() {
        let db = Db::open(&temp_dir("secret-fill")).unwrap();
        let vault = Vault::new(Arc::new(Memory::default()));
        let login = json!({"sites": ["threads.net"], "username": "me", "password": "Hunter2-pass", "totp": "GEZDGNBVGY3TQOJQ"});
        let id = vault
            .add_secret(&db, new(Kind::Login, "threads", &login))
            .await
            .unwrap();
        let before = db.tail_seq().await.unwrap();
        let fill = vault.reveal_fields_for_bot(&db, id, using()).await.unwrap();
        assert_eq!(fill.value("username").as_deref(), Some("me"));
        assert_eq!(fill.value("password").as_deref(), Some("Hunter2-pass"));
        let code = fill.value("otp").unwrap();
        assert_eq!(code.len(), 6);
        assert!(code.chars().all(|c| c.is_ascii_digit()));
        assert_eq!(fill.names(), ["username", "password", "otp"]);
        let events = db.read_since(before, 10).await.unwrap();
        assert_eq!(events.len(), 1);
        assert!(events[0].data.body.contains("\"use\""));
        assert!(!events[0].data.body.contains("Hunter2-pass"));
        assert!(!format!("{fill:?}").contains("Hunter2-pass"));
    }

    #[tokio::test]
    async fn a_login_without_a_two_step_key_has_no_code_and_a_service_key_cannot_be_filled() {
        let db = Db::open(&temp_dir("secret-fill-plain")).unwrap();
        let vault = Vault::new(Arc::new(Memory::default()));
        let login = json!({"sites": [], "username": "me", "password": "Hunter2-pass"});
        let id = vault
            .add_secret(&db, new(Kind::Login, "a", &login))
            .await
            .unwrap();
        let fill = vault.reveal_fields_for_bot(&db, id, using()).await.unwrap();
        assert_eq!(fill.value("otp"), None);
        let key = vault
            .add_secret(
                &db,
                NewSecret {
                    kind: Kind::CommandKey,
                    name: "k".into(),
                    env_name: Some("TOKEN".into()),
                    hint: String::new(),
                    bots: Vec::new(),
                    value: "tok".into(),
                },
            )
            .await
            .unwrap();
        assert!(
            vault
                .reveal_fields_for_bot(&db, key, using())
                .await
                .is_err()
        );
        assert!(
            vault
                .reveal_fields_for_bot(&db, key + 50, using())
                .await
                .is_err()
        );
    }
}
