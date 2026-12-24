-- The pictures on web pages a Bot read: the answer names one by `id`, never by address,
-- so only a picture that really was on a page read can be shown.
CREATE TABLE web_pictures (
    id      TEXT PRIMARY KEY,
    url     TEXT NOT NULL,
    page    TEXT NOT NULL,
    seen_ms INTEGER NOT NULL
);
