//! The loop's settings of one Bot (FR-loop-20): the step limit from the
//! settings list, and the internal values wiki 103 took out of it (12-04).

use anybot_store::{Db, ViewCtx};

/// Old tool results are collapsed once this percent of the window would go
/// at once; in between the history stays as it was (the prompt cache).
pub(crate) const COLLAPSE_BATCH_PCT: u32 = anybot_core::limits::CONTEXT_COLLAPSE_BATCH_PCT;

/// Internal values of the loop and the threads. They were settings until
/// wiki 103 cut them; the defaults are the old ones. Tests change them
/// through `Inner::tuning`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tuning {
    /// Threads of one Bot that run at once; the rest wait in line.
    pub max_threads: usize,
    /// Repeats that count as stuck.
    pub stuck_count: usize,
    /// Percent of the window where the background summary starts.
    pub start_pct: u32,
    /// Percent where the loop must wait for a summary.
    pub stop_pct: u32,
    /// Messages always kept as written.
    pub keep: usize,
    /// How many tokens the model reads at most.
    pub window: u64,
    /// Percent of the window that old results must add up to before they
    /// are collapsed (0 collapses at every step).
    pub collapse_batch_pct: u32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            max_threads: anybot_core::limits::MAX_CONCURRENT_THREADS,
            stuck_count: anybot_core::limits::TURN_STUCK_REPEAT,
            start_pct: anybot_core::limits::CONTEXT_START_PCT,
            stop_pct: anybot_core::limits::CONTEXT_STOP_PCT,
            keep: anybot_core::limits::CONTEXT_KEEP_RECENT,
            window: anybot_core::CONTEXT_WINDOW,
            collapse_batch_pct: COLLAPSE_BATCH_PCT,
        }
    }
}

/// One Bot's loop settings.
#[derive(Debug, Clone)]
pub(crate) struct LoopSettings {
    /// Steps before the pause card.
    pub max_steps: u32,
    /// Repeats that count as stuck.
    pub stuck_count: usize,
    /// Percent of the window where the background summary starts.
    pub start_pct: u32,
    /// Percent where the loop must wait for a summary.
    pub stop_pct: u32,
    /// Percent where the conversation really is too long for the model.
    pub full_pct: u32,
    /// Messages always kept as written.
    pub keep: usize,
    /// How many tokens the model reads at most.
    pub window: u64,
    /// Percent of the window that old results must add up to before they
    /// are collapsed (0 collapses at every step).
    pub collapse_batch_pct: u32,
}

impl LoopSettings {
    /// The settings of `bot_id`; a value that cannot be read is the default.
    pub(crate) async fn load(db: &Db, tuning: Tuning, bot_id: i64) -> Self {
        let ctx = ViewCtx {
            bot: Some(bot_id),
            device: None,
        };
        let steps = db.get_setting("bot.max_steps", ctx).await.ok();
        let default_steps =
            u64::try_from(anybot_core::limits::TURN_MAX_STEPS_DEFAULT).unwrap_or(8_000);
        let steps = steps.and_then(|(v, _)| v.as_u64()).unwrap_or(default_steps);
        Self {
            max_steps: u32::try_from(steps).unwrap_or(u32::MAX),
            stuck_count: tuning.stuck_count,
            start_pct: tuning.start_pct,
            stop_pct: tuning.stop_pct,
            full_pct: tuning.stop_pct,
            keep: tuning.keep,
            window: tuning.window,
            collapse_batch_pct: tuning.collapse_batch_pct,
        }
    }

    /// Take the real window of a known model, and keep tidying the conversation
    /// at the same length: the percents shrink as the window grows. An explicit
    /// test tuning override stays.
    pub(crate) fn for_model(mut self, model: Option<&str>) -> Self {
        if self.window == anybot_core::CONTEXT_WINDOW
            && let Some(name) = model
        {
            self.window = anybot_core::model_context_window(name);
            let tidy = anybot_core::model_tidy_window(name);
            let of_real = |pct: u32| {
                let part = u64::from(pct) * tidy / self.window.max(1);
                u32::try_from(part).unwrap_or(pct)
            };
            self.start_pct = of_real(self.start_pct);
            self.stop_pct = of_real(self.stop_pct);
            self.collapse_batch_pct = of_real(self.collapse_batch_pct);
        }
        self
    }

    /// The same for the model a turn goes on with: worked out from `tuning`
    /// again, not from what the last model made of it.
    pub(crate) fn for_next_model(mut self, tuning: Tuning, model: &str) -> Self {
        self.window = tuning.window;
        self.start_pct = tuning.start_pct;
        self.stop_pct = tuning.stop_pct;
        self.full_pct = tuning.stop_pct;
        self.collapse_batch_pct = tuning.collapse_batch_pct;
        self.for_model(Some(model))
    }
}

#[cfg(test)]
mod tests {
    use anybot_store::Target;
    use serde_json::json;

    use super::*;
    use crate::test_support::setup;

    // FR-loop-20
    #[tokio::test]
    async fn the_defaults_are_the_specs_and_a_bot_value_wins() {
        let s = setup("loop-settings", 1).await;
        let t = Tuning::default();
        let d = LoopSettings::load(&s.db, t, s.bot).await;
        assert_eq!((d.max_steps, d.stuck_count), (8000, 3));
        assert_eq!((d.start_pct, d.stop_pct, d.keep), (50, 85, 6));
        assert_eq!((d.window, t.max_threads), (128_000, 3));
        assert_eq!(t.window, anybot_core::CONTEXT_WINDOW);
        s.db.set_setting("bot.max_steps", Target::Bot(s.bot), json!(40), "test")
            .await
            .unwrap();
        let b = LoopSettings::load(&s.db, t, s.bot).await;
        assert_eq!(b.max_steps, 40);
        let custom = LoopSettings::load(&s.db, Tuning { window: 4000, ..t }, s.bot).await;
        assert_eq!(custom.for_model(Some("claude-4.6-sonnet")).window, 4000);
    }

    // INV-ctx-12
    #[tokio::test]
    async fn a_models_real_window_does_not_move_when_it_is_tidied() {
        let s = setup("loop-window", 1).await;
        let t = Tuning::default();
        let base = LoopSettings::load(&s.db, t, s.bot).await;
        let of = |l: &LoopSettings| {
            let pcts = (l.start_pct, l.stop_pct, l.full_pct, l.collapse_batch_pct);
            (l.window, pcts)
        };
        let sonnet = base.clone().for_model(Some("claude-sonnet-5-6"));
        assert_eq!(of(&sonnet), (1_000_000, (10, 17, 85, 2)));
        let gemini = base.clone().for_model(Some("gemini-3.1-pro"));
        assert_eq!(of(&gemini), (1_000_000, (50, 85, 85, 10)));
        // a fallback model starts from the defaults, not from the last model's percents
        let next = sonnet.for_next_model(t, "husky");
        assert_eq!(of(&next), of(&base));
    }
}
