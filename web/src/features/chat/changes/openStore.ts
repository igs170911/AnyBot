import { useSyncExternalStore } from "react";

let open = false;
const listeners = new Set<() => void>();

function set(next: boolean) {
  if (open === next) return;
  open = next;
  for (const l of listeners) l();
}

/** Whether 「改動」 of this conversation is showing (the button in the chat header opens it). */
export const openChanges = () => set(true);
export const closeChanges = () => set(false);

export function useChangesOpen(): boolean {
  return useSyncExternalStore(
    (cb) => {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    () => open,
  );
}
