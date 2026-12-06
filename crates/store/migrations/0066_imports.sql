-- Old data imports (wiki 22): one batch per import, and what each old thing became (FR-mig-6, 7).
CREATE TABLE import_batches (
    id          INTEGER PRIMARY KEY,
    source      TEXT NOT NULL,
    started_ms  INTEGER NOT NULL,
    finished_ms INTEGER,
    -- running, done, failed (undone because something went wrong) or undone
    state       TEXT NOT NULL,
    report      TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE import_items (
    batch_id INTEGER NOT NULL REFERENCES import_batches(id),
    kind     TEXT NOT NULL,
    old_key  TEXT NOT NULL,
    new_id   TEXT NOT NULL,
    PRIMARY KEY (batch_id, kind, old_key)
);

CREATE INDEX import_items_old ON import_items (kind, old_key);
