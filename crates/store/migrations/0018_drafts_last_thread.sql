-- One unsent draft per thread, shared by every device.
CREATE TABLE drafts (
    thread_id  INTEGER PRIMARY KEY,
    text       TEXT NOT NULL,
    updated_ms INTEGER NOT NULL
);

-- The thread each device last looked at, per Bot.
CREATE TABLE device_last_thread (
    device_id TEXT NOT NULL,
    bot_id    INTEGER NOT NULL,
    thread_id INTEGER NOT NULL,
    PRIMARY KEY (device_id, bot_id)
);
