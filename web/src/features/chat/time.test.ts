import { describe, expect, it } from "vitest";
import { dateLabel, needsStamp } from "./time";

const at = (y: number, mo: number, d: number, h: number, mi: number) =>
  new Date(y, mo - 1, d, h, mi).getTime();
const NOW = at(2026, 12, 2, 12, 0);

describe("dateLabel", () => {
  it("shows only the time today", () => {
    expect(dateLabel(at(2026, 12, 2, 9, 50), NOW)).toBe("上午9:50");
    expect(dateLabel(at(2026, 12, 2, 18, 5), NOW)).toBe("下午6:05");
    expect(dateLabel(at(2026, 12, 2, 0, 7), NOW)).toBe("上午12:07");
    expect(dateLabel(at(2026, 12, 2, 12, 0), NOW)).toBe("下午12:00");
  });
  // FR-chat-31
  it("adds the day and weekday this year", () => {
    expect(dateLabel(at(2026, 11, 2, 9, 50), NOW)).toBe("11月2日週一 上午9:50");
  });
  it("adds the year for older ones", () => {
    expect(dateLabel(at(2025, 11, 2, 9, 50), NOW)).toBe(
      "2025年11月2日 上午9:50",
    );
  });
});

describe("needsStamp", () => {
  // FR-chat-31
  it("needs one for the first message, a long gap or a new day", () => {
    expect(needsStamp(null, at(2026, 12, 2, 9, 0))).toBe(true);
    expect(needsStamp(at(2026, 12, 2, 9, 0), at(2026, 12, 2, 9, 31))).toBe(
      true,
    );
    expect(needsStamp(at(2026, 12, 1, 23, 50), at(2026, 12, 2, 0, 5))).toBe(
      true,
    );
  });
  it("needs none within 30 minutes of the same day", () => {
    expect(needsStamp(at(2026, 12, 2, 9, 0), at(2026, 12, 2, 9, 30))).toBe(
      false,
    );
  });
});
