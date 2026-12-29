//! Which profile (its own sign-ins) a Bot's pages open in, the others it can change to, and where each is kept.

use std::path::PathBuf;

use anybot_store::BrowserProfile;
use anybot_tools::ToolContext;

use super::Browser;
use crate::error::{Error, Result};
use crate::snap;

impl Browser {
    /// The profile `ctx`'s Bot opens pages in: the one it names (by name or
    /// id) among those given to it, else its default (made the first time).
    pub async fn profile_for(
        &self,
        ctx: &ToolContext,
        named: Option<&str>,
    ) -> Result<BrowserProfile> {
        let db = &self.inner.db;
        let name = match db.get_bot(ctx.bot_id).await {
            Ok(Some(b)) => b.name,
            _ => format!("Bot {}", ctx.bot_id),
        };
        let own = db
            .default_browser_profile(ctx.bot_id, &name)
            .await
            .map_err(|e| Error::Store(e.to_string()))?;
        let Some(want) = named.filter(|n| !n.trim().is_empty()) else {
            return Ok(own);
        };
        let given = db
            .bot_browser_profiles(ctx.bot_id)
            .await
            .map_err(|e| Error::Store(e.to_string()))?;
        given
            .into_iter()
            .find(|p| p.name == want || p.id.to_string() == want)
            .ok_or_else(|| Error::NotAssigned(want.to_owned()))
    }

    /// The name of the profile `now` and those of the others given to `ctx`'s Bot; `None` when it has only one.
    pub(crate) async fn profiles_besides(
        &self,
        ctx: &ToolContext,
        now: i64,
    ) -> Option<(String, Vec<String>)> {
        let given = self.inner.db.bot_browser_profiles(ctx.bot_id).await.ok()?;
        let (here, others): (Vec<_>, Vec<_>) = given.into_iter().partition(|p| p.id == now);
        let here = here.into_iter().next()?;
        let others: Vec<String> = others.into_iter().map(|p| p.name).collect();
        (!others.is_empty()).then_some((here.name, others))
    }

    /// Where profile folders are kept: the data folder, or the one place a browser packed as a snap can write to.
    fn kept_in(&self) -> PathBuf {
        let data = anybot_tools::paths::data_dir(&self.inner.db);
        self.executable()
            .zip(std::env::home_dir())
            .and_then(|(exe, home)| snap::profiles(&exe, &home, &data))
            .unwrap_or_else(|| data.join("browser"))
    }

    /// The profile folder of the browser that reads one page alone.
    pub(crate) fn alone_dir(&self) -> PathBuf {
        self.kept_in().join("alone")
    }

    pub(super) fn profile_dir(&self, id: i64) -> PathBuf {
        self.kept_in().join("profiles").join(id.to_string())
    }

    /// Everywhere the logins of profile `id` may be: the browser of this machine may have been another one before.
    pub(super) fn profile_dirs(&self, id: i64) -> [PathBuf; 2] {
        let before = anybot_tools::paths::data_dir(&self.inner.db).join("browser/profiles");
        [self.profile_dir(id), before.join(id.to_string())]
    }
}
