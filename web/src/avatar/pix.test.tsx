import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { PixelBot } from "./PixelBot";
import {
  ACCESSORIES,
  bodyCells,
  eyeCells,
  SHAPES,
  STATES,
  sprite,
} from "./pix";

describe("avatar", () => {
  it("avatar_renders_all_shapes", () => {
    for (const shape of SHAPES) {
      for (const accessory of [null, ...ACCESSORIES.slice(0, 4)]) {
        for (const state of STATES) {
          const html = renderToStaticMarkup(
            <PixelBot
              shape={shape}
              color="#c06244"
              accessory={accessory}
              state={state}
            />,
          );
          expect(html).toContain("<svg");
          expect(html).toContain('shape-rendering="crispEdges"');
          expect(html).toContain("<rect");
        }
      }
      const body = bodyCells(shape);
      expect(body.size).toBeGreaterThan(40);
      for (const e of eyeCells(shape)) {
        expect(body.has(`${e.x},${e.y}`), `${shape} eye at ${e.x},${e.y}`).toBe(
          true,
        );
      }
    }
  });

  it("avatar_every_accessory_and_state_draws_something", () => {
    const base = { shape: "blob", color: "#c06244" } as const;
    const plain = JSON.stringify(sprite(base));
    for (const accessory of ACCESSORIES) {
      expect(JSON.stringify(sprite({ ...base, accessory }))).not.toBe(plain);
    }
    for (const state of STATES.filter((s) => s !== "idle")) {
      expect(JSON.stringify(sprite({ ...base, state }))).not.toBe(plain);
    }
  });
});
