import type {
  CardType,
  FlowEdge,
  FlowNode,
  FlowNote,
  Graph,
  NodeId,
  NodeKind,
} from "../../lib/api/flows";
import { newRuleForm, ruleOf } from "../../lib/scheduleRule";
import { CARD_H, CARD_W, type Pt } from "./geometry";
import type { TriggerOn } from "./triggers";

/** What a new card starts with: the first Bot and the first model, if any. */
export type Defaults = {
  bot: number;
  model: { provider_id: number; model: string } | null;
};

export function newKind(type: CardType, d: Defaults): NodeKind {
  const m = d.model ?? { provider_id: 0, model: "" };
  switch (type) {
    case "trigger":
      return { type, on: "manual" };
    case "prompt":
      return { type, text: "" };
    case "material":
      return { type, files: [] };
    case "bot":
      return { type, bot: d.bot, task: "", files: false };
    case "model":
      return { type, ...m, system: "", prompt: "" };
    case "check":
      return { type, judge: { by: "bot", bot: d.bot }, condition: "" };
    case "approve":
      return { type, prompt: "" };
    case "output":
      return { type, bot: null, notify: true, save: false, text: "" };
  }
}

/** A number no card or note has. */
export function nextId(g: Graph): NodeId {
  return (
    Math.max(0, ...g.nodes.map((n) => n.id), ...g.notes.map((n) => n.id)) + 1
  );
}

const GAP_X = 80;
const GAP_Y = 40;

function overlaps(g: Graph, p: Pt): boolean {
  return g.nodes.some(
    (n) =>
      Math.abs(n.x - p.x) < CARD_W && Math.abs(n.y - p.y) < CARD_H + GAP_Y / 2,
  );
}

/** A free spot: right of `after`, going down until nothing is in the way. */
export function spotAfter(g: Graph, after: FlowNode): Pt {
  const p = { x: after.x + CARD_W + GAP_X, y: after.y };
  while (overlaps(g, p)) p.y += CARD_H + GAP_Y;
  return p;
}

/**
 * Add a card (FR-wf-3): behind the selected card with a line from it, or at
 * `at` when nothing is selected. A trigger is never added: there is one.
 */
export function addCard(
  g: Graph,
  type: CardType,
  d: Defaults,
  after: FlowNode | null,
  at: Pt,
): { graph: Graph; id: NodeId } {
  const id = nextId(g);
  const p = after ? spotAfter(g, after) : at;
  const node = {
    id,
    x: Math.round(p.x),
    y: Math.round(p.y),
    ...newKind(type, d),
  } as FlowNode;
  const edges = after ? [...g.edges, { from: after.id, to: id }] : g.edges;
  return { graph: { ...g, nodes: [...g.nodes, node], edges }, id };
}

/** A copy of a card next to it, without its lines. */
export function duplicate(
  g: Graph,
  id: NodeId,
): { graph: Graph; id: NodeId } | null {
  const n = g.nodes.find((x) => x.id === id);
  if (!n || n.type === "trigger") return null;
  const copy = { ...n, id: nextId(g), x: n.x + 32, y: n.y + CARD_H + GAP_Y };
  return { graph: { ...g, nodes: [...g.nodes, copy] }, id: copy.id };
}

/** Draw a line; whether it may be drawn is the server's answer when saving (FR-wf-11). */
export function connect(g: Graph, e: FlowEdge): Graph {
  return { ...g, edges: [...g.edges, e] };
}

export const sameEdge = (a: FlowEdge, b: FlowEdge) =>
  a.from === b.from && a.to === b.to && (a.port ?? "yes") === (b.port ?? "yes");

export function removeEdge(g: Graph, e: FlowEdge): Graph {
  return { ...g, edges: g.edges.filter((x) => !sameEdge(x, e)) };
}

/** Take cards and notes away with their lines; the trigger stays (FR-wf-4). */
export function removeIds(g: Graph, ids: NodeId[]): Graph {
  const gone = new Set(
    ids.filter((id) => g.nodes.find((n) => n.id === id)?.type !== "trigger"),
  );
  return {
    nodes: g.nodes.filter((n) => !gone.has(n.id)),
    notes: g.notes.filter((n) => !gone.has(n.id)),
    edges: g.edges.filter((e) => !gone.has(e.from) && !gone.has(e.to)),
  };
}

export function moveCard(g: Graph, id: NodeId, p: Pt): Graph {
  return {
    ...g,
    nodes: g.nodes.map((n) =>
      n.id === id ? { ...n, x: Math.round(p.x), y: Math.round(p.y) } : n,
    ),
  };
}

export function patchCard(
  g: Graph,
  id: NodeId,
  patch: Partial<NodeKind>,
): Graph {
  return {
    ...g,
    nodes: g.nodes.map((n) =>
      n.id === id ? ({ ...n, ...patch } as FlowNode) : n,
    ),
  };
}

export function patchNote(
  g: Graph,
  id: NodeId,
  patch: Partial<FlowNote>,
): Graph {
  return {
    ...g,
    notes: g.notes.map((n) => (n.id === id ? { ...n, ...patch } : n)),
  };
}

export function addNote(
  g: Graph,
  note: Omit<FlowNote, "id">,
): { graph: Graph; id: NodeId } {
  const id = nextId(g);
  return { graph: { ...g, notes: [...g.notes, { ...note, id }] }, id };
}

/**
 * Make the one trigger 手動, 定時, 網頁有變化 or Webhook (FR-wf-4, wiki 17 FR-sch-1); a
 * timed one keeps its rule, a new one starts weekly on today at 09:00 like
 * 「＋ 排程」.
 */
export function setTrigger(g: Graph, id: NodeId, on: TriggerOn): Graph {
  return {
    ...g,
    nodes: g.nodes.map((n) => {
      if (n.id !== id || n.type !== "trigger") return n;
      if (on === "watch")
        return n.on === "watch"
          ? n
          : {
              id: n.id,
              x: n.x,
              y: n.y,
              type: "trigger",
              on,
              rule: { freq: "minutes", every: 60 },
              watch: { url: "", words: "" },
            };
      if (on !== "schedule")
        return { id: n.id, x: n.x, y: n.y, type: "trigger", on };
      if (n.on === "schedule" && n.rule) return n;
      return {
        ...n,
        on: "schedule",
        rule: ruleOf(newRuleForm(Date.now())),
      };
    }),
  };
}
