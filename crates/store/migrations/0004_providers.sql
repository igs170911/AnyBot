CREATE TABLE providers (
    id            INTEGER PRIMARY KEY,
    name          TEXT NOT NULL,
    protocol      TEXT NOT NULL CHECK (protocol IN ('openai', 'anthropic')),
    base_url      TEXT NOT NULL,
    key_secret_id INTEGER,
    models_json   TEXT NOT NULL DEFAULT '[]',
    last_test_ok  INTEGER,
    created_ms    INTEGER NOT NULL
);
