/** Places a parsed flowchart with dagre and turns it into React Flow nodes and edges. */
import { Graph, layout } from "@dagrejs/dagre";
import { type Edge, MarkerType, type Node, Position } from "@xyflow/react";
import type { Direction, Flow, FlowEdge, Shape } from "./flowParse";

export type FlowData = { label: string; shape: Shape };
export type FlowNodeType = Node<FlowData, "flow">;

export type Placed = {
  nodes: FlowNodeType[];
  edges: Edge[];
  width: number;
  height: number;
};

/** About how wide the text is at 14px: CJK glyphs are square, the rest about half. */
export function textWidth(text: string): number {
  let w = 0;
  for (const ch of text) w += (ch.codePointAt(0) ?? 0) >= 0x2e80 ? 14 : 7.6;
  return w;
}

/** The box a node needs for its words and shape. */
export function nodeSize(label: string, shape: Shape): [number, number] {
  const lines = label.split("\n");
  const w = Math.max(...lines.map(textWidth)) + 32;
  const h = lines.length * 20 + 20;
  if (shape === "diamond") {
    const side = Math.max(w * 0.75 + h * 0.75, 80);
    return [Math.round(side * 1.3), Math.round(side * 0.9)];
  }
  if (shape === "circle") {
    const d = Math.max(w, h, 56);
    return [Math.round(d), Math.round(d)];
  }
  const extra = shape === "hexagon" || shape === "slant" ? 24 : 0;
  return [Math.round(Math.max(w + extra, 72)), Math.round(Math.max(h, 40))];
}

const SIDES: Record<Direction, [Position, Position]> = {
  TB: [Position.Bottom, Position.Top],
  BT: [Position.Top, Position.Bottom],
  LR: [Position.Right, Position.Left],
  RL: [Position.Left, Position.Right],
};

export type Point = { x: number; y: number };
/** The way the layout kept free for a line, and for the words on it. */
export type Route = {
  bends: Point[];
  words?: Point;
  /** Where a line that runs back up the flow leaves and arrives: not the sides the others use. */
  ends?: [Point, Point];
};

type Box = Point & { width: number; height: number };

/** The point on the edge of a box, or of a diamond, on the way from its middle to `to`. */
export function edgeOf(box: Box, shape: Shape, to: Point): Point {
  const [dx, dy] = [to.x - box.x, to.y - box.y];
  const [x, y] = [
    Math.abs(dx) / (box.width / 2),
    Math.abs(dy) / (box.height / 2),
  ];
  const reach = shape === "diamond" ? x + y : Math.max(x, y);
  if (!reach) return { x: box.x, y: box.y };
  return { x: box.x + dx / reach, y: box.y + dy / reach };
}

/** Whether `to` comes before `from` in the direction the flow runs. */
function runsBack(dir: Direction, from: Point, to: Point): boolean {
  if (dir === "TB") return to.y <= from.y;
  if (dir === "BT") return to.y >= from.y;
  return dir === "LR" ? to.x <= from.x : to.x >= from.x;
}

/** A smooth line through `points`: straight at the ends, rounded where it bends. */
export function smoothPath(points: Point[]): string {
  const [first, ...rest] = points;
  if (!first) return "";
  let d = `M${first.x},${first.y}`;
  rest.forEach((p, i) => {
    const next = rest[i + 1];
    d += next
      ? ` Q${p.x},${p.y} ${(p.x + next.x) / 2},${(p.y + next.y) / 2}`
      : ` L${p.x},${p.y}`;
  });
  return d;
}

function toEdge(e: FlowEdge, i: number, route: Route): Edge {
  const marker = { type: MarkerType.ArrowClosed, width: 18, height: 18 };
  return {
    id: `e${i}`,
    source: e.from,
    target: e.to,
    type: "route",
    data: route,
    label: e.label || undefined,
    className: `flow-edge ${e.line}`,
    markerEnd: e.head ? marker : undefined,
    markerStart: e.tail ? marker : undefined,
  };
}

/** Space around the whole graph, in the graph library's own units. */
const MARGIN = 8;

/** The flow for a narrow screen: a sideways one that would shrink too far runs downwards. */
export function turnFor(flow: Flow, room: number): Flow {
  if (flow.dir !== "LR" && flow.dir !== "RL") return flow;
  if (placeFlow(flow).width <= room / 0.75) return flow;
  return { ...flow, dir: flow.dir === "LR" ? "TB" : "BT" };
}

/** Positions from dagre (top-left corners), sized to fit each label. */
export function placeFlow(flow: Flow): Placed {
  const g = new Graph({ multigraph: true });
  g.setGraph({
    rankdir: flow.dir,
    nodesep: 36,
    ranksep: 56,
    edgesep: 16,
    marginx: MARGIN,
    marginy: MARGIN,
  });
  g.setDefaultEdgeLabel(() => ({}));
  for (const n of flow.nodes) {
    const [width, height] = nodeSize(n.label, n.shape);
    g.setNode(n.id, { width, height });
  }
  flow.edges.forEach((e, i) => {
    const [width, height] = e.label ? [textWidth(e.label) + 12, 22] : [0, 0];
    g.setEdge(e.from, e.to, { width, height, labelpos: "c" }, `e${i}`);
  });
  layout(g);
  const shapes = new Map(flow.nodes.map((n) => [n.id, n.shape]));
  const [sourcePosition, targetPosition] = SIDES[flow.dir];
  const nodes = flow.nodes.map((n): FlowNodeType => {
    const box = g.node(n.id);
    return {
      id: n.id,
      type: "flow",
      position: { x: box.x - box.width / 2, y: box.y - box.height / 2 },
      width: box.width,
      height: box.height,
      data: { label: n.label, shape: n.shape },
      sourcePosition,
      targetPosition,
      draggable: false,
      connectable: false,
      selectable: false,
    };
  });
  const size = g.graph();
  return {
    nodes,
    edges: flow.edges.map((e, i) => {
      const way = g.edge(e.from, e.to, `e${i}`);
      const words = e.label ? { x: way.x ?? 0, y: way.y ?? 0 } : undefined;
      // the first and last points lie on the boxes, where the line's own ends are
      const bends = way.points.slice(1, -1);
      const [a, b] = [g.node(e.from), g.node(e.to)] as [Box, Box];
      const [first, last] = [bends[0], bends.at(-1)];
      if (!first || !last || !runsBack(flow.dir, a, b))
        return toEdge(e, i, { bends, words });
      const ends: [Point, Point] = [
        edgeOf(a, shapes.get(e.from) ?? "rect", first),
        edgeOf(b, shapes.get(e.to) ?? "rect", last),
      ];
      return toEdge(e, i, { bends, words, ends });
    }),
    width: size.width ?? 0,
    height: size.height ?? 0,
  };
}
