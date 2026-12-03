-- Deleting a service keeps its row (and its key) so 「復原」 can bring it back.
ALTER TABLE providers ADD COLUMN deleted_ms INTEGER;
