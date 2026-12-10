-- The activity search's index lost an event whose body was changed (#692): SQLite runs the
-- AFTER UPDATE triggers of a table newest first, so 0075's re-adding ran before its removing,
-- which then took the new entry out. One trigger now does both, in that order.
DROP TRIGGER event_search_change;
DROP TRIGGER event_search_changed;

CREATE TRIGGER event_search_update AFTER UPDATE ON events
BEGIN
    DELETE FROM event_search WHERE rowid = old.seq
      AND old.thread_id IS NOT NULL AND old.kind NOT IN ('text.delta', 'step.prompt');
    INSERT INTO event_search (rowid, body)
    SELECT new.seq, new.body
    WHERE new.thread_id IS NOT NULL AND new.kind NOT IN ('text.delta', 'step.prompt')
      AND typeof(new.body) = 'text';
END;

-- The events that may have been lost: those of the threads where a stored event was changed
-- (migration 0074 counts them). A database coming straight from before 0075 has none.
DELETE FROM event_search WHERE rowid IN (
    SELECT seq FROM events WHERE thread_id IN (SELECT thread_id FROM thread_rewrites));
INSERT INTO event_search (rowid, body)
SELECT seq, unpack_body(body) FROM events
WHERE thread_id IN (SELECT thread_id FROM thread_rewrites)
  AND kind NOT IN ('text.delta', 'step.prompt') AND unpack_body(body) IS NOT NULL;
