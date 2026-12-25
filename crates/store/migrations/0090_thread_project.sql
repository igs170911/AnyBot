-- The project folder a conversation works in; NULL: the Bot's own work folder.
ALTER TABLE threads ADD COLUMN project_dir TEXT;
CREATE INDEX threads_project ON threads (updated_ms) WHERE project_dir IS NOT NULL;
