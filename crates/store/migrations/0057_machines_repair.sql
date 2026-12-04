-- Repair (12-04): for a while main listed 0050 before 0044, so a database
-- upgraded then counted 0050 as step 42 and later skipped 0044 when 0044 took
-- that place. Its threads already have machine_id (0045 ran); only the two
-- tables of 0044 and the host row are missing. On a database that has them
-- this does nothing.
CREATE TABLE IF NOT EXISTS machines (
    id           INTEGER PRIMARY KEY,
    name         TEXT NOT NULL,
    alias        TEXT NOT NULL DEFAULT '',
    is_host      INTEGER NOT NULL DEFAULT 0,
    fingerprint  TEXT NOT NULL DEFAULT '',
    key_hash     TEXT UNIQUE,
    caps_json    TEXT NOT NULL DEFAULT '{}',
    version      TEXT NOT NULL DEFAULT '',
    needs_update INTEGER NOT NULL DEFAULT 0,
    last_seen_ms INTEGER,
    created_ms   INTEGER NOT NULL,
    removed_ms   INTEGER
);
INSERT OR IGNORE INTO machines (id, name, is_host, created_ms) VALUES (1, '', 1, 0);

CREATE TABLE IF NOT EXISTS machine_pair (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    code_hash  TEXT NOT NULL,
    expires_ms INTEGER NOT NULL,
    fails      INTEGER NOT NULL DEFAULT 0
);
