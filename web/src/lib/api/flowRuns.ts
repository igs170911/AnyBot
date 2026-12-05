import { request } from "../request";
import type { NodeId, Port } from "./flows";

export type RunState =
  | "queued"
  | "running"
  | "waiting"
  | "done"
  | "failed"
  | "stopped"
  | "interrupted";

export type StepState =
  | "running"
  | "waiting"
  | "done"
  | "failed"
  | "skipped"
  | "stopped"
  | "interrupted";

/** One card of a run (FR-wf-16, 19). `why` may be an `@i18n:` coded text. */
export type FlowStep = {
  node: NodeId;
  state: StepState;
  output: string;
  files: string[];
  thread_id: number | null;
  port: Port | null;
  why: string | null;
  started_ms: number | null;
  ended_ms: number | null;
  ms: number | null;
};

export type FlowRun = {
  id: number;
  flow_id: number;
  /** manual, bot:<id>, schedule, webhook… */
  by: string;
  state: RunState;
  why: string | null;
  input: string;
  created_ms: number;
  started_ms: number | null;
  ended_ms: number | null;
  steps: FlowStep[];
};

/** Running a workflow, its run log, and one card tried alone (FR-wf-8, 10, 15 to 19). */
export const flowRunsApi = {
  runFlow: (id: number) =>
    request<{ run_id: number }>("POST", `/flows/${id}/run`, {}),
  flowRuns: (id: number, before?: number, limit = 20) =>
    request<{ runs: FlowRun[] }>(
      "GET",
      `/flows/${id}/runs?limit=${limit}${before ? `&before=${before}` : ""}`,
    ).then((r) => r.runs),
  stopRun: (run: number) =>
    request<{ ok: true }>("POST", `/flow-runs/${run}/stop`, {}),
  continueRun: (run: number) =>
    request<{ ok: true }>("POST", `/flow-runs/${run}/continue`, {}),
  resumeRun: (run: number) =>
    request<{ ok: true }>("POST", `/flow-runs/${run}/resume`, {}),
  tryCard: (id: number, node: NodeId) =>
    request<{ output: string; thread_id: number | null }>(
      "POST",
      `/flows/${id}/nodes/${node}/try`,
      {},
    ),
};
