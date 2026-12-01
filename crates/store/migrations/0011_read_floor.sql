-- Replies up to this seq were already there when the device logged in: they count as read.
ALTER TABLE devices ADD COLUMN read_floor_seq INTEGER NOT NULL DEFAULT 0;
