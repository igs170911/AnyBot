/** A list that loads the next page when its end scrolls into view; no upper limit. */
import { useCallback, useEffect, useRef, useState } from "react";

export type Infinite<T> = {
  items: T[];
  /** The first or the next page is on its way (a reload of shown items is not told). */
  loading: boolean;
  done: boolean;
  failed: boolean;
  /** Put on an element after the list; reaching it loads the next page. */
  sentinel: (el: HTMLElement | null) => void;
  /** Load the next page now (a list with a button instead of `sentinel`). */
  more: () => void;
  /** Read what is shown again; it stays on screen until the new answer is there. */
  reload: () => void;
};

/** What one `key` has loaded so far. */
type Run<C> = {
  key: string;
  /** False once another key took over: later answers are dropped. */
  live: boolean;
  busy: boolean;
  /** Asked to reload while busy: once more afterwards. */
  again: boolean;
  failed: boolean;
  pages: number;
  next: C | null;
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
  const [done, setDone] = useState(false);
  const [work, setWork] = useState<"load" | "reload" | null>(null);
  const [failed, setFailed] = useState(false);
  const [end, setEnd] = useState<HTMLElement | null>(null);
  const run = useRef<Run<C> | null>(null);
  const fetchRef = useRef(fetchPage);
  fetchRef.current = fetchPage;

  /** The next page, or (`all`) every page shown so far from the start. */
  const load = useCallback(async (r: Run<C>, all: boolean) => {
    if (r.busy) {
      r.again ||= all;
      return;
    }
    r.busy = true;
    let whole = all;
    do {
      r.again = false;
      setWork(whole && r.pages > 0 && !r.failed ? "reload" : "load");
      if (r.failed) setFailed(false);
      try {
        const got: T[] = [];
        let cursor = whole ? null : r.next;
        let pages = 0;
        do {
          const page = await fetchRef.current(cursor);
          if (!r.live) return;
          got.push(...page.items);
          cursor = page.next;
          pages++;
        } while (whole && cursor !== null && pages < r.pages);
        const fresh = whole;
        r.next = cursor;
        r.pages = fresh ? pages : r.pages + pages;
        r.failed = false;
        setItems((old) => (fresh ? got : [...old, ...got]));
        setDone(cursor === null);
      } catch {
        if (!r.live) return;
        r.failed = true;
        setFailed(true);
      }
      whole = true;
    } while (r.again);
    r.busy = false;
    setWork(null);
  }, []);

  useEffect(() => {
    const r: Run<C> = {
      key,
      live: true,
      busy: false,
      again: false,
      failed: false,
      pages: 0,
      next: null,
    };
    run.current = r;
    setItems([]);
    setDone(false);
    setFailed(false);
    void load(r, true);
    return () => {
      r.live = false;
    };
  }, [key, load]);

  // A new observer reports whether the end is in view right now, so a page
  // that did not fill the window asks for the next one by itself.
  const idle = work === null;
  useEffect(() => {
    if (!end || done || failed || !idle || items.length === 0) return;
    const watch = new IntersectionObserver((entries) => {
      if (run.current && entries.some((e) => e.isIntersecting))
        void load(run.current, false);
    });
    watch.observe(end);
    return () => watch.disconnect();
  }, [end, done, failed, idle, items.length, load]);

  const reload = useCallback(() => {
    if (run.current) void load(run.current, true);
  }, [load]);

  const more = useCallback(() => {
    if (run.current && !run.current.busy) void load(run.current, false);
  }, [load]);

  return {
    items,
    loading: work === "load",
    done,
    failed,
    sentinel: setEnd,
    more,
    reload,
  };
}
