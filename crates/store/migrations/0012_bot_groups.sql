-- Sections of the left rail: a Bot is in at most one.
CREATE TABLE bot_groups (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL,
    sort       INTEGER NOT NULL,
    created_ms INTEGER NOT NULL
);
CREATE UNIQUE INDEX bot_groups_name ON bot_groups (name COLLATE NOCASE);
ALTER TABLE bots ADD COLUMN group_id INTEGER REFERENCES bot_groups (id) ON DELETE SET NULL;
