-- The post log (#120, wiki 83 FR-br-17, FR-br-22): what each browser profile
-- sent, so one profile never answers the same article twice. The profile is
-- named by its id, so renaming it changes nothing.
CREATE TABLE browser_posts (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_id  INTEGER NOT NULL,
    bot_id      INTEGER NOT NULL,
    thread_id   INTEGER NOT NULL,
    site        TEXT NOT NULL,
    post_url    TEXT NOT NULL,
    sent_url    TEXT NOT NULL DEFAULT '',
    text        TEXT NOT NULL DEFAULT '',
    created_ms  INTEGER NOT NULL
);
CREATE INDEX browser_posts_profile_post ON browser_posts(profile_id, post_url);
CREATE INDEX browser_posts_time ON browser_posts(created_ms);
