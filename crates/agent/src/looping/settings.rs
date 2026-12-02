//! The loop's settings of one Bot (FR-loop-20), read from the settings list.

use anybot_store::{Db, ViewCtx};

/// What to do when the Bot is stuck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StuckAction {
    /// Show the stuck card.
    Ask,
    /// Try the first method alone once, then ask.
    Switch,
    /// End the turn.
    Stop,
}

/// One Bot's loop settings.
#[derive(Debug, Clone)]
pub(crate) struct LoopSettings {
    /// Steps before the pause card.
    pub max_steps: u32,
    /// Repeats that count as stuck.
    pub stuck_count: usize,
    /// What to do then.
    pub stuck_action: StuckAction,
    /// Percent of the window where the background summary starts.
    pub start_pct: u32,
    /// Percent where the loop must wait for a summary.
    pub stop_pct: u32,
    /// Messages always kept as written.
    pub keep: usize,
    /// How many tokens the model reads at most.
    pub window: u64,
    /// The model that writes summaries; empty means the Bot's own.
    pub summary_model: String,
}

impl LoopSettings {
    /// The settings of `bot_id`; a value that cannot be read is the default.
    pub(crate) async fn load(db: &Db, bot_id: i64) -> Self {
        let get = |key: &'static str| async move {
            let ctx = ViewCtx {
                bot: Some(bot_id),
                device: None,
            };
            db.get_setting(key, ctx).await.ok().map(|(v, _)| v)
        };
        let int = |v: Option<serde_json::Value>, d: u64| v.and_then(|v| v.as_u64()).unwrap_or(d);
        let action = match get("bot.stuck_action")
            .await
            .as_ref()
            .and_then(|v| v.as_str())
        {
            Some("switch") => StuckAction::Switch,
            Some("stop") => StuckAction::Stop,
            _ => StuckAction::Ask,
        };
        let pct = |v: u64| u32::try_from(v).unwrap_or(100);
        Self {
            max_steps: u32::try_from(int(get("bot.max_steps").await, 8000)).unwrap_or(u32::MAX),
            stuck_count: usize::try_from(int(get("bot.stuck_count").await, 3)).unwrap_or(3),
            stuck_action: action,
            start_pct: pct(int(get("bot.summary_start_pct").await, 50)),
            stop_pct: pct(int(get("bot.summary_stop_pct").await, 85)),
            keep: usize::try_from(int(get("bot.keep_messages").await, 6)).unwrap_or(6),
            window: int(get("bot.context_tokens").await, 128_000),
            summary_model: get("bot.summary_model")
                .await
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default(),
        }
    }
}
