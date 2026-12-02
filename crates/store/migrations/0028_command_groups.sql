-- The process groups of the commands Bots started (#281, NFR-files-5): what
-- is still listed when AnyBot starts was left running by a crash, and is ended.
-- `mark` tells the group's first process from a later one that got its number.
CREATE TABLE command_groups (
    pgid        INTEGER PRIMARY KEY,
    mark        TEXT NOT NULL,
    bot_id      INTEGER NOT NULL,
    started_ms  INTEGER NOT NULL
);
