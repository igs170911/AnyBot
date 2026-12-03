-- Browser clicks and typing are allowed by default (#119, wiki 83 FR-br-12;
-- the payment words still ask). Every Bot that already has its copy of the
-- default rules (and the template) gets the two rules it was made without.
INSERT INTO gate_rules (bot_id, category, action, target, machine, result, note, enabled, sort, created_ms)
SELECT s.bot_id, 'browser', a.name, '*', '*', 'allow', '@public_web', 1,
       COALESCE((SELECT MAX(sort) FROM gate_rules g WHERE g.bot_id = s.bot_id), 0) + 1,
       CAST(strftime('%s', 'now') AS INTEGER) * 1000
FROM gate_seeded s
CROSS JOIN (SELECT 'click' AS name UNION ALL SELECT 'type') AS a
WHERE NOT EXISTS (
    SELECT 1 FROM gate_rules g
    WHERE g.bot_id = s.bot_id AND g.category = 'browser' AND g.action = a.name
      AND g.target = '*' AND g.result = 'allow'
);
