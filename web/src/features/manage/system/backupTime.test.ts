import { describe, expect, it } from "vitest";
import { whenText } from "./backupTime";

const at = (d: number, h: number, min = 0) =>
  new Date(2026, 11, d, h, min).getTime();

describe("whenText", () => {
  const now = at(6, 10);
  it("says today, yesterday, a date, or a week's", () => {
    expect(whenText(at(6, 4), false, now)).toBe("今天 04:00");
    expect(whenText(at(5, 4, 5), false, now)).toBe("昨天 04:05");
    expect(whenText(at(1, 23, 59), false, now)).toBe("12/1 23:59");
    expect(whenText(at(1, 4), true, now)).toBe("12/1（週）");
  });
});
