import { useSyncExternalStore } from "react";

let open = false;
const listeners = new Set<() => void>();

function set(next: boolean) {
  if (open === next) return;
  open = next;
  for (const l of listeners) l();
}

/** Whether the drawer of this conversation's files is showing (the chat header's ⋯ opens it). */
export const openThreadFiles = () => set(true);
export const closeThreadFiles = () => set(false);

export function useThreadFilesOpen(): boolean {
  return useSyncExternalStore(
    (cb) => {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    () => open,
  );
}
