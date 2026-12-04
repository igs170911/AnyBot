-- The rule that turns every answer into Traditional Chinese (FR-rule-11), on in every Bot that
-- has its rules and in the template new Bots copy.
INSERT INTO gate_rules (bot_id, category, action, target, machine, result, note, enabled, sort,
                        created_ms, phase, how)
SELECT s.bot_id, 'text', 'simplified', '*', '*', 'allow', '@traditional', 1,
       COALESCE((SELECT MAX(sort) FROM gate_rules g WHERE g.bot_id = s.bot_id), 0) + 1,
       CAST(strftime('%s', 'now') AS INTEGER) * 1000, 'reply', 'fix'
FROM gate_seeded s;
