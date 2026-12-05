import type { FlowEdge, Graph, NodeId, Port } from "../../lib/api/flows";
import { CARD_W, outPoint, type Pt } from "./geometry";
import { connect, moveCard } from "./graphEdit";
import { moveNote } from "./noteDraw";
import type { View } from "./view";

/** What the canvas has selected. */
export type Selection =
  | { kind: "card"; id: NodeId }
  | { kind: "note"; id: NodeId }
  | { kind: "edge"; edge: FlowEdge }
  | null;

/** What a press on the canvas started. */
export type Gesture =
  | { kind: "pan"; from: Pt; view: View }
  | { kind: "card"; id: NodeId; from: Pt; start: Pt; moved: boolean }
  | { kind: "link"; from: NodeId; port?: Port; a: Pt; b: Pt }
  | { kind: "note"; id: NodeId; from: Pt; start: Pt; moved: boolean }
  | { kind: "pen"; points: Pt[] }
  | { kind: "shape"; a: Pt; b: Pt };

/** Where a press landed, read from the data attributes under the pointer. */
export type Target =
  | { kind: "port"; card: NodeId; port: string }
  | { kind: "card"; id: NodeId }
  /** A card's state pill, which opens its conversation in the run. */
  | { kind: "step"; card: NodeId }
  | { kind: "note"; id: NodeId }
  | { kind: "edge"; key: string }
  | { kind: "empty" };

export function targetOf(el: Element | null): Target {
  const port = el?.closest("[data-port]");
  const card = el?.closest("[data-card]");
  if (port && card)
    return {
      kind: "port",
      card: Number(card.getAttribute("data-card")),
      port: port.getAttribute("data-port") ?? "out",
    };
  if (card && el?.closest("[data-step]"))
    return { kind: "step", card: Number(card.getAttribute("data-card")) };
  if (card) return { kind: "card", id: Number(card.getAttribute("data-card")) };
  const note = el?.closest("[data-note]");
  if (note) return { kind: "note", id: Number(note.getAttribute("data-note")) };
  const edge = el?.closest("[data-edge]");
  if (edge) return { kind: "edge", key: edge.getAttribute("data-edge") ?? "" };
  return { kind: "empty" };
}

/** Start dragging a line out of a card's dot. */
export function startLink(
  g: Graph,
  card: NodeId,
  port: string,
  at: Pt,
): Gesture | null {
  const n = g.nodes.find((x) => x.id === card);
  if (!n) return null;
  const p = port === "yes" || port === "no" ? port : undefined;
  const a = outPoint(n, p);
  return { kind: "link", from: card, port: p, a, b: at };
}

/** Moving the pointer by `d` (screen pixels) during a gesture. */
export function dragTo(
  gest: Gesture,
  g: Graph,
  v: View,
  screen: Pt,
  world: Pt,
): { gesture: Gesture; view?: View; graph?: Graph } {
  if (gest.kind === "pan")
    return {
      gesture: gest,
      view: {
        ...gest.view,
        x: gest.view.x + screen.x - gest.from.x,
        y: gest.view.y + screen.y - gest.from.y,
      },
    };
  if (gest.kind === "link" || gest.kind === "shape")
    return { gesture: { ...gest, b: world } };
  if (gest.kind === "pen")
    return { gesture: { ...gest, points: [...gest.points, world] } };
  const dx = (screen.x - gest.from.x) / v.z;
  const dy = (screen.y - gest.from.y) / v.z;
  const moved =
    gest.moved ||
    Math.hypot(screen.x - gest.from.x, screen.y - gest.from.y) > 3;
  if (!moved) return { gesture: gest };
  const to = { x: gest.start.x + dx, y: gest.start.y + dy };
  const graph =
    gest.kind === "card" ? moveCard(g, gest.id, to) : moveNote(g, gest.id, to);
  return { gesture: { ...gest, moved }, graph };
}

/** Letting go of a line over card `to`: the picture with the line, or null for none. */
export function dropLink(
  gest: Extract<Gesture, { kind: "link" }>,
  g: Graph,
  to: Target,
): Graph | null {
  const id =
    to.kind === "card" || to.kind === "port"
      ? to.kind === "card"
        ? to.id
        : to.card
      : null;
  if (id === null || id === gest.from) return null;
  const e: FlowEdge = gest.port
    ? { from: gest.from, to: id, port: gest.port }
    : { from: gest.from, to: id };
  return connect(g, e);
}

/** Half a card, for placing a new card so its middle is at a point. */
export const HALF_CARD = { x: CARD_W / 2, y: 48 };
