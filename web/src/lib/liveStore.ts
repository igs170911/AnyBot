import { useSyncExternalStore } from "react";

/** A picture the person pinned: the conversation it is of and which picture of it (`browser`, `screen:<machine>`). */
export type LivePin = { thread: number; source: string };

/**
 * Whether the drawer at the right of the chat is open, which picture the person picked in the title
 * bar, and the picture they pinned. With none picked, the drawer follows the Bot: it shows the picture
 * of the tool the Bot used last (`/live`), and moves along when the Bot uses the other one. A pick holds
 * until the turn ends; a pin holds until it is let go (it stays when the conversation changes, and after a reload).
 */
export type LiveWhere = {
  open: boolean;
  pick: string | null;
  pin: LivePin | null;
};

const KEY = "anybot.live.pin";

function stored(): LivePin | null {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "null") as LivePin | null;
    const ok =
      v && typeof v.thread === "number" && typeof v.source === "string";
    return ok ? { thread: v.thread, source: v.source } : null;
  } catch {
    return null;
  }
}

function remember(pin: LivePin | null) {
  try {
    if (pin) localStorage.setItem(KEY, JSON.stringify(pin));
    else localStorage.removeItem(KEY);
  } catch {
    return;
  }
}

const SHUT: LiveWhere = { open: false, pick: null, pin: null };
const first = stored();
let state: LiveWhere = first ? { open: true, pick: null, pin: first } : SHUT;
const listeners = new Set<() => void>();

function set(next: LiveWhere) {
  state = next;
  for (const l of listeners) l();
}

/** Open the drawer; it follows the Bot (or shows what was pinned). */
export const openLive = () => set({ ...state, open: true, pick: null });
/** The person picked a picture (a source id) in the title bar; a pinned drawer takes the pin to it. */
export const chooseLive = (source: string) => {
  if (!state.pin) return set({ ...state, open: true, pick: source });
  const pin = { ...state.pin, source };
  remember(pin);
  set({ ...state, pin });
};
/** The Bot hands the person a step on one picture (#670): the drawer opens on it; a pin is left as it is. */
export const showLive = (source: string) =>
  set(
    state.pin
      ? { ...state, open: true }
      : { ...state, open: true, pick: source },
  );
/** The turn ended: the drawer follows the Bot again (not when a picture is pinned). */
export const followBot = () => {
  if (state.pick) set({ ...state, pick: null });
};
/** Pin a picture: the drawer stays on it, whatever the Bot does and whichever conversation is open. */
export const pinLive = (pin: LivePin) => {
  remember(pin);
  set({ open: true, pick: null, pin });
};
/** Let the pin go; the drawer follows the Bot again. */
export const unpinLive = () => {
  remember(null);
  set({ ...state, pick: null, pin: null });
};
export const closeLive = () => {
  if (!state.open) return;
  remember(null);
  set(SHUT);
};

export function useLive(): LiveWhere {
  return useSyncExternalStore(
    (cb) => {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    () => state,
  );
}
