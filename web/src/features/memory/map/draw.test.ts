import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeCanvas } from "./canvas.testutil";
import { around, draw, pointAt, screenR, spotAt, wishes } from "./draw";
import { DATA } from "./map.testutil";
import { chart, FIRST_KINDS, sceneOf } from "./scene";
import { fitSpots } from "./view";

afterEach(() => vi.restoreAllMocks());

const size = { w: 1000, h: 600 };
const scene = (more: Partial<Parameters<typeof sceneOf>[1]> = {}) =>
  sceneOf(chart(DATA, 1.7), {
    kinds: FIRST_KINDS,
    until: 1e9,
    alike: false,
    floor: 60,
    lit: new Set(),
    open: null,
    restName: (k) => `rest ${k}`,
    ...more,
  });
const canvas = () => {
  const c = document.createElement("canvas");
  c.width = size.w;
  c.height = size.h;
  return c;
};

describe("the map's picture", () => {
  // FR-mem-38
  it("finds_the_note_and_the_group_under_the_pointer", () => {
    const s = scene();
    const v = fitSpots(s.spots, size);
    const at = (i: number): [number, number] => [
      (s.xy[i * 2] ?? 0) * v.k + v.tx,
      (s.xy[i * 2 + 1] ?? 0) * v.k + v.ty,
    ];
    expect(pointAt(s, v, ...at(3))).toBe(3);
    expect(pointAt(s, v, -900, -900)).toBe(-1);
    // a journal is not shown, so it is not there to press
    expect(pointAt(s, v, ...at(9))).not.toBe(9);
    const g = s.spots[0];
    if (!g) throw new Error("no group");
    const [gx, gy] = [g.x * v.k + v.tx, g.y * v.k + v.ty];
    expect(spotAt(s, v, gx, gy + g.r * v.k - 2)).toBe(0);
    // its name, just above it
    expect(spotAt(s, v, gx, gy - g.r * v.k - 12)).toBe(0);
    expect(spotAt(s, v, -900, -900)).toBe(-1);
  });

  it("names_groups_far_away_and_notes_close_up", () => {
    const s = scene();
    const far = fitSpots(s.spots, { w: 200, h: 120 });
    const words = (v: typeof far) =>
      wishes(s, v, size, -1, new Set()).map((w) => w.text);
    expect(words(far)).toEqual(["House", "Lin", "rest project", "rest topic"]);
    expect(words(fitSpots(s.spots, size))).toContain("Lights");
  });

  it("a_note_does_not_become_a_blob_close_up", () => {
    expect(screenR(10, 4)).toBe(15);
    expect(screenR(10, 1)).toBe(10);
    expect(screenR(10, 0.01)).toBe(3);
  });

  it("the_open_note_brings_its_neighbours", () => {
    const s = scene({ open: 1 });
    expect(s.sel).toBe(0);
    expect([...around(s, 0)].sort((a, b) => a - b)).toEqual([0, 1, 2, 3, 9]);
    expect(around(s, -1).size).toBe(0);
  });

  it("draws_only_what_is_shown", () => {
    const { calls, texts } = fakeCanvas();
    draw(canvas(), scene(), fitSpots(scene().spots, size), -1);
    // 8 notes and 4 groups; the journals and their group wait
    expect(calls.filter((c) => c === "arc")).toHaveLength(12);
    expect(texts).toContain("House");
    expect(texts.join()).not.toContain("day");
  });

  it("draws_everything_alike_only_when_asked_and_rings_what_is_lit", () => {
    const { calls } = fakeCanvas();
    const lines = (more: Parameters<typeof scene>[0]) => {
      calls.length = 0;
      const s = scene(more);
      draw(canvas(), s, fitSpots(s.spots, size), -1);
      return {
        lines: calls.filter((c) => c === "quadraticCurveTo").length,
        rings: calls.filter((c) => c === "arc").length,
      };
    };
    const plain = lines({});
    expect(lines({ alike: true }).lines).toBe(plain.lines + 3);
    expect(lines({ lit: new Set([3, 4]) }).rings).toBe(plain.rings + 2);
    // one open: its own lines again on top, its own ring only
    const one = lines({ open: 1, lit: new Set([3, 4]) });
    expect(one.rings).toBe(plain.rings + 1);
    expect(one.lines).toBeGreaterThan(plain.lines);
  });
});
