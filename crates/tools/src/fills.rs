//! Where a login, card or contact comes from when a tool types it into a page (FR-sec-13, FR-sec-18).
//!
//! On the host that is the vault. A hand has no vault: it asks the host for
//! the one field, once, over the encrypted connection (`anybot-machine`).

use anybot_store::{Use, Vault};
use serde_json::Value;

use crate::{BoxFuture, ToolContext};

/// What a secret is, without its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FillInfo {
    /// Its name.
    pub name: String,
    /// `login`, `card`, `contact`…
    pub kind: String,
    /// The sites a login lists.
    pub sites: Vec<String>,
}

/// The source of the values a tool types into a page.
pub trait Fills: Send + Sync {
    /// What secret `id` is; `None` when there is no such secret.
    fn info<'a>(
        &'a self,
        ctx: &'a ToolContext,
        id: i64,
    ) -> BoxFuture<'a, Result<Option<FillInfo>, String>>;

    /// The text of `field` of secret `id`, for `ctx`'s Bot, recorded as a use
    /// for `purpose`. The caller has asked the permission gate. `None` when
    /// the secret has no such field.
    fn reveal<'a>(
        &'a self,
        ctx: &'a ToolContext,
        id: i64,
        field: &'a str,
        purpose: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>>;
}

/// No secrets: nothing can be filled.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoFills;

impl Fills for NoFills {
    fn info<'a>(
        &'a self,
        _ctx: &'a ToolContext,
        _id: i64,
    ) -> BoxFuture<'a, Result<Option<FillInfo>, String>> {
        Box::pin(async { Ok(None) })
    }

    fn reveal<'a>(
        &'a self,
        _ctx: &'a ToolContext,
        _id: i64,
        _field: &'a str,
        _purpose: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>> {
        Box::pin(async { Ok(None) })
    }
}

/// The vault of this program.
#[derive(Debug, Clone)]
pub struct VaultFills(pub Vault);

impl Fills for VaultFills {
    fn info<'a>(
        &'a self,
        ctx: &'a ToolContext,
        id: i64,
    ) -> BoxFuture<'a, Result<Option<FillInfo>, String>> {
        Box::pin(async move {
            let found = self
                .0
                .secret_info(&ctx.db, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(found.map(|i| FillInfo {
                sites: i.meta["sites"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default(),
                name: i.name,
                kind: i.kind,
            }))
        })
    }

    fn reveal<'a>(
        &'a self,
        ctx: &'a ToolContext,
        id: i64,
        field: &'a str,
        purpose: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>> {
        Box::pin(async move {
            let using = Use {
                bot_id: ctx.bot_id,
                purpose,
                approved_by: "gate",
            };
            let fill = self
                .0
                .reveal_fields_for_bot(&ctx.db, id, using)
                .await
                .map_err(|e| e.to_string())?;
            Ok(fill.value(field))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn without_secrets_nothing_is_found() {
        let s = crate::test_support::setup("tools-no-fills", 0).await;
        let (ctx, _stop) = s.ctx("c1");
        assert_eq!(NoFills.info(&ctx, 1).await, Ok(None));
        assert_eq!(NoFills.reveal(&ctx, 1, "password", "x").await, Ok(None));
    }
}
