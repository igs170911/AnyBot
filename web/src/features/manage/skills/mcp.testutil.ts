import type { Bot, McpServer } from "../../../lib/api";

export const server = (
  id: number,
  name: string,
  over: Partial<McpServer> = {},
): McpServer => ({
  id,
  name,
  transport: "stdio",
  command: "/bin/fake",
  args: ["--quiet"],
  env: {},
  url: "",
  headers: {},
  enabled: true,
  signed_in: false,
  created_ms: 1,
  bots: [],
  status: { state: "idle", tools: 0 },
  ...over,
});

export const bot = (id: number, name: string): Bot => ({
  id,
  name,
  description: "",
  instructions: "",
  face: {} as Bot["face"],
  pinned: false,
  sort: id,
  group_id: null,
  deleted: false,
  kind: "bot",
  members: [],
});

/** What the page needs of the browser to draw menus. */
export function stubBrowser(vi: typeof import("vitest").vi) {
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  }));
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
}
