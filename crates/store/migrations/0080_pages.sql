-- Interactive pages created by Bots or the person (canvas-style standalone pages
-- that can open beside a conversation or in the pages library) and their kept versions.
CREATE TABLE pages (
    id          TEXT PRIMARY KEY,
    title       TEXT NOT NULL,
    summary     TEXT NOT NULL DEFAULT '',
    code        TEXT NOT NULL,
    bot_id      INTEGER REFERENCES bots(id) ON DELETE SET NULL,
    thread_id   INTEGER REFERENCES threads(id) ON DELETE SET NULL,
    version     INTEGER NOT NULL DEFAULT 1,
    pinned      INTEGER NOT NULL DEFAULT 0,
    created_ms  INTEGER NOT NULL,
    updated_ms  INTEGER NOT NULL,
    deleted_ms  INTEGER
);

CREATE INDEX pages_active_idx ON pages (deleted_ms, pinned DESC, updated_ms DESC);
CREATE INDEX pages_thread_idx ON pages (thread_id, updated_ms DESC) WHERE deleted_ms IS NULL;

CREATE TABLE page_versions (
    page_id     TEXT NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
    version     INTEGER NOT NULL,
    title       TEXT NOT NULL,
    code        TEXT NOT NULL,
    created_ms  INTEGER NOT NULL,
    PRIMARY KEY (page_id, version)
);

-- The `page` tool only writes interactive pages inside AnyBot's own database.
-- Every Bot (and the template) with the "@harmless" rule gets it allowed too.
INSERT INTO gate_rules (bot_id, category, action, target, machine, result, note, enabled, sort, created_ms)
SELECT h.bot_id, 'tool', 'run', 'page', h.machine, 'allow', '@harmless', 1, h.sort,
       CAST(strftime('%s', 'now') AS INTEGER) * 1000
FROM (SELECT bot_id, MIN(machine) AS machine, MAX(sort) AS sort
      FROM gate_rules
      WHERE note = '@harmless' AND category = 'tool' AND action = 'run'
      GROUP BY bot_id) AS h
WHERE NOT EXISTS (
    SELECT 1 FROM gate_rules g
    WHERE g.bot_id = h.bot_id AND g.category = 'tool' AND g.action = 'run' AND g.target = 'page'
);
