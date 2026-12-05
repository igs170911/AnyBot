import type { Graph, NodeId } from "../../lib/api/flows";
import type { Tool } from "./Board";
import { edgeOf } from "./Edges";
import type { Pt } from "./geometry";
import { placeNote } from "./noteDraw";
import {
  type Gesture,
  type Selection,
  startLink,
  type Target,
} from "./pointer";
import type { View } from "./view";

/** What a press starts: a gesture, a new selection, a note put down. */
export type Pressed = {
  gesture?: Gesture;
  select?: Selection;
  /** A sticky note or words were put down: the new picture and the note to edit. */
  placed?: { graph: Graph; id: NodeId };
};

/** Decide what a press on the board does, from the tool and what is under the pointer. */
export function pressOn(
  tg: Target,
  o: {
    graph: Graph;
    tool: Tool;
    view: View;
    screen: Pt;
    world: Pt;
    middle: boolean;
    author: string;
  },
): Pressed {
  const { graph, tool, screen, world } = o;
  const pan: Gesture = { kind: "pan", from: screen, view: o.view };
  if (o.middle || tool === "hand") return { gesture: pan };
  if (tool === "pen")
    return { gesture: { kind: "pen", points: [world] }, select: null };
  if (tool === "shape")
    return { gesture: { kind: "shape", a: world, b: world }, select: null };
  if (tool === "sticky" || tool === "text") {
    const placed = placeNote(graph, tool, world, o.author);
    return { placed, select: { kind: "note", id: placed.id } };
  }
  // the board opens the conversation; the selection stays
  if (tg.kind === "step") return {};
  if (tg.kind === "port")
    return { gesture: startLink(graph, tg.card, tg.port, world) ?? undefined };
  if (tg.kind === "card" || tg.kind === "note") {
    const list = tg.kind === "card" ? graph.nodes : graph.notes;
    const n = list.find((x) => x.id === tg.id);
    const select: Selection = { kind: tg.kind, id: tg.id };
    if (!n) return { select };
    return {
      select,
      gesture: {
        kind: tg.kind,
        id: n.id,
        from: screen,
        start: { x: n.x, y: n.y },
        moved: false,
      },
    };
  }
  if (tg.kind === "edge") {
    const edge = edgeOf(graph, tg.key);
    return { select: edge ? { kind: "edge", edge } : null };
  }
  return { select: null, gesture: pan };
}
