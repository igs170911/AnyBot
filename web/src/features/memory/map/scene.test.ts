import { describe, expect, it } from "vitest";
import { DATA } from "./map.testutil";
import { chart, counts, FIRST_KINDS, radius, sceneOf } from "./scene";

const opts = {
  kinds: FIRST_KINDS,
  until: 1e9,
  alike: false,
  floor: 60,
  lit: new Set<number>(),
  open: null,
  restName: (k: string) => k,
};
const shown = (more: Partial<Parameters<typeof sceneOf>[1]>) =>
  sceneOf(chart(DATA, 1.7), { ...opts, ...more })
    .points.filter((p) => p.shown)
    .map((p) => p.id);

describe("the map's scene", () => {
  // FR-mem-38
  it("shows_the_kinds_picked_up_to_a_day_and_whatever_is_lit_or_open", () => {
    expect(shown({})).toEqual([1, 2, 3, 4, 5, 6, 7, 8]);
    expect(shown({ kinds: ["person"] })).toEqual([2, 5]);
    expect(shown({ until: 200 })).toEqual([1, 2]);
    expect(shown({ kinds: [], lit: new Set([9]), open: 10 })).toEqual([9, 10]);
  });

  // FR-mem-35, FR-mem-36
  it("sizes_notes_by_text_and_use_and_drops_lines_to_nowhere", () => {
    expect(radius({ chunks: 9, uses: 7 })).toBeGreaterThan(
      radius({ chunks: 1, uses: 0 }),
    );
    expect(radius({ chunks: 999, uses: 999 })).toBe(19);
    const c = chart(DATA, 1.7);
    expect(c.links).toHaveLength(5);
    expect(c.span).toEqual([100, 1000]);
    expect(counts(DATA)).toEqual({
      person: 2,
      project: 2,
      topic: 4,
      journal: 2,
    });
    expect(sceneOf(c, { ...opts, floor: 75 }).alike).toEqual([[2, 3]]);
  });
});
