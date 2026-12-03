-- Skills waiting for the user's 「install」 (#411, wiki 91 FR-skill-6): every way
-- in makes one of these first, and nothing reaches the library until the card
-- is confirmed. Also where an installed skill came from, so the market can say
-- 「added」 and 「update available」.
ALTER TABLE skills ADD COLUMN source_ref TEXT NOT NULL DEFAULT '';
ALTER TABLE skills ADD COLUMN source_hash TEXT NOT NULL DEFAULT '';

CREATE TABLE skill_pending (
    id          INTEGER PRIMARY KEY,
    source      TEXT NOT NULL,
    source_ref  TEXT NOT NULL DEFAULT '',
    source_hash TEXT NOT NULL DEFAULT '',
    name        TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    created_ms  INTEGER NOT NULL
);

CREATE TABLE skill_pending_files (
    pending_id INTEGER NOT NULL REFERENCES skill_pending (id) ON DELETE CASCADE,
    path       TEXT NOT NULL,
    content    BLOB NOT NULL,
    hash       TEXT NOT NULL,
    PRIMARY KEY (pending_id, path)
);
