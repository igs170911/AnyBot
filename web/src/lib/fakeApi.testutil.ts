import { vi } from "vitest";

/**
 * Test helper: a fake `/api` behind `fetch`. Routes are "METHOD /path" with
 * `:name` segments (query strings are ignored for matching); a handler gets
 * the parsed JSON body, the path params and the full URL, and returns the JSON
 * reply, or a `Response` for a status other than 200. Unknown routes reply
 * 404 so a test notices a call it did not expect. Every call is recorded.
 */
export type Handler = (
  body: unknown,
  params: Record<string, string>,
  url: URL,
) => unknown;

export interface FakeCall {
  method: string;
  path: string;
  url: URL;
  body: unknown;
}

export interface FakeApi {
  calls: FakeCall[];
  /** Add or replace a route while the test runs. */
  on(route: string, handler: Handler | unknown): void;
  /** Calls to one route, e.g. `api.called("PUT /bots/:id")`. */
  called(route: string): FakeCall[];
}

const json = (status: number, data: unknown) =>
  new Response(JSON.stringify(data), {
    status,
    headers: { "Content-Type": "application/json" },
  });

/** A non-200 reply for a handler to return. */
export const reply = (status: number, data: unknown = {}) => json(status, data);

function match(pattern: string, path: string): Record<string, string> | null {
  const want = pattern.split("/");
  const got = path.split("/");
  if (want.length !== got.length) return null;
  const params: Record<string, string> = {};
  for (let i = 0; i < want.length; i++) {
    if (want[i].startsWith(":"))
      params[want[i].slice(1)] = decodeURIComponent(got[i]);
    else if (want[i] !== got[i]) return null;
  }
  return params;
}

export function fakeApi(
  routes: Record<string, Handler | unknown> = {},
): FakeApi {
  const table = new Map<string, Handler | unknown>(Object.entries(routes));
  const calls: FakeCall[] = [];
  const find = (method: string, path: string) => {
    for (const [route, handler] of table) {
      const [m, p] = route.split(" ");
      if (m !== method) continue;
      const params = match(p, path);
      if (params) return { route, handler, params };
    }
    return null;
  };
  const fetcher = vi.fn(
    async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = new URL(
        String(input instanceof Request ? input.url : input),
        "http://test",
      );
      const method = (init?.method ?? "GET").toUpperCase();
      const path = url.pathname.replace(/^\/api/, "");
      let body: unknown = init?.body;
      if (typeof body === "string") {
        try {
          body = JSON.parse(body);
        } catch {
          // not JSON: keep the text
        }
      }
      calls.push({ method, path, url, body });
      const hit = find(method, path);
      if (!hit)
        return json(404, { error: `no fake route for ${method} ${path}` });
      const out =
        typeof hit.handler === "function"
          ? await (hit.handler as Handler)(body, hit.params, url)
          : hit.handler;
      return out instanceof Response ? out : json(200, out ?? null);
    },
  );
  vi.stubGlobal("fetch", fetcher);
  return {
    calls,
    on: (route, handler) => table.set(route, handler),
    called: (route) => {
      const [m, p] = route.split(" ");
      return calls.filter((c) => c.method === m && match(p, c.path));
    },
  };
}
