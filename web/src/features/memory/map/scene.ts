import type { MapData, NoteKind } from "../../../lib/memoryApi";
import type { MapPoint, Scene } from "./draw";
import { type Group, groupNotes, KINDS, weight } from "./groups";
import { type Places, place } from "./place";

/** The map's data with everything in its place; what is shown comes later. */
export type Chart = {
  data: MapData;
  groups: Group[];
  places: Places;
  links: [number, number][];
  /** Alike in meaning, with how much (0 to 1). */
  similar: [number, number, number][];
  /** When the first and the last note were made. */
  span: [number, number];
};

/** A note's radius at 100%: bigger for more text and more use (FR-mem-35). */
export function radius(n: { chunks: number; uses: number }): number {
  return Math.min(19, 10 + Math.sqrt(weight(n)) * 1.4);
}

export function chart(data: MapData, aspect: number): Chart {
  const at = new Map(data.nodes.map((n, i) => [n.id, i]));
  const pair = (a: number, b: number): [number, number][] => {
    const [i, j] = [at.get(a), at.get(b)];
    return i === undefined || j === undefined ? [] : [[i, j]];
  };
  const groups = groupNotes(data);
  const made = data.nodes.map((n) => n.created_ms);
  return {
    data,
    groups,
    places: place(groups, data.nodes.length, aspect),
    links: data.links.flatMap(([a, b]) => pair(a, b)),
    similar: data.similar.flatMap(([a, b, s]) =>
      pair(a, b).map(([i, j]): [number, number, number] => [i, j, s]),
    ),
    span: made.length
      ? [
          made.reduce((a, b) => Math.min(a, b)),
          made.reduce((a, b) => Math.max(a, b)),
        ]
      : [0, 0],
  };
}

/** How many notes of each kind there are. */
export function counts(d: MapData): Record<NoteKind, number> {
  const out = { person: 0, project: 0, topic: 0, journal: 0 };
  for (const n of d.nodes) out[n.kind] += 1;
  return out;
}

/** What is drawn: `kinds` made up to `until`, and whatever is lit up or open. */
export function sceneOf(
  c: Chart,
  o: {
    kinds: NoteKind[];
    until: number;
    alike: boolean;
    floor: number;
    lit: Set<number>;
    open: number | null;
    restName: (kind: NoteKind) => string;
  },
): Scene {
  const points: MapPoint[] = c.data.nodes.map((n) => ({
    id: n.id,
    title: n.title,
    kind: n.kind,
    r: radius(n),
    shown:
      (o.kinds.includes(n.kind) && n.created_ms <= o.until) ||
      o.lit.has(n.id) ||
      n.id === o.open,
  }));
  return {
    points,
    xy: c.places.xy,
    spots: c.groups.map((g, i) => ({
      ...(c.places.spots[i] ?? { x: 0, y: 0, r: 0 }),
      name: g.hub === null ? o.restName(g.rest) : (points[g.hub]?.title ?? ""),
      members: g.members,
      shown: g.members.some((m) => points[m]?.shown),
    })),
    links: c.links,
    alike: c.similar
      .filter((s) => s[2] * 100 >= o.floor)
      .map(([a, b]) => [a, b]),
    allAlike: o.alike,
    lit: o.lit,
    sel: o.open === null ? -1 : points.findIndex((p) => p.id === o.open),
  };
}

/** The kinds shown until the person picks others: the journal is one note a day, so it waits. */
export const FIRST_KINDS: NoteKind[] = KINDS.filter((k) => k !== "journal");
