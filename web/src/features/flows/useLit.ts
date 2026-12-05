import { useEffect, useState } from "react";
import type { NodeId } from "../../lib/api/flows";
import { onServerEvent } from "../../lib/eventStream";
import { jumpedFor } from "../../lib/flowBeside";

/** How long the cards and notes a Bot changed stay lit (FR-wf-22). */
export const LIT_MS = 2000;

type Changed = { flow_id?: number; deleted?: boolean; touched?: number[] };

/**
 * The cards and notes of workflow `flow` a Bot just added or changed, for
 * 2 s after its change arrives (from any conversation, so the full canvas
 * lights too, and the change that made a chat jump here); empty otherwise.
 */
export function useLit(flow: number | null): Set<NodeId> {
  const [lit, setLit] = useState<Set<NodeId>>(new Set());
  useEffect(() => {
    if (flow === null) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    // the change that brought the chat here came just before this canvas opened
    const first = jumpedFor(flow, LIT_MS);
    if (first.length) {
      setLit(new Set(first));
      timer = setTimeout(() => setLit(new Set()), LIT_MS);
    }
    const off = onServerEvent((ev) => {
      if (ev.kind !== "flow.changed") return;
      const b = ev.body as Changed;
      if (b.flow_id !== flow || b.deleted || !b.touched?.length) return;
      setLit(new Set(b.touched));
      clearTimeout(timer);
      timer = setTimeout(() => setLit(new Set()), LIT_MS);
    });
    return () => {
      off();
      clearTimeout(timer);
      setLit(new Set());
    };
  }, [flow]);
  return lit;
}
