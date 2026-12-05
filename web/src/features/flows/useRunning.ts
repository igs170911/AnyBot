import type { Bot } from "../../lib/api";
import { flowRunsApi } from "../../lib/api/flowRuns";
import type { Graph } from "../../lib/api/flows";
import { reasonOf, toast } from "../../ui/toastStore";
import { type RunView, runView } from "./runView";
import { useLatestRun } from "./useLatestRun";

export type Running = {
  view: RunView;
  run: () => void;
  stop: () => void;
  goOn: () => void;
  resume: () => void;
};

const EMPTY: Graph = { nodes: [], edges: [], notes: [] };

/**
 * 執行／停止 and the latest run's state (FR-wf-8, 15 to 17). A run uses the
 * saved picture, so what is waiting to be saved goes first.
 */
export function useRunning(
  flowId: number | null,
  graph: Graph | null,
  bots: Bot[],
  flush: () => Promise<void>,
): Running {
  const latest = useLatestRun(flowId);
  const view = runView(latest.run, graph ?? EMPTY, bots);
  const done = (p: Promise<unknown>) =>
    p.then(latest.reload).catch((e: unknown) => {
      toast.failed(reasonOf(e));
      latest.reload();
    });
  const id = view.run?.id;
  return {
    view,
    run: () => {
      if (flowId === null) return;
      void done(flush().then(() => flowRunsApi.runFlow(flowId)));
    },
    stop: () => {
      if (id !== undefined) void done(flowRunsApi.stopRun(id));
    },
    goOn: () => {
      if (id !== undefined) void done(flowRunsApi.continueRun(id));
    },
    resume: () => {
      if (id !== undefined) void done(flowRunsApi.resumeRun(id));
    },
  };
}
