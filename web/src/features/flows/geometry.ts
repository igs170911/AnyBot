import type {
  FlowEdge,
  FlowNode,
  Graph,
  NodeId,
  Port,
} from "../../lib/api/flows";

/** Every card is the same size, so lines can be drawn without measuring. */
export const CARD_W = 240;
export const CARD_H = 96;

export type Pt = { x: number; y: number };
export type Box = { x: number; y: number; w: number; h: number };

/** Where a line leaves a card: the right edge; a condition has 是 above 否. */
export function outPoint(n: FlowNode, port?: Port): Pt {
  if (n.type !== "check") return { x: n.x + CARD_W, y: n.y + CARD_H / 2 };
  return { x: n.x + CARD_W, y: n.y + CARD_H * (port === "no" ? 0.72 : 0.4) };
}

/** Where a line enters a card: the left edge. */
export function inPoint(n: FlowNode): Pt {
  return { x: n.x, y: n.y + CARD_H / 2 };
}

/** A smooth line from `a` (going right) to `b` (coming in from the left). */
export function curve(a: Pt, b: Pt): string {
  const d = Math.max(40, Math.abs(b.x - a.x) / 2);
  return `M${a.x},${a.y} C${a.x + d},${a.y} ${b.x - d},${b.y} ${b.x},${b.y}`;
}

export function edgePath(g: Graph, e: FlowEdge): string | null {
  const a = g.nodes.find((n) => n.id === e.from);
  const b = g.nodes.find((n) => n.id === e.to);
  if (!a || !b) return null;
  return curve(outPoint(a, e.port), inPoint(b));
}

/** The box around everything on the canvas, or null when it is empty. */
export function graphBounds(g: Graph): Box | null {
  const boxes: Box[] = [
    ...g.nodes.map((n) => ({ x: n.x, y: n.y, w: CARD_W, h: CARD_H })),
    ...g.notes.map((n) => ({ x: n.x, y: n.y, w: n.w, h: n.h })),
  ];
  if (boxes.length === 0) return null;
  const x = Math.min(...boxes.map((b) => b.x));
  const y = Math.min(...boxes.map((b) => b.y));
  const r = Math.max(...boxes.map((b) => b.x + b.w));
  const btm = Math.max(...boxes.map((b) => b.y + b.h));
  return { x, y, w: r - x, h: btm - y };
}

/** The cards a run can get to from the trigger; the others are shown faded (FR-wf-13). */
export function reachable(g: Graph): Set<NodeId> {
  const start = g.nodes.find((n) => n.type === "trigger");
  const seen = new Set<NodeId>(start ? [start.id] : []);
  const todo = [...seen];
  while (todo.length > 0) {
    const at = todo.pop() as NodeId;
    for (const e of g.edges)
      if (e.from === at && !seen.has(e.to)) {
        seen.add(e.to);
        todo.push(e.to);
      }
  }
  return seen;
}
