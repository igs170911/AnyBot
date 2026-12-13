import { request } from "../request";

/** A screen's page: its HTML, what it declared for its sandbox, and the entry of the tool it shows. */
export type McpAppPage = {
  html: string;
  csp: Record<string, unknown> | null;
  permissions: Record<string, unknown> | null;
  prefers_border: boolean | null;
  tool: Record<string, unknown> | null;
};

/** The screens of MCP Apps in the chat: their page, the tools of their own server, and the context they leave. */
export const mcpAppApi = {
  page: (serverId: number, uri: string, tool?: string) =>
    request<McpAppPage>(
      "GET",
      `/mcp/${serverId}/ui?uri=${encodeURIComponent(uri)}${tool ? `&tool=${encodeURIComponent(tool)}` : ""}`,
    ),
  /** Fails with code `mcp_app_confirm` (with a one-time `approval_token`) for a tool that changes things. */
  call: (
    serverId: number,
    b: {
      tool: string;
      arguments: Record<string, unknown>;
      approval_token?: string;
      thread_id?: number;
    },
  ) => request<Record<string, unknown>>("POST", `/mcp/${serverId}/app/call`, b),
  read: (serverId: number, uri: string) =>
    request<unknown>("POST", `/mcp/${serverId}/app/read`, { uri }),
  context: (
    threadId: number,
    b: {
      server_id: number;
      tool: string;
      content?: unknown[];
      structuredContent?: Record<string, unknown>;
    },
  ) => request<{ ok: boolean }>("POST", `/threads/${threadId}/app-context`, b),
};
