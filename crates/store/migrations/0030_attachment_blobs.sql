-- An attachment's bytes are kept under files/<sha256> (one copy of the same
-- content, like what a Bot sends). Rows from before keep '' here and their
-- bytes stay at files/<id>.
ALTER TABLE attachments ADD COLUMN blob TEXT NOT NULL DEFAULT '';
