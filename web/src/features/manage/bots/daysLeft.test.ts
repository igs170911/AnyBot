import { describe, expect, it } from "vitest";
import { daysLeft } from "./daysLeft";

const DAY = 86_400_000;

describe("daysLeft", () => {
  // FR-bot-11 (fake clock: `now` is passed in)
  it("counts_whole_days_rounding_up_and_never_below_one", () => {
    const now = 1_800_000_000_000;
    expect(daysLeft(now + 30 * DAY, now)).toBe(30);
    expect(daysLeft(now + 2 * DAY - 1, now)).toBe(2);
    expect(daysLeft(now + 1, now)).toBe(1);
    expect(daysLeft(now - DAY, now)).toBe(1);
  });
});
