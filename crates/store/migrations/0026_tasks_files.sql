-- Tasks, usage and files: all of them are worked out from the event table
-- (and can be rebuilt from it), kept in tables so a page of them is one
-- indexed read however many events there are.

-- One task per message of the person; its id is the seq of that message.
CREATE TABLE tasks (
    id          INTEGER PRIMARY KEY,
    bot_id      INTEGER NOT NULL,
    thread_id   INTEGER NOT NULL,
    text        TEXT NOT NULL,
    started_ms  INTEGER NOT NULL,
    last_ms     INTEGER NOT NULL,
    ended_ms    INTEGER,
    status      TEXT NOT NULL,
    rank        INTEGER NOT NULL,
    open_turns  INTEGER NOT NULL DEFAULT 0,
    steps       INTEGER NOT NULL DEFAULT 0,
    reads       INTEGER NOT NULL DEFAULT 0,
    writes      INTEGER NOT NULL DEFAULT 0,
    runs        INTEGER NOT NULL DEFAULT 0,
    sends       INTEGER NOT NULL DEFAULT 0,
    failed      INTEGER NOT NULL DEFAULT 0,
    input       INTEGER NOT NULL DEFAULT 0,
    output      INTEGER NOT NULL DEFAULT 0,
    provider_id INTEGER,
    model       TEXT
);
CREATE INDEX tasks_order ON tasks (rank, id DESC);
CREATE INDEX tasks_bot_order ON tasks (bot_id, rank, id DESC);
CREATE INDEX tasks_thread ON tasks (thread_id, id);

-- Tokens per hour, Bot and model; tool uses per hour, Bot and tool.
CREATE TABLE usage_hourly (
    hour        INTEGER NOT NULL,
    bot_id      INTEGER NOT NULL,
    provider_id INTEGER NOT NULL,
    model       TEXT NOT NULL,
    calls       INTEGER NOT NULL DEFAULT 0,
    input       INTEGER NOT NULL DEFAULT 0,
    output      INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (hour, bot_id, provider_id, model)
);
CREATE TABLE tool_hourly (
    hour   INTEGER NOT NULL,
    bot_id INTEGER NOT NULL,
    tool   TEXT NOT NULL,
    n      INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (hour, bot_id, tool)
);

-- What a service costs per million tokens (set by the person).
CREATE TABLE provider_prices (
    provider_id INTEGER PRIMARY KEY,
    price_in    REAL,
    price_out   REAL
);

-- Every file shown in a chat or on the files page. The bytes live in
-- <data>/files/<blob>: named by SHA-256 for what a Bot sent (one copy of the
-- same content), by the upload's random id for what the person attached.
CREATE TABLE files (
    n          INTEGER PRIMARY KEY AUTOINCREMENT,
    id         TEXT NOT NULL UNIQUE,
    blob       TEXT NOT NULL,
    sha256     TEXT NOT NULL,
    name       TEXT NOT NULL,
    bytes      INTEGER NOT NULL,
    mime       TEXT NOT NULL,
    kind       TEXT NOT NULL,
    dir        TEXT NOT NULL CHECK (dir IN ('out', 'in')),
    bot_id     INTEGER NOT NULL,
    thread_id  INTEGER,
    machine    TEXT NOT NULL DEFAULT 'host',
    created_ms INTEGER NOT NULL
);
CREATE INDEX files_bot ON files (bot_id, n DESC);
CREATE INDEX files_thread ON files (thread_id, n DESC);
CREATE INDEX files_blob ON files (blob);

-- A device that opened or downloaded a file (the two ticks).
CREATE TABLE file_views (
    file_id TEXT NOT NULL,
    device  TEXT NOT NULL,
    at_ms   INTEGER NOT NULL,
    PRIMARY KEY (file_id, device)
);

ALTER TABLE attachments ADD COLUMN sha256 TEXT NOT NULL DEFAULT '';
