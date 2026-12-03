-- Where the background memory work has read up to (#123, FR-mem-8, 26): one
-- row per thread the curation read ("curate:<thread>") and per Bot's journal
-- ("journal:<bot>"); the value is the last event number it has taken in.
CREATE TABLE memory_cursors (
    name        TEXT PRIMARY KEY,
    seq         INTEGER NOT NULL,
    updated_ms  INTEGER NOT NULL
);
