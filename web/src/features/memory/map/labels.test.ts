import fc from "fast-check";
import { describe, expect, it } from "vitest";
import { cut, pickLabels } from "./labels";

const wide = (s: string, big = false) => [...s].length * (big ? 14 : 12);

describe("labels", () => {
  it("cuts_a_long_name_with_an_ellipsis", () => {
    expect(cut("短", 40, wide)).toBe("短");
    expect(cut("很長很長的名字", 48, wide)).toBe("很長很…");
  });

  it("the_open_note_is_named_even_over_another", () => {
    const at = { x: 50, y: 50, max: 100 };
    const names = pickLabels(
      [
        { text: "one", ...at },
        { text: "two", ...at },
        { text: "open", ...at, must: true },
      ],
      wide,
    );
    expect(names.map((l) => l.text)).toEqual(["one", "open"]);
  });

  // INV-mem-6
  it("no_two_names_overlap_and_none_is_wider_than_allowed", () => {
    const wish = fc.record({
      text: fc.string({ minLength: 1, maxLength: 30 }),
      x: fc.integer({ min: 0, max: 400 }),
      y: fc.integer({ min: 0, max: 200 }),
      max: fc.integer({ min: 24, max: 200 }),
      big: fc.boolean(),
    });
    fc.assert(
      fc.property(fc.array(wish, { maxLength: 60 }), (all) => {
        const got = pickLabels(all, wide);
        got.forEach((a, i) => {
          expect(a.w).toBeLessThanOrEqual(a.max);
          for (const b of got.slice(i + 1)) {
            const apart = Math.abs(a.x - b.x) >= (a.w + b.w) / 2;
            const below = Math.abs(a.y - b.y) >= 14;
            expect(apart || below).toBe(true);
          }
        });
      }),
    );
  });
});
