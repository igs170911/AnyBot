import { describe, expect, it } from "vitest";
import type { Graph } from "../../lib/api/flows";
import { CARD_W } from "./geometry";
import {
  addCard,
  addNote,
  connect,
  duplicate,
  moveCard,
  newKind,
  nextId,
  patchCard,
  patchNote,
  removeEdge,
  removeIds,
} from "./graphEdit";

const d = { bot: 7, model: { provider_id: 2, model: "husky" } };
const base: Graph = {
  nodes: [{ id: 1, x: 0, y: 0, type: "trigger", on: "manual" }],
  edges: [],
  notes: [],
};

describe("editing the picture", () => {
  // FR-wf-3
  it("a new card goes behind the selected one with a line, below anything in the way", () => {
    const a = addCard(base, "bot", d, base.nodes[0], { x: 0, y: 0 });
    expect(a.id).toBe(2);
    expect(a.graph.edges).toEqual([{ from: 1, to: 2 }]);
    const n2 = a.graph.nodes[1];
    expect(n2).toMatchObject({ type: "bot", bot: 7, x: CARD_W + 80, y: 0 });
    const b = addCard(a.graph, "prompt", d, base.nodes[0], { x: 0, y: 0 });
    expect(b.graph.nodes[2].y).toBeGreaterThan(0);
    const loose = addCard(base, "approve", d, null, { x: 33.4, y: 50 });
    expect(loose.graph.edges).toEqual([]);
    expect(loose.graph.nodes[1]).toMatchObject({ x: 33, y: 50 });
  });

  it("every kind starts with its fields", () => {
    for (const t of [
      "trigger",
      "prompt",
      "material",
      "bot",
      "model",
      "check",
      "approve",
      "output",
    ] as const)
      expect(newKind(t, d).type).toBe(t);
    expect(newKind("model", { bot: 0, model: null })).toMatchObject({
      provider_id: 0,
      model: "",
    });
    expect(newKind("check", d)).toMatchObject({ judge: { by: "bot", bot: 7 } });
  });

  // FR-wf-4
  it("the trigger stays; other cards go with their lines", () => {
    const g = addCard(base, "prompt", d, base.nodes[0], { x: 0, y: 0 }).graph;
    expect(removeIds(g, [1]).nodes).toHaveLength(2);
    const left = removeIds(g, [2]);
    expect(left.nodes.map((n) => n.id)).toEqual([1]);
    expect(left.edges).toEqual([]);
    expect(duplicate(g, 1)).toBeNull();
    const dup = duplicate(g, 2);
    expect(dup?.graph.nodes).toHaveLength(3);
    expect(dup?.graph.edges).toHaveLength(1);
  });

  it("lines, moves, patches and notes", () => {
    const g = addCard(base, "check", d, null, { x: 0, y: 0 }).graph;
    const c = connect(g, { from: 2, to: 1, port: "no" });
    expect(c.edges).toHaveLength(1);
    expect(removeEdge(c, { from: 2, to: 1, port: "no" }).edges).toEqual([]);
    expect(removeEdge(c, { from: 2, to: 1 }).edges).toHaveLength(1);
    expect(moveCard(g, 2, { x: 4.6, y: 5 }).nodes[1]).toMatchObject({
      x: 5,
      y: 5,
    });
    expect(
      patchCard(g, 2, { condition: "有連結" } as never).nodes[1],
    ).toMatchObject({ condition: "有連結" });
    const n = addNote(g, {
      kind: "sticky",
      x: 0,
      y: 0,
      w: 10,
      h: 10,
      text: "",
      color: "yellow",
      author: "你",
      points: [],
    });
    expect(n.id).toBe(3);
    expect(nextId(n.graph)).toBe(4);
    expect(patchNote(n.graph, 3, { text: "週末" }).notes[0].text).toBe("週末");
    expect(removeIds(n.graph, [3]).notes).toEqual([]);
  });
});
