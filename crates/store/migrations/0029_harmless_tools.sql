-- The Bot's own harmless tools added after a database was made (#283):
-- every Bot (and the template) that still has its "@harmless" rule gets
-- work_notes, ask_user and activity_search allowed too. A Bot whose user
-- removed that rule gets nothing.
INSERT INTO gate_rules (bot_id, category, action, target, machine, result, note, enabled, sort, created_ms)
SELECT h.bot_id, 'tool', 'run', t.name, h.machine, 'allow', '@harmless', 1, h.sort,
       CAST(strftime('%s', 'now') AS INTEGER) * 1000
FROM (SELECT bot_id, MIN(machine) AS machine, MAX(sort) AS sort
      FROM gate_rules
      WHERE note = '@harmless' AND category = 'tool' AND action = 'run'
      GROUP BY bot_id) AS h
CROSS JOIN (SELECT 'work_notes' AS name
            UNION ALL SELECT 'ask_user'
            UNION ALL SELECT 'activity_search') AS t
WHERE NOT EXISTS (
    SELECT 1 FROM gate_rules g
    WHERE g.bot_id = h.bot_id AND g.category = 'tool' AND g.action = 'run' AND g.target = t.name
);
