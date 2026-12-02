import { useCallback, useSyncExternalStore } from "react";

/**
 * Whether a CSS media query matches now, and follows it as the window
 * changes. Read from the query at every render (not kept in state), so a
 * render that comes before the query's change event (a resize and a
 * navigation in the same moment) already sees the new answer.
 */
export function useMedia(query: string): boolean {
  const subscribe = useCallback(
    (changed: () => void) => {
      const m = window.matchMedia(query);
      m.addEventListener("change", changed);
      return () => m.removeEventListener("change", changed);
    },
    [query],
  );
  return useSyncExternalStore(
    subscribe,
    () => window.matchMedia(query).matches,
  );
}

/** The phone layout: the title switcher becomes a bottom sheet. */
export const PHONE = "(max-width: 720px)";
