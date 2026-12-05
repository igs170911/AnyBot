-- The background job table (wiki 20 ARCH-8, #130): one row per job, with
-- when it runs next and how its last runs went, so it goes on after a
-- restart. Today the only kind is `flow` (a scheduled workflow, ref_id = the
-- workflow). Pausing and missed times are also events (flow.schedule,
-- flow.missed) written in the same transaction.

CREATE TABLE jobs (
    kind       TEXT NOT NULL,
    ref_id     INTEGER NOT NULL,
    -- the rule as it was set (JSON), to see when it changes
    rule       TEXT NOT NULL,
    -- when the rule was set; every N counts from here
    anchor_ms  INTEGER NOT NULL,
    -- the next time; NULL when it never comes round again
    next_ms    INTEGER,
    paused_ms  INTEGER,
    paused_why TEXT NOT NULL DEFAULT '',
    -- failed runs in a row (FR-sch-10)
    fails      INTEGER NOT NULL DEFAULT 0,
    last_ms    INTEGER,
    PRIMARY KEY (kind, ref_id)
);

-- A scheduled run whose answer was the same as the last one (FR-sch-17).
ALTER TABLE flow_runs ADD COLUMN unchanged INTEGER NOT NULL DEFAULT 0;
