import { Pencil, Square, StickyNote, Type } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import { api, type Bot, type Provider } from "../../lib/api";
import type { StepState } from "../../lib/api/flowRuns";
import type { CardType, Graph, NodeId } from "../../lib/api/flows";
import { isEscape } from "../../lib/ime";
import { ZoomBar } from "../../ui/ZoomBar";
import { Board, type NoteState, type Tool } from "./Board";
import { CARD_H, CARD_W, graphBounds } from "./geometry";
import {
  addCard,
  patchNote,
  removeEdge,
  removeIds,
  setTrigger,
} from "./graphEdit";
import { Minimap } from "./Minimap";
import { NodePalette } from "./NodePalette";
import { HALF_CARD, type Selection } from "./pointer";
import type { StepChat } from "./runView";
import { SearchBar } from "./SearchBar";
import { Side } from "./Side";
import type { Match } from "./search";
import { ToolButton, Toolbar } from "./Toolbar";
import type { TriggerOn } from "./triggers";
import { centerOn, fitView, type View, zoomAt } from "./view";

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

/** The room left of the settings panel, where a new card must be seen. */
const PANEL = 360;

/** The view moved so card `n` sits in the free part of the screen (left of `panel`), if it is not there yet. */
export function inSight(
  v: View,
  n: { x: number; y: number },
  size: { w: number; h: number },
  panel = PANEL,
): View {
  const free = { w: Math.max(size.w - panel, 200), h: size.h };
  const sx = n.x * v.z + v.x;
  const sy = n.y * v.z + v.y;
  const seen =
    sx >= 0 &&
    sy >= 64 &&
    sx + CARD_W * v.z <= free.w &&
    sy + CARD_H * v.z <= size.h - 80;
  return seen
    ? v
    : centerOn(v, { x: n.x + CARD_W / 2, y: n.y + CARD_H / 2 }, free);
}

/** The services a model card can ask directly (no external agents). */
function useApiProviders(): Provider[] {
  const [providers, setProviders] = useState<Provider[]>([]);
  useEffect(() => {
    api
      .providers()
      .then((ps) => setProviders(ps.filter((p) => p.mode === "api")))
      .catch(() => {});
  }, []);
  return providers;
}

/** The canvas of one workflow: the board and what floats on it. */
export function Canvas({
  flowId,
  graph,
  edit,
  bots,
  states,
  lit,
  chats,
  openChat,
}: {
  flowId: number;
  graph: Graph;
  edit: (g: Graph, opts?: { save?: boolean }) => void;
  bots: Bot[];
  states: Map<NodeId, StepState>;
  /** What a Bot just changed: lit, and brought into view (FR-wf-22). */
  lit?: Set<NodeId>;
  /** Each card's conversation in the run on screen, and opening one beside the canvas. */
  chats?: Map<NodeId, StepChat>;
  openChat?: (c: StepChat) => void;
}) {
  const t = useT();
  const [view, setView] = useState<View>({ x: 0, y: 0, z: 1 });
  const [size, setSize] = useState({ w: 0, h: 0 });
  const [sel, setSel] = useState<Selection>(null);
  const [tool, setTool] = useState<Tool>("select");
  const [fitted, setFitted] = useState<number | null>(null);
  const [editing, setEditing] = useState<NodeId | null>(null);
  const [hits, setHits] = useState<Set<NodeId>>(new Set());
  const providers = useApiProviders();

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

  // what a Bot changed off the screen: everything comes into view, once per change, as soon as
  // the new picture holding it has arrived (the lit event comes before the reloaded picture)
  const now = useRef({ view, size, fitAll });
  now.current = { view, size, fitAll };
  const done = useRef<Set<NodeId> | null>(null);
  useEffect(() => {
    const { view: v, size: sz, fitAll: refit } = now.current;
    if (!lit?.size || sz.w === 0 || done.current === lit) return;
    const here = graph.nodes.filter((n) => lit.has(n.id));
    const notes = graph.notes.filter((n) => lit.has(n.id)).length;
    if (here.length + notes < lit.size) return;
    done.current = lit;
    if (here.some((n) => inSight(v, n, sz) !== v)) refit();
  }, [lit, graph]);

  // the card whose conversation just opened beside the canvas stays in sight once the canvas narrows
  const [watched, setWatched] = useState<NodeId | null>(null);
  const nodes = useRef(graph.nodes);
  nodes.current = graph.nodes;
  useEffect(() => {
    const n = nodes.current.find((x) => x.id === watched);
    if (!n || size.w === 0) return;
    // no settings panel opens for a watched card
    setView((v) => inSight(v, n, size, 0));
  }, [watched, size]);
  const watch = useCallback(
    (c: StepChat, card: NodeId) => {
      setSel(null);
      setWatched(card);
      openChat?.(c);
    },
    [openChat],
  );

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (typing(e.target)) return;
      if (isEscape(e)) setSel(null);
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
  const selNode =
    sel?.kind === "card"
      ? (graph.nodes.find((n) => n.id === sel.id) ?? null)
      : null;

  // FR-wf-3: behind the selected card with a line, or in the middle of the screen
  const add = (kind: CardType, on?: TriggerOn) => {
    if (kind === "trigger") {
      const tr = graph.nodes.find((n) => n.type === "trigger");
      if (!tr) return;
      // the one trigger changes its kind of start (FR-wf-4)
      edit(setTrigger(graph, tr.id, on ?? "manual"));
      setSel({ kind: "card", id: tr.id });
      return;
    }
    const mid = {
      x: (center.x - view.x) / view.z - HALF_CARD.x,
      y: (center.y - view.y) / view.z - HALF_CARD.y,
    };
    const p = providers[0];
    const d = {
      bot: bots.find((b) => b.kind === "bot")?.id ?? 0,
      model: p ? { provider_id: p.id, model: p.models[0] ?? "" } : null,
    };
    const r = addCard(graph, kind, d, selNode, mid);
    edit(r.graph);
    const n = r.graph.nodes.find((x) => x.id === r.id);
    if (n) setView((v) => inSight(v, n, size));
    setTool("select");
    setSel({ kind: "card", id: r.id });
  };

  const notes: NoteState = {
    author: t("flows.note.you"),
    editing,
    setEditing,
    setText: (id, text) => edit(patchNote(graph, id, { text })),
    drawn: () => setTool("select"),
  };

  // FR-wf-1: the match in the middle of the screen, selected
  const showMatch = (m: Match | null, all: Match[]) => {
    setHits(new Set(all.map((x) => x.id)));
    if (!m) return;
    setView((v) => centerOn(v, m.center, size));
    setSel({ kind: m.kind, id: m.id });
  };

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
        hits={hits}
        lit={lit}
        notes={notes}
        chats={chats}
        openChat={openChat ? watch : undefined}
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
      <Toolbar tool={tool} pick={setTool}>
        <span className="fl-sep" />
        <ToolButton tool="pen" icon={Pencil} current={tool} pick={setTool} />
        <ToolButton
          tool="sticky"
          icon={StickyNote}
          current={tool}
          pick={setTool}
        />
        <ToolButton tool="shape" icon={Square} current={tool} pick={setTool} />
        <ToolButton tool="text" icon={Type} current={tool} pick={setTool} />
        <span className="fl-sep" />
        <SearchBar graph={graph} bots={bots} show={showMatch} />
        <span className="fl-sep" />
        <NodePalette add={add} />
      </Toolbar>
      <Side
        flowId={flowId}
        graph={graph}
        edit={edit}
        sel={sel}
        select={setSel}
        bots={bots}
        providers={providers}
      />
    </div>
  );
}
