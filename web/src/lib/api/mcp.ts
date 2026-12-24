import { request } from "../request";

/** A value of `env` or `headers`: text, or a reference to a secret of the vault. */
export type McpValue = string | { secret: number };

/** How a server is doing: `idle` is not connected yet (nothing needed it). */
export type McpStatus = {
  state: "connected" | "idle" | "failed";
  tools: number;
  /** For `failed`: the code of the error (translated in `err.*`) and its parameters. */
  code?: string;
  params?: Record<string, string>;
  error?: string;
};

/** One external MCP server, and the Bots that may use it. */
export type McpServer = {
  id: number;
  name: string;
  transport: "stdio" | "http";
  command: string;
  args: string[];
  env: Record<string, McpValue>;
  url: string;
  headers: Record<string, McpValue>;
  enabled: boolean;
  /** The person signed in to it (its tokens are in the vault). */
  signed_in: boolean;
  created_ms: number;
  bots: number[];
  status: McpStatus;
};

/** What POST and PATCH take (PATCH any part of it, except `bots`). */
export type McpInput = {
  name: string;
  transport: "stdio" | "http";
  command: string;
  args: string[];
  env: Record<string, McpValue>;
  url: string;
  headers: Record<string, McpValue>;
  enabled: boolean;
};

/** One tool a server offers, as the test lists it (without the `mcp__server__` prefix). */
export type McpTool = {
  name: string;
  description: string;
  read_only: boolean;
};

/** What to sign in to: a server there is, or a new one. */
export type SignInFor = { id: number } | { name: string; url: string };

/** `/api/mcp`: the external MCP servers and which Bots get them. */
export const mcpApi = {
  list: () =>
    request<{ servers: McpServer[] }>("GET", "/mcp").then((r) => r.servers),
  add: (b: McpInput & { bots: number[] }) =>
    request<McpServer>("POST", "/mcp", b),
  change: (id: number, b: Partial<McpInput>) =>
    request<McpServer>("PATCH", `/mcp/${id}`, b),
  remove: (id: number) => request<{ ok: boolean }>("DELETE", `/mcp/${id}`),
  test: (id: number) =>
    request<{ ok: boolean; tools: McpTool[] }>("POST", `/mcp/${id}/test`, {}),
  setBots: (id: number, bots: number[]) =>
    request<unknown>("PUT", `/mcp/${id}/bots`, bots),
  /** The service's page to open, and the key to ask after this sign-in with. */
  signIn: (what: SignInFor) =>
    request<{ page: string; key: string }>("POST", "/mcp/sign-in", what),
  /** The server that is signed in; `null` while the person is at the service. */
  signInState: (key: string) =>
    request<{ server: number | null }>(
      "GET",
      `/mcp/sign-in/${encodeURIComponent(key)}`,
    ),
  /** The address the browser could not open on the way back. */
  signInBack: (url: string) =>
    request<McpServer>("POST", "/mcp/sign-in/back", { url }),
};
