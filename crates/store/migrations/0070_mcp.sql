-- External MCP servers the person connects (stdio child process or streamable HTTP) and which Bots use them.
-- Values of env and headers are plain strings or {"secret": <vault secret id>}.
CREATE TABLE mcp_servers (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL UNIQUE,
  transport TEXT NOT NULL CHECK(transport IN ('stdio','http')),
  command TEXT NOT NULL DEFAULT '',
  args_json TEXT NOT NULL DEFAULT '[]',
  env_json TEXT NOT NULL DEFAULT '{}',
  url TEXT NOT NULL DEFAULT '',
  headers_json TEXT NOT NULL DEFAULT '{}',
  enabled INTEGER NOT NULL DEFAULT 1,
  created_ms INTEGER NOT NULL
);

CREATE TABLE mcp_bots (
  server_id INTEGER NOT NULL REFERENCES mcp_servers(id) ON DELETE CASCADE,
  bot_id INTEGER NOT NULL,
  PRIMARY KEY(server_id, bot_id)
);
