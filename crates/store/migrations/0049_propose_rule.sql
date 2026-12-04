-- propose_rule (#444) only makes a candidate rule the user must confirm: every Bot (and the
-- template) that still has its "@harmless" rule gets it allowed too. And the built-in rule that
-- marks an answer whose changes were never checked (FR-rule-18) comes to every Bot that has rules.
INSERT INTO gate_rules (bot_id, category, action, target, machine, result, note, enabled, sort, created_ms)
SELECT h.bot_id, 'tool', 'run', 'propose_rule', h.machine, 'allow', '@harmless', 1, h.sort,
       CAST(strftime('%s', 'now') AS INTEGER) * 1000
FROM (SELECT bot_id, MIN(machine) AS machine, MAX(sort) AS sort
      FROM gate_rules
      WHERE note = '@harmless' AND category = 'tool' AND action = 'run'
      GROUP BY bot_id) AS h
WHERE NOT EXISTS (
    SELECT 1 FROM gate_rules g
    WHERE g.bot_id = h.bot_id AND g.category = 'tool' AND g.action = 'run' AND g.target = 'propose_rule'
);

INSERT INTO gate_rules (bot_id, category, action, target, machine, result, note, enabled, sort,
                        created_ms, phase, how)
SELECT s.bot_id, 'text', 'unverified', '*', '*', 'allow', '@unverified', 1,
       COALESCE((SELECT MAX(sort) FROM gate_rules g WHERE g.bot_id = s.bot_id), 0) + 1,
       CAST(strftime('%s', 'now') AS INTEGER) * 1000, 'reply', 'flag'
FROM gate_seeded s;
