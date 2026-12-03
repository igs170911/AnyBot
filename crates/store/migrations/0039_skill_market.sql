-- The market list (#411, wiki 91 FR-skill-8): data, not code, so it can be
-- updated. `kind` is `builtin` (compiled into AnyBot, `reference` is its key)
-- or `github` (`reference` is owner/repo/path). `latest_hash` is what the
-- source looked like the last time it was checked; a skill installed from it
-- with another hash has an update.
CREATE TABLE skill_market (
    key         TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    kind        TEXT NOT NULL,
    reference   TEXT NOT NULL,
    latest_hash TEXT NOT NULL DEFAULT '',
    checked_ms  INTEGER,
    sort        INTEGER NOT NULL DEFAULT 0
);

INSERT INTO skill_market (key, name, description, kind, reference, sort) VALUES
    ('pdf', 'pdf', 'Read, fill and make PDF files', 'builtin', 'pdf', 1),
    ('xlsx', 'xlsx', 'Read and make Excel spreadsheets', 'builtin', 'xlsx', 2),
    ('docx', 'docx', 'Read and make Word documents', 'builtin', 'docx', 3),
    ('pptx', 'pptx', 'Read and make PowerPoint decks', 'builtin', 'pptx', 4),
    ('web-design', 'web-design', 'Design and build web pages', 'builtin', 'web-design', 5),
    ('deep-research', 'deep-research', 'Research a question across many sources', 'builtin', 'deep-research', 6),
    ('browser-automation', 'browser-automation', 'Drive the browser step by step', 'builtin', 'browser-automation', 7),
    ('skill-creator', 'skill-creator', 'Write a new skill', 'builtin', 'skill-creator', 8),
    ('anthropics-algorithmic-art', 'algorithmic-art', 'Anthropic: generative art with p5.js', 'github', 'anthropics/skills/skills/algorithmic-art', 20),
    ('anthropics-canvas-design', 'canvas-design', 'Anthropic: posters and visual designs', 'github', 'anthropics/skills/skills/canvas-design', 21),
    ('anthropics-frontend-design', 'frontend-design', 'Anthropic: distinctive front-end interfaces', 'github', 'anthropics/skills/skills/frontend-design', 22),
    ('anthropics-mcp-builder', 'mcp-builder', 'Anthropic: build MCP servers', 'github', 'anthropics/skills/skills/mcp-builder', 23),
    ('anthropics-webapp-testing', 'webapp-testing', 'Anthropic: test web apps with Playwright', 'github', 'anthropics/skills/skills/webapp-testing', 24);
