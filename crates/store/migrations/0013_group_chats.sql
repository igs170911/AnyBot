-- A group chat is a row of bots with kind = 'group'; its members live here.
ALTER TABLE bots ADD COLUMN kind TEXT NOT NULL DEFAULT 'bot';
CREATE TABLE group_members (
    chat_id INTEGER NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
    bot_id  INTEGER NOT NULL REFERENCES bots (id) ON DELETE CASCADE,
    rank    INTEGER NOT NULL,
    PRIMARY KEY (chat_id, bot_id)
);
