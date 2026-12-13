import { useSyncExternalStore } from "react";

export type PageDrawerState = {
  open: boolean;
  botId: number | null;
  pageId: string | null;
};

const SHUT: PageDrawerState = { open: false, botId: null, pageId: null };
let state: PageDrawerState = SHUT;
const listeners = new Set<() => void>();

function set(next: PageDrawerState) {
  state = next;
  for (const l of listeners) l();
}

/** Open the page drawer beside the chat, optionally focusing a specific page id. */
export const openPageDrawer = (botId: number, pageId?: string) =>
  set({
    open: true,
    botId,
    pageId: pageId ?? (state.botId === botId ? state.pageId : null),
  });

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
