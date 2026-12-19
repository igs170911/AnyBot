-- Track cached input tokens per hour so the usage page shows prompt-cache hits and hit rate.
ALTER TABLE usage_hourly ADD COLUMN cache_read INTEGER NOT NULL DEFAULT 0;
ALTER TABLE usage_hourly ADD COLUMN cache_write INTEGER NOT NULL DEFAULT 0;

UPDATE usage_hourly
SET cache_read = c.cr, cache_write = c.cw
FROM (
    SELECT
        e.at_ms / 3600000 AS hour,
        COALESCE(e.bot_id, 0) AS bot_id,
        COALESCE(CAST(json_extract(raw, '$.provider_id') AS INTEGER), 0) AS provider_id,
        COALESCE(json_extract(raw, '$.model'), '') AS model,
        SUM(MAX(0, COALESCE(CAST(json_extract(raw, '$.cache_read') AS INTEGER), 0))) AS cr,
        SUM(MAX(0, COALESCE(CAST(json_extract(raw, '$.cache_write') AS INTEGER), 0))) AS cw
    FROM (
        SELECT
            at_ms,
            bot_id,
            CASE WHEN typeof(body) = 'blob' THEN unpack_body(body) ELSE body END AS raw
        FROM events
        WHERE kind = 'model.call' AND thread_id IS NOT NULL
    ) e
    GROUP BY 1, 2, 3, 4
) c
WHERE usage_hourly.hour = c.hour
  AND usage_hourly.bot_id = c.bot_id
  AND usage_hourly.provider_id = c.provider_id
  AND usage_hourly.model = c.model;
