import type { FlowNote, Graph, NodeId } from "../../lib/api/flows";
import type { Pt } from "./geometry";
import { addNote } from "./graphEdit";

/** The six sticky colours (old STICKY_NAMES) and the pen's colours; each is a theme variable. */
export const STICKY = [
  "orange",
  "yellow",
  "green",
  "blue",
  "pink",
  "grey",
] as const;
export const INK = ["ink", "red", "orange", "green", "blue", "purple"] as const;

const INK_VAR: Record<string, string> = {
  ink: "var(--ink)",
  red: "var(--bad)",
  orange: "var(--acc)",
  green: "var(--ok)",
  blue: "var(--blue)",
  purple: "var(--purple)",
};

/** The CSS colour of a note: a sticky's paper, or the line and words of the others. */
export function noteColor(n: Pick<FlowNote, "kind" | "color">): string {
  if (n.kind === "sticky")
    return `var(--note-${(STICKY as readonly string[]).includes(n.color) ? n.color : "yellow"})`;
  return INK_VAR[n.color] ?? INK_VAR.ink;
}

export const STICKY_SIZE = { w: 200, h: 110 };
export const TEXT_SIZE = { w: 200, h: 40 };
const SHAPE_MIN = 24;

const blank = {
  text: "",
  color: "",
  author: "",
  points: [] as [number, number][],
};

/** A sticky note or a line of words with its middle where the board was clicked. */
export function placeNote(
  g: Graph,
  kind: "sticky" | "text",
  at: Pt,
  author: string,
): { graph: Graph; id: NodeId } {
  const s = kind === "sticky" ? STICKY_SIZE : TEXT_SIZE;
  return addNote(g, {
    ...blank,
    kind,
    x: Math.round(at.x - s.w / 2),
    y: Math.round(at.y - s.h / 2),
    ...s,
    color: kind === "sticky" ? "yellow" : "ink",
    author: kind === "sticky" ? author : "",
  });
}

/** A box dragged from `a` to `b`; a click alone makes a box of the usual size. */
export function shapeNote(
  g: Graph,
  a: Pt,
  b: Pt,
): { graph: Graph; id: NodeId } {
  const w = Math.abs(b.x - a.x);
  const h = Math.abs(b.y - a.y);
  const small = w < SHAPE_MIN && h < SHAPE_MIN;
  return addNote(g, {
    ...blank,
    kind: "shape",
    x: Math.round(Math.min(a.x, b.x)),
    y: Math.round(Math.min(a.y, b.y)),
    w: Math.round(small ? 160 : w),
    h: Math.round(small ? 100 : h),
    color: "ink",
  });
}

/** A pen stroke through `pts` (canvas points), kept relative to its corner; null for a dot. */
export function penNote(
  g: Graph,
  pts: Pt[],
): { graph: Graph; id: NodeId } | null {
  if (pts.length < 2) return null;
  const x = Math.min(...pts.map((p) => p.x));
  const y = Math.min(...pts.map((p) => p.y));
  const w = Math.max(...pts.map((p) => p.x)) - x;
  const h = Math.max(...pts.map((p) => p.y)) - y;
  const points = pts.map(
    (p) => [Math.round(p.x - x), Math.round(p.y - y)] as [number, number],
  );
  return addNote(g, {
    ...blank,
    kind: "pen",
    x: Math.round(x),
    y: Math.round(y),
    w: Math.round(w),
    h: Math.round(h),
    color: "ink",
    points,
  });
}

export function moveNote(g: Graph, id: NodeId, p: Pt): Graph {
  return {
    ...g,
    notes: g.notes.map((n) =>
      n.id === id ? { ...n, x: Math.round(p.x), y: Math.round(p.y) } : n,
    ),
  };
}

/** The SVG points of a stroke. */
export const strokePoints = (pts: [number, number][]) =>
  pts.map(([a, b]) => `${a},${b}`).join(" ");
