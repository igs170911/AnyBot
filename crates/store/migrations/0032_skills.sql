-- The skill library (#121, wiki 91): one row per skill, every saved version
-- with its files, which Bots may use it, and a line for every use.
-- `builtin_key` names a built-in skill; `skill_seeded` remembers which ones
-- were put in the library once, so a deleted one does not come back.
CREATE TABLE skills (
    id             INTEGER PRIMARY KEY,
    name           TEXT NOT NULL,
    description    TEXT NOT NULL DEFAULT '',
    source         TEXT NOT NULL,
    builtin_key    TEXT,
    enabled        INTEGER NOT NULL DEFAULT 1,
    version        INTEGER NOT NULL DEFAULT 1,
    uses           INTEGER NOT NULL DEFAULT 0,
    last_thread_id INTEGER,
    last_used_ms   INTEGER,
    scripts        INTEGER NOT NULL DEFAULT 0,
    created_ms     INTEGER NOT NULL,
    deleted_ms     INTEGER
);
CREATE INDEX skills_name ON skills (name COLLATE NOCASE);

CREATE TABLE skill_versions (
    skill_id   INTEGER NOT NULL REFERENCES skills (id) ON DELETE CASCADE,
    version    INTEGER NOT NULL,
    created_ms INTEGER NOT NULL,
    note       TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (skill_id, version)
);

CREATE TABLE skill_files (
    skill_id INTEGER NOT NULL REFERENCES skills (id) ON DELETE CASCADE,
    version  INTEGER NOT NULL,
    path     TEXT NOT NULL,
    content  BLOB NOT NULL,
    hash     TEXT NOT NULL,
    PRIMARY KEY (skill_id, version, path)
);

-- Which Bots may use a skill when the Bot's `bot.skills.mode` is `selected`.
CREATE TABLE skill_bots (
    bot_id   INTEGER NOT NULL,
    skill_id INTEGER NOT NULL REFERENCES skills (id) ON DELETE CASCADE,
    PRIMARY KEY (bot_id, skill_id)
);

CREATE TABLE skill_uses (
    id        INTEGER PRIMARY KEY,
    skill_id  INTEGER NOT NULL REFERENCES skills (id) ON DELETE CASCADE,
    bot_id    INTEGER NOT NULL,
    thread_id INTEGER NOT NULL,
    used_ms   INTEGER NOT NULL
);
CREATE INDEX skill_uses_skill ON skill_uses (skill_id, id);

CREATE TABLE skill_seeded (
    builtin_key TEXT PRIMARY KEY
);
