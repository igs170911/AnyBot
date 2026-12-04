import { useSyncExternalStore } from "react";
import type { LiveKind } from "./threadLive";

/**
 * Whether the drawer at the right of the chat is open, and which picture the person (or a question
 * card) asked for; with none asked for, it shows the one the server says the Bot used last (`/live`).
 */
export type LiveWhere = { open: boolean; want: LiveKind | null };

const SHUT: LiveWhere = { open: false, want: null };
let state = SHUT;
const listeners = new Set<() => void>();

function set(next: LiveWhere) {
  state = next;
  for (const l of listeners) l();
}

/** Open the drawer, on `kind` when it is given. */
export const openLive = (kind?: LiveKind) =>
  set({ open: true, want: kind ?? null });
/** Switch the open drawer to the other picture. */
export const chooseLive = (kind: LiveKind) => set({ open: true, want: kind });
export const closeLive = () => {
  if (state.open) set(SHUT);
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
