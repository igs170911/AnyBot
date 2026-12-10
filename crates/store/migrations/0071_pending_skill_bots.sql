-- Bots that had a waiting skill ticked in the old version (the import, wiki 22): when the
-- person installs the skill, these Bots get it ticked. Gone with the waiting skill.
CREATE TABLE skill_pending_bots (
    pending_id INTEGER NOT NULL REFERENCES skill_pending (id) ON DELETE CASCADE,
    bot_id     INTEGER NOT NULL,
    PRIMARY KEY (pending_id, bot_id)
);
