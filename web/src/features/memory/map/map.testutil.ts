import fc from "fast-check";
import type { MapData, MapNode, NoteKind } from "../../../lib/memoryApi";
import { KINDS } from "./groups";

/** A note of a test map. */
export function node(
  id: number,
  title: string,
  kind: NoteKind,
  more: Partial<MapNode> = {},
): MapNode {
  return {
    id,
    title,
    kind,
    scope: "all",
    owner_bot: null,
    chunks: 1,
    uses: 0,
    created_ms: id * 100,
    updated_ms: id * 100,
    ...more,
  };
}

/** A project with a person and a topic, a person with a topic, loose notes, two journals. */
export const DATA: MapData = {
  nodes: [
    node(1, "House", "project"),
    node(2, "Jay", "person"),
    node(3, "Lights", "topic", { uses: 9 }),
    node(4, "Kitchen", "topic"),
    node(5, "Lin", "person"),
    node(6, "Loan", "topic"),
    node(7, "Music", "topic"),
    node(8, "Move", "project"),
    node(9, "11-01 day", "journal"),
    node(10, "11-02 day", "journal"),
  ],
  links: [
    [1, 2],
    [4, 1],
    [6, 5],
    [9, 7],
    [10, 1],
    [1, 99],
  ],
  similar: [
    [1, 3, 0.7],
    [7, 8, 0.6],
    [3, 4, 0.9],
  ],
  meaning: { state: "ready" },
};

/** Any small map: kinds, links and likenesses at random. */
export const anyMap = fc
  .integer({ min: 1, max: 40 })
  .chain((n) => {
    const id = fc.integer({ min: 1, max: n + 2 });
    return fc.record({
      kinds: fc.array(fc.constantFrom(...KINDS), {
        minLength: n,
        maxLength: n,
      }),
      links: fc.array(fc.tuple(id, id), { maxLength: 60 }),
      similar: fc.array(
        fc.tuple(id, id, fc.double({ min: 0.3, max: 1, noNaN: true })),
        { maxLength: 60 },
      ),
    });
  })
  .map(
    ({ kinds, links, similar }): MapData => ({
      nodes: kinds.map((k, i) => node(i + 1, `note ${i + 1}`, k)),
      links,
      similar,
      meaning: { state: "ready" },
    }),
  );
