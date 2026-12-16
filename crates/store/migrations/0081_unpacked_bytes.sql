-- 0078 measured the bodies the upkeep still has to compress in characters, but the sizes of
-- `pack::KINDS` (what a new body is held to) are bytes: a body of mostly Chinese text is three
-- bytes a character, so one of 4,096 bytes or more but fewer characters was never compressed.
-- The same index, measured in bytes; the query in `pack::pack_old` repeats this condition.
DROP INDEX events_unpacked;
CREATE INDEX events_unpacked ON events (kind, seq)
WHERE typeof(body) = 'text'
  AND ((kind = 'step.prompt' AND length(CAST(body AS BLOB)) >= 1024)
       OR (kind = 'tool.finished' AND length(CAST(body AS BLOB)) >= 4096));
