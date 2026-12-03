import { request } from "./request";

export type LiveState = {
  live: boolean;
  url?: string;
  title?: string;
  /** The person is driving the tab. */
  taken?: boolean;
};
export type LiveFrame = { data: string; w: number; h: number };

/**
 * Open the live view of a thread's browser tab. Frames arrive only while this is open; closing it
 * stops them on the server. Returns the function that closes it.
 */
export function watchBrowser(
  threadId: number,
  on: { state: (s: LiveState) => void; frame: (f: LiveFrame) => void },
): () => void {
  const es = new EventSource(`/api/threads/${threadId}/browser/live`);
  const parse = <T>(e: Event): T | null => {
    try {
      return JSON.parse((e as MessageEvent<string>).data) as T;
    } catch {
      return null;
    }
  };
  es.addEventListener("state", (e) => {
    const s = parse<LiveState>(e);
    if (s) on.state(s);
  });
  es.addEventListener("frame", (e) => {
    const f = parse<LiveFrame>(e);
    if (f) on.frame(f);
  });
  return () => es.close();
}

/** What the person does in the live view, in page coordinates. */
export type LiveInput =
  | { type: "click" | "move"; x: number; y: number }
  | { type: "wheel"; x: number; y: number; dx: number; dy: number }
  | { type: "key"; key: string }
  | { type: "text"; text: string };

/** `/api/threads/{id}/browser`: take the tab over, hand it back, send the person's input. */
export const browserLiveApi = {
  status: (thread: number) =>
    request<{ live: boolean; taken: boolean }>(
      "GET",
      `/threads/${thread}/browser`,
    ),
  take: (thread: number, taken: boolean) =>
    request<{ taken: boolean }>("PUT", `/threads/${thread}/browser/taken`, {
      taken,
    }),
  send: (thread: number, input: LiveInput) =>
    request<{ ok: boolean }>("POST", `/threads/${thread}/browser/input`, input),
};
