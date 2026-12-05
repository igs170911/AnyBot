import { describe, expect, it } from "vitest";
import type { Graph } from "../../lib/api/flows";
import { removeSelected } from "./Canvas";
import { mapBox, mapToWorld } from "./Minimap";
import { dragTo, dropLink, startLink, targetOf } from "./pointer";

const g: Graph = {
  nodes: [
    { id: 1, x: 0, y: 0, type: "trigger", on: "manual" },
    {
      id: 2,
      x: 400,
      y: 0,
      type: "check",
      judge: { by: "bot", bot: 1 },
      condition: "",
    },
    { id: 3, x: 800, y: 0, type: "approve", prompt: "" },
  ],
  edges: [{ from: 1, to: 2 }],
  notes: [],
};
const v = { x: 0, y: 0, z: 2 };

function el(html: string, pick: string): Element {
  const d = document.createElement("div");
  d.innerHTML = html;
  return d.querySelector(pick) as Element;
}

describe("canvas pointer", () => {
  it("reads what was pressed from the data attributes", () => {
    expect(
      targetOf(
        el(
          '<div data-card="2"><span data-port="no"><b>x</b></span></div>',
          "b",
        ),
      ),
    ).toEqual({
      kind: "port",
      card: 2,
      port: "no",
    });
    expect(targetOf(el('<div data-card="3"><i>x</i></div>', "i"))).toEqual({
      kind: "card",
      id: 3,
    });
    expect(targetOf(el('<div data-note="5"><i>x</i></div>', "i"))).toEqual({
      kind: "note",
      id: 5,
    });
    expect(
      targetOf(
        el('<svg><g data-edge="1-2-yes"><path></path></g></svg>', "path"),
      ),
    ).toEqual({
      kind: "edge",
      key: "1-2-yes",
    });
    expect(targetOf(null)).toEqual({ kind: "empty" });
  });

  // FR-wf-1
  it("dragging the board pans it; dragging a card moves it by the zoomed distance", () => {
    const pan = dragTo(
      { kind: "pan", from: { x: 10, y: 10 }, view: v },
      g,
      v,
      { x: 30, y: 15 },
      { x: 0, y: 0 },
    );
    expect(pan.view).toEqual({ x: 20, y: 5, z: 2 });
    const still = dragTo(
      {
        kind: "card",
        id: 3,
        from: { x: 0, y: 0 },
        start: { x: 800, y: 0 },
        moved: false,
      },
      g,
      v,
      { x: 1, y: 1 },
      { x: 0, y: 0 },
    );
    expect(still.graph).toBeUndefined();
    const moved = dragTo(
      {
        kind: "card",
        id: 3,
        from: { x: 0, y: 0 },
        start: { x: 800, y: 0 },
        moved: false,
      },
      g,
      v,
      { x: 40, y: 20 },
      { x: 0, y: 0 },
    );
    expect(moved.graph?.nodes[2]).toMatchObject({ x: 820, y: 10 });
  });

  // FR-wf-11
  it("a line from a condition's 否 dot lands on the card it is let go over", () => {
    const link = startLink(g, 2, "no", { x: 0, y: 0 });
    expect(link).toMatchObject({ kind: "link", from: 2, port: "no" });
    if (link?.kind !== "link") throw new Error("no link");
    const moved = dragTo(link, g, v, { x: 0, y: 0 }, { x: 700, y: 30 });
    expect(moved.gesture).toMatchObject({ b: { x: 700, y: 30 } });
    expect(dropLink(link, g, { kind: "card", id: 3 })?.edges).toContainEqual({
      from: 2,
      to: 3,
      port: "no",
    });
    expect(dropLink(link, g, { kind: "card", id: 2 })).toBeNull();
    expect(dropLink(link, g, { kind: "empty" })).toBeNull();
    const plain = startLink(g, 1, "out", { x: 0, y: 0 });
    if (plain?.kind !== "link") throw new Error("no link");
    expect(
      dropLink(plain, g, { kind: "port", card: 3, port: "out" })?.edges,
    ).toContainEqual({ from: 1, to: 3 });
    expect(startLink(g, 9, "out", { x: 0, y: 0 })).toBeNull();
  });

  // FR-wf-1, FR-wf-4
  it("Delete takes the selection away, never the trigger", () => {
    expect(removeSelected(g, { kind: "card", id: 1 })).toBeNull();
    expect(removeSelected(g, { kind: "card", id: 2 })?.edges).toEqual([]);
    expect(
      removeSelected(g, { kind: "edge", edge: { from: 1, to: 2 } })?.edges,
    ).toEqual([]);
    expect(removeSelected(g, null)).toBeNull();
  });

  // FR-wf-1
  it("the minimap covers the cards and the screen, and a click means a canvas point", () => {
    const box = mapBox(g, { x: 0, y: 0, z: 1 }, { w: 200, h: 100 });
    expect(box).toEqual({ x: 0, y: 0, w: 1040, h: 100 });
    const p = mapToWorld(box, 80, 0);
    expect(p.x).toBeCloseTo(520);
  });
});

describe("minimap frame", () => {
  it("keeps all four sides of the screen frame inside the map", async () => {
    const { frame } = await import("./Minimap");
    expect(frame(-10, -10, 500, 500)).toEqual({
      x: 1,
      y: 1,
      width: 158,
      height: 98,
    });
    expect(frame(10, 20, 30, 40)).toEqual({
      x: 10,
      y: 20,
      width: 30,
      height: 40,
    });
  });
});

describe("a new card is seen", () => {
  // FR-wf-3
  it("moves the view only when the new card is off the free part of the screen", async () => {
    const { inSight } = await import("./Canvas");
    const v = { x: 0, y: 0, z: 1 };
    const size = { w: 1200, h: 800 };
    expect(inSight(v, { x: 100, y: 100 }, size)).toBe(v);
    const moved = inSight(v, { x: 1000, y: 100 }, size);
    expect(moved.x).toBeLessThan(0);
  });
});
