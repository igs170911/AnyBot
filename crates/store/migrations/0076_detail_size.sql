-- The size of the step prompts and tool results together (what the hourly upkeep keeps under
-- its cap), kept up to date as they are written, changed and removed, so the upkeep does not
-- read every one of them each hour to add them up. `length` as the upkeep always counted.
CREATE TABLE detail_size (
    id    INTEGER PRIMARY KEY CHECK (id = 1),
    bytes INTEGER NOT NULL
);

INSERT INTO detail_size (id, bytes)
SELECT 1, COALESCE(SUM(length(body)), 0) FROM events
WHERE kind IN ('step.prompt', 'tool.finished');

CREATE TRIGGER detail_size_add AFTER INSERT ON events
WHEN new.kind IN ('step.prompt', 'tool.finished')
BEGIN
    UPDATE detail_size SET bytes = bytes + length(new.body) WHERE id = 1;
END;

CREATE TRIGGER detail_size_old AFTER UPDATE ON events
WHEN old.kind IN ('step.prompt', 'tool.finished')
BEGIN
    UPDATE detail_size SET bytes = bytes - length(old.body) WHERE id = 1;
END;

CREATE TRIGGER detail_size_new AFTER UPDATE ON events
WHEN new.kind IN ('step.prompt', 'tool.finished')
BEGIN
    UPDATE detail_size SET bytes = bytes + length(new.body) WHERE id = 1;
END;

CREATE TRIGGER detail_size_gone AFTER DELETE ON events
WHEN old.kind IN ('step.prompt', 'tool.finished')
BEGIN
    UPDATE detail_size SET bytes = bytes - length(old.body) WHERE id = 1;
END;

-- The long results not yet shortened, which the upkeep looks through each hour; a shortened
-- one is short, so it leaves this index.
CREATE INDEX events_long_results ON events (seq)
WHERE kind = 'tool.finished' AND length(body) > 4096;
