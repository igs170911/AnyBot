import type { NoteKind } from "../../../lib/memoryApi";
import type { Spot } from "./place";

/** Where the map is looked at: screen = map × k + (tx, ty). */
export type View = { k: number; tx: number; ty: number };
export type Size = { w: number; h: number };

const MIN = 0.05;
const MAX = 4;
/** Closest that 「看全部」 and 「看這一組」 go. */
const FIT_MAX = 1.4;

export const clampK = (k: number) => Math.min(MAX, Math.max(MIN, k));

/** Zoom to `k`, keeping the screen point (`x`, `y`) over the same place. */
export function zoomAt(v: View, k: number, x: number, y: number): View {
  const n = clampK(k);
  return {
    k: n,
    tx: x - ((x - v.tx) * n) / v.k,
    ty: y - ((y - v.ty) * n) / v.k,
  };
}

/** The view that shows all of `spots`, with a margin. */
export function fitSpots(spots: Spot[], size: Size): View {
  if (spots.length === 0) return { k: 1, tx: size.w / 2, ty: size.h / 2 };
  const x0 = Math.min(...spots.map((s) => s.x - s.r));
  const x1 = Math.max(...spots.map((s) => s.x + s.r));
  const y0 = Math.min(...spots.map((s) => s.y - s.r));
  const y1 = Math.max(...spots.map((s) => s.y + s.r));
  const pad = 28;
  const k = clampK(
    Math.min(
      FIT_MAX,
      (size.w - pad * 2) / Math.max(1, x1 - x0),
      (size.h - pad * 2) / Math.max(1, y1 - y0),
    ),
  );
  return {
    k,
    tx: size.w / 2 - ((x0 + x1) / 2) * k,
    ty: size.h / 2 - ((y0 + y1) / 2) * k,
  };
}

/** The map point (`x`, `y`) in the middle, zoomed in at least to `k`. */
export function centre(v: View, x: number, y: number, size: Size, k = 1): View {
  const n = Math.max(v.k, k);
  return { k: n, tx: size.w / 2 - x * n, ty: size.h / 2 - y * n };
}

/** Part of the way (`t` from 0 to 1) from one view to another. */
export function between(a: View, b: View, t: number): View {
  const e = 1 - (1 - t) ** 3;
  const mix = (p: number, q: number) => p + (q - p) * e;
  return { k: mix(a.k, b.k), tx: mix(a.tx, b.tx), ty: mix(a.ty, b.ty) };
}

const SAVED = "memory-map-view";

/** What the map was like when it was left: opened again, it is the same. */
export type Saved = {
  bot: string;
  kinds: NoteKind[];
  view: View;
  /** The note that was open. */
  open: number | null;
};

/** Last time's map (a per-device convenience: may be missing). */
export function savedMap(): Partial<Saved> {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(SAVED) ?? "{}");
    return v && typeof v === "object" ? (v as Partial<Saved>) : {};
  } catch {
    return {};
  }
}

export function saveMap(s: Partial<Saved>) {
  try {
    localStorage.setItem(SAVED, JSON.stringify({ ...savedMap(), ...s }));
    // the places of the old map: up to a few hundred KB nothing reads any more
    localStorage.removeItem("memory-map-places");
  } catch {
    // no storage here: the next opening shows the whole map
  }
}
