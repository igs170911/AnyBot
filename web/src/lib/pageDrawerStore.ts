import { useSyncExternalStore } from "react";

export type PageDrawerState = {
  open: boolean;
  pageId: string | null;
};

const SHUT: PageDrawerState = { open: false, pageId: null };
let state: PageDrawerState = SHUT;
const listeners = new Set<() => void>();

function set(next: PageDrawerState) {
  state = next;
  for (const l of listeners) l();
}

/** Open the page drawer beside the chat, optionally focusing a specific page id. */
export const openPageDrawer = (pageId?: string) =>
  set({ open: true, pageId: pageId ?? state.pageId });

/** Select a page inside the already-open drawer. */
export const selectDrawerPage = (pageId: string) => set({ open: true, pageId });

/** Close the page drawer. */
export const closePageDrawer = () => {
  if (!state.open) return;
  set({ ...state, open: false });
};

export function usePageDrawer(): PageDrawerState {
  return useSyncExternalStore(
    (cb) => {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    () => state,
  );
}
