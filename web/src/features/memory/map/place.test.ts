import fc from "fast-check";
import { describe, expect, it } from "vitest";
import { groupNotes, KINDS } from "./groups";
import { anyMap, node } from "./map.testutil";
import { cells, place } from "./place";

describe("place", () => {
  it("fills_from_the_middle_out", () => {
    const c = cells(7);
    expect(c[0]).toEqual([0, 0]);
    const far = c.map(([x, y]) => Math.hypot(x, y));
    expect(far).toEqual([...far].sort((a, b) => a - b));
  });

  // INV-mem-5
  it("groups_never_overlap_and_hold_their_notes", () => {
    fc.assert(
      fc.property(anyMap, fc.constantFrom(0.6, 1.7), (d, aspect) => {
        const groups = groupNotes(d);
        const p = place(groups, d.nodes.length, aspect);
        p.spots.forEach((a, i) => {
          for (const b of p.spots.slice(i + 1))
            expect(Math.hypot(a.x - b.x, a.y - b.y)).toBeGreaterThan(a.r + b.r);
          for (const m of groups[i]?.members ?? [])
            expect(
              Math.hypot(
                (p.xy[m * 2] ?? 0) - a.x,
                (p.xy[m * 2 + 1] ?? 0) - a.y,
              ),
            ).toBeLessThan(a.r);
        });
      }),
    );
  });

  // FR-mem-39: opened again, every note is where it was
  it("the_same_notes_land_on_the_same_places", () => {
    fc.assert(
      fc.property(anyMap, (d) => {
        const once = () => place(groupNotes(d), d.nodes.length, 1.7).xy;
        expect(once()).toEqual(once());
      }),
      { numRuns: 20 },
    );
  });

  // NFR-mem-5
  it("lays_out_ten_thousand_notes_quickly", () => {
    const nodes = Array.from({ length: 10_000 }, (_, i) =>
      node(i + 1, `n${i}`, KINDS[i % 4] ?? "topic"),
    );
    const links = nodes.map((n): [number, number] => [
      n.id,
      ((n.id * 7) % 10_000) + 1,
    ]);
    const d = {
      nodes,
      links,
      similar: [],
      meaning: { state: "ready" as const },
    };
    const t0 = performance.now();
    place(groupNotes(d), nodes.length, 1.7);
    expect(performance.now() - t0).toBeLessThan(1000);
  });
});
