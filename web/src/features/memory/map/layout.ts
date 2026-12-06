/**
 * The memory map's force layout (FR-mem-39): points push each other apart
 * (only near ones, through a grid, so 10,000 points stay fast), lines pull
 * their ends together, and everything drifts to the middle. Pure functions:
 * the worker runs them off the page's thread.
 */

/** Positions and speeds, two numbers per point each. */
export type Layout = {
  x: Float32Array;
  y: Float32Array;
  vx: Float32Array;
  vy: Float32Array;
};

/** A line between two points (by index) and how hard it pulls (0 to 1). */
export type Spring = [number, number, number];

/** How far a point's push reaches, in map units. */
const REACH = 40;
/** The length a line likes. */
const REST = 30;
const PUSH = 0.6;
const PULL = 0.08;
const GRAVITY = 0.004;
const DECAY = 0.6;

/** Ticks a fresh layout runs; a layout that starts from saved places runs fewer. */
export const TICKS = 180;
export const SETTLE_TICKS = 40;

function hash(n: number): number {
  let h = (n * 2654435761) >>> 0;
  h ^= h >>> 15;
  return (h % 10000) / 10000;
}

/**
 * Starting places: each group (a note kind) gets a slice of the circle, so the
 * first frame already looks sorted; `saved` places (from last time) win.
 */
export function seed(
  ids: number[],
  groups: number[],
  saved: Map<number, [number, number]> = new Map(),
): Layout {
  const n = ids.length;
  const l: Layout = {
    x: new Float32Array(n),
    y: new Float32Array(n),
    vx: new Float32Array(n),
    vy: new Float32Array(n),
  };
  const spread = Math.sqrt(n) * 12 + 40;
  for (let i = 0; i < n; i++) {
    const id = ids[i] ?? i;
    const at = saved.get(id);
    if (at) {
      l.x[i] = at[0];
      l.y[i] = at[1];
      continue;
    }
    const angle = ((groups[i] ?? 0) + hash(id) * 0.8) * (Math.PI / 2);
    const r = spread * (0.3 + 0.7 * hash(id + 7));
    l.x[i] = Math.cos(angle) * r;
    l.y[i] = Math.sin(angle) * r;
  }
  return l;
}

function cellKey(x: number, y: number): number {
  return Math.floor(x / REACH) * 100003 + Math.floor(y / REACH);
}

function push(l: Layout, alpha: number) {
  const n = l.x.length;
  const grid = new Map<number, number[]>();
  for (let i = 0; i < n; i++) {
    const k = cellKey(l.x[i] ?? 0, l.y[i] ?? 0);
    const cell = grid.get(k);
    if (cell) cell.push(i);
    else grid.set(k, [i]);
  }
  for (let i = 0; i < n; i++) {
    const xi = l.x[i] ?? 0;
    const yi = l.y[i] ?? 0;
    const cx = Math.floor(xi / REACH);
    const cy = Math.floor(yi / REACH);
    for (let dx = -1; dx <= 1; dx++)
      for (let dy = -1; dy <= 1; dy++) {
        const cell = grid.get((cx + dx) * 100003 + cy + dy);
        if (!cell) continue;
        for (const j of cell) {
          if (j === i) continue;
          let ex = xi - (l.x[j] ?? 0);
          let ey = yi - (l.y[j] ?? 0);
          let d = Math.hypot(ex, ey);
          if (d >= REACH) continue;
          if (d < 0.01) {
            ex = hash(i) - 0.5;
            ey = hash(j) - 0.5;
            d = 0.01;
          }
          const f = ((REACH - d) / d) * PUSH * alpha;
          l.vx[i] = (l.vx[i] ?? 0) + ex * f * 0.5;
          l.vy[i] = (l.vy[i] ?? 0) + ey * f * 0.5;
        }
      }
  }
}

function pull(l: Layout, springs: Spring[], alpha: number) {
  for (const [a, b, s] of springs) {
    const ex = (l.x[b] ?? 0) - (l.x[a] ?? 0);
    const ey = (l.y[b] ?? 0) - (l.y[a] ?? 0);
    const d = Math.hypot(ex, ey) || 0.01;
    const f = ((d - REST) / d) * PULL * s * alpha;
    l.vx[a] = (l.vx[a] ?? 0) + ex * f;
    l.vy[a] = (l.vy[a] ?? 0) + ey * f;
    l.vx[b] = (l.vx[b] ?? 0) - ex * f;
    l.vy[b] = (l.vy[b] ?? 0) - ey * f;
  }
}

/** One step of the layout at strength `alpha` (it cools from 1 towards 0). */
export function tick(l: Layout, springs: Spring[], alpha: number) {
  push(l, alpha);
  pull(l, springs, alpha);
  const n = l.x.length;
  for (let i = 0; i < n; i++) {
    const vx = ((l.vx[i] ?? 0) - (l.x[i] ?? 0) * GRAVITY * alpha) * DECAY;
    const vy = ((l.vy[i] ?? 0) - (l.y[i] ?? 0) * GRAVITY * alpha) * DECAY;
    l.vx[i] = vx;
    l.vy[i] = vy;
    l.x[i] = (l.x[i] ?? 0) + vx;
    l.y[i] = (l.y[i] ?? 0) + vy;
  }
}

/** The strength of tick `i` of `of`. */
export function alphaAt(i: number, of: number): number {
  return Math.max(0, 1 - i / of) ** 1.5;
}

/** Run `ticks` steps, telling `each` the places every `every` steps. */
export function run(
  l: Layout,
  springs: Spring[],
  ticks: number,
  each?: (l: Layout, done: boolean) => void,
  every = 10,
) {
  for (let i = 0; i < ticks; i++) {
    tick(l, springs, alphaAt(i, ticks));
    if (each && (i % every === every - 1 || i === ticks - 1))
      each(l, i === ticks - 1);
  }
}
