import fc from "fast-check";
import { describe, expect, it } from "vitest";
import type { MapData } from "../../../lib/memoryApi";
import { groupNotes } from "./groups";
import { anyMap, DATA, node } from "./map.testutil";

const titles = (d: MapData) =>
  groupNotes(d).map((g) => [
    g.hub === null ? `rest ${g.rest}` : d.nodes[g.hub]?.title,
    g.members.map((i) => d.nodes[i]?.title),
  ]);

describe("groupNotes", () => {
  // FR-mem-35, FR-mem-36
  it("gathers_people_and_topics_around_their_project_or_person", () => {
    expect(titles(DATA)).toEqual([
      ["House", ["House", "Lights", "Jay", "Kitchen"]],
      ["Lin", ["Lin", "Loan"]],
      ["rest project", ["Move"]],
      ["rest topic", ["Music"]],
      ["rest journal", ["11-02 day", "11-01 day"]],
    ]);
  });

  it("a_link_beats_likeness_and_faint_likeness_pulls_nothing", () => {
    const d: MapData = {
      ...DATA,
      nodes: [
        node(1, "A", "project"),
        node(2, "B", "project"),
        node(3, "t", "topic"),
      ],
      links: [[3, 2]],
      similar: [[3, 1, 0.99]],
    };
    expect(titles(d)[0]).toEqual(["B", ["B", "t"]]);
    expect(
      titles({ ...d, links: [], similar: [[3, 1, 0.65]] }).map((g) => g[0]),
    ).toEqual(["rest project", "rest topic"]);
  });

  // INV-mem-5
  it("every_note_is_in_exactly_one_group", () => {
    fc.assert(
      fc.property(anyMap, (d) => {
        const all = groupNotes(d).flatMap((g) => g.members);
        expect(all.sort((a, b) => a - b)).toEqual(d.nodes.map((_, i) => i));
      }),
    );
  });
});
