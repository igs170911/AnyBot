import { request } from "../request";
import type { RunState } from "./flowRuns";
import type { Rule, ScheduleState } from "./schedule";

/** A card's number; cards and notes share the numbers of one workflow. */
export type NodeId = number;

export type TriggerKind = "manual" | "schedule" | "webhook" | "watch";

/** The page a workflow watches, and the words that count on it (none: the whole page). */
export type Watch = { url: string; words: string };

export type Judge =
  | { by: "bot"; bot: number }
  | { by: "model"; provider_id: number; model: string };

/** What a card does (wiki 18 FR-wf-3); the same shape as `anybot_flows::Kind`. */
export type NodeKind =
  | {
      type: "trigger";
      on?: TriggerKind;
      /** When, for a scheduled one (wiki 17 FR-sch-2); how often it looks, for one that watches a page. */
      rule?: Rule;
      watch?: Watch;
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
  /** A scheduled one's timer; only one workflow read by itself has it. */
  schedule?: ScheduleState | null;
  /** Server-derived summary fields returned by `GET /api/flows`. */
  bot_ids?: number[];
  step_count?: number;
  trigger_kind?: TriggerKind;
  schedule_paused?: boolean;
  last_run_state?: RunState | null;
  last_run_ms?: number | null;
};

export type FlowListQuery = {
  /** `"all"`, `"none"` (unassigned), or a Bot id string. */
  bot_id?: string;
  q?: string;
  trigger?: "all" | TriggerKind;
  page?: number;
  page_size?: number;
};

export type FlowListPage = {
  flows: Flow[];
  total: number;
  all_total: number;
  page: number;
  page_size: number;
  bot_counts: Record<string, number>;
  unassigned_count: number;
  /** True when the server returned pagination metadata directly. */
  server_paged: boolean;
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

function listQueryString(q?: FlowListQuery): string {
  if (!q) return "";
  const p = new URLSearchParams();
  if (q.bot_id && q.bot_id !== "all") p.set("bot_id", q.bot_id);
  if (q.q?.trim()) p.set("q", q.q.trim());
  if (q.trigger && q.trigger !== "all") p.set("trigger", q.trigger);
  if (q.page !== undefined) p.set("page", String(q.page));
  if (q.page_size !== undefined) p.set("page_size", String(q.page_size));
  const s = p.toString();
  return s ? `?${s}` : "";
}

type RawList = {
  flows: Flow[];
  total?: number;
  all_total?: number;
  page?: number;
  page_size?: number;
  bot_counts?: Record<string, number>;
  unassigned_count?: number;
};

/** `/api/flows`: workflows, their pictures and kept versions (wiki 18). */
export const flowsApi = {
  flows: () =>
    request<{ flows: Flow[] }>("GET", "/flows").then((r) =>
      r.flows.map(withGraph),
    ),
  listFlows: (query?: FlowListQuery): Promise<FlowListPage> =>
    request<RawList>("GET", `/flows${listQueryString(query)}`).then((r) => {
      const flows = r.flows.map(withGraph);
      const server_paged = typeof r.total === "number";
      return {
        flows,
        total: r.total ?? flows.length,
        all_total: r.all_total ?? flows.length,
        page: r.page ?? query?.page ?? 1,
        page_size: r.page_size ?? query?.page_size ?? Math.max(flows.length, 1),
        bot_counts: r.bot_counts ?? {},
        unassigned_count: r.unassigned_count ?? 0,
        server_paged,
      };
    }),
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
