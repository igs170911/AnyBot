import type { Accessory } from "./accessories";
import { drawMouth, drawStyledEyes } from "./expressions";
import { type FaceData, wornOf } from "./face";
import { frameOf } from "./frames";
import { type Grid, key, put, range, rect } from "./grid";
import { SLOTS } from "./items";
import { DK, light, PK, shade, WH } from "./palette";
import { patternFill } from "./patterns";
import { bodyMask, EYE_Y, type Shape } from "./shapes";
import { drawEyes, drawState, type State } from "./states";
import { bottomRow, drawItem, topRow } from "./wear";

export { ACCESSORIES, type Accessory } from "./accessories";
export { SHAPES, type Shape } from "./shapes";
export { STATES, type State } from "./states";

/** Canvas of 32x32 cells: room for hats above, wings beside and props below or to the right. */
export const W = 32;
export const H = 32;
export const OX = 8;
export const OY = 10;
/** The window the first version showed (28x26); small avatars keep using it. */
export const VIEW = { x: 3, y: 3, w: 28, h: 26 };
const EYE_X = [5, 10];

/** One painted cell; `a` is its opacity (missing means 1). */
export type Cell = { x: number; y: number; fill: string; a?: number };

export type SpriteOptions = {
  shape: Shape;
  color: string;
  state?: State;
  accessory?: Accessory | null;
  blush?: boolean;
  /** A layered face; when given it replaces shape, colour, accessory and blush. */
  face?: FaceData;
  /** Which frame of the state's animation (0 is the still picture). */
  frame?: number;
};

/** Where the eyes sit on the canvas (cells of the idle eye). */
export function eyeCells(shape: Shape): { x: number; y: number }[] {
  const ey = (EYE_Y[shape] ?? 7) + OY;
  return EYE_X.flatMap((x) => [
    { x: x + OX, y: ey },
    { x: x + OX, y: ey + 1 },
  ]);
}

/** Cells of the body on the canvas. */
export function bodyCells(shape: Shape): Set<string> {
  const out = new Set<string>();
  for (const k of bodyMask(shape)) {
    const [x, y] = k.split(",").map(Number);
    out.add(key((x ?? 0) + OX, (y ?? 0) + OY));
  }
  return out;
}

function paintBody(g: Grid, shape: Shape, color: string, m: Set<string>) {
  const has = (x: number, y: number) => m.has(key(x, y));
  for (const k of m) {
    const [x = 0, y = 0] = k.split(",").map(Number);
    g.set(key(x + OX, y + OY), color);
  }
  for (const k of m) {
    const [x = 0, y = 0] = k.split(",").map(Number);
    if (!has(x, y + 1)) g.set(key(x + OX, y + OY), shade(color));
    if (!has(x, y - 1) && has(x - 1, y) && has(x + 1, y) && y < 8) {
      g.set(key(x + OX, y + OY), light(color, 0.18));
    }
  }
  if (shape === "mushroom") {
    for (const k of m) {
      const [x = 0, y = 0] = k.split(",").map(Number);
      if (y >= 8)
        g.set(key(x + OX, y + OY), has(x, y + 1) ? "#f1e6d2" : "#d8c8ad");
    }
    const spots = [
      [3, 4],
      [4, 4],
      [3, 5],
      [10, 2],
      [11, 2],
      [12, 5],
      [12, 4],
      [7, 3],
    ] as const;
    put(
      g,
      spots.map(([x, y]) => [x + OX, y + OY] as const),
      WH,
    );
  }
  if (shape === "onigiri") {
    for (const [x, y] of rect(range(5, 11), range(11, 15))) {
      if (has(x, y)) g.set(key(x + OX, y + OY), "#1f2a24");
    }
  }
}

const toRel = (k: string): [number, number] => {
  const [x = 0, y = 0] = k.split(",").map(Number);
  return [x, y];
};

function luma(c: string): number {
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map((i) =>
    Number.parseInt(c.slice(i, i + 2), 16),
  );
  return (0.3 * r + 0.59 * g + 0.11 * b) / 255;
}

