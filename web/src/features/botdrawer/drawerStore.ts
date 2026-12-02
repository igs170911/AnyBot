import { useSyncExternalStore } from "react";

let open = false;
const listeners = new Set<() => void>();

function set(next: boolean) {
  if (open === next) return;
  open = next;
  for (const l of listeners) l();
}

/** Whether the Bot settings panel is showing (the ⚙ button and the title open it). */
export const openBotDrawer = () => set(true);
export const closeBotDrawer = () => set(false);

export function useBotDrawerOpen(): boolean {
  return useSyncExternalStore(
    (cb) => {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    () => open,
  );
}
