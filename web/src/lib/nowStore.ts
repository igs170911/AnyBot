import { useSyncExternalStore } from "react";
import { type Now, nowApi } from "./api/now";
import { onServerEvent } from "./eventStream";

/** What the 「現在」 page, its badge and the choice of the first page all read: one copy, kept fresh. */
export type NowState = {
  /** Null until it was read once. */
  now: Now | null;
  /** The last try to read it did not work. */
  failed: boolean;
};

const NONE: NowState = { now: null, failed: false };
/** A Bot at work sends many events in a row: ask once after they settle. */
const SETTLE_MS = 250;

let state = NONE;
let asked = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
let off: (() => void) | undefined;
const listeners = new Set<() => void>();

function publish(next: NowState) {
  state = next;
  for (const l of listeners) l();
}

/** Read it again. Answers can arrive out of order: only the newest counts. */
export async function refreshNow(): Promise<void> {
  const mine = ++asked;
  try {
    const now = await nowApi.now();
    if (mine === asked) publish({ now, failed: false });
  } catch {
    if (mine === asked) publish({ now: state.now, failed: true });
  }
}

/** Events after which something may wait, run or have ended. */
function matters(kind: string): boolean {
  return (
    kind === "chat.user" ||
    kind === "turn.started" ||
    kind === "turn.ended" ||
    kind === "bot.deleted" ||
    kind === "bot.restored" ||
    kind === "flow.run" ||
    kind === "flow.step" ||
    kind.startsWith("thread.") ||
    kind.startsWith("gate.") ||
    kind.startsWith("loop.")
  );
}

function subscribe(cb: () => void) {
  listeners.add(cb);
  if (!off) {
    off = onServerEvent((ev) => {
      if (!matters(ev.kind)) return;
      clearTimeout(timer);
      timer = setTimeout(() => void refreshNow(), SETTLE_MS);
    });
    void refreshNow();
  }
  return () => {
    listeners.delete(cb);
    if (listeners.size > 0) return;
    off?.();
    off = undefined;
    clearTimeout(timer);
    // nobody looks any more (logged out): what comes in late is not shown to the next one
    asked++;
    state = NONE;
  };
}

export function useNow(): NowState {
  return useSyncExternalStore(subscribe, () => state);
}

/** How many things wait for a decision: the number on the badge. */
export function waitingCount(now: Now | null): number {
  return now ? now.waiting.length + now.flows.length : 0;
}

/** Whether AnyBot should open on 「現在」: something waits, or did not get done and was not seen. */
export function needsYou(now: Now): boolean {
  return (
    waitingCount(now) > 0 ||
    now.recent.some((t) => t.unseen && t.error !== null)
  );
}
