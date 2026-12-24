-- The sign-in (OAuth) of an MCP server: the vault secret that keeps its tokens. NULL: not signed in.
ALTER TABLE mcp_servers ADD COLUMN sign_in_secret INTEGER;
