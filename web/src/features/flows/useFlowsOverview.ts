import { useCallback, useEffect, useRef, useState } from "react";
import {
  type FlowListPage,
  type FlowListQuery,
  flowsApi,
} from "../../lib/api/flows";
import { onServerEvent } from "../../lib/eventStream";
import { applyClientFilter } from "./flowSummary";

export const OVERVIEW_PAGE_SIZE = 20;

/**
 * Fetches one page of workflows for the overview page, reloading automatically
 * when any workflow changes or finishes a run. Falls back cleanly to
 * client-side filtering when talking to legacy mocks without pagination metadata.
 */
export function useFlowsOverview(query: FlowListQuery) {
  const [data, setData] = useState<FlowListPage | null>(null);
  const seq = useRef(0);
  const botId = query.bot_id ?? "all";
  const q = query.q ?? "";
  const trigger = query.trigger ?? "all";
  const page = query.page ?? 1;
  const pageSize = query.page_size ?? OVERVIEW_PAGE_SIZE;

  const reload = useCallback(() => {
    const id = ++seq.current;
    const req: FlowListQuery = {
      bot_id: botId,
      q,
      trigger,
      page,
      page_size: pageSize,
    };
    flowsApi
      .listFlows(req)
      .then((res) => {
        if (id !== seq.current) return;
        setData(res.server_paged ? res : applyClientFilter(res.flows, req));
      })
      .catch(() => {
        if (id !== seq.current) return;
        setData(
          (prev) =>
            prev ?? {
              flows: [],
              total: 0,
              all_total: 0,
              page,
              page_size: pageSize,
              bot_counts: {},
              unassigned_count: 0,
              server_paged: false,
            },
        );
      });
  }, [botId, q, trigger, page, pageSize]);

  useEffect(() => {
    reload();
    return onServerEvent((ev) => {
      if (ev.kind === "flow.changed" || ev.kind === "flow.run") reload();
    });
  }, [reload]);

  return { data, reload };
}
