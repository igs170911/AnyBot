import { useEffect, useSyncExternalStore } from "react";
import { RESIZABLE, useMedia } from "./useMedia";

/**
 * How wide the side panels are on this device: the Bot list at the left, the drawers at the right
 * (one width for every ordinary drawer, one for the wide picture drawers, whose default is a share
 * of the window rather than a fixed size). A dragged width is kept in localStorage; one never
 * dragged (or unreadable) is the default, which the CSS already has, so nothing is set for it.
 * The widths only apply where a splitter is shown (a computer with a mouse, a window wider than a
 * phone's): a phone keeps its layout.
 */
export type Side = "rail" | "drawer" | "wide";

/** The Bot list: 64–360px, 236 by default; under 140px it shows only the faces. */
export const RAIL = { min: 64, max: 360, def: 236, compact: 140 } as const;
/** A drawer is at least this wide, and leaves the chat at least `CHAT_MIN`. */
export const DRAWER_MIN = 320;
export const CHAT_MIN = 420;
/** One press of an arrow key on a splitter. */
export const STEP = 16;

const PREFIX = "anybot.width.";
const VARS: Record<Side, string> = {
  rail: "--rail-w",
  drawer: "--drawer-w",
  wide: "--side-wide",
};
const SIDES = Object.keys(VARS) as Side[];

/** Widths of a window where localStorage throws, so a drag still holds until a reload. */
const memory = new Map<Side, number>();

/** The default of a side; the wide drawer's follows drawer.css: 60% of the window, but the chat keeps its 420px. */
export function defaultOf(side: Side): number {
  if (side === "rail") return RAIL.def;
  if (side === "drawer") return 440;
  const room = window.innerWidth - widthOf("rail") - CHAT_MIN;
  return Math.round(
    Math.max(DRAWER_MIN, Math.min(window.innerWidth * 0.6, 1100, room)),
  );
}

/**
 * The range a side can be dragged in now. A drawer leaves the chat 420px, but its default always
 * stays inside (a window too narrow for both keeps today's width rather than jumping on the first drag).
 */
export function rangeOf(side: Side): { min: number; max: number } {
  if (side === "rail") return { min: RAIL.min, max: RAIL.max };
  const room = window.innerWidth - widthOf("rail") - CHAT_MIN;
  return {
    min: DRAWER_MIN,
    max: Math.max(DRAWER_MIN, room, defaultOf(side)),
  };
}

const clamp = (w: number, { min, max }: { min: number; max: number }) =>
  Math.min(max, Math.max(min, Math.round(w)));

/** The width the person set, or null (never set, removed, or not a number). */
function kept(side: Side): number | null {
  const held = memory.get(side);
  if (held !== undefined) return held;
  try {
    const raw = localStorage.getItem(PREFIX + side);
    if (raw === null) return null;
    const n = Number(raw);
    return Number.isFinite(n) && n > 0 ? n : null;
  } catch {
    return null;
  }
}

/** The width of a side now: the kept one within its range, or the default. */
export function widthOf(side: Side): number {
  const w = kept(side);
  return w === null ? defaultOf(side) : clamp(w, rangeOf(side));
}

const listeners = new Set<() => void>();
const notify = () => {
  for (const f of listeners) f();
};

/** Keep a dragged width (clamped to the range). */
export function setWidth(side: Side, w: number) {
  const v = clamp(w, rangeOf(side));
  try {
    localStorage.setItem(PREFIX + side, String(v));
    memory.delete(side);
  } catch {
    memory.set(side, v);
  }
  notify();
}

/** Back to the default (a double click on the splitter). */
export function resetWidth(side: Side) {
  memory.delete(side);
  try {
    localStorage.removeItem(PREFIX + side);
  } catch {
    /* nothing was kept there */
  }
  notify();
}

function subscribe(f: () => void) {
  listeners.add(f);
  window.addEventListener("resize", f);
  return () => {
    listeners.delete(f);
    window.removeEventListener("resize", f);
  };
}

/** The width of a side, following drags, resets and the window size. */
export function useSideWidth(side: Side): number {
  return useSyncExternalStore(subscribe, () => widthOf(side));
}

/** Whether splitters are shown here: a computer with a mouse and a window wider than a phone's. */
export function useResizable(): boolean {
  return useMedia(RESIZABLE);
}

/** Set the CSS variables of the sides the person changed; clear them all where nothing resizes. */
export function applyWidths(on: boolean) {
  const style = document.documentElement.style;
  for (const side of SIDES) {
    if (on && kept(side) !== null)
      style.setProperty(VARS[side], `${widthOf(side)}px`);
    else style.removeProperty(VARS[side]);
  }
}

/** Keep the CSS variables in step with the kept widths (once, at the top of the app). */
export function useSideWidths() {
  const on = useResizable();
  useEffect(() => {
    const apply = () => applyWidths(on);
    apply();
    const off = subscribe(apply);
    return () => {
      off();
      applyWidths(false);
    };
  }, [on]);
}
