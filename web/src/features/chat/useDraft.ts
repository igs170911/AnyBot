import { useCallback, useLayoutEffect, useRef, useState } from "react";
import { api } from "../../lib/api";

/** Seconds of quiet (in ms) before the draft is saved to the server. */
export const DRAFT_SAVE_MS = 1500;

type Live = { id: number | null; text: string; dirty: boolean };

/**
 * The unsent text of one thread: loaded when the thread opens, saved to the
 * server after typing pauses (and when leaving), cleared when sent.
 */
export function useDraft(threadId: number | null) {
  const [text, show] = useState("");
  const live = useRef<Live>({ id: null, text: "", dirty: false });
  const timer = useRef<number | undefined>(undefined);

  const flush = useCallback(() => {
    window.clearTimeout(timer.current);
    const l = live.current;
    if (!l.dirty || l.id === null) return;
    l.dirty = false;
    api.saveDraft(l.id, l.text).catch(() => {});
  }, []);

  // together with the box, not a moment later: that would wipe what was typed at once
  useLayoutEffect(() => {
    // Text typed while the thread was still loading goes with that thread.
    const carried = threadId !== null && live.current.id === null;
    const typed = carried ? live.current.text : "";
    live.current = { id: threadId, text: typed, dirty: typed !== "" };
    if (typed === "") show("");
    else timer.current = window.setTimeout(flush, DRAFT_SAVE_MS);
    if (threadId === null) return;
    let alive = true;
    api
      .draft(threadId)
      .then((t) => {
        // What was typed while this was loading wins over the saved text.
        if (!alive || live.current.dirty || t === "") return;
        live.current.text = t;
        show(t);
      })
      .catch(() => {});
    return () => {
      alive = false;
      flush();
    };
  }, [threadId, flush]);

  const set = useCallback(
    (next: string | ((prev: string) => string)) => {
      const l = live.current;
      const v = typeof next === "function" ? next(l.text) : next;
      l.text = v;
      l.dirty = true;
      show(v);
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(flush, DRAFT_SAVE_MS);
    },
    [flush],
  );

  /** The text was sent: empty the box and the saved draft at once. */
  const clear = useCallback(() => {
    window.clearTimeout(timer.current);
    const l = live.current;
    l.text = "";
    l.dirty = false;
    show("");
    if (l.id !== null) api.saveDraft(l.id, "").catch(() => {});
  }, []);

  return { text, set, clear };
}
