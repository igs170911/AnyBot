/** The two events a live view sends: what it is about (`state`) and one picture (`frame`). */
export function openLiveStream<S, F>(
  url: string,
  on: { state: (s: S) => void; frame: (f: F) => void },
): () => void {
  const es = new EventSource(url);
  const parse = <T>(e: Event): T | null => {
    try {
      return JSON.parse((e as MessageEvent<string>).data) as T;
    } catch {
      return null;
    }
  };
  es.addEventListener("state", (e) => {
    const s = parse<S>(e);
    if (s) on.state(s);
  });
  es.addEventListener("frame", (e) => {
    const f = parse<F>(e);
    if (f) on.frame(f);
  });
  return () => es.close();
}
