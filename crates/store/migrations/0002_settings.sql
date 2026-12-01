CREATE TABLE settings (
    scope      TEXT NOT NULL CHECK (scope IN ('system', 'default', 'bot', 'device')),
    owner      TEXT NOT NULL DEFAULT '',
    key        TEXT NOT NULL,
    value_json TEXT NOT NULL,
    updated_ms INTEGER NOT NULL,
    PRIMARY KEY (scope, owner, key)
);
