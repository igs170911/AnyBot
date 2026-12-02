import { describe, expect, it } from "vitest";
import { compareCells, isNumeric, numberOf, toCsv, toTsv } from "./tableData";

describe("tableData", () => {
  it("reads numbers with signs, commas, currency and percent", () => {
    expect(numberOf("62,400")).toBe(62400);
    expect(numberOf("−3.5%")).toBe(-3.5);
    expect(numberOf("$12")).toBe(12);
    expect(numberOf("快")).toBeNull();
    expect(isNumeric(["1", "2,000"])).toBe(true);
    expect(isNumeric(["1", "a"])).toBe(false);
  });
  it("sorts numbers by value and words by text", () => {
    expect(compareCells("9", "10", true)).toBeLessThan(0);
    expect(compareCells("9", "10", false)).toBeGreaterThan(0);
  });
  // FR-chat-34
  it("makes TSV and CSV with quoting", () => {
    const rows = [
      ["名", "說明"],
      ["甲", 'a,"b"'],
    ];
    expect(toTsv(rows)).toBe('名\t說明\n甲\ta,"b"');
    expect(toCsv(rows)).toBe('﻿名,說明\r\n甲,"a,""b"""');
  });
});
