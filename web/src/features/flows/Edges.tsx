import { memo } from "react";
import type { FlowEdge, Graph } from "../../lib/api/flows";
import { curve, edgePath, type Pt } from "./geometry";
import { sameEdge } from "./graphEdit";

const key = (e: FlowEdge) => `${e.from}-${e.to}-${e.port ?? "yes"}`;

/** The lines between cards, the selected one in the accent colour, and the one being dragged. */
export const Edges = memo(function Edges({
  graph,
  selected,
  dragging,
}: {
  graph: Graph;
  selected: FlowEdge | null;
  dragging: { a: Pt; b: Pt } | null;
}) {
  return (
    <svg className="fl-edges" aria-hidden="true">
      {graph.edges.map((e) => {
        const d = edgePath(graph, e);
        if (!d) return null;
        const sel = selected !== null && sameEdge(selected, e);
        return (
          <g
            key={key(e)}
            data-edge={key(e)}
            className={sel ? "fl-edge sel" : "fl-edge"}
          >
            <path className="fl-edge-hit" d={d} />
            <path className="fl-edge-line" d={d} />
          </g>
        );
      })}
      {dragging ? (
        <path className="fl-edge-line drag" d={curve(dragging.a, dragging.b)} />
      ) : null}
    </svg>
  );
});

/** The line a `data-edge` key names. */
export function edgeOf(graph: Graph, k: string): FlowEdge | null {
  return graph.edges.find((e) => key(e) === k) ?? null;
}
