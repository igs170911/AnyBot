-- A scheduled time that went by while AnyBot was off now simply runs once as
-- an ordinary scheduled run (wiki 17 FR-sch-8, 12-05): nothing writes or reads
-- flow.missed any more, so its index (0062) goes. Old flow.missed events stay
-- in the event table as history.
DROP INDEX IF EXISTS events_flow_missed;
