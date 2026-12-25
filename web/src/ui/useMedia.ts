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
      if (typeof window.matchMedia !== "function") return () => {};
      const m = window.matchMedia(query);
      m.addEventListener("change", changed);
      return () => m.removeEventListener("change", changed);
    },
    [query],
  );
  return useSyncExternalStore(
    subscribe,
    () =>
      typeof window.matchMedia === "function" &&
      window.matchMedia(query).matches,
  );
}

/** The phone layout: the title switcher becomes a bottom sheet. */
export const PHONE = "(max-width: 720px)";

/** Side panels can be dragged wider or narrower: a mouse, and a window wider than the phone layout. */
export const RESIZABLE =
  "(hover: hover) and (pointer: fine) and (min-width: 721px)";

/** Fingers, not a mouse: a phone or a tablet. */
export const TOUCH = "(pointer: coarse)";
