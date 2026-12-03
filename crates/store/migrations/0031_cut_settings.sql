-- Settings cut from the list on 12-04 (wiki 103): their values are internal
-- now, so stored values of these keys are dropped. Keep in step with
-- anybot_core::CUT_SETTINGS.
DELETE FROM settings WHERE key IN (
    'bot.max_threads',
    'bot.stuck_action',
    'bot.stuck_count',
    'bot.summary_start_pct',
    'bot.summary_stop_pct',
    'bot.keep_messages',
    'bot.context_tokens',
    'bot.summary_model',
    'bot.memory_curate',
    'bot.post_check',
    'system.timezone',
    'provider.connect_timeout_s',
    'provider.first_token_timeout_s',
    'provider.idle_timeout_s'
);
