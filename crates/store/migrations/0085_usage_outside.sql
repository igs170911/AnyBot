-- Calls made outside any conversation (asides, trying a service out) were never on the usage page: count them.
INSERT INTO usage_hourly (hour, bot_id, provider_id, model, calls, input, output, cache_read, cache_write)
SELECT
    e.at_ms / 3600000,
    COALESCE(e.bot_id, 0),
    MAX(0, COALESCE(CAST(json_extract(e.raw, '$.provider_id') AS INTEGER), 0)),
    COALESCE(json_extract(e.raw, '$.model'), ''),
    COUNT(*),
    SUM(MAX(0, COALESCE(CAST(json_extract(e.raw, '$.input') AS INTEGER), 0))),
    SUM(MAX(0, COALESCE(CAST(json_extract(e.raw, '$.output') AS INTEGER), 0))),
    SUM(MAX(0, COALESCE(CAST(json_extract(e.raw, '$.cache_read') AS INTEGER), 0))),
    SUM(MAX(0, COALESCE(CAST(json_extract(e.raw, '$.cache_write') AS INTEGER), 0)))
FROM (
    SELECT at_ms, bot_id, CASE WHEN typeof(body) = 'blob' THEN unpack_body(body) ELSE body END AS raw
    FROM events
    WHERE kind = 'model.call' AND thread_id IS NULL
) e
WHERE TRUE
GROUP BY 1, 2, 3, 4
ON CONFLICT (hour, bot_id, provider_id, model) DO UPDATE SET
    calls = calls + excluded.calls,
    input = input + excluded.input,
    output = output + excluded.output,
    cache_read = cache_read + excluded.cache_read,
    cache_write = cache_write + excluded.cache_write;
