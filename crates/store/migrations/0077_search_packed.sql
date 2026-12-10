-- Results kept compressed (#687.2): the index of the long results not yet shortened holds every
-- compressed one, since only its text says how long it is. (The search index takes the text of a
-- compressed body from the program as it is written: see `pack::index_packed`.)
DROP INDEX events_long_results;
CREATE INDEX events_long_results ON events (seq)
WHERE kind = 'tool.finished' AND (typeof(body) = 'blob' OR length(body) > 4096);
