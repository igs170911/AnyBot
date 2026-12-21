import { useCallback, useEffect, useRef, useState } from "react";
import { t } from "../../i18n";
import {
  ApiError,
  type AttachmentInfo,
  api,
  type ServerEvent,
} from "../../lib/api";
import { eventsStarted, freshId, onServerEvent } from "../../lib/eventStream";
import { canvasBeside } from "../../lib/flowBeside";
import { gateError } from "../../lib/gateText";
import { type Decision, loopApi } from "../../lib/loopApi";
import { replace } from "../../lib/router";
import {
  addPending,
  applyEvent,
  type ChatState,
  emptyChat,
  fromPage,
  markSent,
  type PendingMessage,
  prepend,
  setPendingFailed,
} from "./chatState";

function message(e: unknown): string {
  return e instanceof Error ? gateError(e.message) : t("chat.err.generic");
}

/**
 * One thread of a Bot: loaded once, then kept current by events. Without a
 * `threadId` the Bot's latest thread is looked up and put in the address.
 */
export function useChat(botId: number, threadId?: number) {
  const [thread, setThread] = useState<{ id: number } | null>(null);
  const [state, setState] = useState<ChatState>(emptyChat);
  const [error, setError] = useState("");
  const current = useRef<number | null>(null);
  const loadingOlder = useRef(false);
  const early = useRef<PendingMessage[]>([]);
  const opened = useRef<{ botId: number; threadId?: number } | null>(null);

  useEffect(() => {
    // Opening the Bot first looks up its latest thread and then puts it in the
    // address; what was sent during that lookup belongs to that thread.
    const was = opened.current;
    const carry = was?.botId === botId && was.threadId === undefined;
    opened.current = { botId, threadId };
    setThread(null);
    if (!carry) early.current = [];
    setState(carry ? (s) => ({ ...emptyChat, pending: s.pending }) : emptyChat);
    setError("");
    current.current = null;
    let alive = true;
    let ready = false;
    const buffer: ServerEvent[] = [];
    const off = onServerEvent((ev) => {
      if (ev.thread_id === null) return;
      if (!ready) buffer.push(ev);
      else if (ev.thread_id === current.current)
        setState((s) => applyEvent(s, ev));
    });
    (async () => {
      // The stream's start point is fixed before the history is read, so the
      // history is never older than the first event the stream delivers.
      await eventsStarted();
      if (threadId === undefined) {
        const latest = await api.thread(botId);
        if (alive) replace(`#/chat/${botId}/${latest.id}`);
        return;
      }
      const t = { id: threadId };
      const page = await api.messages(t.id);
      if (!alive) return;
      current.current = t.id;
      let s = fromPage(page);
      for (const ev of buffer) if (ev.thread_id === t.id) s = applyEvent(s, ev);
      ready = true;
      setThread(t);
      setState(s);
      // This device opens this thread again next time (FR-thr-2).
      api.viewed(t.id).catch(() => {});
    })().catch((e) => {
      if (!alive) return;
      // A thread that is gone (deleted): show the Bot's latest one instead.
      if (e instanceof ApiError && e.status === 404 && threadId !== undefined)
        replace(`#/chat/${botId}`);
      else setError(message(e));
    });
    return () => {
      alive = false;
      off();
    };
  }, [botId, threadId]);

  const guard = useCallback(async (f: () => Promise<unknown>) => {
    setError("");
    try {
      await f();
    } catch (e) {
      setError(message(e));
    }
  }, []);

  const post = async (id: number, m: PendingMessage) => {
    setState((s) => setPendingFailed(s, m.clientId, false));
    try {
      // Stays shown until its event arrives, so there is no gap or flicker.
      await api.sendMessage(
        id,
        m.clientId,
        m.text,
        m.mode,
        (m.files ?? []).map((f) => f.id),
        canvasBeside(),
        Boolean(m.voice),
      );
      setState((s) => markSent(s, m.clientId));
    } catch {
      setState((s) => setPendingFailed(s, m.clientId, true));
    }
  };
  const send = (
    text: string,
    mode: "queue" | "now",
    files: AttachmentInfo[] = [],
    voice = false,
  ) => {
    const m: PendingMessage = {
      clientId: freshId(),
      text,
      mode,
      failed: false,
      files,
      voice,
    };
    setState((s) => addPending(s, m));
    // Sent while the thread is still loading: it goes out as soon as it is ready.
    if (!thread) {
      early.current.push(m);
      return Promise.resolve();
    }
    return post(thread.id, m);
  };
  useEffect(() => {
    if (!thread) return;
    const waiting = early.current.splice(0);
    for (const m of waiting) {
      setState((s) => addPending(s, m));
      void post(thread.id, m);
    }
  });
  const retry = (clientId: string) => {
    const m = state.pending.find((p) => p.clientId === clientId);
    return thread && m ? post(thread.id, m) : Promise.resolve();
  };
  /** Stop the turn; the messages it had not read come back as text. */
  const stop = async (): Promise<string[]> => {
    if (!thread) return [];
    setError("");
    try {
      const r = await api.stopThread(thread.id);
      setState((s) => ({ ...s, queued: false }));
      return r.returned;
    } catch (e) {
      setError(message(e));
      return [];
    }
  };
  const cancel = (seq: number) =>
    thread ? guard(() => api.cancelQueued(thread.id, seq)) : null;
  const promote = (seq: number) =>
    thread ? guard(() => api.promoteQueued(thread.id, seq)) : null;
  const regenerate = (fallback = false) =>
    thread ? guard(() => api.regenerate(thread.id, fallback)) : null;
  const resend = (fallback = false) =>
    thread ? guard(() => api.resend(thread.id, fallback)) : null;
  /** Answer the step-limit card or the stuck card. */
  const decide = (d: Decision) =>
    thread ? guard(() => loopApi.decide(thread.id, d)) : null;
  /** 「繼續」 an interrupted turn. */
  const resume = () => (thread ? guard(() => loopApi.resume(thread.id)) : null);
  const loadOlder = () => {
    const before = state.nextBefore;
    if (!thread || before === null || loadingOlder.current) return;
    loadingOlder.current = true;
    guard(async () => {
      try {
        const page = await api.messages(thread.id, before);
        setState((s) => prepend(s, page));
      } finally {
        loadingOlder.current = false;
      }
    });
  };

  return {
    state,
    error,
    ready: thread !== null,
    threadId: thread?.id ?? null,
    send,
    retry,
    stop,
    cancel,
    promote,
    regenerate,
    resend,
    decide,
    resume,
    loadOlder,
  };
}
