import { memo, type PointerEvent } from "react";
import { useT } from "../../i18n";
import type { Graph } from "../../lib/api/flows";
import { type Box, CARD_H, CARD_W, graphBounds, type Pt } from "./geometry";
import { toWorld, type View } from "./view";

export const MAP_W = 160;
export const MAP_H = 100;

/** The box the minimap shows: everything, and the part on screen. */
export function mapBox(g: Graph, v: View, size: { w: number; h: number }): Box {
  const tl = toWorld(v, { x: 0, y: 0 });
  const br = toWorld(v, { x: size.w, y: size.h });
  const b = graphBounds(g) ?? { x: tl.x, y: tl.y, w: 0, h: 0 };
  const x = Math.min(b.x, tl.x);
  const y = Math.min(b.y, tl.y);
  const w = Math.max(b.x + b.w, br.x) - x;
  const h = Math.max(b.y + b.h, br.y) - y;
  return { x, y, w: Math.max(w, 1), h: Math.max(h, 1) };
}

/** The canvas point a click on the minimap at (`mx`, `my`) means. */
export function mapToWorld(box: Box, mx: number, my: number): Pt {
  const s = Math.min(MAP_W / box.w, MAP_H / box.h);
  return { x: box.x + mx / s, y: box.y + my / s };
}

/**
 * The notes and cards at their places on the canvas: the minimap scales and moves them as one, so a pan
 * or a zoom changes one attribute, not one per card (NFR-wf-1). A note is never thinner than 2 px (its
 * outline does not scale).
 */
const Shapes = memo(function Shapes({ graph }: { graph: Graph }) {
  return (
    <>
      {graph.notes.map((n) => (
        <rect
          key={n.id}
          className="fl-map-note"
          x={n.x}
          y={n.y}
          width={n.w}
          height={n.h}
        />
      ))}
      {graph.nodes.map((n) => (
        <rect
          key={n.id}
          className="fl-map-card"
          x={n.x}
          y={n.y}
          width={CARD_W}
          height={CARD_H}
        />
      ))}
    </>
  );
});

/** Bottom left: the whole canvas small, the screen as a frame; click or drag to go there. */
export function Minimap({
  graph,
  view,
  size,
  goTo,
}: {
  graph: Graph;
  view: View;
  size: { w: number; h: number };
  goTo: (p: Pt) => void;
}) {
  const t = useT();
  const box = mapBox(graph, view, size);
  const s = Math.min(MAP_W / box.w, MAP_H / box.h);
  const at = (x: number, y: number) => ({
    x: (x - box.x) * s,
    y: (y - box.y) * s,
  });
  const tl = at(...xy(toWorld(view, { x: 0, y: 0 })));
  const move = (e: PointerEvent<SVGSVGElement>) => {
    if (e.buttons !== 1 && e.type !== "pointerdown") return;
    const r = e.currentTarget.getBoundingClientRect();
    goTo(mapToWorld(box, e.clientX - r.left, e.clientY - r.top));
  };
  return (
    <svg
      className="fl-map"
      width={MAP_W}
      height={MAP_H}
      role="img"
      aria-label={t("flows.minimap")}
      onPointerDown={(e) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        move(e);
      }}
      onPointerMove={move}
    >
      <g transform={`scale(${s}) translate(${-box.x} ${-box.y})`}>
        <Shapes graph={graph} />
      </g>
      <rect
        className="fl-map-view"
        {...frame(tl.x, tl.y, (size.w / view.z) * s, (size.h / view.z) * s)}
      />
    </svg>
  );
}

const xy = (p: Pt): [number, number] => [p.x, p.y];

/** The screen's frame, kept inside the minimap so all four sides show. */
export function frame(x: number, y: number, w: number, h: number) {
  const x0 = Math.max(1, x);
  const y0 = Math.max(1, y);
  const x1 = Math.min(MAP_W - 1, x + w);
  const y1 = Math.min(MAP_H - 1, y + h);
  return {
    x: x0,
    y: y0,
    width: Math.max(0, x1 - x0),
    height: Math.max(0, y1 - y0),
  };
}
