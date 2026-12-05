import { useCallback, useEffect, useState } from "react";
import type { Bot } from "../../lib/api";
import type { StepState } from "../../lib/api/flowRuns";
import type { Graph, NodeId } from "../../lib/api/flows";
import { Board, type Tool } from "./Board";
import { graphBounds } from "./geometry";
import { removeEdge, removeIds } from "./graphEdit";
import { Minimap } from "./Minimap";
import type { Selection } from "./pointer";
import { Toolbar } from "./Toolbar";
import { centerOn, fitView, type View, zoomAt } from "./view";
import { ZoomBar } from "./ZoomBar";

const typing = (el: EventTarget | null) =>
  el instanceof HTMLElement &&
  (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName));

/** Delete takes the selection away (the trigger stays, FR-wf-1, 4). */
export function removeSelected(g: Graph, sel: Selection): Graph | null {
  if (!sel) return null;
  if (sel.kind === "edge") return removeEdge(g, sel.edge);
  const next = removeIds(g, [sel.id]);
  return next.nodes.length === g.nodes.length &&
    next.notes.length === g.notes.length
    ? null
    : next;
}

/** The canvas of one workflow: the board and what floats on it. */
export function Canvas({
  flowId,
  graph,
  edit,
  bots,
  states,
}: {
  flowId: number;
  graph: Graph;
  edit: (g: Graph, opts?: { save?: boolean }) => void;
  bots: Bot[];
  states: Map<NodeId, StepState>;
}) {
  const [view, setView] = useState<View>({ x: 0, y: 0, z: 1 });
  const [size, setSize] = useState({ w: 0, h: 0 });
  const [sel, setSel] = useState<Selection>(null);
  const [tool, setTool] = useState<Tool>("select");
  const [fitted, setFitted] = useState<number | null>(null);

  const fitAll = useCallback(
    () => setView(fitView(graphBounds(graph), size)),
    [graph, size],
  );
  // a workflow opens with everything in view
  useEffect(() => {
    if (size.w === 0 || fitted === flowId) return;
    setFitted(flowId);
    setSel(null);
    fitAll();
  }, [flowId, size, fitted, fitAll]);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (typing(e.target)) return;
      if (e.key === "Escape") setSel(null);
      if (e.key !== "Delete" && e.key !== "Backspace") return;
      const next = removeSelected(graph, sel);
      if (!next) return;
      e.preventDefault();
      setSel(null);
      edit(next);
    };
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [graph, sel, edit]);

  const center = { x: size.w / 2, y: size.h / 2 };
  return (
    <div className="fl-stage">
      <Board
        graph={graph}
        edit={edit}
        bots={bots}
        view={view}
        setView={setView}
        setSize={setSize}
        sel={sel}
        select={setSel}
        tool={tool}
        states={states}
      />
      <div className="fl-corner">
        <ZoomBar
          z={view.z}
          zoom={(f) => setView((v) => zoomAt(v, v.z * f, center))}
          fit={fitAll}
        />
        <Minimap
          graph={graph}
          view={view}
          size={size}
          goTo={(p) => setView((v) => centerOn(v, p, size))}
        />
      </div>
      <Toolbar tool={tool} pick={setTool} />
    </div>
  );
}
