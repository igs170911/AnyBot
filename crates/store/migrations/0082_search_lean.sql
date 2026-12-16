-- The activity search's index (0075) held every event of a thread but the text pieces and the
-- prompts. Four more kinds have nothing a person searches for: the permission decisions
-- (`gate.decided`), the model calls' usage numbers (`model.call`), the markers of a tool starting
-- (`tool.started`, only an id) and the choice of how to show an answer (`presentation.decided`).
-- What a call asked and what it gave back is in `tool.call` and `tool.finished`, the failure of a
-- turn and its model in `turn.ended`. They are no longer added, and the entries they have are
-- taken out. (`pack::NOT_SEARCHED` and the two queries of `tasks/list.rs` have the same list.)
DROP TRIGGER event_search_add;
CREATE TRIGGER event_search_add AFTER INSERT ON events
WHEN new.thread_id IS NOT NULL
     AND new.kind NOT IN ('text.delta', 'step.prompt', 'gate.decided', 'model.call',
                          'tool.started', 'presentation.decided')
     AND typeof(new.body) = 'text'
BEGIN
    INSERT INTO event_search (rowid, body) VALUES (new.seq, new.body);
END;

DROP TRIGGER event_search_update;
CREATE TRIGGER event_search_update AFTER UPDATE ON events
BEGIN
    DELETE FROM event_search WHERE rowid = old.seq
      AND old.thread_id IS NOT NULL AND old.kind NOT IN ('text.delta', 'step.prompt');
    INSERT INTO event_search (rowid, body)
    SELECT new.seq, new.body
    WHERE new.thread_id IS NOT NULL
      AND new.kind NOT IN ('text.delta', 'step.prompt', 'gate.decided', 'model.call',
                           'tool.started', 'presentation.decided')
      AND typeof(new.body) = 'text';
END;

DELETE FROM event_search WHERE rowid IN (
    SELECT seq FROM events
    WHERE kind IN ('gate.decided', 'model.call', 'tool.started', 'presentation.decided'));
