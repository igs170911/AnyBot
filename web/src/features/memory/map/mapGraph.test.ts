import { describe, expect, it } from "vitest";
import type { MapData } from "../../../lib/memoryApi";
import { SETTLE_TICKS, TICKS } from "./layout";
import { mapGraph, radius, visible } from "./mapGraph";

const data: MapData = {
  nodes: [
    {
      id: 7,
      title: "王小明",
      kind: "person",
      scope: "all",
      owner_bot: null,
      chunks: 2,
      uses: 3,
      created_ms: 100,
      updated_ms: 100,
    },
    {
      id: 8,
      title: "官網",
      kind: "project",
      scope: "all",
      owner_bot: null,
      chunks: 1,
      uses: 0,
      created_ms: 200,
      updated_ms: 200,
    },
    {
      id: 9,
      title: "咖啡",
      kind: "topic",
      scope: "all",
      owner_bot: null,
      chunks: 1,
      uses: 0,
      created_ms: 300,
      updated_ms: 300,
    },
  ],
  links: [
    [8, 7],
    [8, 99],
  ],
  similar: [
    [7, 9, 0.7],
    [8, 9, 0.4],
  ],
  meaning: { state: "ready" },
};

describe("mapGraph", () => {
  // FR-mem-35, FR-mem-36
  it("turns_ids_into_indexes_and_sizes_points", () => {
    const g = mapGraph(data, []);
    expect(g.links).toEqual([[1, 0]]);
    expect(g.similar).toEqual([
      [0, 2, 0.7],
      [1, 2, 0.4],
    ]);
    expect(g.job.springs).toEqual([
      [1, 0, 1],
      [0, 2, 0.7 * 0.4],
    ]);
    expect(g.points.map((p) => p.group)).toEqual([0, 1, 2]);
    expect(g.points[0]?.r).toBeGreaterThan(g.points[1]?.r ?? 0);
    expect(g.job.ticks).toBe(TICKS);
    expect(radius(1000, 1000)).toBe(14);
  });

  it("settles_quickly_from_saved_places", () => {
    const g = mapGraph(data, [
      [7, 1, 1],
      [8, 2, 2],
      [9, 3, 3],
      [42, 0, 0],
    ]);
    expect(g.job.ticks).toBe(SETTLE_TICKS);
    expect(g.job.saved).toHaveLength(3);
  });

  // FR-mem-38
  it("filters_by_kind_and_time", () => {
    const g = mapGraph(data, []);
    expect(visible(data, g.points, "person", 1000).map((p) => p.shown)).toEqual(
      [true, false, false],
    );
    expect(visible(data, g.points, "all", 200).map((p) => p.shown)).toEqual([
      true,
      true,
      false,
    ]);
  });
});
