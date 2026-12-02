import { describe, expect, it } from "vitest";
import golden from "./legacy.golden.json";
import { ACCESSORIES, SHAPES, STATES, sprite, VIEW } from "./pix";

function fnv(s: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h.toString(16);
}

describe("first-version faces", () => {
  it("old_faces_render_identically", () => {
    const want = golden as Record<string, string>;
    let n = 0;
    for (const shape of SHAPES) {
      for (const accessory of [null, ...ACCESSORIES]) {
        for (const state of STATES) {
          for (const blush of [false, true]) {
            const cells = sprite({
              shape,
              color: "#7fc8ff",
              accessory,
              state,
              blush,
            })
              // the canvas grew by 3 cells to the left and top; the old window is VIEW
              .filter((c) => c.x >= VIEW.x && c.y >= VIEW.y)
              .map((c) => `${c.x - VIEW.x},${c.y - VIEW.y},${c.fill}`)
              .sort()
              .join(";");
            const k = `${shape}|${accessory}|${state}|${blush}`;
            expect(fnv(cells), k).toBe(want[k]);
            n++;
          }
        }
      }
    }
    expect(n).toBe(Object.keys(want).length);
  });
});
