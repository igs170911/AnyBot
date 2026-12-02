-- 我的風格: faces saved to reuse on other Bots, shared by every device.
CREATE TABLE face_presets (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT NOT NULL,
    face_json  TEXT NOT NULL,
    created_ms INTEGER NOT NULL
);
