-- Deterministic skill quality tracking: bind each skill_uses row to its turn and version,
-- and settle its outcome when that turn ends.
ALTER TABLE skill_uses ADD COLUMN turn_id INTEGER;
ALTER TABLE skill_uses ADD COLUMN skill_version INTEGER;
ALTER TABLE skill_uses ADD COLUMN outcome TEXT;
CREATE INDEX skill_uses_thread_turn ON skill_uses (thread_id, turn_id);
