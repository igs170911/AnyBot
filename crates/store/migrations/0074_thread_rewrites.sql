-- How many times events of each thread already stored were changed or removed (the upkeep
-- shortens old results, a purge removes a Bot's events…). A reader that keeps a thread's events
-- decoded checks this number: unchanged, only the events after the newest one it has are new.
-- The text pieces and the step prompts are not part of what is kept, so changes to them do not count.
CREATE TABLE thread_rewrites (
    thread_id INTEGER PRIMARY KEY,
    n         INTEGER NOT NULL
);

CREATE TRIGGER events_rewritten_old AFTER UPDATE ON events
WHEN old.thread_id IS NOT NULL AND old.kind NOT IN ('text.delta', 'step.prompt')
BEGIN
    INSERT INTO thread_rewrites (thread_id, n) VALUES (old.thread_id, 1)
    ON CONFLICT (thread_id) DO UPDATE SET n = n + 1;
END;

CREATE TRIGGER events_rewritten_new AFTER UPDATE ON events
WHEN new.thread_id IS NOT NULL AND new.kind NOT IN ('text.delta', 'step.prompt')
     AND (new.thread_id IS NOT old.thread_id OR old.kind IN ('text.delta', 'step.prompt'))
BEGIN
    INSERT INTO thread_rewrites (thread_id, n) VALUES (new.thread_id, 1)
    ON CONFLICT (thread_id) DO UPDATE SET n = n + 1;
END;

CREATE TRIGGER events_removed AFTER DELETE ON events
WHEN old.thread_id IS NOT NULL AND old.kind NOT IN ('text.delta', 'step.prompt')
BEGIN
    INSERT INTO thread_rewrites (thread_id, n) VALUES (old.thread_id, 1)
    ON CONFLICT (thread_id) DO UPDATE SET n = n + 1;
END;
