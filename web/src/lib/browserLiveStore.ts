import { useSyncExternalStore } from "react";

let open = false;
const listeners = new Set<() => void>();

function set(next: boolean) {
  if (open === next) return;
  open = next;
  for (const l of listeners) l();
}

/** Whether the drawer 「Bot 的瀏覽器」 is showing (the chat header's ⋯ menu or a step's link opens it). */
export const openBrowserLive = () => set(true);
export const closeBrowserLive = () => set(false);

export function useBrowserLiveOpen(): boolean {
  return useSyncExternalStore(
    (cb) => {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    () => open,
  );
}
