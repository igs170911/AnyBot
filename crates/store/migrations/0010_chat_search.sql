CREATE VIRTUAL TABLE chat_fts USING fts5(
    text,
    thread_id UNINDEXED,
    seq UNINDEXED,
    tokenize = 'trigram'
);

INSERT INTO chat_fts (text, thread_id, seq)
SELECT json_extract(body, '$.text'), thread_id, seq
FROM events
WHERE kind IN ('chat.user', 'text.done')
  AND thread_id IS NOT NULL
  AND json_valid(body)
  AND json_extract(body, '$.text') IS NOT NULL;
