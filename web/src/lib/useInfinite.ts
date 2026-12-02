/** A list that loads the next page when its end scrolls into view; no upper limit. */
import { useCallback, useEffect, useRef, useState } from "react";

export type Infinite<T> = {
  items: T[];
  loading: boolean;
  done: boolean;
  failed: boolean;
  /** Put on an element after the list; reaching it loads the next page. */
  sentinel: (el: HTMLElement | null) => void;
  reload: () => void;
};

/**
 * `fetchPage(cursor)` answers one page and the cursor of the next (null at
 * the end). The list starts over whenever `key` changes.
 */
export function useInfinite<T, C>(
  key: string,
  fetchPage: (cursor: C | null) => Promise<{ items: T[]; next: C | null }>,
): Infinite<T> {
  const [items, setItems] = useState<T[]>([]);
  const [cursor, setCursor] = useState<C | null>(null);
  const [done, setDone] = useState(false);
  const [loading, setLoading] = useState(false);
  const [failed, setFailed] = useState(false);
  const [tick, setTick] = useState(0);
  const [end, setEnd] = useState<HTMLElement | null>(null);
  // answers that belong to an older key are dropped
  const epoch = useRef("");
  const busy = useRef(false);
  const fetchRef = useRef(fetchPage);
  fetchRef.current = fetchPage;

  const load = useCallback(async (from: C | null, mine: string) => {
    if (busy.current) return;
    busy.current = true;
    setLoading(true);
    try {
      const page = await fetchRef.current(from);
      if (mine !== epoch.current) return;
      setItems((old) => (from === null ? page.items : [...old, ...page.items]));
      setCursor(page.next);
      setDone(page.next === null);
      setFailed(false);
    } catch {
      if (mine === epoch.current) setFailed(true);
    } finally {
      busy.current = false;
      if (mine === epoch.current) setLoading(false);
    }
  }, []);

  const signature = `${key}#${tick}`;
  useEffect(() => {
    epoch.current = signature;
    busy.current = false;
    setItems([]);
    setCursor(null);
    setDone(false);
    setFailed(false);
    void load(null, signature);
  }, [signature, load]);

  // A new observer reports whether the end is in view right now, so a page
  // that did not fill the window asks for the next one by itself.
  useEffect(() => {
    if (!end || done || failed || loading || items.length === 0) return;
    const watch = new IntersectionObserver((entries) => {
      if (entries.some((e) => e.isIntersecting)) {
        void load(cursor, epoch.current);
      }
    });
    watch.observe(end);
    return () => watch.disconnect();
  }, [end, done, failed, loading, items.length, cursor, load]);

  return {
    items,
    loading,
    done,
    failed,
    sentinel: setEnd,
    reload: () => setTick((n) => n + 1),
  };
}
