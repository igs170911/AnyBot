-- What a workflow that watches a web page saw at its last look: the next look
-- compares with it. `seen` is a JSON list of lines, NULL until the page was read once.
CREATE TABLE flow_watches (
    flow_id    INTEGER PRIMARY KEY,
    url        TEXT NOT NULL,
    words      TEXT NOT NULL,
    seen       TEXT,
    checked_ms INTEGER NOT NULL,
    changed_ms INTEGER,
    fails      INTEGER NOT NULL DEFAULT 0,
    failing_ms INTEGER,
    why        TEXT NOT NULL DEFAULT ''
);
