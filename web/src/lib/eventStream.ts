import { useSyncExternalStore } from "react";
import { api, type ServerEvent } from "./api";

/** One shared server-sent-events connection for the whole page. */
export type Link = "connecting" | "online" | "reconnecting";
export type EventsState = { link: Link; latest: ServerEvent[] };

const KEEP = 10;
const RETRY_MS = 2000;

let state: EventsState = { link: "connecting", latest: [] };
let source: EventSource | null = null;
let retry: number | undefined;
let lastSeq = 0;
const listeners = new Set<() => void>();

let markStarted: () => void = () => {};
let started = newStarted();

function newStarted(): Promise<void> {
  return new Promise((resolve) => {
    markStarted = resolve;
  });
}

/**
 * Resolves once the stream's start point (the server's newest seq) is fixed.
 * A view that loads history must wait for this first: what it loads is then at
 * least as new as the start point, so no event falls between the two.
 */
export function eventsStarted(): Promise<void> {
  return started;
}

function set(next: Partial<EventsState>) {
  state = { ...state, ...next };
  for (const l of listeners) l();
}

const taps = new Set<(e: ServerEvent) => void>();

/** Call `fn` with every event that arrives from now on; returns the way to stop. */
export function onServerEvent(fn: (e: ServerEvent) => void): () => void {
  taps.add(fn);
  return () => taps.delete(fn);
}

function onMessage(m: MessageEvent) {
  let ev: ServerEvent;
  try {
    ev = JSON.parse(String(m.data)) as ServerEvent;
  } catch {
    return;
  }
  if (!ev || typeof ev.seq !== "number") return;
  lastSeq = Math.max(lastSeq, ev.seq);
  for (const t of taps) t(ev);
  if (state.latest.some((e) => e.seq === ev.seq)) return;
  set({ latest: [ev, ...state.latest].slice(0, KEEP) });
}

function open() {
  const es = new EventSource(`/api/events?since=${lastSeq}`);
  source = es;
  es.onopen = () => set({ link: "online" });
  es.onerror = () => {
    set({ link: "reconnecting" });
    // The browser retries by itself (resuming with Last-Event-ID) unless it
    // gave up, e.g. after an error status; then start over from the last seq.
    if (es.readyState === EventSource.CLOSED) {
      es.close();
      retry = window.setTimeout(open, RETRY_MS);
    }
  };
  es.onmessage = onMessage;
}

async function begin(gen: object) {
  for (;;) {
    try {
      const { seq } = await api.eventsTail();
      if (gen !== current) return;
      lastSeq = seq;
      open();
      markStarted();
      return;
    } catch {
      if (gen !== current) return;
      set({ link: "reconnecting" });
      await new Promise((r) => {
        retry = window.setTimeout(r, RETRY_MS);
      });
      if (gen !== current) return;
    }
  }
}

let current: object | null = null;

/** Start from the newest event: history comes from each view's own API. */
export function startEvents() {
  if (current) return;
  current = {};
  void begin(current);
}

export function stopEvents() {
  current = null;
  started = newStarted();
  window.clearTimeout(retry);
  source?.close();
  source = null;
  lastSeq = 0;
  state = { link: "connecting", latest: [] };
}

function subscribe(cb: () => void) {
  listeners.add(cb);
  return () => listeners.delete(cb);
}

export function useEvents(): EventsState {
  return useSyncExternalStore(subscribe, () => state);
}

/** A random id for this click; `randomUUID` needs https, so avoid it. */
export function freshId(): string {
  const bytes = new Uint8Array(12);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}
