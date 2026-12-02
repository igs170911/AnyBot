//! `{{secret:名稱}}` in a command: filled in only at execution time, never shown to the model.

use rusqlite::params;

use super::Vault;
use super::records::{Kind, Use};
use crate::Db;
use crate::error::{Error, Result};

const OPEN: &str = "{{secret:";
const CLOSE: &str = "}}";

/// A command with its placeholders filled in. Run `command`, but show
/// `display` (the text the model wrote) in the steps and the log; both the
/// output and any error text still go through [`Vault::redactor`].
pub struct Resolved {
    /// The command to execute. Contains secret values.
    pub command: String,
    /// The command as written, placeholders intact. Safe to show.
    pub display: String,
    /// Names of the secrets that were filled in.
    pub used: Vec<String>,
    /// Environment variables to set for the command (`ENV=value`), for the
    /// command keys named in the call. Values are secret.
    pub env: Vec<(String, String)>,
}

impl std::fmt::Debug for Resolved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Resolved")
            .field("display", &self.display)
            .field("used", &self.used)
            .finish_non_exhaustive()
    }
}

/// What the model may be told about a command key: never the value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandKeyHint {
    /// Name, as written in `{{secret:name}}`.
    pub name: String,
    /// Environment variable that `env` calls set.
    pub env_name: String,
    /// The hint the user wrote.
    pub hint: String,
}

/// The placeholder names in `text`, in order, and an error for an unclosed one.
fn names_in(text: &str) -> Result<Vec<&str>> {
    let mut names = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(OPEN) {
        let after = &rest[start + OPEN.len()..];
        let end = after
            .find(CLOSE)
            .ok_or_else(|| Error::bad_secret("placeholder_unclosed", &[]))?;
        names.push(&after[..end]);
        rest = &after[end + CLOSE.len()..];
    }
    Ok(names)
}

impl Vault {
    /// Command keys `bot_id` may use, as the model may see them (name, the
    /// environment variable, hint) for the prompt or the tool description.
    pub async fn command_keys_for(&self, db: &Db, bot_id: i64) -> Result<Vec<CommandKeyHint>> {
        let all = self.list_secrets(db).await?;
        Ok(all
            .into_iter()
            .filter(|s| s.kind == Kind::CommandKey.as_str() && s.bots.contains(&bot_id))
            .map(|s| CommandKeyHint {
                name: s.name,
                env_name: s.env_name.unwrap_or_default(),
                hint: s.hint,
            })
            .rev()
            .collect())
    }

    async fn command_key_id(&self, db: &Db, name: &str) -> Result<Option<i64>> {
        let name = name.to_owned();
        db.read(move |c| {
            use rusqlite::OptionalExtension;
            Ok(c.query_row(
                "SELECT id FROM secrets WHERE kind = 'command_key' AND name = ?1",
                params![name],
                |r| r.get(0),
            )
            .optional()?)
        })
        .await
    }

    /// Fill the `{{secret:名稱}}` placeholders of a command and open the
    /// command keys listed in `with_env` as environment variables. Every
    /// secret used is checked against the Bot's allowed list and recorded in
    /// the activity log. Fails, without running anything, if a name is
    /// unknown or not allowed for this Bot.
    pub async fn resolve_command(
        &self,
        db: &Db,
        text: &str,
        with_env: &[String],
        using: Use<'_>,
    ) -> Result<Resolved> {
        let mut command = text.to_owned();
        let mut used: Vec<String> = Vec::new();
        for name in names_in(text)? {
            if used.iter().any(|u| u == name) {
                continue;
            }
            let id = self
                .command_key_id(db, name)
                .await?
                .ok_or_else(|| Error::bad_secret("placeholder_unknown", &[("name", name)]))?;
            let value = self.reveal_for_bot(db, id, using).await?;
            command = command.replace(&format!("{OPEN}{name}{CLOSE}"), &value);
            used.push(name.to_owned());
        }
        let mut env = Vec::new();
        for name in with_env {
            let id = self
                .command_key_id(db, name)
                .await?
                .ok_or_else(|| Error::bad_secret("placeholder_unknown", &[("name", name)]))?;
            let info = self
                .secret_info(db, id)
                .await?
                .ok_or(Error::NoSuchSecret(id))?;
            let value = self.reveal_for_bot(db, id, using).await?;
            env.push((info.env_name.unwrap_or_default(), value));
            if !used.contains(name) {
                used.push(name.clone());
            }
        }
        Ok(Resolved {
            command,
            display: text.to_owned(),
            used,
            env,
        })
    }
}
