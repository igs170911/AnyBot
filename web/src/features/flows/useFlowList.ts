import { useCallback, useEffect, useState } from "react";
import { type Flow, flowsApi } from "../../lib/api/flows";
import { onServerEvent } from "../../lib/eventStream";

/** Every workflow, read again whenever any of them changes (in this tab or another). */
export function useFlowList(): {
  flows: Flow[] | null;
  /** They could not be read; what was read before stays. */
  failed: boolean;
  reload: () => void;
} {
  const [flows, setFlows] = useState<Flow[] | null>(null);
  const [failed, setFailed] = useState(false);
  const reload = useCallback(() => {
    flowsApi
      .flows()
      .then((f) => {
        setFlows(f);
        setFailed(false);
      })
      .catch(() => setFailed(true));
  }, []);
  useEffect(() => {
    reload();
    return onServerEvent((ev) => {
      if (ev.kind === "flow.changed") reload();
    });
  }, [reload]);
  return { flows, failed, reload };
}
