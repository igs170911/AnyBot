import { describe, expect, it } from "vitest";
import { alphaAt, run, seed, tick } from "./layout";

describe("layout", () => {
  // FR-mem-39
  it("pulls_linked_points_together_and_pushes_others_apart", () => {
    const l = seed([1, 2, 3], [0, 0, 2]);
    const d = (a: number, b: number) =>
      Math.hypot((l.x[a] ?? 0) - (l.x[b] ?? 0), (l.y[a] ?? 0) - (l.y[b] ?? 0));
    run(l, [[0, 1, 1]], 200);
    expect(d(0, 1)).toBeLessThan(d(0, 2));
    expect(d(0, 1)).toBeGreaterThan(5);
  });

  // FR-mem-39: last time's places are where it starts
  it("starts_from_saved_places", () => {
    const l = seed([5, 6], [0, 1], new Map([[5, [100, -50]]]));
    expect([l.x[0], l.y[0]]).toEqual([100, -50]);
    expect(alphaAt(0, 10)).toBe(1);
    expect(alphaAt(10, 10)).toBe(0);
  });

  it("points_on_the_same_spot_come_apart", () => {
    const l = seed(
      [1, 2],
      [0, 0],
      new Map([
        [1, [0, 0]],
        [2, [0, 0]],
      ]),
    );
    tick(l, [], 1);
    expect(l.x[0] !== l.x[1] || l.y[0] !== l.y[1]).toBe(true);
  });

  // NFR-mem-5: the layout of 10,000 points is quick enough for a worker
  it("lays_out_ten_thousand_points", () => {
    const n = 10000;
    const ids = Array.from({ length: n }, (_, i) => i + 1);
    const l = seed(
      ids,
      ids.map((i) => i % 4),
    );
    const t0 = performance.now();
    tick(l, [], 1);
    expect(performance.now() - t0).toBeLessThan(500);
  });
});
