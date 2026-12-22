import type { NoteKind } from "../../../lib/memoryApi";
import { type Label, pickLabels, type Wish } from "./labels";
import { CELL_W, type Spot } from "./place";
import type { View } from "./view";

/** A note on the map. */
export type MapPoint = {
  id: number;
  title: string;
  kind: NoteKind;
  r: number;
  /** Shown by the kinds and the timeline, or lit up. */
  shown: boolean;
};
/** A group on the map, with its name. */
export type MapSpot = Spot & {
  name: string;
  members: number[];
  shown: boolean;
};
/** What is drawn; notes and lines by point index. */
export type Scene = {
  points: MapPoint[];
  xy: Float32Array;
  spots: MapSpot[];
  /** Solid lines: explicit links. */
  links: [number, number][];
  /** Dashed lines: alike in meaning. */
  alike: [number, number][];
  /** Draw every dashed line, not only those of the note in focus. */
  allAlike: boolean;
  /** Ids to light up (a search, or what a reply used); empty: none. */
  lit: Set<number>;
  /** The note that is open, or -1. */
  sel: number;
};

/** The colour of each kind (FR-mem-35): orange, blue, green, grey. */
export const KIND_VARS: Record<NoteKind, string> = {
  person: "--accent-amber",
  project: "--blue",
  topic: "--accent-moss",
  journal: "--sub",
};

/** The kinds' signs (lucide user, folder, hash, calendar) on a 24×24 square. */
const SIGNS: Record<NoteKind, string> = {
  person:
    "M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2M16 7a4 4 0 1 1-8 0a4 4 0 1 1 8 0",
  project:
    "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z",
  topic: "M4 9h16M4 15h16M10 3L8 21M16 3l-2 18",
  journal:
    "M8 2v4M16 2v4M3 10h18M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2Z",
};

/** Below this the names of notes are left out: only the groups' remain. */
const NAMES_FROM = 0.4;

/** A note's radius on screen: it grows slower than the map, so close up it is not a blob. */
export function screenR(r: number, k: number): number {
  return r * Math.min(1.5, Math.max(0.3, k ** 0.6));
}

/** The note under (`x`, `y`) on screen, or -1. */
export function pointAt(s: Scene, v: View, x: number, y: number): number {
  let best = -1;
  let bestD = Number.POSITIVE_INFINITY;
  s.points.forEach((p, i) => {
    if (!p.shown) return;
    const d = Math.hypot(
      (s.xy[i * 2] ?? 0) * v.k + v.tx - x,
      (s.xy[i * 2 + 1] ?? 0) * v.k + v.ty - y,
    );
    if (d <= Math.max(screenR(p.r, v.k) + 4, 14) && d < bestD) {
      best = i;
      bestD = d;
    }
  });
  return best;
}

/** The group under (`x`, `y`) on screen (its name counts too), or -1. */
export function spotAt(s: Scene, v: View, x: number, y: number): number {
  return s.spots.findIndex((g) => {
    if (!g.shown) return false;
    const [cx, cy, r] = [g.x * v.k + v.tx, g.y * v.k + v.ty, g.r * v.k];
    const onName = Math.abs(x - cx) < Math.max(r, 40) && y > cy - r - 26;
    return Math.hypot(x - cx, y - cy) <= r || (onName && y <= cy - r);
  });
}

/** `i` and the notes a line joins to it. */
export function around(s: Scene, i: number): Set<number> {
  const out = new Set<number>();
  if (i < 0) return out;
  out.add(i);
  for (const [a, b] of [...s.links, ...s.alike]) {
    if (a === i) out.add(b);
    if (b === i) out.add(a);
  }
  return out;
}

