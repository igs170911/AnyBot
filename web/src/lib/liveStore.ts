import { useSyncExternalStore } from "react";
import type { LiveKind } from "./threadLive";

/**
 * Whether the drawer at the right of the chat is open, and which picture the person picked in the
 * title bar. With none picked, the drawer follows the Bot: it shows the picture of the tool the Bot
 * used last (`/live`), and moves along when the Bot uses the other one. A pick holds until the turn ends.
 */
export type LiveWhere = { open: boolean; pick: LiveKind | null };

const SHUT: LiveWhere = { open: false, pick: null };
let state = SHUT;
const listeners = new Set<() => void>();

function set(next: LiveWhere) {
  state = next;
  for (const l of listeners) l();
}

/** Open the drawer; it follows the Bot. */
export const openLive = () => set({ open: true, pick: null });
/** The person picked a picture in the title bar. */
export const chooseLive = (kind: LiveKind) => set({ open: true, pick: kind });
/** The turn ended: the drawer follows the Bot again. */
export const followBot = () => {
  if (state.pick) set({ ...state, pick: null });
};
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
