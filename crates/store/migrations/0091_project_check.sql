-- The command the person wants run in a project whenever a Bot says it is done changing it (「寫程式」).
CREATE TABLE project_checks (
    dir     TEXT PRIMARY KEY,
    command TEXT NOT NULL
) STRICT;
