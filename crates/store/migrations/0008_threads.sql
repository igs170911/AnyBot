CREATE TABLE threads (
    id          INTEGER PRIMARY KEY,
    bot_id      INTEGER NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
    title       TEXT NOT NULL DEFAULT '',
    created_ms  INTEGER NOT NULL,
    updated_ms  INTEGER NOT NULL,
    archived_ms INTEGER
);
CREATE INDEX threads_bot ON threads (bot_id);
