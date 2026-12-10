import { useSyncExternalStore } from "react";
import { frameIndex } from "./frames";
import type { State } from "./states";

/** One tick per this many milliseconds, shared by every avatar on the page. */
export const TICK_MS = 450;

let tick = 0;
let timer: ReturnType<typeof setInterval> | undefined;
const listeners = new Set<() => void>();

function subscribe(fn: () => void): () => void {
  listeners.add(fn);
  if (timer === undefined) {
    timer = setInterval(() => {
      tick += 1;
      for (const l of listeners) l();
    }, TICK_MS);
  }
  return () => {
    listeners.delete(fn);
    if (listeners.size === 0 && timer !== undefined) {
      clearInterval(timer);
      timer = undefined;
    }
  };
}

const none = () => () => {};

const REDUCED = "(prefers-reduced-motion: reduce)";
const media = () =>
  typeof window !== "undefined" && typeof window.matchMedia === "function"
    ? window.matchMedia(REDUCED)
    : null;

function watchMotion(changed: () => void): () => void {
  const m = media();
  m?.addEventListener("change", changed);
  return () => m?.removeEventListener("change", changed);
}

/** Whether the system asks for less motion; the avatars then stay on their first frame. */
function useStill(): boolean {
  return useSyncExternalStore(
    watchMotion,
    () => media()?.matches ?? false,
    () => true,
  );
}

/**
 * The frame to draw for a state. One timer serves all avatars; an avatar re-renders
 * only when its own frame changes, and not at all with motion off
 * (`prefers-reduced-motion`), which shows the first frame.
 */
export function useFrame(state: State | undefined): number {
  const still = useStill();
  const live = state !== undefined && !still;
  return useSyncExternalStore(
    live ? subscribe : none,
    () => (state && live ? frameIndex(state, tick, false) : 0),
    () => 0,
  );
}