/** The names wanted on screen, most wanted first. */
export function wishes(
  s: Scene,
  v: View,
  size: { w: number; h: number },
  hover: number,
  near: Set<number>,
  bright: (i: number) => boolean = () => true,
): Wish[] {
  const at = (i: number) => {
    const x = (s.xy[i * 2] ?? 0) * v.k + v.tx;
    const y = (s.xy[i * 2 + 1] ?? 0) * v.k + v.ty;
    return { x, y: y + screenR(s.points[i]?.r ?? 0, v.k) + 4 };
  };
  const seen = (w: { x: number; y: number }) =>
    w.x > -60 && w.x < size.w + 60 && w.y > -20 && w.y < size.h + 20;
  const max = Math.min(240, CELL_W * Math.max(1, v.k) - 8);
  const name = (i: number, more: Partial<Wish> = {}): Wish[] => {
    const p = s.points[i];
    const w = at(i);
    return p?.shown && seen(w)
      ? [{ text: p.title, ...w, max, faint: !bright(i), ...more }]
      : [];
  };
  const first = [hover, s.sel].filter((i, n, all) => all.indexOf(i) === n);
  const lit = s.points.flatMap((p, i) => (s.lit.has(p.id) ? [i] : []));
  const early = new Set([...first, ...near, ...lit]);
  const groups = s.spots.flatMap((g): Wish[] => {
    const w = { x: g.x * v.k + v.tx, y: (g.y - g.r) * v.k + v.ty - 22 };
    if (!g.shown || !seen(w)) return [];
    return [
      { text: g.name, ...w, max: Math.max(g.r * 2 * v.k, 96), big: true },
    ];
  });
  const rest =
    v.k < NAMES_FROM
      ? []
      : s.spots.flatMap((g) => g.members.filter((i) => !early.has(i)));
  return [
    ...first.flatMap((i) => name(i, { max: 260, must: true })),
    ...groups,
    ...[...early].filter((i) => !first.includes(i)).flatMap((i) => name(i)),
    ...rest.flatMap((i) => name(i)),
  ];
}

type Palette = Record<NoteKind, string> & {
  line: string;
  ink: string;
  sub: string;
  card: string;
  acc: string;
  small: string;
  big: string;
};

function palette(el: Element): Palette {
  const s = getComputedStyle(el);
  const v = (name: string, or = "gray") =>
    s.getPropertyValue(name).trim() || or;
  const font = v("--font-ui", "sans-serif");
  return {
    person: v(KIND_VARS.person),
    project: v(KIND_VARS.project),
    topic: v(KIND_VARS.topic),
    journal: v(KIND_VARS.journal),
    line: v("--line"),
    ink: v("--ink"),
    sub: v("--sub"),
    card: v("--card"),
    acc: v("--acc"),
    small: `${v("--fs-caption", "12px")} ${font}`,
    big: `600 ${v("--fs-body", "14px")} ${font}`,
  };
}

function drawSpots(g: CanvasRenderingContext2D, s: Scene, v: View, c: Palette) {
  g.fillStyle = c.card;
  g.strokeStyle = c.line;
  g.lineWidth = 1;
  for (const spot of s.spots) {
    if (!spot.shown) continue;
    g.beginPath();
    g.arc(
      spot.x * v.k + v.tx,
      spot.y * v.k + v.ty,
      spot.r * v.k,
      0,
      Math.PI * 2,
    );
    g.fill();
    g.stroke();
  }
}

/** Gently bent lines, so one between two far notes does not hide behind those in a row. */
function drawLines(
  g: CanvasRenderingContext2D,
  s: Scene,
  v: View,
  pairs: [number, number][],
) {
  g.beginPath();
  for (const [a, b] of pairs) {
    if (!s.points[a]?.shown || !s.points[b]?.shown) continue;
    const [ax, ay] = [
      (s.xy[a * 2] ?? 0) * v.k + v.tx,
      (s.xy[a * 2 + 1] ?? 0) * v.k + v.ty,
    ];
    const [bx, by] = [
      (s.xy[b * 2] ?? 0) * v.k + v.tx,
      (s.xy[b * 2 + 1] ?? 0) * v.k + v.ty,
    ];
    g.moveTo(ax, ay);
    g.quadraticCurveTo(
      (ax + bx) / 2 + (by - ay) * 0.12,
      (ay + by) / 2 - (bx - ax) * 0.12,
      bx,
      by,
    );
  }
  g.stroke();
}

