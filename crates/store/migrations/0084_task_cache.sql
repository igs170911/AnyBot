-- Cached input tokens per task, so what a task cost can count them.
ALTER TABLE tasks ADD COLUMN cache_read INTEGER NOT NULL DEFAULT 0;
ALTER TABLE tasks ADD COLUMN cache_write INTEGER NOT NULL DEFAULT 0;

-- An event belongs to the newest task of its thread that started before it.
UPDATE tasks
SET cache_read = c.cr, cache_write = c.cw
FROM (
    SELECT
        e.task,
        SUM(MAX(0, COALESCE(CAST(json_extract(e.raw, '$.cache_read') AS INTEGER), 0))) AS cr,
        SUM(MAX(0, COALESCE(CAST(json_extract(e.raw, '$.cache_write') AS INTEGER), 0))) AS cw
    FROM (
        SELECT
            (SELECT MAX(t.id) FROM tasks t WHERE t.thread_id = ev.thread_id AND t.id < ev.seq) AS task,
            CASE WHEN typeof(ev.body) = 'blob' THEN unpack_body(ev.body) ELSE ev.body END AS raw
        FROM events ev
        WHERE ev.kind = 'model.call' AND ev.thread_id IS NOT NULL
    ) e
    GROUP BY 1
) c
WHERE tasks.id = c.task;
