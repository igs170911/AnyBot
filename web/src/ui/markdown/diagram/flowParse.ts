/**
 * The common part of mermaid `flowchart`/`graph`: nodes with the usual shapes
 * and edges with labels. Anything else returns null, and mermaid draws it.
 */

export type Shape =
  | "rect"
  | "round"
  | "stadium"
  | "circle"
  | "diamond"
  | "hexagon"
  | "cylinder"
  | "subroutine"
  | "slant";

export type Direction = "TB" | "BT" | "LR" | "RL";

export type FlowNode = { id: string; label: string; shape: Shape };

export type FlowEdge = {
  from: string;
  to: string;
  label: string;
  line: "solid" | "dotted" | "thick";
  /** Arrow heads: at the target, and also at the source for `<-->`. */
  head: boolean;
  tail: boolean;
};

export type Flow = { dir: Direction; nodes: FlowNode[]; edges: FlowEdge[] };

/** Longest opener first, so `((` wins over `(`. */
const OPENERS: [string, string, Shape][] = [
  ["(((", ")))", "circle"],
  ["((", "))", "circle"],
  ["([", "])", "stadium"],
  ["[[", "]]", "subroutine"],
  ["[(", ")]", "cylinder"],
  ["{{", "}}", "hexagon"],
  ["[/", "/]", "slant"],
  ["[\\", "\\]", "slant"],
  ["[/", "\\]", "slant"],
  ["[\\", "/]", "slant"],
  [">", "]", "slant"],
  ["[", "]", "rect"],
  ["(", ")", "round"],
  ["{", "}", "diamond"],
];

const ID = /^[\p{L}\p{N}_]+/u;
const SKIP = /^(classDef|class|style|linkStyle|click|direction)\b/;
const ARROW = /^(<?)(-{2,}|={2,}|-\.+-)([>ox]?)/;
const MIDDLE =
  /^(<?)(--|==|-\.)\s+(.*?)\s+(-{2,}>|-{3,}|={2,}>|={3,}|\.+->|\.+-)(?![-=.>])/u;

function cleanText(text: string): string {
  let t = text.trim();
  const quoted = /^"(.*)"$/s.exec(t);
  if (quoted) t = quoted[1] ?? "";
  const ticked = /^`(.*)`$/s.exec(t);
  if (ticked) t = ticked[1] ?? "";
  return t.replace(/<br\s*\/?>/gi, "\n").replace(/&quot;/g, '"');
}

/** Splits on `;` and newlines that are outside quotes and brackets. */
export function statements(code: string): string[] {
  const out: string[] = [];
  let cur = "";
  let depth = 0;
  let quote = false;
  for (const ch of code) {
    if (ch === '"') quote = !quote;
    else if (!quote && "[({".includes(ch)) depth++;
    else if (!quote && "])}".includes(ch)) depth = Math.max(0, depth - 1);
    if ((ch === "\n" || (ch === ";" && !quote && depth === 0)) && !quote) {
      out.push(cur);
      cur = "";
      depth = 0;
    } else cur += ch;
  }
  out.push(cur);
  return out.map((s) => s.trim()).filter((s) => s && !s.startsWith("%%"));
}

type Cursor = { s: string; i: number };

function ws(c: Cursor) {
  while (c.i < c.s.length && /\s/.test(c.s[c.i] ?? "")) c.i++;
}

function readNode(c: Cursor): FlowNode | null {
  ws(c);
  const m = ID.exec(c.s.slice(c.i));
  if (!m) return null;
  const id = m[0];
  c.i += id.length;
  let node: FlowNode = { id, label: id, shape: "rect" };
  for (const [open, close, shape] of OPENERS) {
    if (!c.s.startsWith(open, c.i)) continue;
    const from = c.i + open.length;
    const textEnd = c.s[from] === '"' ? c.s.indexOf('"', from + 1) + 1 : from;
    if (textEnd === 0) return null;
    const end = c.s.indexOf(close, textEnd);
    if (end < 0) continue;
    node = { id, label: cleanText(c.s.slice(from, end)), shape };
    c.i = end + close.length;
    break;
  }
  const cls = /^:::[\w-]+/.exec(c.s.slice(c.i));
  if (cls) c.i += cls[0].length;
  return node;
}

