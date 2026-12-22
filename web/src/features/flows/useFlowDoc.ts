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
  /** It could not be read and there is nothing to show. */
  failed: boolean;
  reload: () => void;
};

/**
 * One stay on one workflow's canvas. Everything a save or an answer needs is
 * here, so what belongs to one workflow never reaches another one opened after
 * it.
 */
type Stay = {
  id: number | null;
  /** False once another workflow (or page) is open. */
  open: boolean;
  /** As the server has it. */
  saved: Flow | null;
  /** The name and picture on the screen. */
  name: string;
  graph: Graph | null;
  /** They differ from what was last sent. */
  waiting: boolean;
  /** The saves going on, ended when nothing waits any more. */
  saving: Promise<void> | null;
  changed: boolean;
  timer?: ReturnType<typeof setTimeout>;
  idle?: ReturnType<typeof setTimeout>;
};

const stayOn = (id: number | null): Stay => ({
  id,
  open: true,
  saved: null,
  name: "",
  graph: null,
  waiting: false,
  saving: null,
  changed: false,
});

/**
 * One workflow being edited: its picture saved shortly after each change (the
 * server checks the rules and a refused change is taken back with its reason,
 * FR-wf-11), read again when another tab changes it, and a version kept when
 * the person stops for 20 s or leaves the canvas (FR-wf-24).
 */
export function useFlowDoc(id: number | null): FlowDoc {
  const [flow, setFlow] = useState<Flow | null>(null);
  const [graph, setGraph] = useState<Graph | null>(null);
  const [failed, setFailed] = useState(false);
  const stay = useRef(stayOn(null));

  const put = useCallback((s: Stay, f: Flow) => {
    s.saved = f;
    s.name = f.name;
    s.graph = f.graph;
    if (!s.open) return;
    setFailed(false);
    setFlow(f);
    setGraph(f.graph);
  }, []);

  const load = useCallback(
    async (s: Stay) => {
      if (s.id === null) return;
      try {
        const f = await flowsApi.flow(s.id);
        if (!s.open || s.waiting || s.saving) return;
        // our own save comes back as an event too: nothing new in it
        if (s.saved && f.updated_ms <= s.saved.updated_ms) return;
        put(s, f);
      } catch {
        if (s.open && !s.saved) setFailed(true);
      }
    },
    [put],
  );
  const reload = useCallback(() => {
    setFailed(false);
    void load(stay.current);
  }, [load]);

  const save = useCallback(
    async (s: Stay) => {
      while (s.waiting && s.id !== null && s.graph) {
        s.waiting = false;
        try {
          const f = await flowsApi.saveFlow(s.id, s.name, s.graph);
          s.changed = true;
          // a restore that came meanwhile is newer than this save
          if (s.saved && f.updated_ms < s.saved.updated_ms) continue;
          s.saved = f;
          if (s.open) setFlow({ ...f, name: s.waiting ? s.name : f.name });
        } catch (e) {
          toast.failed(reasonOf(e));
          // take the refused change back, unless another one came meanwhile
          if (!s.waiting && s.saved) put(s, s.saved);
        }
      }
    },
    [put],
  );

  /** Send what waits; ends when it and every save before it has ended. */
  const send = useCallback(
    (s: Stay) => {
      clearTimeout(s.timer);
      s.saving ??= save(s).finally(() => {
        s.saving = null;
        if (!s.open || !s.changed || s.id === null) return;
        const { id } = s;
        clearTimeout(s.idle);
        s.idle = setTimeout(() => {
          void flowsApi.keepFlowVersion(id, "idle").catch(() => {});
        }, IDLE_MS);
      });
      return s.saving;
    },
    [save],
  );

  const flush = useCallback(async () => {
    const s = stay.current;
    if (s.waiting || s.saving) await send(s);
  }, [send]);

  const queue = useCallback(
    (s: Stay) => {
      s.waiting = true;
      clearTimeout(s.timer);
      s.timer = setTimeout(() => void send(s), SAVE_MS);
    },
    [send],
  );

  const edit = useCallback(
    (g: Graph, opts?: { save?: boolean }) => {
      const s = stay.current;
      setGraph(g);
      if (!s.saved) return;
      s.graph = g;
      if (opts?.save !== false) queue(s);
    },
    [queue],
  );

  const rename = useCallback(
    (name: string) => {
      const s = stay.current;
      if (!s.saved) return;
      s.name = name;
      setFlow((f) => (f ? { ...f, name } : f));
      queue(s);
    },
    [queue],
  );

  const show = useCallback(
    (f: Flow) => {
      const s = stay.current;
      clearTimeout(s.timer);
      s.waiting = false;
      put(s, f);
    },
    [put],
  );

  useEffect(() => {
    setFlow(null);
    setGraph(null);
    setFailed(false);
    const s = stayOn(id);
    stay.current = s;
    if (id === null) return;
    void load(s);
    const off = onServerEvent((ev) => {
      if (ev.kind !== "flow.changed") return;
      const b = ev.body as { flow_id?: number; deleted?: boolean };
      if (b.flow_id === id && !b.deleted) void load(s);
    });
    return () => {
      off();
      s.open = false;
      clearTimeout(s.idle);
      // leaving the canvas: save what is left, then keep a version
      void send(s)
        .then(() =>
          s.changed ? flowsApi.keepFlowVersion(id, "closed") : undefined,
        )
        .catch(() => {});
    };
  }, [id, load, send]);

  return { flow, graph, edit, rename, show, flush, failed, reload };
}
