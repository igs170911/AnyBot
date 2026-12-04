-- The machines AnyBot runs on (FR-mach-3): the host is always row 1; every
-- other row is a hand that paired with `anybot join`. Only the hash of a
-- hand's key is kept (FR-mach-5).
CREATE TABLE machines (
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
INSERT INTO machines (id, name, is_host, created_ms) VALUES (1, '', 1, 0);

-- The one pairing code that is open now (FR-mach-4, NFR-mach-4): its hash,
-- when it runs out, and how many wrong guesses it has had.
CREATE TABLE machine_pair (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    code_hash  TEXT NOT NULL,
    expires_ms INTEGER NOT NULL,
    fails      INTEGER NOT NULL DEFAULT 0
);
