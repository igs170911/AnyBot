import { describe, expect, it } from "vitest";
import { computePlacement, EDGE } from "./placement";

const view = { width: 1000, height: 800 };
const box = (left: number, top: number, width = 40, height = 30) => ({
  left,
  top,
  width,
  height,
});

describe("computePlacement", () => {
  it("hangs below the opener when there is room", () => {
    const p = computePlacement(
      box(100, 100),
      { width: 200, height: 150 },
      view,
    );
    expect(p.side).toBe("below");
    expect(p.top).toBe(138);
    expect(p.left).toBe(100);
  });

  it("flips above near the bottom", () => {
    const p = computePlacement(
      box(100, 700),
      { width: 200, height: 300 },
      view,
    );
    expect(p.side).toBe("above");
    expect(p.top + 300).toBeLessThanOrEqual(700);
  });

  it("caps the height on the roomier side when neither fits", () => {
    const p = computePlacement(
      box(100, 400),
      { width: 200, height: 2000 },
      view,
    );
    expect(p.maxHeight).toBeLessThan(2000);
    const h = Math.min(2000, p.maxHeight);
    expect(p.top).toBeGreaterThanOrEqual(EDGE);
    expect(p.top + h).toBeLessThanOrEqual(view.height - EDGE);
  });

  it("slides sideways to stay 12px from the right edge", () => {
    const p = computePlacement(
      box(960, 100),
      { width: 300, height: 100 },
      view,
    );
    expect(p.left + 300).toBe(view.width - EDGE);
  });

  it("right-aligns to the opener", () => {
    const p = computePlacement(
      box(500, 100),
      { width: 200, height: 100 },
      view,
      {
        align: "end",
      },
    );
    expect(p.left).toBe(340);
  });

  it("opens to the left of the opener without covering it", () => {
    const p = computePlacement(
      box(900, 760),
      { width: 160, height: 50 },
      view,
      {
        side: "left",
      },
    );
    expect(p.side).toBe("left");
    expect(p.left + 160).toBeLessThanOrEqual(900);
    expect(p.top + 50).toBeLessThanOrEqual(view.height - EDGE);
  });

  it("is never wider than the window minus the margins", () => {
    const p = computePlacement(
      box(10, 10),
      { width: 900, height: 50 },
      { width: 390, height: 800 },
    );
    expect(p.maxWidth).toBe(390 - 2 * EDGE);
    expect(p.left).toBe(EDGE);
  });
});
