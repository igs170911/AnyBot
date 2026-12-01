-- A service that a Bot still uses cannot be deleted: no cascade from providers.
CREATE TABLE bot_models_new (
    bot_id      INTEGER NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
    rank        INTEGER NOT NULL CHECK (rank BETWEEN 0 AND 3),
    provider_id INTEGER NOT NULL REFERENCES providers (id),
    model       TEXT NOT NULL,
    thinking    TEXT NOT NULL DEFAULT 'auto',
    PRIMARY KEY (bot_id, rank)
);
INSERT INTO bot_models_new SELECT bot_id, rank, provider_id, model, thinking FROM bot_models;
DROP TABLE bot_models;
ALTER TABLE bot_models_new RENAME TO bot_models;
