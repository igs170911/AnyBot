ALTER TABLE threads ADD COLUMN title_auto TEXT NOT NULL DEFAULT '';
ALTER TABLE threads ADD COLUMN title_custom TEXT;
ALTER TABLE threads ADD COLUMN deleted_ms INTEGER;
ALTER TABLE threads ADD COLUMN forked_from_thread INTEGER;
ALTER TABLE threads ADD COLUMN forked_from_seq INTEGER;
UPDATE threads SET title_auto = title;
ALTER TABLE threads DROP COLUMN title;
CREATE INDEX threads_bot_updated ON threads (bot_id, updated_ms);

CREATE TABLE thread_reads (
    device_id     TEXT NOT NULL,
    thread_id     INTEGER NOT NULL,
    last_read_seq INTEGER NOT NULL,
    PRIMARY KEY (device_id, thread_id)
);
