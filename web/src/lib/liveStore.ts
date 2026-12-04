import { useSyncExternalStore } from "react";

/** What the drawer on the right of the chat shows: the Bot's browser tab, or the screen of a machine. */
export type LiveKind = "browser" | "screen";
export type LiveWhere = {
  open: boolean;
  /** The one shown last: the drawer opens on it again. */
  kind: LiveKind;
  /** The machine of the screen shown last; `null` means the machine this conversation works on. */
  machine: number | null;
};

let state: LiveWhere = { open: false, kind: "browser", machine: null };
const listeners = new Set<() => void>();

function set(next: LiveWhere) {
  state = next;
  for (const l of listeners) l();
}

/** The Bot's browser, from a browser step or a question about a page. */
export const openBrowserLive = () =>
  set({ open: true, kind: "browser", machine: state.machine });
/** The screen of machine `machine`, from the status line, a step or a question. */
export const openScreenLive = (machine: number) =>
  set({ open: true, kind: "screen", machine });
/** Open on whatever was shown last (the chat header's ⋯ menu). */
export const openLive = () => set({ ...state, open: true });
/** Switch between the screen and the browser inside the open drawer. */
export const chooseLive = (kind: LiveKind) => set({ ...state, kind });
export const closeLive = () => {
  if (state.open) set({ ...state, open: false });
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
