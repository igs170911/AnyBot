-- The conversation one Bot keeps for questions from another: NULL for ordinary threads.
ALTER TABLE threads ADD COLUMN asked_by_bot INTEGER;
CREATE INDEX threads_asked_by ON threads (bot_id, asked_by_bot) WHERE asked_by_bot IS NOT NULL;
