import type { Group } from "./groups";

/** A group on the map: a circle around its notes. */
export type Spot = { x: number; y: number; r: number };
/** Where everything is, in map units: `xy` is x, y, x, y… by point index. */
export type Places = { xy: Float32Array; spots: Spot[] };

/** Room for one note and the name under it, so at 100% no two names meet. */
export const CELL_W = 104;
const CELL_H = 62;
/** From the outermost note to the edge of its group. */
const EDGE = 56;
/** Between two groups: the lower one's name goes here. */
const GAP = 44;
/** Directions tried when finding room for a group. */
const TURNS = 72;

/** The first `n` places of a honeycomb, from the middle out. */
export function cells(n: number): [number, number][] {
  const reach = Math.sqrt((n * CELL_W * CELL_H) / Math.PI) + CELL_W * 1.5;
  const rows = Math.ceil(reach / CELL_H);
  const cols = Math.ceil(reach / CELL_W) + 1;
  const all: [number, number][] = [];
  for (let j = -rows; j <= rows; j++)
    for (let i = -cols; i <= cols; i++)
      all.push([(i + (j % 2 === 0 ? 0 : 0.5)) * CELL_W, j * CELL_H]);
  const d2 = ([x, y]: [number, number]) => x * x + y * y;
  return all
    .sort((a, b) => d2(a) - d2(b) || a[1] - b[1] || a[0] - b[0])
    .slice(0, n);
}

/** The first `n` of `comb` moved so they sit in the middle, and how far out they reach. */
function centred(comb: [number, number][], n: number) {
  const own = comb.slice(0, n);
  const mid = (of: number[]) =>
    (of.reduce((a, b) => Math.min(a, b)) +
      of.reduce((a, b) => Math.max(a, b))) /
    2;
  const [mx, my] = [mid(own.map((c) => c[0])), mid(own.map((c) => c[1]))];
  const at = own.map(([x, y]): [number, number] => [x - mx, y - my]);
  return {
    at,
    reach: at.reduce((far, [x, y]) => Math.max(far, Math.hypot(x, y)), 0),
  };
}

/** How far out along (`ux`, `uy`) a circle of radius `r` first fits. */
function firstFree(spots: Spot[], r: number, ux: number, uy: number): number {
  const blocked: [number, number][] = [];
  for (const s of spots) {
    const need = s.r + r + GAP;
    const along = s.x * ux + s.y * uy;
    const off2 = s.x * s.x + s.y * s.y - along * along;
    const half2 = need * need - off2;
    if (half2 <= 0) continue;
    const half = Math.sqrt(half2);
    blocked.push([along - half, along + half]);
  }
  blocked.sort((a, b) => a[0] - b[0]);
  let at = 0;
  for (const [from, to] of blocked) {
    if (from > at) break;
    at = Math.max(at, to);
  }
  return at;
}

/**
 * Puts the groups down one after the other, each as near the middle as it
 * fits; `aspect` (width ÷ height of the window) makes the whole as wide or as
 * tall as the screen. The same notes always land on the same places.
 */
export function place(groups: Group[], count: number, aspect: number): Places {
  const xy = new Float32Array(count * 2);
  const comb = cells(Math.max(1, ...groups.map((g) => g.members.length)));
  const spots: Spot[] = [];
  for (const g of groups) {
    const own = centred(comb, g.members.length);
    const r = own.reach + EDGE;
    let best: Spot = { x: 0, y: 0, r };
    let bestCost = Number.POSITIVE_INFINITY;
    for (let k = 0; k < TURNS; k++) {
      const a = (k / TURNS) * Math.PI * 2;
      const [ux, uy] = [Math.cos(a), Math.sin(a)];
      const d = firstFree(spots, r, ux, uy);
      const cost = Math.hypot((d * ux) / aspect, d * uy);
      if (cost < bestCost - 0.01) {
        best = { x: d * ux, y: d * uy, r };
        bestCost = cost;
      }
    }
    spots.push(best);
    g.members.forEach((m, i) => {
      const [cx, cy] = own.at[i] ?? [0, 0];
      xy[m * 2] = best.x + cx;
      xy[m * 2 + 1] = best.y + cy;
    });
  }
  return { xy, spots };
}
