-- use_machine (#124) only changes which machine the next calls are for (each call is judged on that
-- machine as before; a machine the Bot may not use asks first): every Bot (and the template) that
-- still has its "@harmless" rule gets it allowed too.
INSERT INTO gate_rules (bot_id, category, action, target, machine, result, note, enabled, sort, created_ms)
SELECT h.bot_id, 'tool', 'run', 'use_machine', h.machine, 'allow', '@harmless', 1, h.sort,
       CAST(strftime('%s', 'now') AS INTEGER) * 1000
FROM (SELECT bot_id, MIN(machine) AS machine, MAX(sort) AS sort
      FROM gate_rules
      WHERE note = '@harmless' AND category = 'tool' AND action = 'run'
      GROUP BY bot_id) AS h
WHERE NOT EXISTS (
    SELECT 1 FROM gate_rules g
    WHERE g.bot_id = h.bot_id AND g.category = 'tool' AND g.action = 'run' AND g.target = 'use_machine'
);
