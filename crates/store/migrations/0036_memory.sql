-- Memory notes (#122, FR-mem-1..9): the notes and their versions are the
-- source of truth; chunks, links and the full-text index can be rebuilt from them.
CREATE TABLE notes (
    id          INTEGER PRIMARY KEY,
    title       TEXT NOT NULL,
    title_key   TEXT NOT NULL,
    kind        TEXT NOT NULL DEFAULT 'topic',      -- person, project, topic, journal
    scope       TEXT NOT NULL DEFAULT 'bot',        -- bot: only owner_bot; all: every Bot
    owner_bot   INTEGER,                            -- the Bot that made it (NULL: the user)
    by          TEXT NOT NULL DEFAULT 'user',       -- user or bot: who made it
    pinned      INTEGER NOT NULL DEFAULT 0,
    uses        INTEGER NOT NULL DEFAULT 0,
    used_ms     INTEGER,
    created_ms  INTEGER NOT NULL,
    updated_ms  INTEGER NOT NULL,
    deleted_ms  INTEGER
);
CREATE UNIQUE INDEX notes_title_live ON notes (title_key, COALESCE(owner_bot, 0), scope)
    WHERE deleted_ms IS NULL;
CREATE INDEX notes_updated ON notes (updated_ms);

CREATE TABLE note_versions (
    id          INTEGER PRIMARY KEY,
    note_id     INTEGER NOT NULL REFERENCES notes (id) ON DELETE CASCADE,
    body        TEXT NOT NULL,
    by          TEXT NOT NULL,                      -- user, or bot:<id>
    message_seq INTEGER,                            -- the message that made the change
    created_ms  INTEGER NOT NULL
);
CREATE INDEX note_versions_note ON note_versions (note_id, id);

CREATE TABLE note_chunks (
    id          INTEGER PRIMARY KEY,
    note_id     INTEGER NOT NULL REFERENCES notes (id) ON DELETE CASCADE,
    idx         INTEGER NOT NULL,
    heading     TEXT NOT NULL,
    body        TEXT NOT NULL,
    stale       INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX note_chunks_note ON note_chunks (note_id, idx);

CREATE TABLE chunk_sources (
    chunk_id    INTEGER NOT NULL REFERENCES note_chunks (id) ON DELETE CASCADE,
    message_seq INTEGER NOT NULL,
    thread_id   INTEGER,
    bot_id      INTEGER,
    PRIMARY KEY (chunk_id, message_seq)
);

CREATE TABLE note_links (
    note_id     INTEGER NOT NULL REFERENCES notes (id) ON DELETE CASCADE,
    target_key  TEXT NOT NULL,
    target_title TEXT NOT NULL,
    PRIMARY KEY (note_id, target_key)
);
CREATE INDEX note_links_target ON note_links (target_key);

-- the index text of a chunk is made by the memory crate (OpenCC, two-character grams)
CREATE VIRTUAL TABLE note_fts USING fts5(body, tokenize = 'unicode61 remove_diacritics 0');

-- The Bot's memory tools are harmless like the other tools of its own (see 0029):
-- every Bot that still has its "@harmless" rule gets them allowed.
INSERT INTO gate_rules (bot_id, category, action, target, machine, result, note, enabled, sort, created_ms)
SELECT h.bot_id, 'tool', 'run', t.name, h.machine, 'allow', '@harmless', 1, h.sort,
       CAST(strftime('%s', 'now') AS INTEGER) * 1000
FROM (SELECT bot_id, MIN(machine) AS machine, MAX(sort) AS sort
      FROM gate_rules
      WHERE note = '@harmless' AND category = 'tool' AND action = 'run'
      GROUP BY bot_id) AS h
CROSS JOIN (SELECT 'recall' AS name
            UNION ALL SELECT 'remember'
            UNION ALL SELECT 'update_note'
            UNION ALL SELECT 'forget') AS t
WHERE NOT EXISTS (
    SELECT 1 FROM gate_rules g
    WHERE g.bot_id = h.bot_id AND g.category = 'tool' AND g.action = 'run' AND g.target = t.name
);
