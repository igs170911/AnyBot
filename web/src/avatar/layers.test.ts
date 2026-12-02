import { describe, expect, it } from "vitest";
import { ITEMS, type Slot } from "./items";
import { bodyCells, eyeCells, H, OX, SHAPES, sprite, W } from "./pix";

const xy = (k: string) => k.split(",").map(Number) as [number, number];

function itemCells(shape: (typeof SHAPES)[number], slot: Slot, item: string) {
  const plain = new Map(
    sprite({ shape, color: "#7fc8ff" }).map((c) => [`${c.x},${c.y}`, c.fill]),
  );
  const worn = sprite({
    shape,
    color: "#7fc8ff",
    face: {
      shape,
      accessory: null,
      color: "#7fc8ff",
      worn: { [slot]: { item, c1: "#ff0000", c2: "#00ff00" } },
    },
  });
  return worn.filter((c) => plain.get(`${c.x},${c.y}`) !== c.fill);
}

describe("layer anchoring", () => {
  it("every_item_draws_inside_the_canvas_on_every_shape", () => {
    for (const shape of SHAPES) {
      for (const it of ITEMS) {
        const cells = itemCells(shape, it.slot, it.id);
        expect(cells.length, `${it.id} on ${shape}`).toBeGreaterThan(0);
        for (const c of cells) {
          expect(
            c.x >= 0 && c.x < W && c.y >= 0 && c.y < H,
            `${it.id}/${shape}`,
          ).toBe(true);
        }
      }
    }
  });

  it("hats_sit_above_the_eyes_and_hand_items_beside_the_body", () => {
    for (const shape of SHAPES) {
      const eyeTop = Math.min(...eyeCells(shape).map((e) => e.y));
      const body = bodyCells(shape);
      const right = Math.max(...[...body].map((k) => xy(k)[0]));
      for (const it of ITEMS.filter((i) => !i.legacy && i.slot === "head")) {
        const cells = itemCells(shape, "head", it.id);
        expect(
          Math.max(...cells.map((c) => c.y)),
          `${it.id}/${shape}`,
        ).toBeLessThan(eyeTop);
      }
      for (const it of ITEMS.filter((i) => i.slot === "hand")) {
        const cells = itemCells(shape, "hand", it.id);
        // most of a held item is outside the body, to its right
        const outside = cells.filter((c) => c.x > right).length;
        expect(outside, `${it.id}/${shape}`).toBeGreaterThan(cells.length / 2);
      }
      for (const it of ITEMS.filter((i) => i.slot === "back")) {
        for (const c of itemCells(shape, "back", it.id)) {
          expect(body.has(`${c.x},${c.y}`), `${it.id}/${shape}`).toBe(false);
        }
      }
    }
  });

  it("clipped_face_items_stay_on_the_body", () => {
    for (const shape of SHAPES) {
      const body = bodyCells(shape);
      for (const it of ITEMS.filter((i) => i.clip)) {
        for (const c of itemCells(shape, "face", it.id)) {
          expect(body.has(`${c.x},${c.y}`), `${it.id}/${shape}`).toBe(true);
        }
      }
    }
  });

  it("translucent_body_and_hidden_items", () => {
    const base = { shape: "blob", accessory: null, color: "#00e5ff" };
    const cells = sprite({
      shape: "blob",
      color: "#00e5ff",
      face: { ...base, alpha: 55, worn: { head: { item: "pom", hide: true } } },
    });
    expect(cells.some((c) => c.a === 0.55)).toBe(true);
    expect(cells.some((c) => c.y < 10)).toBe(false);
    expect(OX).toBe(8);
  });
});
