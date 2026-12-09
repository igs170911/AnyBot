-- The built-in rule for a change nobody checked (FR-rule-18) sends the answer back to be checked
-- instead of only marking it.
UPDATE gate_rules SET how = 'retry'
WHERE note = '@unverified' AND category = 'text' AND how = 'flag';
