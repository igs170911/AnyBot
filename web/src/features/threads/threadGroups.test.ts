import { describe, expect, it } from "vitest";
import { thread } from "../../lib/fixtures.testutil";
import { groupThreads } from "./threadGroups";

const DAY_MS = 24 * 60 * 60 * 1000;

describe("groupThreads", () => {
  it("groups threads into today, yesterday, past 7 days, and older with flat indices", () => {
    const now = new Date(2026, 11, 12, 15, 0, 0).getTime();
    const list = [
      thread(1, 1, { title: "Now", updated_ms: now - 60_000 }),
      thread(2, 1, { title: "Yesterday", updated_ms: now - DAY_MS }),
      thread(3, 1, { title: "Three days ago", updated_ms: now - 3 * DAY_MS }),
      thread(4, 1, { title: "Two weeks ago", updated_ms: now - 14 * DAY_MS }),
    ];

    const groups = groupThreads(list, now);
    expect(groups.map((g) => g.key)).toEqual([
      "today",
      "yesterday",
      "week",
      "older",
    ]);
    expect(groups.flatMap((g) => g.items.map((x) => x.index))).toEqual([
      0, 1, 2, 3,
    ]);
  });

  it("omits empty groups", () => {
    const now = new Date(2026, 11, 12, 15, 0, 0).getTime();
    const list = [thread(1, 1, { title: "Only today", updated_ms: now })];
    const groups = groupThreads(list, now);
    expect(groups.map((g) => g.key)).toEqual(["today"]);
  });
});
