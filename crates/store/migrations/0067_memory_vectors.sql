-- Search by meaning (#137, FR-mem-9, 10, 14, 36): one vector per chunk, made by
-- the named model (vectors of another model are made again), and each note's
-- most alike notes. Both are rebuilt from the notes at any time.
CREATE TABLE chunk_vectors (
    chunk_id    INTEGER PRIMARY KEY REFERENCES note_chunks (id) ON DELETE CASCADE,
    model       TEXT NOT NULL,
    vec         BLOB NOT NULL                       -- little-endian f32, unit length
);
CREATE INDEX chunk_vectors_model ON chunk_vectors (model);

CREATE TABLE note_similar (
    note_id     INTEGER NOT NULL REFERENCES notes (id) ON DELETE CASCADE,
    other_id    INTEGER NOT NULL REFERENCES notes (id) ON DELETE CASCADE,
    score       REAL NOT NULL,
    PRIMARY KEY (note_id, other_id)
);
