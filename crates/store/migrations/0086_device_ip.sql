-- The address a device was last used from; so far, where it signed in.
ALTER TABLE devices ADD COLUMN last_ip TEXT NOT NULL DEFAULT '';

UPDATE devices
SET last_ip = COALESCE((
    SELECT json_extract(e.body, '$.ip')
    FROM events e
    WHERE e.kind IN ('auth.setup', 'auth.login')
      AND json_extract(e.body, '$.device_id') = devices.id
    ORDER BY e.seq DESC
    LIMIT 1
), '');
