import { describe, expect, it } from "vitest";
import { rank, score, step, whenLabel } from "./match";

describe("score", () => {
  it("ignores case and matches substrings", () => {
    expect(score("AB", "xxabxx")).toBe(3);
    expect(score("客", "客服")).toBe(0);
    expect(score("z", "abc")).toBeNull();
    expect(score("  ", "abc")).toBe(0);
  });
});

describe("rank", () => {
  it("puts prefixes first, then earlier matches, keeping ties in order", () => {
    const names = ["週末客人名單", "客訴回覆", "客服", "新客"];
    expect(rank("客", names, (n) => n)).toEqual([
      "客訴回覆",
      "客服",
      "新客",
      "週末客人名單",
    ]);
  });
  it("keeps everything for an empty query", () => {
    expect(rank("", ["b", "a"], (n) => n)).toEqual(["b", "a"]);
  });
});

describe("step", () => {
  it("wraps both ways", () => {
    expect(step(0, -1, 3)).toBe(2);
    expect(step(2, 1, 3)).toBe(0);
    expect(step(0, 1, 0)).toBe(0);
  });
});

describe("whenLabel", () => {
  const now = new Date(2026, 11, 2, 15).getTime();
  it("says today, yesterday, weekday, date", () => {
    expect(whenLabel(new Date(2026, 11, 2, 1).getTime(), now)).toBe("今天");
    expect(whenLabel(new Date(2026, 11, 1, 23).getTime(), now)).toBe("昨天");
    expect(whenLabel(new Date(2026, 10, 29).getTime(), now)).toBe("週日");
    expect(whenLabel(new Date(2026, 10, 1).getTime(), now)).toBe("11月1日");
  });
});
