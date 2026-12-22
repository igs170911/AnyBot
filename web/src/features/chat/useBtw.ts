import { useCallback, useEffect, useRef, useState } from "react";
import { t } from "../../i18n";
import { ApiError } from "../../lib/api";
import { askBtw } from "../../lib/api/btw";

/** One side question: its answer grows while it streams. */
export type Aside = {
  id: number;
  question: string;
  answer: string;
  state: "running" | "done" | "failed";
  /** Why it failed: `kind` is the service's, null when AnyBot itself refused or could not be reached. */
  error: { kind: string | null; message: string } | null;
};

export type Btw = {
  items: Aside[];
  /** `false` when the thread is not open yet: nothing was asked. */
  ask: (question: string) => boolean;
  retry: (id: number) => void;
  close: () => void;
};

const failed = (kind: string | null, message: string): Partial<Aside> => ({
  state: "failed",
  error: { kind, message },
});

/**
 * The side questions of a thread (`/btw`). They live on this page only: closing the panel, changing the thread
 * or reloading forgets them and stops the model.
 */
export function useBtw(threadId: number | null): Btw {
  const [items, setItems] = useState<Aside[]>([]);
  const calls = useRef(new Map<number, AbortController>());
  const next = useRef(1);

  const close = useCallback(() => {
    for (const c of calls.current.values()) c.abort();
    calls.current.clear();
    setItems([]);
  }, []);
  useEffect(() => {
    void threadId;
    return close;
  }, [threadId, close]);

  const patch = (id: number, change: (a: Aside) => Partial<Aside>) =>
    setItems((all) =>
      all.map((a) => (a.id === id ? { ...a, ...change(a) } : a)),
    );

  const run = async (thread: number, id: number, question: string) => {
    const call = new AbortController();
    calls.current.set(id, call);
    const earlier = items
      .filter((a) => a.id < id && a.state === "done")
      .map((a) => ({ question: a.question, answer: a.answer }));
    let ended = false;
    try {
      await askBtw(
        thread,
        { question, earlier },
        (e) => {
          if (call.signal.aborted) return;
          if (e.type === "text_delta")
            patch(id, (a) => ({ answer: a.answer + e.text }));
          else if (e.type === "done" || e.type === "error") {
            ended = true;
            patch(id, () =>
              e.type === "done" ? { state: "done" } : failed(e.kind, e.message),
            );
          }
        },
        call.signal,
      );
      if (!ended) patch(id, () => failed(null, t("chat.btw.cut")));
    } catch (e) {
      if (call.signal.aborted) return;
      const why = e instanceof ApiError ? e.message : t("chat.btw.unreachable");
      patch(id, () => failed(null, why));
    } finally {
      if (calls.current.get(id) === call) calls.current.delete(id);
    }
  };

  const ask = (question: string) => {
    if (threadId === null) return false;
    const id = next.current++;
    const asked: Aside = {
      id,
      question,
      answer: "",
      state: "running",
      error: null,
    };
    setItems((all) => [...all, asked]);
    void run(threadId, id, question);
    return true;
  };

  const retry = (id: number) => {
    const a = items.find((x) => x.id === id);
    if (!a || threadId === null) return;
    patch(id, () => ({ answer: "", state: "running", error: null }));
    void run(threadId, id, a.question);
  };

  return { items, ask, retry, close };
}
