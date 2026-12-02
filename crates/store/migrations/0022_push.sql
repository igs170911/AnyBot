-- Web Push: the server's VAPID key pair (the private half is a sealed secret)
-- and one subscription per device with its notification kinds.
CREATE TABLE push_vapid (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    public_key TEXT NOT NULL,
    secret_id  INTEGER NOT NULL REFERENCES secrets(id)
);

CREATE TABLE push_subscriptions (
    device_id   TEXT PRIMARY KEY REFERENCES devices(id) ON DELETE CASCADE,
    endpoint    TEXT NOT NULL,
    p256dh      TEXT NOT NULL,
    auth        TEXT NOT NULL,
    kind_done   INTEGER NOT NULL DEFAULT 1,
    kind_ask    INTEGER NOT NULL DEFAULT 1,
    kind_approve INTEGER NOT NULL DEFAULT 1,
    updated_ms  INTEGER NOT NULL
);
