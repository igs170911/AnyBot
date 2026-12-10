-- Lookups by kind (last activity of each Bot, the last update or backup, usage,
-- history) and by kind inside one thread (interjections, last user text, calls)
-- walked every event, text chunks included. These two indexes answer them.
CREATE INDEX IF NOT EXISTS events_kind_seq ON events(kind, seq);
CREATE INDEX IF NOT EXISTS events_thread_kind_seq ON events(thread_id, kind, seq);
