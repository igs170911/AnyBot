import { type Accessory, drawAccessory } from "./accessories";
import { type Grid, key, put, range, rect } from "./grid";
import { DK, light, PK, shade, WH } from "./palette";
import { bodyMask, EYE_Y, type Shape } from "./shapes";
import { drawEyes, drawState, type State } from "./states";

export { ACCESSORIES, type Accessory } from "./accessories";
export { SHAPES, type Shape } from "./shapes";
export { STATES, type State } from "./states";

/** Canvas of 28x26 cells: room for hats above and props to the right. */
export const W = 28;
export const H = 26;
export const OX = 5;
export const OY = 7;
const EYE_X = [5, 10];

export type Cell = { x: number; y: number; fill: string };

export type SpriteOptions = {
  shape: Shape;
  color: string;
  state?: State;
  accessory?: Accessory | null;
  blush?: boolean;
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

/** All coloured cells of a bot, clipped to the canvas, in paint order. */
export function sprite(o: SpriteOptions): Cell[] {
  const { shape, color, state = "idle", accessory = null } = o;
  const g: Grid = new Map();
  const m = bodyMask(shape);
  paintBody(g, shape, color, m);
  const ey = EYE_Y[shape] ?? 7;
  const ink = shape === "mushroom" ? DK : WH;
  drawEyes(g, state, EYE_X, OX, ey + OY, ink);
  if (o.blush || state === "done") {
    put(
      g,
      [3, 12].map((x) => [x + OX, ey + 2 + OY] as const),
      PK,
    );
  }
  drawState(g, state, OX, OY, OX + 16);
  if (accessory) {
    const top = OY + Math.min(...[...m].map((k) => Number(k.split(",")[1])));
    drawAccessory(g, accessory, {
      ox: OX,
      oy: OY,
      top,
      eyeY: ey + OY,
      body: m,
    });
  }
  const cells: Cell[] = [];
  for (const [k, fill] of g) {
    const [x = 0, y = 0] = k.split(",").map(Number);
    if (x >= 0 && x < W && y >= 0 && y < H) cells.push({ x, y, fill });
  }
  return cells;
}
