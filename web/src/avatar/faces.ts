import type { FaceData } from "./BotFace";
import { ACCESSORIES, SHAPES } from "./pix";

/** The colours offered by the face editor; the server uses the same list. */
export const FACE_COLORS = [
  "#f2c14e",
  "#ff9fb2",
  "#7fc8ff",
  "#9be3a6",
  "#c3a6ff",
  "#ffb27a",
  "#7fe0d4",
  "#e8e0d0",
  "#f08a8a",
  "#a8b4c4",
];

export function sameFace(a: FaceData, b: FaceData): boolean {
  return (
    a.shape === b.shape && a.accessory === b.accessory && a.color === b.color
  );
}

function pick<T>(list: readonly T[], rnd: () => number): T | undefined {
  return list[Math.floor(rnd() * list.length)];
}

/** A random face that differs from `not`. */
export function randomFace(
  not: FaceData,
  rnd: () => number = Math.random,
): FaceData {
  for (;;) {
    const face: FaceData = {
      shape: pick(SHAPES, rnd) ?? "squircle",
      accessory: pick([...ACCESSORIES, null], rnd) ?? null,
      color: pick(FACE_COLORS, rnd) ?? "#f2c14e",
    };
    if (!sameFace(face, not)) return face;
  }
}
