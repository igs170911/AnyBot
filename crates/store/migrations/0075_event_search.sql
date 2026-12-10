-- What finds the events a word is in for the activity search, instead of reading every body:
-- the three-character pieces of each body of a thread's event (but the text pieces and the step
-- prompts, which the search leaves out), by seq. It only says which events may hold the words;
-- the search still checks each of those, so it finds exactly what reading every body found.
CREATE VIRTUAL TABLE event_search USING fts5(
    body,
    content = '',
    contentless_delete = 1,
    detail = none,
    tokenize = 'trigram'
);

CREATE TRIGGER event_search_add AFTER INSERT ON events
WHEN new.thread_id IS NOT NULL AND new.kind NOT IN ('text.delta', 'step.prompt')
     AND typeof(new.body) = 'text'
BEGIN
    INSERT INTO event_search (rowid, body) VALUES (new.seq, new.body);
END;

CREATE TRIGGER event_search_change AFTER UPDATE ON events
WHEN old.thread_id IS NOT NULL AND old.kind NOT IN ('text.delta', 'step.prompt')
BEGIN
    DELETE FROM event_search WHERE rowid = old.seq;
END;

CREATE TRIGGER event_search_changed AFTER UPDATE ON events
WHEN new.thread_id IS NOT NULL AND new.kind NOT IN ('text.delta', 'step.prompt')
     AND typeof(new.body) = 'text'
BEGIN
    INSERT INTO event_search (rowid, body) VALUES (new.seq, new.body);
END;

CREATE TRIGGER event_search_gone AFTER DELETE ON events
WHEN old.thread_id IS NOT NULL AND old.kind NOT IN ('text.delta', 'step.prompt')
BEGIN
    DELETE FROM event_search WHERE rowid = old.seq;
END;

INSERT INTO event_search (rowid, body)
SELECT seq, body FROM events
WHERE thread_id IS NOT NULL AND kind NOT IN ('text.delta', 'step.prompt')
  AND typeof(body) = 'text';
