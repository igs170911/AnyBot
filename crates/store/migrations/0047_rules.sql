-- The permission rules grow into rules about text (09-2, #440): the same table, with the moment
-- the rule runs (message, before, after, reply), what it does when it finds something (how:
-- fix, retry, ask, flag), the words a fix puts in (replace), whether it is in force (status:
-- active, candidate, dismissed), its version with the one before it (prev, for restoring) and
-- the texts it must catch (cases, a JSON list). A text rule has category 'text', its condition
-- block as the action and the block's value as the target.
ALTER TABLE gate_rules ADD COLUMN phase TEXT NOT NULL DEFAULT 'before';
ALTER TABLE gate_rules ADD COLUMN how TEXT NOT NULL DEFAULT '';
ALTER TABLE gate_rules ADD COLUMN replace TEXT NOT NULL DEFAULT '';
ALTER TABLE gate_rules ADD COLUMN status TEXT NOT NULL DEFAULT 'active';
ALTER TABLE gate_rules ADD COLUMN version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE gate_rules ADD COLUMN prev TEXT NOT NULL DEFAULT '';
ALTER TABLE gate_rules ADD COLUMN cases TEXT NOT NULL DEFAULT '[]';
