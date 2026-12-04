-- Asking another Bot for help (#449, wiki 106 FR-ask-4) is allowed by default:
-- every Bot (and the template) that already has its copy of the default rules
-- gets the one rule it was made without (and only if it has none about
-- asking Bots, so running this twice adds nothing).
INSERT INTO gate_rules (bot_id, category, action, target, machine, result, note, enabled, sort, created_ms)
SELECT s.bot_id, 'bot', 'ask', '*', '*', 'allow', '@bots', 1,
       COALESCE((SELECT MAX(sort) FROM gate_rules g WHERE g.bot_id = s.bot_id), 0) + 1,
       CAST(strftime('%s', 'now') AS INTEGER) * 1000
FROM gate_seeded s
WHERE NOT EXISTS (
    SELECT 1 FROM gate_rules g
    WHERE g.bot_id = s.bot_id AND g.category = 'bot' AND g.action = 'ask'
);
