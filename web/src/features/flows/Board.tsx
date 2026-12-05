import {
  type PointerEvent,
  type ReactNode,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { Bot } from "../../lib/api";
import type { StepState } from "../../lib/api/flowRuns";
import type { FlowNode, Graph, NodeId } from "../../lib/api/flows";
import { type CardText, cardText } from "./cardText";
import { Edges, edgeOf } from "./Edges";
import { FlowCard } from "./FlowCard";
import { reachable } from "./geometry";
import {
  dragTo,
  dropLink,
  type Gesture,
  type Selection,
  startLink,
  targetOf,
} from "./pointer";
import { clampZoom, toWorld, type View, zoomAt } from "./view";

export type Tool = "select" | "hand" | "pen" | "sticky" | "shape" | "text";

/**
 * The surface: a dotted board that pans and zooms with one CSS transform
 * (FR-wf-1, NFR-wf-1), the cards and lines on it, and the pointer: drag the
 * empty board (or anything with the hand tool) to pan, Ctrl/⌘ + wheel or a
 * pinch to zoom, drag a card to move it, drag from a card's dot to draw a line.
 */
export function Board({
  graph,
  edit,
  bots,
  view,
  setView,
  setSize,
  sel,
  select,
  tool,
  states,
  hits,
  press,
  children,
}: {
  graph: Graph;
  edit: (g: Graph, opts?: { save?: boolean }) => void;
  bots: Bot[];
  view: View;
  setView: (v: View | ((v: View) => View)) => void;
  setSize: (s: { w: number; h: number }) => void;
  sel: Selection;
  select: (s: Selection) => void;
  tool: Tool;
  states: Map<NodeId, StepState>;
  hits?: Set<NodeId>;
  /** A press on the empty board with a drawing tool (the notes take it). */
  press?: (
    e: PointerEvent<HTMLDivElement>,
    world: { x: number; y: number },
  ) => boolean;
  /** The notes, drawn in the same moving layer. */
  children?: ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [gest, setGest] = useState<Gesture | null>(null);
  const live = useRef(graph);
  live.current = graph;

  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const ro = new ResizeObserver(() =>
      setSize({ w: el.clientWidth, h: el.clientHeight }),
    );
    ro.observe(el);
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      const r = el.getBoundingClientRect();
      const at = { x: e.clientX - r.left, y: e.clientY - r.top };
      if (e.ctrlKey || e.metaKey)
        setView((v) =>
          zoomAt(v, clampZoom(v.z * Math.exp(-e.deltaY * 0.01)), at),
        );
      else setView((v) => ({ ...v, x: v.x - e.deltaX, y: v.y - e.deltaY }));
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => {
      ro.disconnect();
      el.removeEventListener("wheel", wheel);
    };
  }, [setSize, setView]);

  const local = (e: PointerEvent) => {
    const r = box.current?.getBoundingClientRect();
    return { x: e.clientX - (r?.left ?? 0), y: e.clientY - (r?.top ?? 0) };
  };

  const down = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 && e.button !== 1) return;
    const screen = local(e);
    const world = toWorld(view, screen);
    const tg = targetOf(e.target as Element);
    const pan = (): Gesture => ({ kind: "pan", from: screen, view });
    let g: Gesture | null = null;
    if (e.button === 1 || tool === "hand") g = pan();
    else if (tg.kind === "port") g = startLink(graph, tg.card, tg.port, world);
    else if (tg.kind === "card") {
      select({ kind: "card", id: tg.id });
      const n = graph.nodes.find((x) => x.id === tg.id);
      if (n && tool === "select")
        g = {
          kind: "card",
          id: n.id,
          from: screen,
          start: { x: n.x, y: n.y },
          moved: false,
        };
    } else if (tg.kind === "edge") {
      const edge = edgeOf(graph, tg.key);
      select(edge ? { kind: "edge", edge } : null);
    } else if (tg.kind === "note") {
      if (press?.(e, world)) return;
    } else if (press?.(e, world)) return;
    else {
      select(null);
      g = pan();
    }
    if (!g) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    setGest(g);
  };

  const move = (e: PointerEvent<HTMLDivElement>) => {
    if (!gest) return;
    const screen = local(e);
    const r = dragTo(gest, live.current, view, screen, toWorld(view, screen));
    setGest(r.gesture);
    if (r.view) setView(r.view);
    if (r.graph) edit(r.graph, { save: false });
  };

  const up = (e: PointerEvent<HTMLDivElement>) => {
    if (!gest) return;
    setGest(null);
    if (gest.kind === "card" && gest.moved) edit(live.current);
    if (gest.kind === "link") {
      const to = targetOf(document.elementFromPoint(e.clientX, e.clientY));
      const next = dropLink(gest, live.current, to);
      if (next) edit(next);
    }
  };

  const reach = useMemo(() => reachable(graph), [graph]);
  // the same text object for an unchanged card, so a drag redraws one card
  const cache = useRef<{ bots: Bot[]; texts: WeakMap<FlowNode, CardText> }>({
    bots,
    texts: new WeakMap(),
  });
  if (cache.current.bots !== bots)
    cache.current = { bots, texts: new WeakMap() };
  const texts = cache.current.texts;
  const textOf = (n: FlowNode) => {
    let got = texts.get(n);
    if (!got) {
      got = cardText(n, bots);
      texts.set(n, got);
    }
    return got;
  };
  const selCard = sel?.kind === "card" ? sel.id : null;
  const dot = 20 * view.z;
  return (
    <div
      ref={box}
      className={`fl-board tool-${tool}${gest?.kind === "pan" ? " panning" : ""}`}
      style={{
        backgroundSize: `${dot}px ${dot}px`,
        backgroundPosition: `${view.x}px ${view.y}px`,
      }}
      onPointerDown={down}
      onPointerMove={move}
      onPointerUp={up}
      onPointerCancel={() => setGest(null)}
    >
      <div
        className="fl-world"
        style={{
          transform: `translate(${view.x}px, ${view.y}px) scale(${view.z})`,
        }}
      >
        {children}
        <Edges
          graph={graph}
          selected={sel?.kind === "edge" ? sel.edge : null}
          dragging={gest?.kind === "link" ? { a: gest.a, b: gest.b } : null}
        />
        {graph.nodes.map((n) => (
          <FlowCard
            key={n.id}
            node={n}
            text={textOf(n)}
            bots={bots}
            selected={selCard === n.id}
            faded={!reach.has(n.id)}
            state={states.get(n.id)}
            hit={hits?.has(n.id)}
          />
        ))}
      </div>
    </div>
  );
}
