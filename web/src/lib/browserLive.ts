/** What the live stream of a Bot's tab says. */
export type LiveState = { live: boolean; url?: string; title?: string };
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
