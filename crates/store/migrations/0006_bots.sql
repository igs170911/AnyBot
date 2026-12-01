CREATE TABLE bots (
    id           INTEGER PRIMARY KEY,
    name         TEXT NOT NULL,
    description  TEXT NOT NULL DEFAULT '',
    instructions TEXT NOT NULL DEFAULT '',
    face_json    TEXT NOT NULL,
    pinned       INTEGER NOT NULL DEFAULT 1,
    sort         INTEGER NOT NULL DEFAULT 0,
    created_ms   INTEGER NOT NULL,
    deleted_ms   INTEGER
);
-- A name is unique among Bots that are not deleted, ignoring case.
CREATE UNIQUE INDEX bots_name_live ON bots (name COLLATE NOCASE) WHERE deleted_ms IS NULL;

CREATE TABLE bot_models (
    bot_id      INTEGER NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
    rank        INTEGER NOT NULL CHECK (rank BETWEEN 0 AND 3),
    provider_id INTEGER NOT NULL REFERENCES providers (id) ON DELETE CASCADE,
    model       TEXT NOT NULL,
    thinking    TEXT NOT NULL DEFAULT 'auto',
    PRIMARY KEY (bot_id, rank)
);
