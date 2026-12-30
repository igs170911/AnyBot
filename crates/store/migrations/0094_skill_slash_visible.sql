-- Per-skill override for `/` slash-menu visibility (NULL = follow default by frontmatter/source, 1 = show, 0 = hide).
ALTER TABLE skills ADD COLUMN slash_visible INTEGER;
