//! English texts of the errors of MCP servers.

pub(super) static TABLE: &[(&str, &str)] = &[
    (
        "err.mcp_name_taken",
        "An MCP server named {name} already exists",
    ),
    (
        "err.mcp_bad_name",
        "An MCP server name is 1 to 40 characters: letters, digits, underscore (not two in a row) and hyphen",
    ),
    (
        "err.mcp_bad_config",
        "The MCP server setup is incomplete: a local program needs a command, a remote one an http or https address",
    ),
    ("err.not_found_mcp", "No such MCP server"),
    (
        "err.mcp_connect_failed",
        "Could not connect to this MCP server: {why}",
    ),
    ("err.mcp_timeout", "The MCP server took too long to answer"),
    (
        "err.mcp_secret_unreadable",
        "Secret {id} in the MCP server setup is missing or cannot be opened",
    ),
    (
        "err.mcp_app_tool_refused",
        "This screen may not call the tool {tool}",
    ),
    (
        "err.mcp_app_confirm",
        "This screen wants to run {tool}; it needs your yes first",
    ),
    (
        "err.mcp_app_bad_uri",
        "A screen's address must start with ui://: {uri}",
    ),
    (
        "err.mcp_app_no_page",
        "The MCP server gave no screen at {uri}",
    ),
    ("err.mcp_app_server_off", "This MCP server is switched off"),
];
