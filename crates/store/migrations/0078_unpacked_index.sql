-- The bodies the upkeep still has to compress (#687.2: step prompts from 1,024 characters, tool
-- results from 4,096, kept as text), so it finds them without reading every body each hour. The
-- sizes are those of `pack::KINDS`; the query in `pack::pack_old` repeats this condition.
CREATE INDEX events_unpacked ON events (kind, seq)
WHERE typeof(body) = 'text'
  AND ((kind = 'step.prompt' AND length(body) >= 1024)
       OR (kind = 'tool.finished' AND length(body) >= 4096));
