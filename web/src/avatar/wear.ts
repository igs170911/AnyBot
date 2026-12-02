/** Drawing worn items onto the canvas, anchored to the body of a shape. */
import { type Accessory, drawAccessory } from "./accessories";
import { type Grid, key } from "./grid";
import { type ItemDef, itemDef } from "./items";
import { mix } from "./patterns";

export type Body = {
  /** Body cells in body coordinates ("x,y", 0..15). */
  mask: Set<string>;
  /** Canvas position of body coordinate (0,0). */
  ox: number;
  oy: number;
  /** Eye row, in body coordinates. */
  eyeY: number;
};

const INK = "#1d1a17";

/** Leftmost and rightmost body cells of a row, or `null` when the row is empty. */
export function span(mask: Set<string>, y: number): [number, number] | null {
  let lo = 99;
  let hi = -1;
  for (let x = 0; x < 16; x++) {
    if (mask.has(key(x, y))) {
      lo = Math.min(lo, x);
      hi = Math.max(hi, x);
    }
  }
  return hi < 0 ? null : [lo, hi];
}

const rows = (mask: Set<string>) =>
  [...mask].map((k) => Number(k.split(",")[1]));

/** Topmost row of the body (ear tips and all). */
export const topRow = (mask: Set<string>): number => Math.min(...rows(mask));
export const bottomRow = (mask: Set<string>): number => Math.max(...rows(mask));

/** First row at least six cells wide: where a hat sits. */
export function crownRow(mask: Set<string>): number {
  for (let y = topRow(mask); y <= bottomRow(mask); y++) {
    const s = span(mask, y);
    if (s && s[1] - s[0] >= 5) return y;
  }
  return topRow(mask);
}

function palette(c1: string, c2: string): Record<string, string> {
  return {
    "#": c1,
    "=": c2,
    "+": mix(c1, "#ffffff", 0.4),
    "-": mix(c1, "#000000", 0.45),
    w: "#ffffff",
    k: INK,
    g: "#f5c542",
    y: "#ffe58a",
    r: "#e63946",
    b: "#8fd8ff",
  };
}

/** The colour that covers most of a drawn accessory. */
function dominant(g: Grid): string | undefined {
  const n = new Map<string, number>();
  for (const c of g.values()) n.set(c, (n.get(c) ?? 0) + 1);
  return [...n.entries()].sort((a, b) => b[1] - a[1])[0]?.[0];
}

function legacyItem(def: ItemDef, c1: string | undefined, b: Body): Grid {
  const g: Grid = new Map();
  drawAccessory(g, def.id as Accessory, {
    ox: b.ox,
    oy: b.oy,
    top: b.oy + topRow(b.mask),
    eyeY: b.oy + b.eyeY,
    body: b.mask,
  });
  const main = dominant(g);
  if (c1 && main && c1 !== def.c1) {
    for (const [k, v] of g) if (v === main) g.set(k, c1);
  }
  return g;
}

/** Earrings sit on the body's left and right edge, two rows below the eyes. */
function earrings(c1: string, b: Body): Grid {
  const g: Grid = new Map();
  for (const dy of [2, 3]) {
    const s = span(b.mask, b.eyeY + dy);
    if (!s) continue;
    const col = dy === 2 ? c1 : mix(c1, "#000000", 0.25);
    g.set(key(b.ox + s[0] - 1, b.oy + b.eyeY + dy), col);
    g.set(key(b.ox + s[1] + 1, b.oy + b.eyeY + dy), col);
  }
  return g;
}

type Place = { x: number; y: number };

function place(def: ItemDef, w: number, h: number, b: Body): Place {
  const cx = Math.round((16 - w) / 2) + (def.dx ?? 0);
  const crown = crownRow(b.mask);
  const bottom = bottomRow(b.mask);
  const dy = def.dy ?? 0;
  switch (def.at) {
    case "top":
      return { x: cx, y: crown - h + 2 + dy };
    case "eye":
      return { x: cx, y: b.eyeY + dy };
    case "mouth":
      return { x: cx, y: b.eyeY + 3 + dy };
    case "neck":
      return { x: cx, y: bottom - 2 + dy };
    case "hand":
      return { x: 16 + (def.dx ?? 0), y: bottom - h + 1 + dy };
    default:
      return { x: 0, y: crown + 2 + dy };
  }
}

function artItem(def: ItemDef, c1: string, c2: string, b: Body): Grid {
  const art = def.art ?? [];
  const w = art[0]?.length ?? 0;
  const p = palette(c1, c2);
  const at = place(def, w, art.length, b);
  const g: Grid = new Map();
  const dot = (x: number, y: number, ch: string) => {
    const k = key(x, y);
    const inBody = b.mask.has(k);
    if (def.at === "back" ? inBody : def.clip && !inBody) return;
    const fill = p[ch];
    if (fill) g.set(key(b.ox + x, b.oy + y), fill);
  };
  const [lo, hi] = span(b.mask, at.y + Math.floor(art.length / 2)) ?? [1, 14];
  art.forEach((row, r) => {
    [...row].forEach((ch, c) => {
      if (ch === ".") return;
      if (def.at !== "back") {
        dot(at.x + c, at.y + r, ch);
        return;
      }
      dot(lo - w + 1 + c, at.y + r, ch);
      if (def.mirror) dot(hi + w - 1 - c, at.y + r, ch);
    });
  });
  return g;
}

/** Cells of one worn item, in canvas coordinates. */
export function drawItem(
  id: string,
  c1: string | undefined,
  c2: string | undefined,
  b: Body,
): Grid {
  const def = itemDef(id);
  if (!def) return new Map();
  if (def.legacy) return legacyItem(def, c1, b);
  const main = c1 ?? def.c1;
  if (def.custom) return earrings(main, b);
  return artItem(def, main, c2 ?? def.c2 ?? mix(main, "#000000", 0.35), b);
}
