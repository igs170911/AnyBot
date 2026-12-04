import { useSyncExternalStore } from "react";

/** Whether the drawer at the right of the chat is open; what it shows is the server's answer (`/live`). */
let open = false;
const listeners = new Set<() => void>();

function set(next: boolean) {
  open = next;
  for (const l of listeners) l();
}

export const openLive = () => set(true);
export const closeLive = () => {
  if (open) set(false);
};

export function useLive(): boolean {
  return useSyncExternalStore(
    (cb) => {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    () => open,
  );
}