function drawPoints(
  g: CanvasRenderingContext2D,
  s: Scene,
  v: View,
  c: Palette,
  bright: (i: number) => boolean,
) {
  s.points.forEach((p, i) => {
    if (!p.shown) return;
    const x = (s.xy[i * 2] ?? 0) * v.k + v.tx;
    const y = (s.xy[i * 2 + 1] ?? 0) * v.k + v.ty;
    const r = screenR(p.r, v.k);
    g.globalAlpha = bright(i) ? 1 : 0.25;
    g.fillStyle = c[p.kind];
    g.beginPath();
    g.arc(x, y, r, 0, Math.PI * 2);
    g.fill();
    if (i === s.sel || (s.sel < 0 && s.lit.has(p.id))) {
      g.strokeStyle = c.acc;
      g.lineWidth = i === s.sel ? 3 : 2;
      g.beginPath();
      g.arc(x, y, r + 4, 0, Math.PI * 2);
      g.stroke();
    }
    if (r < 8 || typeof Path2D === "undefined") return;
    const z = (r * 1.1) / 24;
    g.save();
    g.translate(x - 12 * z, y - 12 * z);
    g.scale(z, z);
    g.strokeStyle = c.card;
    g.lineWidth = 2;
    g.lineCap = "round";
    g.lineJoin = "round";
    g.stroke(new Path2D(SIGNS[p.kind]));
    g.restore();
  });
  g.globalAlpha = 1;
}

function drawLabels(g: CanvasRenderingContext2D, all: Label[], c: Palette) {
  g.textAlign = "center";
  g.textBaseline = "top";
  g.lineJoin = "round";
  g.lineWidth = 3;
  g.strokeStyle = c.card;
  for (const l of all) {
    g.font = l.big ? c.big : c.small;
    if (!l.big) g.strokeText(l.text, l.x, l.y);
    g.fillStyle = l.faint ? c.sub : c.ink;
    g.fillText(l.text, l.x, l.y);
  }
}

/** Draws the map; `hover` is the note under the mouse, or -1. */
export function draw(el: HTMLCanvasElement, s: Scene, v: View, hover: number) {
  const g = el.getContext("2d");
  if (!g) return;
  const c = palette(el);
  const dpr = window.devicePixelRatio || 1;
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  g.clearRect(0, 0, el.width, el.height);
  drawSpots(g, s, v, c);
  const focus = s.sel >= 0 ? s.sel : hover;
  const near = around(s, focus);
  const mine = ([a, b]: [number, number]) => a === focus || b === focus;
  g.strokeStyle = c.sub;
  g.globalAlpha = s.sel >= 0 ? 0.12 : 0.3;
  // a journal links to all it mentions: those lines only show for the note in focus
  const daily = (i: number) => s.points[i]?.kind === "journal";
  drawLines(
    g,
    s,
    v,
    s.links.filter(([a, b]) => !daily(a) && !daily(b)),
  );
  g.setLineDash([4, 4]);
  if (s.allAlike) drawLines(g, s, v, s.alike);
  if (focus >= 0) {
    g.globalAlpha = 0.9;
    g.strokeStyle = c.acc;
    g.lineWidth = 1.5;
    drawLines(g, s, v, s.alike.filter(mine));
    g.setLineDash([]);
    drawLines(g, s, v, s.links.filter(mine));
  }
  g.setLineDash([]);
  const bright = (i: number) =>
    s.sel >= 0
      ? near.has(i)
      : s.lit.size === 0 || s.lit.has(s.points[i]?.id ?? -1);
  drawPoints(g, s, v, c, bright);
  const size = { w: el.width / dpr, h: el.height / dpr };
  const measure = (t: string, big: boolean) => {
    g.font = big ? c.big : c.small;
    return g.measureText(t).width;
  };
  drawLabels(
    g,
    pickLabels(wishes(s, v, size, hover, near, bright), measure),
    c,
  );
}
