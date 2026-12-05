-- The calendar (wiki 17 FR-sch-8, 14) reads the times a schedule missed from
-- the flow.missed events of a stretch of days; this keeps it off the rest of
-- the event table.
CREATE INDEX events_flow_missed ON events (at_ms) WHERE kind = 'flow.missed';