function applyPattern(g: Grid, face: FaceData, m: Set<string>) {
  const kind = face.pattern?.kind;
  if (!kind || kind === "none") return;
  const top = topRow(m);
  const bottom = bottomRow(m);
  for (const k of m) {
    const [x, y] = toRel(k);
    const fill = g.get(key(x + OX, y + OY));
    if (!fill) continue;
    g.set(
      key(x + OX, y + OY),
      patternFill(kind, {
        x,
        y,
        top,
        bottom,
        fill,
        base: face.color,
        color: face.pattern?.color,
      }),
    );
  }
}

type Out = Map<string, Cell>;

function stamp(out: Out, g: Grid, a = 1) {
  for (const [k, fill] of g) {
    const [x, y] = toRel(k);
    out.set(k, a < 1 ? { x, y, fill, a } : { x, y, fill });
  }
}

/** Eyes, mouth and blush for a state, over the body. */
function drawExpression(
  g: Grid,
  face: FaceData,
  state: State,
  shape: Shape,
  blink: boolean,
) {
  const ey = (EYE_Y[shape] ?? 7) + OY;
  const over = face.expr?.[state];
  const style = over?.eyes ?? (state === "idle" ? face.eyes : undefined);
  const modern = face.eyes !== undefined || over !== undefined;
  const legacyInk = shape === "mushroom" ? DK : WH;
  const ink = modern ? (luma(face.color) < 0.4 ? WH : DK) : legacyInk;
  if (style) drawStyledEyes(g, blink ? "sleepy" : style, OX, ey, ink);
  else drawEyes(g, blink ? "sleep" : state, EYE_X, OX, ey, ink);
  const mouth = over?.mouth ?? face.mouth;
  if (mouth) drawMouth(g, mouth, OX, ey, shape === "onigiri" ? WH : ink);
}

/** All coloured cells of a face in a state (and animation frame), clipped to the canvas, in paint order. */
export function spriteOf(
  face: FaceData,
  state: State = "idle",
  step = 0,
): Cell[] {
  const f = frameOf(state, step);
  const shape = face.shape as Shape;
  const m = bodyMask(shape);
  const ey = EYE_Y[shape] ?? 7;
  const out: Out = new Map();
  const body: Grid = new Map();
  paintBody(body, shape, face.color, m);
  applyPattern(body, face, m);
  const frame = { mask: m, ox: OX, oy: OY, eyeY: ey };
  const worn = wornOf(face);
  const back = worn.back;
  if (back && !back.hide) {
    stamp(
      out,
      drawItem(back.item, back.c1, back.c2, frame),
      (back.a ?? 100) / 100,
    );
  }
  stamp(out, body, (face.alpha ?? 100) / 100);
  const g: Grid = new Map();
  drawExpression(g, face, state, shape, f.blink === true);
  const blush = face.blush ?? (state === "done" ? PK : null);
  if (blush) {
    put(
      g,
      [3, 12].map((x) => [x + OX, ey + 2 + OY] as const),
      blush,
    );
  }
  drawState(g, state, OX, OY + (f.prop ?? 0), OX + 16);
  stamp(out, g);
  for (const slot of SLOTS) {
    const w = worn[slot];
    if (slot === "back" || !w || w.hide) continue;
    stamp(out, drawItem(w.item, w.c1, w.c2, frame), (w.a ?? 100) / 100);
  }
  const dy = f.bob ?? 0;
  return [...out.values()]
    .map((c) => (dy === 0 ? c : { ...c, y: c.y + dy }))
    .filter((c) => c.x >= 0 && c.x < W && c.y >= 0 && c.y < H);
}

/** A face made of the first version's options. */
export function sprite(o: SpriteOptions): Cell[] {
  if (o.face) return spriteOf(o.face, o.state, o.frame);
  return spriteOf(
    {
      shape: o.shape,
      color: o.color,
      accessory: o.accessory ?? null,
      blush: o.blush ? PK : null,
    },
    o.state,
    o.frame,
  );
}
