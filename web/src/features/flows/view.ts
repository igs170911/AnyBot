import type { Box, Pt } from "./geometry";

/** Where the canvas is looked at: screen = world × z + (x, y). */
export type View = { x: number; y: number; z: number };

export const MIN_ZOOM = 0.2;
export const MAX_ZOOM = 2;

export const clampZoom = (z: number) =>
  Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, z));

export const toWorld = (v: View, p: Pt): Pt => ({
  x: (p.x - v.x) / v.z,
  y: (p.y - v.y) / v.z,
});

/** Zoom to `z` keeping the screen point `at` over the same spot of the canvas. */
export function zoomAt(v: View, z: number, at: Pt): View {
  const nz = clampZoom(z);
  const w = toWorld(v, at);
  return { x: at.x - w.x * nz, y: at.y - w.y * nz, z: nz };
}

/** 「符合畫面」: everything in view with a margin, never closer than 100%. */
export function fitView(b: Box | null, size: { w: number; h: number }): View {
  if (!b) return { x: size.w / 2, y: size.h / 3, z: 1 };
  const pad = 64;
  const z = clampZoom(
    Math.min(
      1,
      (size.w - pad * 2) / Math.max(b.w, 1),
      (size.h - pad * 2) / Math.max(b.h, 1),
    ),
  );
  return {
    x: (size.w - b.w * z) / 2 - b.x * z,
    y: (size.h - b.h * z) / 2 - b.y * z,
    z,
  };
}

/** Put the canvas point `w` in the middle of the screen. */
export function centerOn(v: View, w: Pt, size: { w: number; h: number }): View {
  return { x: size.w / 2 - w.x * v.z, y: size.h / 2 - w.y * v.z, z: v.z };
}
