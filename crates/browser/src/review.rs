//! The reader of the check before publishing (FR-br-19): asks the Bot's own model whether words may go out.

use std::sync::Arc;

use anybot_store::{Db, ViewCtx};
use anybot_tools::{BoxFuture, ModelAsk, PostCheck, ToolContext};

use crate::words;

#[cfg(test)]
mod tests;

/// Setting: whether this Bot's words are read before they are sent.
pub const ENABLED: &str = "bot.browser.post_check";
/// Setting: the rules the person wrote for the reading.
pub const RULES: &str = "bot.browser.post_rules";

/// A [`PostCheck`] that asks the Bot's models (main, then fallbacks) when the Bot has the check on.
pub struct ModelPostCheck {
    db: Db,
    ask: Arc<dyn ModelAsk>,
}

impl std::fmt::Debug for ModelPostCheck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ModelPostCheck")
    }
}

impl ModelPostCheck {
    /// The check of the Bots of `db`, answered through `ask`.
    pub fn new(db: Db, ask: Arc<dyn ModelAsk>) -> Self {
        Self { db, ask }
    }

    async fn setting(&self, bot: i64, key: &str) -> Option<serde_json::Value> {
        let ctx = ViewCtx {
            bot: Some(bot),
            device: None,
        };
        self.db.get_setting(key, ctx).await.ok().map(|(v, _)| v)
    }
}

/// What the model said: `Ok(None)` to send, `Ok(Some(why))` to keep back, `Err` when it is neither.
pub fn verdict(answer: &str) -> Result<Option<String>, String> {
    let line = answer.lines().map(str::trim).find(|l| !l.is_empty());
    let Some(line) = line else {
        return Err(words::CHECK_EMPTY.to_owned());
    };
    let upper = line.to_uppercase();
    let rest = |n: usize| {
        line.chars()
            .skip(n)
            .collect::<String>()
            .trim_start_matches([':', '：', ' ', '-'])
            .trim()
            .to_owned()
    };
    if upper.starts_with("PASS") {
        return Ok(None);
    }
    if upper.starts_with("FAIL") {
        let why = rest(4);
        return Ok(Some(if why.is_empty() {
            words::CHECK_NO_REASON.to_owned()
        } else {
            why
        }));
    }
    Err(words::check_unreadable(line))
}

impl PostCheck for ModelPostCheck {
    fn check<'a>(
        &'a self,
        ctx: &'a ToolContext,
        text: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>> {
        let bot = ctx.bot_id;
        Box::pin(async move {
            if self.setting(bot, ENABLED).await.and_then(|v| v.as_bool()) != Some(true) {
                return Ok(None);
            }
            let rules = self
                .setting(bot, RULES)
                .await
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default();
            let user = words::check_user(&rules, text);
            let answer = self.ask.ask(bot, words::CHECK_SYSTEM, &user).await?;
            verdict(&answer)
        })
    }
}
