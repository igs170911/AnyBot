import type { MapData, NoteKind } from "../../../lib/memoryApi";

/** The kinds in the order the map lists and colours them. */
export const KINDS = ["person", "project", "topic", "journal"] as const;

/**
 * A group of the map: the notes around one project or person (`hub`), or what
 * is left of a kind (`rest`). Members are point indexes, the hub first, then
 * the most used.
 */
export type Group = { hub: number | null; rest: NoteKind; members: number[] };

/** How alike two notes must be to pull one into the other's group: below this, short notes about nothing in common still score. */
const ALIKE = 0.66;
/** A `[[link]]` counts for more than any likeness. */
const LINKED = 2;
/** Most named groups; the smallest beyond these join the rest of their kind. */
const MAX_GROUPS = 120;
/** How far a topic is followed through other topics to a project or person. */
const HOPS = 3;

/** How much a note weighs on the map: more text and more use. */
export function weight(n: { chunks: number; uses: number }): number {
  return n.chunks + n.uses;
}

type Ties = Map<number, number>[];

function tiesOf(d: MapData): Ties {
  const at = new Map(d.nodes.map((n, i) => [n.id, i]));
  const ties: Ties = d.nodes.map(() => new Map());
  const tie = (a: number, b: number, w: number) => {
    const [i, j] = [at.get(a), at.get(b)];
    if (i === undefined || j === undefined || i === j) return;
    ties[i]?.set(j, (ties[i]?.get(j) ?? 0) + w);
    ties[j]?.set(i, (ties[j]?.get(i) ?? 0) + w);
  };
  for (const [a, b] of d.links) tie(a, b, LINKED);
  for (const [a, b, s] of d.similar) if (s >= ALIKE) tie(a, b, s);
  return ties;
}

/** The group `i` has the strongest ties to, by what is placed so far. */
function pull(ties: Ties, home: (number | null)[], i: number): number | null {
  const sum = new Map<number, number>();
  for (const [j, w] of ties[i] ?? []) {
    const g = home[j];
    if (g !== null && g !== undefined) sum.set(g, (sum.get(g) ?? 0) + w);
  }
  let best: number | null = null;
  for (const [g, w] of sum)
    if (best === null || w > (sum.get(best) ?? 0)) best = g;
  return best;
}

/** `home[i]`: the point whose group `i` belongs to, or null. */
function homes(d: MapData): (number | null)[] {
  const ties = tiesOf(d);
  const of = (kind: NoteKind) =>
    d.nodes.flatMap((n, i) => (n.kind === kind ? [i] : []));
  const home: (number | null)[] = d.nodes.map((n, i) =>
    n.kind === "project" ? i : null,
  );
  // decided together, so the order of the notes does not matter
  const settle = (who: number[]) => {
    const found = who.map((i) => pull(ties, home, i));
    who.forEach((i, at) => {
      home[i] = found[at] ?? null;
    });
  };
  const people = of("person");
  settle(people);
  for (const i of people) home[i] ??= i;
  for (let hop = 0; hop < HOPS; hop++)
    settle(of("topic").filter((i) => home[i] === null));
  return home;
}

/**
 * Sorts the notes into groups (FR-mem-35): people and topics join the project
 * they are tied to, topics a person when no project is closer; a project or
 * person nothing is tied to is not a group of its own. Journals stay together,
 * newest first. Biggest group first, the leftovers and journals last.
 */
export function groupNotes(d: MapData): Group[] {
  const members = new Map<number, number[]>();
  homes(d).forEach((h, i) => {
    if (h === null) return;
    const list = members.get(h);
    if (list) list.push(i);
    else members.set(h, [i]);
  });
  const heavy = (i: number) => {
    const n = d.nodes[i];
    return n ? weight(n) : 0;
  };
  const named: Group[] = [...members]
    .filter(([, m]) => m.length > 1)
    .sort((a, b) => b[1].length - a[1].length || a[0] - b[0])
    .slice(0, MAX_GROUPS)
    .map(([hub, m]) => ({
      hub,
      rest: d.nodes[hub]?.kind ?? "project",
      members: [
        hub,
        ...m
          .filter((i) => i !== hub)
          .sort((a, b) => heavy(b) - heavy(a) || a - b),
      ],
    }));
  const placed = new Set(named.flatMap((g) => g.members));
  const rest = (["project", "person", "topic", "journal"] as const).map(
    (kind): Group => ({
      hub: null,
      rest: kind,
      members: d.nodes
        .flatMap((n, i) => (n.kind === kind && !placed.has(i) ? [i] : []))
        .sort((a, b) =>
          kind === "journal"
            ? (d.nodes[b]?.created_ms ?? 0) - (d.nodes[a]?.created_ms ?? 0) ||
              b - a
            : heavy(b) - heavy(a) || a - b,
        ),
    }),
  );
  return [...named, ...rest.filter((g) => g.members.length > 0)];
}
