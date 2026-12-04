-- The machine a conversation works on now (FR-mach-11, FR-thr-1); NULL means
-- the Bot's default.
ALTER TABLE threads ADD COLUMN machine_id INTEGER;