function readGroup(c: Cursor): FlowNode[] | null {
  const group: FlowNode[] = [];
  for (;;) {
    const node = readNode(c);
    if (!node) return null;
    group.push(node);
    ws(c);
    if (c.s[c.i] !== "&") return group;
    c.i++;
  }
}

function edgeStyle(
  body: string,
  tail: string,
  label: string,
): Omit<FlowEdge, "from" | "to"> {
  return {
    label: cleanText(label),
    line: body.includes(".")
      ? "dotted"
      : body.includes("=")
        ? "thick"
        : "solid",
    head: /[>ox]$/.test(body),
    tail: tail === "<",
  };
}

function readEdge(c: Cursor): Omit<FlowEdge, "from" | "to"> | null {
  ws(c);
  const rest = c.s.slice(c.i);
  const mid = MIDDLE.exec(rest);
  if (mid && !ARROW.exec(rest)?.[3] && !/^\s*\|/.test(rest.slice(2))) {
    c.i += mid[0].length;
    return edgeStyle(`${mid[2]}${mid[4]}`, mid[1] ?? "", mid[3] ?? "");
  }
  const m = ARROW.exec(rest);
  if (!m) return null;
  if ((m[3] === "o" || m[3] === "x") && !/^\s/.test(rest.slice(m[0].length)))
    return readPlain(c, rest, m[0].slice(0, -1), m[1] ?? "");
  return readPlain(c, rest, m[0], m[1] ?? "");
}

function readPlain(
  c: Cursor,
  rest: string,
  arrow: string,
  tail: string,
): Omit<FlowEdge, "from" | "to"> {
  c.i += arrow.length;
  const label = /^\s*\|([^|]*)\|/.exec(rest.slice(arrow.length));
  if (label) c.i += label[0].length;
  return edgeStyle(arrow, tail, label?.[1] ?? "");
}

function readStatement(
  line: string,
  nodes: Map<string, FlowNode>,
  edges: FlowEdge[],
): boolean {
  const c: Cursor = { s: line, i: 0 };
  let from = readGroup(c);
  if (!from) return false;
  const remember = (group: FlowNode[]) => {
    for (const n of group) {
      const seen = nodes.get(n.id);
      if (!seen || n.label !== n.id || n.shape !== "rect") nodes.set(n.id, n);
    }
  };
  remember(from);
  for (;;) {
    ws(c);
    if (c.i >= c.s.length) return true;
    const edge = readEdge(c);
    if (!edge) return false;
    const to = readGroup(c);
    if (!to) return false;
    remember(to);
    for (const a of from)
      for (const b of to) edges.push({ from: a.id, to: b.id, ...edge });
    from = to;
  }
}

const DIRS: Record<string, Direction> = {
  TD: "TB",
  TB: "TB",
  BT: "BT",
  LR: "LR",
  RL: "RL",
};

/** The flowchart, or null when it uses anything outside the common part. */
export function parseFlow(code: string): Flow | null {
  const lines = statements(code.replace(/^---\n[\s\S]*?\n---\n/, ""));
  const head = /^(flowchart|graph)(?:\s+(\w+))?$/.exec(lines.shift() ?? "");
  if (!head) return null;
  const dir = head[2] ? DIRS[head[2].toUpperCase()] : "TB";
  if (!dir) return null;
  const nodes = new Map<string, FlowNode>();
  const edges: FlowEdge[] = [];
  for (const line of lines) {
    if (SKIP.test(line)) continue;
    if (!readStatement(line, nodes, edges)) return null;
  }
  if (!nodes.size) return null;
  return { dir, nodes: [...nodes.values()], edges };
}
