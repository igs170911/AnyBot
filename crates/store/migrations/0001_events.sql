CREATE TABLE events (
    seq       INTEGER PRIMARY KEY AUTOINCREMENT,
    at_ms     INTEGER NOT NULL,
    bot_id    INTEGER,
    thread_id INTEGER,
    turn_id   INTEGER,
    step      INTEGER,
    kind      TEXT NOT NULL,
    actor     TEXT NOT NULL,
    body      TEXT NOT NULL,
    v         INTEGER NOT NULL,
    client_id TEXT UNIQUE
);

CREATE INDEX events_thread_seq ON events (thread_id, seq);
