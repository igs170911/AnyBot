import { describe, expect, it } from "vitest";
import type { Bot } from "../../lib/api";
import { ago, filterRows } from "./phoneState";

const at = (y: number, m: number, d: number, h = 12) =>
  new Date(y, m - 1, d, h).getTime();

describe("phoneState", () => {
  const now = at(2026, 12, 2, 12);
  it("ago_names_the_distance", () => {
    expect(ago(now - 20_000, now)).toBe("剛剛");
    expect(ago(now - 3 * 60_000, now)).toBe("3 分鐘");
    expect(ago(now - 60 * 60_000, now)).toBe("1 小時");
    expect(ago(at(2026, 12, 1, 20), now)).toBe("昨天");
    expect(ago(at(2026, 11, 30), now)).toBe("週一");
    expect(ago(at(2026, 11, 1), now)).toBe("11/1");
  });

  it("filter_matches_name_description_or_last_line", () => {
    const bots = [
      { name: "小研", description: "", last_line: "三家方案" },
      { name: "寫作", description: "幫忙潤稿" },
    ] as Bot[];
    expect(filterRows(bots, "")).toHaveLength(2);
    expect(filterRows(bots, "研")).toHaveLength(1);
    expect(filterRows(bots, "方案")[0]?.name).toBe("小研");
    expect(filterRows(bots, "潤稿")[0]?.name).toBe("寫作");
    expect(filterRows(bots, "沒有")).toHaveLength(0);
  });
});
