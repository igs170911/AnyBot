import type { Bot } from "./api";

/** More Bots than this and the list shows a box to find one. */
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
