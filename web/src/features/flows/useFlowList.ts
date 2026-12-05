import { useCallback, useEffect, useState } from "react";
import { type Flow, flowsApi } from "../../lib/api/flows";
import { onServerEvent } from "../../lib/eventStream";

/** Every workflow, read again whenever any of them changes (in this tab or another). */
export function useFlowList(): { flows: Flow[] | null; reload: () => void } {
  const [flows, setFlows] = useState<Flow[] | null>(null);
  const reload = useCallback(() => {
    flowsApi
      .flows()
      .then(setFlows)
      .catch(() => setFlows((f) => f ?? []));
  }, []);
  useEffect(() => {
    reload();
    return onServerEvent((ev) => {
      if (ev.kind === "flow.changed") reload();
    });
  }, [reload]);
  return { flows, reload };
}
