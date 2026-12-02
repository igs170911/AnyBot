import { ALL_COLORS } from "./colors";
import {
  EYES,
  type FaceData,
  MOUTHS,
  normalizeFace,
  PATTERNS,
  SHAPE_IDS,
  sameFace,
  type Worn,
  wornOf,
} from "./face";
import { ITEMS, SLOT_ITEMS, SLOTS, type Slot } from "./items";

export { sameFace } from "./face";

/** The colours the first version offered; the server uses the same list. */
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

/** What 再捏一次 can keep fixed. */
export type Category = "shape" | "color" | "expr" | "wear" | "pattern";
export const CATEGORIES: Category[] = [
  "shape",
  "color",
  "expr",
  "wear",
  "pattern",
];

function pick<T>(list: readonly T[], rnd: () => number): T {
  return list[Math.floor(rnd() * list.length)] as T;
}

function randomWorn(rnd: () => number): Partial<Record<Slot, Worn>> {
  const worn: Partial<Record<Slot, Worn>> = {};
  for (const slot of SLOTS) {
    if (rnd() < 0.55) continue;
    const item = pick(SLOT_ITEMS[slot], rnd);
    const def = ITEMS.find((i) => i.id === item);
    // old items keep their own colours more often than not
    const colored = !def?.legacy || rnd() < 0.5;
    worn[slot] = colored ? { item, c1: pick(ALL_COLORS, rnd) } : { item };
  }
  return worn;
}

/** A random face that differs from `not`; categories in `locked` are kept as they are. */
export function randomFace(
  not: FaceData,
  rnd: () => number = Math.random,
  locked: ReadonlySet<Category> = new Set(),
): FaceData {
  if (CATEGORIES.every((c) => locked.has(c))) return not;
  for (let tries = 0; tries < 50; tries++) {
    const face: FaceData = { ...not };
    if (!locked.has("shape")) face.shape = pick(SHAPE_IDS, rnd);
    if (!locked.has("color")) {
      face.color = pick([...FACE_COLORS, ...ALL_COLORS], rnd);
      face.alpha = rnd() < 0.15 ? 55 + Math.floor(rnd() * 30) : undefined;
    }
    if (!locked.has("pattern")) {
      const kind = rnd() < 0.5 ? "none" : pick(PATTERNS, rnd);
      face.pattern = kind === "none" ? undefined : { kind };
    }
    if (!locked.has("expr")) {
      face.eyes = pick(EYES, rnd);
      face.mouth = pick(MOUTHS, rnd);
      face.blush = rnd() < 0.4 ? "#ff9fb2" : null;
      face.expr = undefined;
    }
    if (!locked.has("wear")) {
      face.accessory = null;
      face.worn = randomWorn(rnd);
    } else {
      face.worn = wornOf(not);
      face.accessory = null;
    }
    const clean = normalizeFace(face) ?? face;
    if (!sameFace(clean, not)) return clean;
  }
  return not;
}
