import { describe, expect, it } from "vitest";
import { CARD_H, CARD_W, graphBounds, reachable } from "./geometry";
import { centerOn, clampZoom, fitView, toWorld, zoomAt } from "./view";

const node = (id: number, x: number, y: number, type = "prompt") =>
  ({ id, x, y, type, text: "" }) as never;

describe("canvas view", () => {
  // FR-wf-1
  it("zoom stays between 20% and 200% and keeps the point under the pointer", () => {
    expect(clampZoom(0.05)).toBe(0.2);
    expect(clampZoom(9)).toBe(2);
    const v = { x: 10, y: 20, z: 1 };
    const at = { x: 300, y: 200 };
    const before = toWorld(v, at);
    const after = zoomAt(v, 1.5, at);
    expect(after.z).toBe(1.5);
    expect(toWorld(after, at).x).toBeCloseTo(before.x);
    expect(toWorld(after, at).y).toBeCloseTo(before.y);
  });

  // FR-wf-1
  it("符合畫面 puts everything in view, never past 100%", () => {
    const g = {
      nodes: [node(1, 0, 0), node(2, 2000, 1000)],
      edges: [],
      notes: [],
    };
    const b = graphBounds(g);
    expect(b).toEqual({ x: 0, y: 0, w: 2000 + CARD_W, h: 1000 + CARD_H });
    const v = fitView(b, { w: 1200, h: 800 });
    expect(v.z).toBeLessThan(1);
    const tl = { x: v.x, y: v.y };
    expect(tl.x).toBeGreaterThanOrEqual(0);
    const small = fitView(graphBounds({ ...g, nodes: [node(1, 0, 0)] }), {
      w: 1200,
      h: 800,
    });
    expect(small.z).toBe(1);
    expect(fitView(null, { w: 100, h: 90 })).toEqual({ x: 50, y: 30, z: 1 });
    const c = centerOn(
      { x: 0, y: 0, z: 2 },
      { x: 10, y: 10 },
      { w: 100, h: 100 },
    );
    expect(c).toEqual({ x: 30, y: 30, z: 2 });
  });

  // FR-wf-13
  it("cards the trigger does not lead to are found to fade them", () => {
    const g = {
      nodes: [
        node(1, 0, 0, "trigger"),
        node(2, 0, 0),
        node(3, 0, 0),
        node(4, 0, 0),
      ],
      edges: [
        { from: 1, to: 2 },
        { from: 3, to: 4 },
      ],
      notes: [],
    };
    expect([...reachable(g)].sort()).toEqual([1, 2]);
  });
});
