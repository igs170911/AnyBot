import { useCallback, useEffect, useRef, useState } from "react";
import { type FlowRun, flowRunsApi } from "../../lib/api/flowRuns";
import { onServerEvent } from "../../lib/eventStream";

/** The newest run of a workflow, read again as its runs and cards change (FR-wf-16). */
export function useLatestRun(flowId: number | null): {
  run: FlowRun | null;
  reload: () => void;
} {
  const [run, setRun] = useState<FlowRun | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const load = useCallback(() => {
    if (flowId === null) return;
    flowRunsApi
      .flowRuns(flowId, undefined, 1)
      .then((rs) => setRun(rs[0] ?? null))
      .catch(() => {});
  }, [flowId]);
  useEffect(() => {
    setRun(null);
    load();
    // a burst of card events is read once
    const soon = () => {
      clearTimeout(timer.current);
      timer.current = setTimeout(load, 150);
    };
    const off = onServerEvent((ev) => {
      if (
        ev.kind === "flow.run" &&
        (ev.body as { flow_id?: number }).flow_id === flowId
      )
        soon();
      if (ev.kind === "flow.step") soon();
    });
    return () => {
      off();
      clearTimeout(timer.current);
    };
  }, [flowId, load]);
  return { run, reload: load };
}
