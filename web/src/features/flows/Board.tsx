import {
  type PointerEvent,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import type { StepState } from "../../lib/api/flowRuns";
import type { FlowNode, Graph, NodeId } from "../../lib/api/flows";
import { pressOn } from "./boardPress";
import { type CardText, cardText } from "./cardText";
import { Edges } from "./Edges";
import { FlowCard } from "./FlowCard";
import { reachable } from "./geometry";
import { Notes } from "./Notes";
import { penNote, shapeNote, strokePoints } from "./noteDraw";
import {
  dragTo,
  dropLink,
  type Gesture,
  type Selection,
  targetOf,
} from "./pointer";
import type { StepChat } from "./runView";
import { clampZoom, toWorld, type View, zoomAt } from "./view";

export type Tool = "select" | "hand" | "pen" | "sticky" | "shape" | "text";

/** What the board is told about notes: who is putting them down, which one is being written in. */
export type NoteState = {
  author: string;
  editing: NodeId | null;
  setEditing: (id: NodeId | null) => void;
  setText: (id: NodeId, text: string) => void;
  /** A note was drawn or put down: go back to 選取. */
  drawn: () => void;
};

function Preview({ gest }: { gest: Gesture | null }) {
  if (gest?.kind === "pen")
    return (
      <svg className="fl-note pen" overflow="visible" aria-hidden="true">
        <polyline
          points={strokePoints(gest.points.map((p) => [p.x, p.y]))}
          style={{ stroke: "var(--ink)" }}
        />
      </svg>
    );
  if (gest?.kind === "shape") {
    const x = Math.min(gest.a.x, gest.b.x);
    const y = Math.min(gest.a.y, gest.b.y);
    const style = {
      transform: `translate(${x}px, ${y}px)`,
      width: Math.abs(gest.b.x - gest.a.x),
      height: Math.abs(gest.b.y - gest.a.y),
    };
    return <div className="fl-note shape" style={style} aria-hidden="true" />;
  }
  return null;
}

/**
 * The surface: a dotted board that pans and zooms with one CSS transform
 * (FR-wf-1, NFR-wf-1), the notes, lines and cards on it, and the pointer:
 * drag the empty board (or anything with the hand tool) to pan, Ctrl/⌘ +
 * wheel or a pinch to zoom, drag a card or note to move it, drag from a
 * card's dot to draw a line, draw with the pen and shape tools, click to put
 * down a sticky note or words (FR-wf-14), double-click a note to write in it.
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
  lit,
  notes,
  chats,
  openChat,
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
  /** What a Bot just changed (FR-wf-22). */
  lit?: Set<NodeId>;
  notes: NoteState;
  /** Each card's conversation in the run on screen. */
  chats?: Map<NodeId, StepChat>;
  /** Open a card's conversation beside the canvas: from its pill, or a click on a working card. */
  openChat?: (c: StepChat, card: NodeId) => void;
}) {
  const t = useT();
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
      if (e.target instanceof HTMLTextAreaElement) return;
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
    const tg = targetOf(e.target as Element);
    if (tg.kind === "step" && e.button === 0) {
      const talk = chats?.get(tg.card);
      if (talk && openChat) openChat(talk, tg.card);
    }
    // a working card is watched, not edited: no settings panel over it
    const watch =
      tg.kind === "card" &&
      states.get(tg.id) === "running" &&
      chats?.has(tg.id);
    const p = pressOn(tg, {
      graph,
      tool,
      view,
      screen,
      world: toWorld(view, screen),
      middle: e.button === 1,
      author: notes.author,
    });
    if (p.select !== undefined && !watch) select(p.select);
    if (p.placed) {
      edit(p.placed.graph);
      notes.setEditing(p.placed.id);
      notes.drawn();
      e.preventDefault();
    }
    if (!p.gesture) return;
    // no text gets selected while dragging
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    setGest(p.gesture);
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
    const g = live.current;
    if ((gest.kind === "card" || gest.kind === "note") && gest.moved) edit(g);
    // a click (no drag) on a card whose Bot is working shows that conversation too
    const working =
      gest.kind === "card" && !gest.moved && states.get(gest.id) === "running"
        ? chats?.get(gest.id)
        : undefined;
    if (working && openChat && gest.kind === "card") openChat(working, gest.id);
    if (gest.kind === "link") {
      const next = dropLink(
        gest,
        g,
        targetOf(document.elementFromPoint(e.clientX, e.clientY)),
      );
      if (next) edit(next);
    }
    const drawn =
      gest.kind === "pen"
        ? penNote(g, gest.points)
        : gest.kind === "shape"
          ? shapeNote(g, gest.a, gest.b)
          : null;
    if (drawn) {
      edit(drawn.graph);
      select({ kind: "note", id: drawn.id });
      notes.drawn();
    }
  };

  const dbl = (e: React.MouseEvent) => {
    const tg = targetOf(e.target as Element);
    const n =
      tg.kind === "note" ? graph.notes.find((x) => x.id === tg.id) : null;
    if (n && (n.kind === "sticky" || n.kind === "text")) notes.setEditing(n.id);
  };

  const reach = useMemo(() => reachable(graph), [graph]);
  // the same functions on every draw, so a pan or a zoom redraws no note (NFR-wf-1)
  const noteNow = useRef(notes);
  noteNow.current = notes;
  const setNoteText = useCallback(
    (id: NodeId, text: string) => noteNow.current.setText(id, text),
    [],
  );
  const doneNote = useCallback(() => noteNow.current.setEditing(null), []);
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
      onDoubleClick={dbl}
      role="application"
      aria-label={t("flows.canvas")}
    >
      <div
        className="fl-world"
        style={{
          transform: `translate(${view.x}px, ${view.y}px) scale(${view.z})`,
        }}
      >
        <Notes
          notes={graph.notes}
          selected={sel?.kind === "note" ? sel.id : null}
          editing={notes.editing}
          hits={hits}
          lit={lit}
          setText={setNoteText}
          done={doneNote}
        />
        <Preview gest={gest} />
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
            lit={lit?.has(n.id)}
            talk={chats?.has(n.id)}
          />
        ))}
      </div>
    </div>
  );
}
