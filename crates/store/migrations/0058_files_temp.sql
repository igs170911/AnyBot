-- A file the program makes only to show (a screenshot of the screen): kept
-- for a few days, then removed with its row (M4-13).
ALTER TABLE files ADD COLUMN temp INTEGER NOT NULL DEFAULT 0;
