-- The default rule 「ask about every screen action」 is gone: a rule that asks
-- beats one that allows, so it would keep 「always allow this app」 from ever
-- working. With no rule at all an action is asked about anyway.
DELETE FROM gate_rules
WHERE category = 'screen' AND action = 'operate' AND target = '*' AND result = 'ask' AND note = '@screen';

-- Looking at the screen is allowed by default; an action on a button with a
-- payment word is always asked about, and a window with AnyBot in its title
-- is never touched (#126, wiki 84 FR-scr-11). Every Bot (and the template)
-- that already has its copy of the default rules gets the three rules it was
-- made without (each only if it has none like it, so running this twice adds nothing).
INSERT INTO gate_rules (bot_id, category, action, target, machine, result, note, enabled, sort, created_ms)
SELECT s.bot_id, 'screen', r.action, r.target, '*', r.result, r.note, 1,
       COALESCE((SELECT MAX(sort) FROM gate_rules g WHERE g.bot_id = s.bot_id), 0) + 1,
       CAST(strftime('%s', 'now') AS INTEGER) * 1000
FROM gate_seeded s
CROSS JOIN (
    SELECT 'operate' AS action, '* title:anybot' AS target, 'block' AS result, '@own_web' AS note
    UNION ALL SELECT 'operate', '* text:付款|購買|刪除|清空|送出|寄出|轉帳|pay|buy|delete|clear|empty|submit|send', 'ask', '@payment'
    UNION ALL SELECT 'look', '*', 'allow', '@screen_look'
) AS r
WHERE NOT EXISTS (
    SELECT 1 FROM gate_rules g
    WHERE g.bot_id = s.bot_id AND g.category = 'screen' AND g.action = r.action AND g.target = r.target
);
