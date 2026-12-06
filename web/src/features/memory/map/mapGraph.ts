import type { MapData } from "../../../lib/memoryApi";
import type { Spring } from "./layout";
import { SETTLE_TICKS, TICKS } from "./layout";
import type { LayoutJob } from "./layout.worker";
import type { MapPoint } from "./MapCanvas";

const GROUP = { person: 0, project: 1, topic: 2, journal: 3 } as const;

/** Likeness that pulls points together in the layout (the slider only changes what is drawn). */
const PULL_FROM = 0.6;

/** The map's data by point index: what the layout gets, and the lines to draw. */
export type MapGraph = {
  job: LayoutJob;
  points: MapPoint[];
  links: [number, number][];
  similar: [number, number, number][];
};

/** A point's radius: bigger for more text and more use (FR-mem-35). */
export function radius(chunks: number, uses: number): number {
  return Math.min(14, 3 + Math.sqrt(chunks + uses) * 1.5);
}

/** Points, lines and the layout job of `d`; `saved` are last time's places `[id, x, y]`. */
export function mapGraph(
  d: MapData,
  saved: [number, number, number][],
): MapGraph {
  const at = new Map(d.nodes.map((n, i) => [n.id, i]));
  const pair = (a: number, b: number): [number, number] | null => {
    const i = at.get(a);
    const j = at.get(b);
    return i === undefined || j === undefined ? null : [i, j];
  };
  const links = d.links
    .map(([a, b]) => pair(a, b))
    .filter((p): p is [number, number] => p !== null);
  const similar: [number, number, number][] = [];
  for (const [a, b, s] of d.similar) {
    const p = pair(a, b);
    if (p) similar.push([p[0], p[1], s]);
  }
  const springs: Spring[] = [
    ...links.map(([a, b]): Spring => [a, b, 1]),
    ...similar
      .filter((s) => s[2] >= PULL_FROM)
      .map(([a, b, s]): Spring => [a, b, s * 0.4]),
  ];
  const known = new Set(d.nodes.map((n) => n.id));
  const kept = saved.filter(([id]) => known.has(id));
  const fresh = kept.length < d.nodes.length;
  return {
    job: {
      ids: d.nodes.map((n) => n.id),
      groups: d.nodes.map((n) => GROUP[n.kind]),
      saved: kept,
      springs,
      ticks: fresh ? TICKS : SETTLE_TICKS,
    },
    points: d.nodes.map((n) => ({
      id: n.id,
      title: n.title,
      group: GROUP[n.kind],
      r: radius(n.chunks, n.uses),
      shown: true,
    })),
    links,
    similar,
  };
}

/** `points` with only those of `kind` (or every kind) made before `until` shown. */
export function visible(
  d: MapData,
  points: MapPoint[],
  kind: string,
  until: number,
): MapPoint[] {
  return points.map((p, i) => {
    const n = d.nodes[i];
    const shown =
      !!n && (kind === "all" || n.kind === kind) && n.created_ms <= until;
    return shown === p.shown ? p : { ...p, shown };
  });
}
