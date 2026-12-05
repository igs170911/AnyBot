import { useCallback, useEffect, useRef, useState } from "react";
import { type Flow, flowsApi, type Graph } from "../../lib/api/flows";
import { onServerEvent } from "../../lib/eventStream";
import { reasonOf, toast } from "../../ui/toastStore";

/** How long after the last change the picture is saved. */
export const SAVE_MS = 400;
/** Stopping this long after a change keeps a version (FR-wf-24). */
export const IDLE_MS = 20_000;

export type FlowDoc = {
  flow: Flow | null;
  graph: Graph | null;
  /**
   * Show a new picture; `save: false` while a drag is going on, then call
   * again with the last picture to save it.
   */
  edit: (g: Graph, opts?: { save?: boolean }) => void;
  rename: (name: string) => void;
  /** Show the workflow as the server just sent it (after a restore). */
  show: (f: Flow) => void;
  /** Save what is waiting now (before a run, which uses the saved picture). */
  flush: () => Promise<void>;
};

/**
 * One workflow being edited: its picture saved shortly after each change (the
 * server checks the rules and a refused change is taken back with its reason,
 * FR-wf-11), read again when another tab changes it, and a version kept when
 * the person stops for 20 s or leaves the canvas (FR-wf-24).
 */
export function useFlowDoc(id: number | null): FlowDoc {
  const [flow, setFlow] = useState<Flow | null>(null);
  const [graph, setGraph] = useState<Graph | null>(null);
  const saved = useRef<Flow | null>(null);
  const pending = useRef<{ name: string; graph: Graph } | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const idle = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const busy = useRef(false);
  const changed = useRef(false);

  const show = useCallback((f: Flow) => {
    saved.current = f;
    setFlow(f);
    setGraph(f.graph);
  }, []);

  const load = useCallback(() => {
    if (id === null) return;
    flowsApi
      .flow(id)
      .then((f) => {
        if (pending.current || busy.current) return;
        // our own save comes back as an event too: nothing new in it
        if (saved.current && f.updated_ms <= saved.current.updated_ms) return;
        saved.current = f;
        setFlow(f);
        setGraph(f.graph);
      })
      .catch(() => {});
  }, [id]);

  const flush = useCallback(async () => {
    clearTimeout(timer.current);
    const want = pending.current;
    if (id === null || !want || busy.current) return;
    pending.current = null;
    busy.current = true;
    try {
      const f = await flowsApi.saveFlow(id, want.name, want.graph);
      saved.current = f;
      setFlow(f);
      changed.current = true;
      clearTimeout(idle.current);
      idle.current = setTimeout(() => {
        void flowsApi.keepFlowVersion(id, "idle").catch(() => {});
      }, IDLE_MS);
    } catch (e) {
      toast.failed(reasonOf(e));
      // take the refused change back, unless another one came meanwhile
      if (!pending.current && saved.current) {
        setFlow(saved.current);
        setGraph(saved.current.graph);
      }
    } finally {
      busy.current = false;
      if (pending.current) void flush();
    }
  }, [id]);

  const queue = useCallback(
    (name: string, g: Graph) => {
      pending.current = { name, graph: g };
      clearTimeout(timer.current);
      timer.current = setTimeout(() => void flush(), SAVE_MS);
    },
    [flush],
  );

  const edit = useCallback(
    (g: Graph, opts?: { save?: boolean }) => {
      setGraph(g);
      const name = pending.current?.name ?? saved.current?.name;
      if (opts?.save !== false && name !== undefined) queue(name, g);
    },
    [queue],
  );

  const rename = useCallback(
    (name: string) => {
      const g = pending.current?.graph ?? saved.current?.graph;
      if (!g) return;
      setFlow((f) => (f ? { ...f, name } : f));
      queue(name, g);
    },
    [queue],
  );

  useEffect(() => {
    setFlow(null);
    setGraph(null);
    saved.current = null;
    changed.current = false;
    load();
    const off = onServerEvent((ev) => {
      if (ev.kind !== "flow.changed") return;
      const b = ev.body as { flow_id?: number; deleted?: boolean };
      if (b.flow_id === id && !b.deleted) load();
    });
    return () => {
      off();
      clearTimeout(idle.current);
      // leaving the canvas: save what is left, then keep a version
      const left = pending.current;
      pending.current = null;
      clearTimeout(timer.current);
      if (id === null) return;
      const save = left
        ? flowsApi.saveFlow(id, left.name, left.graph).then(() => true)
        : Promise.resolve(changed.current);
      void save
        .then((any) => (any ? flowsApi.keepFlowVersion(id, "closed") : null))
        .catch(() => {});
    };
  }, [id, load]);

  return { flow, graph, edit, rename, show, flush };
}
