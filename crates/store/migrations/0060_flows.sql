-- Workflows (wiki 18, #128). The picture of a workflow and its kept
-- versions are rows of their own; what a run does is in the event table
-- (flow.run, flow.step) and flow_runs / flow_steps are worked out from those
-- events as they are appended (and can be rebuilt from them), like tasks.

CREATE TABLE flows (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT NOT NULL,
    graph      TEXT NOT NULL,
    created_ms INTEGER NOT NULL,
    updated_ms INTEGER NOT NULL,
    deleted_ms INTEGER
);

-- At most 30 per workflow, except those a run that has not ended uses.
CREATE TABLE flow_versions (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    flow_id INTEGER NOT NULL,
    at_ms   INTEGER NOT NULL,
    name    TEXT NOT NULL,
    graph   TEXT NOT NULL,
    reason  TEXT NOT NULL
);
CREATE INDEX flow_versions_flow ON flow_versions (flow_id, id);

-- One run; its id is the seq of its first flow.run event.
CREATE TABLE flow_runs (
    id         INTEGER PRIMARY KEY,
    flow_id    INTEGER NOT NULL,
    version_id INTEGER,
    by_who     TEXT NOT NULL,
    input      TEXT NOT NULL DEFAULT '',
    state      TEXT NOT NULL,
    why        TEXT NOT NULL DEFAULT '',
    created_ms INTEGER NOT NULL,
    started_ms INTEGER,
    ended_ms   INTEGER
);
CREATE INDEX flow_runs_flow ON flow_runs (flow_id, id DESC);
CREATE INDEX flow_runs_state ON flow_runs (state);

-- One card of a run.
CREATE TABLE flow_steps (
    run_id     INTEGER NOT NULL,
    node       INTEGER NOT NULL,
    state      TEXT NOT NULL,
    output     TEXT NOT NULL DEFAULT '',
    files      TEXT NOT NULL DEFAULT '[]',
    thread_id  INTEGER,
    port       TEXT,
    why        TEXT NOT NULL DEFAULT '',
    started_ms INTEGER,
    ended_ms   INTEGER,
    PRIMARY KEY (run_id, node)
);
