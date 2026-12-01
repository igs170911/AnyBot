-- External agents: a service can be an agent started as a program instead of
-- an address. SQLite cannot change a CHECK, so the table is rebuilt; its only
-- child, bot_models, is set aside and put back so no foreign key is broken.
CREATE TABLE bot_models_keep AS SELECT * FROM bot_models;
DROP TABLE bot_models;
CREATE TABLE providers_new (
    id            INTEGER PRIMARY KEY,
    name          TEXT NOT NULL,
    protocol      TEXT NOT NULL CHECK (protocol IN ('openai', 'anthropic', 'acp')),
    base_url      TEXT NOT NULL,
    key_secret_id INTEGER,
    models_json   TEXT NOT NULL DEFAULT '[]',
    last_test_ok  INTEGER,
    created_ms    INTEGER NOT NULL,
    mode          TEXT NOT NULL DEFAULT 'api' CHECK (mode IN ('api', 'agent')),
    agent_kind    TEXT,
    launch        TEXT
);
INSERT INTO providers_new (id, name, protocol, base_url, key_secret_id, models_json, last_test_ok, created_ms)
    SELECT id, name, protocol, base_url, key_secret_id, models_json, last_test_ok, created_ms FROM providers;
DROP TABLE providers;
ALTER TABLE providers_new RENAME TO providers;
CREATE TABLE bot_models (
    bot_id      INTEGER NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
    rank        INTEGER NOT NULL CHECK (rank BETWEEN 0 AND 3),
    provider_id INTEGER NOT NULL REFERENCES providers (id),
    model       TEXT NOT NULL,
    thinking    TEXT NOT NULL DEFAULT 'auto',
    PRIMARY KEY (bot_id, rank)
);
INSERT INTO bot_models SELECT bot_id, rank, provider_id, model, thinking FROM bot_models_keep;
DROP TABLE bot_models_keep;
