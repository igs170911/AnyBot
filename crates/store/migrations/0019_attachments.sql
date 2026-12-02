-- Files given to a Bot with a message. The bytes live in <data>/files/<id>.
CREATE TABLE attachments (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    bytes      INTEGER NOT NULL,
    mime       TEXT NOT NULL,
    image      INTEGER NOT NULL,
    created_ms INTEGER NOT NULL
);

-- Models that refused a picture: later requests to them leave pictures out.
CREATE TABLE model_no_vision (
    provider_id INTEGER NOT NULL,
    model       TEXT NOT NULL,
    at_ms       INTEGER NOT NULL,
    PRIMARY KEY (provider_id, model)
);
