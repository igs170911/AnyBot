import { useCallback, useEffect, useRef, useState } from "react";
import { api, type ChatThread, type ServerEvent } from "../../lib/api";
import { eventsStarted, freshId, onServerEvent } from "../../lib/eventStream";
import {
  addPending,
  applyEvent,
  type ChatState,
  emptyChat,
  fromPage,
  type PendingMessage,
  prepend,
  setPendingFailed,
} from "./chatState";

function message(e: unknown): string {
  return e instanceof Error ? e.message : "發生錯誤";
}

/** The conversation of one Bot: loaded once, then kept current by events. */
export function useChat(botId: number) {
  const [thread, setThread] = useState<ChatThread | null>(null);
  const [state, setState] = useState<ChatState>(emptyChat);
  const [error, setError] = useState("");
  const threadId = useRef<number | null>(null);

  useEffect(() => {
    setThread(null);
    setState(emptyChat);
    setError("");
    threadId.current = null;
    let alive = true;
    let ready = false;
    const buffer: ServerEvent[] = [];
    const off = onServerEvent((ev) => {
      if (ev.thread_id === null) return;
      if (!ready) buffer.push(ev);
      else if (ev.thread_id === threadId.current)
        setState((s) => applyEvent(s, ev));
    });
    (async () => {
      // The stream's start point is fixed before the history is read, so the
      // history is never older than the first event the stream delivers.
      await eventsStarted();
      const t = await api.thread(botId);
      const page = await api.messages(t.id);
      if (!alive) return;
      threadId.current = t.id;
      let s = fromPage(page);
      for (const ev of buffer) if (ev.thread_id === t.id) s = applyEvent(s, ev);
      ready = true;
      setThread(t);
      setState(s);
    })().catch((e) => alive && setError(message(e)));
    return () => {
      alive = false;
      off();
    };
  }, [botId]);

  const guard = useCallback(async (f: () => Promise<unknown>) => {
    setError("");
    try {
      await f();
    } catch (e) {
      setError(message(e));
    }
  }, []);

  const post = async (threadId: number, m: PendingMessage) => {
    setState((s) => setPendingFailed(s, m.clientId, false));
    try {
      // Stays shown until its event arrives, so there is no gap or flicker.
      await api.sendMessage(threadId, m.clientId, m.text, m.mode);
    } catch {
      setState((s) => setPendingFailed(s, m.clientId, true));
    }
  };
  const send = (text: string, mode: "queue" | "now") => {
    if (!thread) return Promise.resolve();
    const m = { clientId: freshId(), text, mode, failed: false };
    setState((s) => addPending(s, m));
    return post(thread.id, m);
  };
  const retry = (clientId: string) => {
    const m = state.pending.find((p) => p.clientId === clientId);
    return thread && m ? post(thread.id, m) : Promise.resolve();
  };
  const stop = () => (thread ? guard(() => api.stopThread(thread.id)) : null);
  const cancel = (seq: number) =>
    thread ? guard(() => api.cancelQueued(thread.id, seq)) : null;
  const promote = (seq: number) =>
    thread ? guard(() => api.promoteQueued(thread.id, seq)) : null;
  const loadOlder = () => {
    const before = state.nextBefore;
    if (!thread || before === null) return;
    guard(async () => {
      const page = await api.messages(thread.id, before);
      setState((s) => prepend(s, page));
    });
  };

  return {
    state,
    error,
    ready: thread !== null,
    send,
    retry,
    stop,
    cancel,
    promote,
    loadOlder,
  };
}
