import type { Bot, Group } from "../../lib/api";

/** Most recently active first; Bots with no message keep their own order, last. */
export function byActivity(bots: Bot[]): Bot[] {
  return [...bots].sort(
    (a, b) => (b.last_active_ms ?? 0) - (a.last_active_ms ?? 0),
  );
}

export type Sections = {
  /** Bots in no section: the "Bot" block at the top. */
  loose: Bot[];
  /** Every section in order, empty ones too. */
  groups: { group: Group; bots: Bot[] }[];
};

/** Bots that are not pinned, sorted into the sections they belong to. */
export function sectionsOf(bots: Bot[], groups: Group[]): Sections {
  const rest = byActivity(bots.filter((b) => !b.pinned));
  const known = new Set(groups.map((g) => g.id));
  return {
    loose: rest.filter((b) => b.group_id === null || !known.has(b.group_id)),
    groups: groups.map((group) => ({
      group,
      bots: rest.filter((b) => b.group_id === group.id),
    })),
  };
}

const KEY = "anybot.rail.collapsed";
export const LOOSE = "bot";

export const groupKey = (id: number) => `g${id}`;

/** Which sections this device keeps folded. */
export function readCollapsed(): Set<string> {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return new Set(Array.isArray(v) ? v.map(String) : []);
  } catch {
    return new Set();
  }
}

export function saveCollapsed(keys: Set<string>) {
  try {
    localStorage.setItem(KEY, JSON.stringify([...keys]));
  } catch {
    /* private window: the choice just is not remembered */
  }
}

/** The Bots in the order the rail shows them: pinned, the "Bot" block, then each section. */
export function railOrder(bots: Bot[], groups: Group[]): Bot[] {
  const s = sectionsOf(bots, groups);
  return [
    ...bots.filter((b) => b.pinned),
    ...s.loose,
    ...s.groups.flatMap((g) => g.bots),
  ];
}

/** More Bots than this and the rail shows a box to find one. */
export const FILTER_FROM = 8;

/** Bots whose name or description holds the words typed (case does not matter). */
export function matchBots(bots: Bot[], q: string): Bot[] {
  const needle = q.trim().toLowerCase();
  if (needle === "") return bots;
  return bots.filter(
    (b) =>
      b.name.toLowerCase().includes(needle) ||
      b.description.toLowerCase().includes(needle),
  );
}
