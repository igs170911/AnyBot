-- Secrets get kinds, an environment variable name (command keys), a hint,
-- the Bots allowed to use them and the last use. Rows and ciphertext are
-- copied as they are: the sealing format does not change, so every secret
-- stored before still opens with the same master key.
CREATE TABLE secrets_new (
    id           INTEGER PRIMARY KEY,
    kind         TEXT NOT NULL CHECK (kind IN ('service_key', 'login', 'card', 'contact', 'command_key')),
    name         TEXT NOT NULL,
    nonce        BLOB NOT NULL,
    ciphertext   BLOB NOT NULL,
    created_ms   INTEGER NOT NULL,
    updated_ms   INTEGER NOT NULL,
    env_name     TEXT,
    hint         TEXT NOT NULL DEFAULT '',
    -- JSON array of Bot ids allowed to use it; [] means no Bot.
    bots_json    TEXT NOT NULL DEFAULT '[]',
    last_used_ms INTEGER,
    last_used_by TEXT,
    last_used_for TEXT
);
INSERT INTO secrets_new (id, kind, name, nonce, ciphertext, created_ms, updated_ms)
    SELECT id, kind, name, nonce, ciphertext, created_ms, updated_ms FROM secrets;
DROP TABLE secrets;
ALTER TABLE secrets_new RENAME TO secrets;
CREATE UNIQUE INDEX secrets_command_name ON secrets (name) WHERE kind = 'command_key';

-- Small facts about the vault itself, e.g. that the recovery key was shown.
CREATE TABLE secret_meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
