-- The permission gate: one list of rules per Bot, and the template new Bots copy
-- (bot_id 0). A Bot gets its copy the first time its rules are read.
CREATE TABLE gate_rules (
    id          INTEGER PRIMARY KEY,
    bot_id      INTEGER NOT NULL,
    category    TEXT NOT NULL,
    action      TEXT NOT NULL,
    target      TEXT NOT NULL,
    machine     TEXT NOT NULL DEFAULT '*',
    result      TEXT NOT NULL CHECK (result IN ('block', 'ask', 'allow')),
    note        TEXT NOT NULL DEFAULT '',
    enabled     INTEGER NOT NULL DEFAULT 1,
    hits        INTEGER NOT NULL DEFAULT 0,
    last_hit_ms INTEGER,
    sort        INTEGER NOT NULL DEFAULT 0,
    created_ms  INTEGER NOT NULL
);
CREATE INDEX gate_rules_bot ON gate_rules (bot_id, sort, id);

-- Who already has a copy of the template (0 is the template itself).
CREATE TABLE gate_seeded (
    bot_id INTEGER PRIMARY KEY
);
