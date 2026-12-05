-- A workflow's webhook password (wiki 18 FR-wf-4, #133). Kept out of the
-- picture so it is in no kept version and no Bot reading the workflow sees it.
CREATE TABLE flow_hooks (
    flow_id    INTEGER PRIMARY KEY,
    token      TEXT NOT NULL,
    created_ms INTEGER NOT NULL
);
