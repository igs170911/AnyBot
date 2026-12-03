-- Browser profiles (#119, wiki 83 FR-br-2): each holds one browser's login data
-- (its folder is <data>/browser/profiles/<id>); a Bot may only use the profiles
-- assigned to it, and one of them is its default.
CREATE TABLE browser_profiles (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT NOT NULL,
    created_ms INTEGER NOT NULL
);

CREATE TABLE bot_browser_profiles (
    bot_id     INTEGER NOT NULL,
    profile_id INTEGER NOT NULL REFERENCES browser_profiles(id) ON DELETE CASCADE,
    is_default INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (bot_id, profile_id)
);
CREATE INDEX bot_browser_profiles_profile ON bot_browser_profiles(profile_id);
