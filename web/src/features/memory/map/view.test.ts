import fc from "fast-check";
import { afterEach, describe, expect, it } from "vitest";
import {
  between,
  centre,
  clampK,
  fitSpots,
  savedMap,
  saveMap,
  zoomAt,
} from "./view";

afterEach(() => localStorage.clear());

describe("map view", () => {
  it("zooming_keeps_the_place_under_the_pointer", () => {
    const n = fc.integer({ min: -500, max: 500 });
    fc.assert(
      fc.property(
        fc.double({ min: 0.05, max: 4, noNaN: true }),
        fc.double({ min: 0.001, max: 50, noNaN: true }),
        n,
        n,
        n,
        (k, to, tx, x, y) => {
          const v = { k, tx, ty: -tx };
          const z = zoomAt(v, to, x, y);
          expect(z.k).toBe(clampK(to));
          expect((x - z.tx) / z.k).toBeCloseTo((x - v.tx) / v.k, 4);
          expect((y - z.ty) / z.k).toBeCloseTo((y - v.ty) / v.k, 4);
        },
      ),
    );
  });

  it("fits_every_group_in_the_window", () => {
    const size = { w: 400, h: 300 };
    expect(fitSpots([], size)).toEqual({ k: 1, tx: 200, ty: 150 });
    const v = fitSpots(
      [
        { x: -300, y: 0, r: 100 },
        { x: 500, y: 50, r: 200 },
      ],
      size,
    );
    expect(-400 * v.k + v.tx).toBeGreaterThanOrEqual(0);
    expect(700 * v.k + v.tx).toBeLessThanOrEqual(400);
    // one small group does not fill the window with a blob
    expect(fitSpots([{ x: 0, y: 0, r: 5 }], size).k).toBe(1.4);
  });

  it("centres_a_note_and_never_zooms_out_for_it", () => {
    const size = { w: 400, h: 300 };
    const v = centre({ k: 0.3, tx: 0, ty: 0 }, 10, 20, size, 0.8);
    expect(v).toEqual({ k: 0.8, tx: 192, ty: 134 });
    expect(centre({ k: 2, tx: 0, ty: 0 }, 0, 0, size).k).toBe(2);
  });

  it("glides_from_one_view_to_the_other", () => {
    const [a, b] = [
      { k: 1, tx: 0, ty: 0 },
      { k: 2, tx: 10, ty: -10 },
    ];
    expect(between(a, b, 0)).toEqual({ k: 1, tx: 0, ty: 0 });
    expect(between(a, b, 1)).toEqual(b);
  });

  it("remembers_the_map_and_survives_bad_storage", () => {
    localStorage.setItem("memory-map-places", "[]");
    saveMap({ bot: "3" });
    saveMap({ open: 7 });
    expect(savedMap()).toEqual({ bot: "3", open: 7 });
    expect(localStorage.getItem("memory-map-places")).toBeNull();
    localStorage.setItem("memory-map-view", "{nope");
    expect(savedMap()).toEqual({});
    localStorage.setItem("memory-map-view", "3");
    expect(savedMap()).toEqual({});
  });
});
