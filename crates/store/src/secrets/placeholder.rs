//! `{{secret:名稱}}` in a command: filled in only at execution time, never shown to the model.
//!
//! The value never goes into the command line (anyone can read a process's
//! arguments with `ps`): each placeholder becomes a reference to an
//! environment variable `ANYBOT_SECRET_<n>` that only the command gets,
//! quoted for where it stands (outside quotes, inside `"…"`, inside `'…'`).

use rusqlite::params;
use zeroize::Zeroize;

use super::Vault;
use super::records::{Kind, Use};
use crate::Db;
use crate::error::{Error, Result};

const OPEN: &str = "{{secret:";
const CLOSE: &str = "}}";

/// A command with its placeholders filled in. Run `command` with `env`, but
/// show `display` (the text the model wrote) in the steps and the log; both
/// the output and any error text still go through [`Vault::redactor`]. The
/// values in `env` are wiped from memory when this is dropped (NFR-sec-2).
pub struct Resolved {
    /// The command to execute: placeholders turned into variable references,
    /// no secret value in it.
    pub command: String,
    /// The command as written, placeholders intact. Safe to show.
    pub display: String,
    /// Names of the secrets that were filled in.
    pub used: Vec<String>,
    /// Environment variables to set for the command (`ENV=value`): one per
    /// placeholder, and the command keys named in the call. Values are secret.
    pub env: Vec<(String, String)>,
}

impl Drop for Resolved {
    fn drop(&mut self) {
        for (_, value) in &mut self.env {
            value.zeroize();
        }
    }
}

/// The variable a placeholder's value travels in.
pub const SECRET_VAR: &str = "ANYBOT_SECRET_";

/// How a shell reads the text at a point of a command line.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Quote {
    None,
    Double,
    Single,
}

/// `text` with every `{{secret:name}}` replaced by a reference to the
/// variable `vars` gives for `name`, quoted so the shell expands it whole.
fn with_refs(text: &str, vars: &[(String, String)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut state = Quote::None;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix(OPEN)
            && let Some(end) = after.find(CLOSE)
            && let Some((_, var)) = vars.iter().find(|(n, _)| n == &after[..end])
        {
            out.push_str(&match state {
                Quote::None => format!("\"${{{var}}}\""),
                Quote::Double => format!("${{{var}}}"),
                Quote::Single => format!("'\"${{{var}}}\"'"),
            });
            rest = &after[end + CLOSE.len()..];
            continue;
        }
        let mut step = c.len_utf8();
        match (state, c) {
            (Quote::None, '\'') => state = Quote::Single,
            (Quote::Single, '\'') | (Quote::Double, '"') => state = Quote::None,
            (Quote::None, '"') => state = Quote::Double,
            (Quote::None | Quote::Double, '\\') => {
                step += rest[step..].chars().next().map_or(0, char::len_utf8);
            }
            _ => {}
        }
        out.push_str(&rest[..step]);
        rest = &rest[step..];
    }
    out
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
        // filled as values are opened, so an error half way still wipes them
        let mut out = Resolved {
            command: String::new(),
            display: text.to_owned(),
            used: Vec::new(),
            env: Vec::new(),
        };
        let mut vars: Vec<(String, String)> = Vec::new();
        for name in names_in(text)? {
            if out.used.iter().any(|u| u == name) {
                continue;
            }
            let id = self
                .command_key_id(db, name)
                .await?
                .ok_or_else(|| Error::bad_secret("placeholder_unknown", &[("name", name)]))?;
            let value = self.reveal_for_bot(db, id, using).await?;
            let var = format!("{SECRET_VAR}{}", vars.len() + 1);
            vars.push((name.to_owned(), var.clone()));
            out.env.push((var, value));
            out.used.push(name.to_owned());
        }
        out.command = with_refs(text, &vars);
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
            out.env.push((info.env_name.unwrap_or_default(), value));
            if !out.used.contains(name) {
                out.used.push(name.clone());
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(command: &str, value: &str) -> String {
        let vars = [("k".to_owned(), "ANYBOT_SECRET_1".to_owned())];
        let line = with_refs(command, &vars);
        assert!(!line.contains(value));
        let out = std::process::Command::new("/bin/sh")
            .args(["-c", &line])
            .env("ANYBOT_SECRET_1", value)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    #[test]
    fn a_placeholder_becomes_the_whole_value_wherever_it_stands() {
        let v = "a b'c\"d $HOME `x` \\ *";
        assert_eq!(run("printf %s {{secret:k}}", v), v);
        assert_eq!(run("printf %s \"{{secret:k}}\"", v), v);
        assert_eq!(run("printf %s '{{secret:k}}'", v), v);
        assert_eq!(run("printf %s \"x={{secret:k}}!\"", v), format!("x={v}!"));
        assert_eq!(run("printf %s 'x={{secret:k}}!'", v), format!("x={v}!"));
        assert_eq!(run("printf %s \\'{{secret:k}}", v), format!("'{v}"));
        // an unknown name is left as written (resolve_command refuses it before)
        assert_eq!(with_refs("{{secret:other}}", &[]), "{{secret:other}}");
    }
}
