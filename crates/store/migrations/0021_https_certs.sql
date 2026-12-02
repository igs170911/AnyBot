CREATE TABLE https_certs (
    role           TEXT PRIMARY KEY CHECK (role IN ('root', 'site', 'custom')),
    cert_pem       TEXT NOT NULL,
    key_secret_id  INTEGER NOT NULL REFERENCES secrets(id),
    names_json     TEXT NOT NULL DEFAULT '[]',
    expires_ms     INTEGER NOT NULL,
    updated_ms     INTEGER NOT NULL
);
