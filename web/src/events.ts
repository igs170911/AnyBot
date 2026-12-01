import { useSyncExternalStore } from "react";
import type { ServerEvent } from "./api";

/** One shared server-sent-events connection for the whole page. */
export type Link = "connecting" | "online" | "reconnecting";
export type EventsState = { link: Link; latest: ServerEvent[] };

/** The server names each SSE message after the event kind, so each kind
 * needs its own listener. */
const KINDS = [
  "test",
  "setting.changed",
  "auth.setup",
  "auth.login",
  "auth.logout",
  "device.revoked",
];
const KEEP = 10;
const RETRY_MS = 2000;

let state: EventsState = { link: "connecting", latest: [] };
let source: EventSource | null = null;
let retry: number | undefined;
let lastSeq = 0;
const listeners = new Set<() => void>();

function set(next: Partial<EventsState>) {
  state = { ...state, ...next };
  for (const l of listeners) l();
}

function onMessage(m: MessageEvent) {
  const ev = JSON.parse(String(m.data)) as ServerEvent;
  lastSeq = Math.max(lastSeq, ev.seq);
  if (state.latest.some((e) => e.seq === ev.seq)) return;
  set({ latest: [ev, ...state.latest].slice(0, KEEP) });
}

function open() {
  const es = new EventSource(
    lastSeq > 0 ? `/api/events?since=${lastSeq}` : "/api/events",
  );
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
  for (const k of KINDS) es.addEventListener(k, onMessage);
}

export function startEvents() {
  if (source) return;
  open();
}

export function stopEvents() {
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
