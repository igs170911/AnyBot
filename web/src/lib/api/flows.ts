import { request } from "../request";
import type { MissedChoice, Rule } from "./schedule";

/** A card's number; cards and notes share the numbers of one workflow. */
export type NodeId = number;

export type Judge =
  | { by: "bot"; bot: number }
  | { by: "model"; provider_id: number; model: string };

/** What a card does (wiki 18 FR-wf-3); the same shape as `anybot_flows::Kind`. */
export type NodeKind =
  | {
      type: "trigger";
      on?: "manual" | "schedule";
      /** When, for a scheduled one (wiki 17 FR-sch-2). */
      rule?: Rule;
      missed?: MissedChoice;
    }
  | { type: "prompt"; text: string }
  | { type: "material"; files: string[] }
  | { type: "bot"; bot: number; task: string; files: boolean }
  | {
      type: "model";
      provider_id: number;
      model: string;
      system: string;
      prompt: string;
    }
  | { type: "check"; judge: Judge; condition: string }
  | { type: "approve"; prompt: string }
  | {
      type: "output";
      bot: number | null;
      notify: boolean;
      save: boolean;
      text: string;
    };

export type CardType = NodeKind["type"];

export type FlowNode = { id: NodeId; x: number; y: number } & NodeKind;

export type Port = "yes" | "no";

export type FlowEdge = { from: NodeId; to: NodeId; port?: Port };

export type NoteKind = "pen" | "sticky" | "shape" | "text";

/** Something drawn or written beside the cards; never run (FR-wf-14). */
export type FlowNote = {
  id: NodeId;
  kind: NoteKind;
  x: number;
  y: number;
  w: number;
  h: number;
  text: string;
  color: string;
  author: string;
  /** A pen stroke's points, relative to x, y. */
  points: [number, number][];
};

export type Graph = { nodes: FlowNode[]; edges: FlowEdge[]; notes: FlowNote[] };

export type Flow = {
  id: number;
  name: string;
  graph: Graph;
  created_ms: number;
  updated_ms: number;
  /** One workflow (`GET /flows/:id`): its timer, null when it is not scheduled. */
  schedule?: { next_ms: number | null; paused: boolean } | null;
};

export type FlowVersion = {
  id: number;
  at_ms: number;
  name: string;
  /** Why it was kept: idle, closed, bot, run, restore. */
  reason: string;
};

/** A graph as the server sent it, with the parts it may leave out filled in. */
export function fullGraph(g: Partial<Graph> | null | undefined): Graph {
  return {
    nodes: g?.nodes ?? [],
    edges: g?.edges ?? [],
    notes: (g?.notes ?? []).map((n) => ({
      ...n,
      kind: n.kind ?? "pen",
      x: n.x ?? 0,
      y: n.y ?? 0,
      w: n.w ?? 0,
      h: n.h ?? 0,
      text: n.text ?? "",
      color: n.color ?? "",
      author: n.author ?? "",
      points: n.points ?? [],
    })),
  };
}

const withGraph = (f: Flow): Flow => ({ ...f, graph: fullGraph(f.graph) });

/** `/api/flows`: workflows, their pictures and kept versions (wiki 18). */
export const flowsApi = {
  flows: () =>
    request<{ flows: Flow[] }>("GET", "/flows").then((r) =>
      r.flows.map(withGraph),
    ),
  flow: (id: number) => request<Flow>("GET", `/flows/${id}`).then(withGraph),
  createFlow: (name: string, graph?: Graph) =>
    request<Flow>("POST", "/flows", { name, graph }).then(withGraph),
  saveFlow: (id: number, name: string, graph: Graph) =>
    request<Flow>("PUT", `/flows/${id}`, { name, graph }).then(withGraph),
  deleteFlow: (id: number) => request<null>("DELETE", `/flows/${id}`),
  restoreFlow: (id: number) =>
    request<Flow>("POST", `/flows/${id}/restore`, {}).then(withGraph),
  flowVersions: (id: number) =>
    request<{ versions: FlowVersion[] }>("GET", `/flows/${id}/versions`).then(
      (r) => r.versions,
    ),
  keepFlowVersion: (id: number, reason: "idle" | "closed") =>
    request<{ id: number }>("POST", `/flows/${id}/versions`, { reason }),
  restoreFlowVersion: (id: number, version: number) =>
    request<Flow>("POST", `/flows/${id}/versions/${version}/restore`, {}).then(
      withGraph,
    ),
};
