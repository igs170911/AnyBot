import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { t } from "../../i18n";
import {
  ApiError,
  type AttachmentInfo,
  api,
  type ServerEvent,
} from "../../lib/api";
import { eventsStarted, freshId, onServerEvent } from "../../lib/eventStream";
import { gateError } from "../../lib/gateText";
import { type Decision, loopApi } from "../../lib/loopApi";
import { replace } from "../../lib/router";
import {
  applyEvent,
  type ChatState,
  emptyChat,
  fromPage,
  prepend,
} from "./chatState";
import {
  discard,
  enter,
  failWaiting,
  keep,
  leave,
  post,
  postWaiting,
  useOutbox,
  waitAgain,
} from "./outbox";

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
  const [loadError, setLoadError] = useState("");
  const [olderError, setOlderError] = useState("");
  const pending = useOutbox(botId, threadId);
  const current = useRef<number | null>(null);
  const loadingOlder = useRef<{ id: number } | null>(null);
  const again = useRef(() => {});
  const opened = useRef<{ botId: number; threadId?: number } | null>(null);

  useEffect(() => {
    // Opening the Bot first looks up its latest thread and then puts it in the
    // address; what was sent during that lookup belongs to that thread.
    const was = opened.current;
    enter(botId, threadId, was?.botId === botId && was.threadId === undefined);
    opened.current = { botId, threadId };
    setThread(null);
    setState(emptyChat);
    setError("");
    setOlderError("");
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
    const read = async () => {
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
      postWaiting(botId, t.id);
      // This device opens this thread again next time (FR-thr-2).
      api.viewed(t.id).catch(() => {});
    };
    let reading = false;
    const start = () => {
      // Read, but not drawn again yet: what was sent in that moment is still waiting.
      if (ready && threadId !== undefined) postWaiting(botId, threadId);
      if (reading || ready) return;
      reading = true;
      setLoadError("");
      read()
        .catch((e) => {
          if (!alive) return;
          // A thread that is gone (deleted): show the Bot's latest one instead.
          if (
            e instanceof ApiError &&
            e.status === 404 &&
            threadId !== undefined
          )
            replace(`#/chat/${botId}`);
          else {
            setLoadError(message(e));
            failWaiting(botId, threadId);
          }
        })
        .finally(() => {
          reading = false;
        });
    };
    again.current = start;
    start();
    return () => {
      alive = false;
      off();
      if (!ready && threadId !== undefined) leave(threadId);
    };
  }, [botId, threadId]);

  /** Read the conversation again after it could not be read. */
  const reload = useCallback(() => again.current(), []);

  /** Run it, and show why when it fails. `false` when it did. */
  const guard = useCallback(async (f: () => Promise<unknown>) => {
    setError("");
    try {
      await f();
      return true;
    } catch (e) {
      setError(message(e));
      return false;
    }
  }, []);

  const send = (
    text: string,
    mode: "queue" | "now",
    files: AttachmentInfo[] = [],
    voice = false,
  ) => {
    const clientId = freshId();
    keep(botId, threadId, {
      clientId,
      text,
      mode,
      failed: false,
      files,
      voice,
    });
    if (thread) return post(thread.id, clientId);
    // Sent while the thread is still loading: it goes out as soon as it is ready.
    reload();
    return Promise.resolve();
  };
  const retry = (clientId: string) => {
    if (thread) return post(thread.id, clientId);
    waitAgain(clientId);
    reload();
    return Promise.resolve();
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
    thread ? guard(() => loopApi.decide(thread.id, d)) : Promise.resolve(false);
  /** 「繼續」 an interrupted turn. */
  const resume = () => (thread ? guard(() => loopApi.resume(thread.id)) : null);
  const { nextBefore } = state;
  /** Read the page before the oldest message shown; it says so when that fails. */
  const loadOlder = useCallback(() => {
    if (!thread || nextBefore === null || loadingOlder.current === thread)
      return;
    loadingOlder.current = thread;
    setOlderError("");
    const here = () => current.current === thread.id;
    api
      .messages(thread.id, nextBefore)
      .then((page) => {
        if (here()) setState((s) => prepend(s, page));
      })
      .catch((e) => {
        if (here()) setOlderError(message(e));
      })
      .finally(() => {
        if (loadingOlder.current === thread) loadingOlder.current = null;
      });
  }, [thread, nextBefore]);

  const shown = useMemo(() => ({ ...state, pending }), [state, pending]);

  return {
    state: shown,
    error,
    loadError,
    olderError,
    reload,
    ready: thread !== null,
    threadId: thread?.id ?? null,
    send,
    retry,
    discard,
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
