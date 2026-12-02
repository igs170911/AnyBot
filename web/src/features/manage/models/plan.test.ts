import { expect, test } from "vitest";
import type { PlanRow, Provider } from "../../../lib/api";
import {
  agoText,
  highestRow,
  planSummary,
  resetText,
  rowReset,
  stateText,
  usedLeft,
  weekStart,
} from "./plan";

const row = (
  label: string,
  used: number | null,
  severity = "normal",
): PlanRow => ({
  label,
  used_percent: used,
  resets_at_ms: null,
  reset_text: null,
  severity,
});

test("reset time names the day only when it is not today", () => {
  const now = new Date(2026, 11, 2, 8, 0);
  expect(resetText(new Date(2026, 11, 2, 9, 5).getTime(), now)).toBe(
    "09:05 重置",
  );
  expect(resetText(new Date(2026, 11, 7, 9, 0).getTime(), now)).toBe(
    "週一 09:00 重置",
  );
  expect(rowReset({ ...row("a", 1), reset_text: "resets 14:30" })).toBe(
    "resets 14:30",
  );
});

test("the week starts on Monday 00:00 local time", () => {
  const wed = new Date(2026, 11, 2, 15, 30);
  expect(weekStart(wed)).toBe(new Date(2026, 10, 30).getTime());
  const sun = new Date(2026, 11, 6, 23, 59);
  expect(weekStart(sun)).toBe(new Date(2026, 10, 30).getTime());
  const mon = new Date(2026, 11, 7, 0, 0);
  expect(weekStart(mon)).toBe(mon.getTime());
});

test("used and left, and the age of a result", () => {
  expect(usedLeft(32.4)).toBe("已用 32% · 剩 68%");
  expect(agoText(0, 30_000)).toBe("剛剛更新");
  expect(agoText(0, 5 * 60_000)).toBe("5 分鐘前更新");
  expect(agoText(0, 3 * 3_600_000)).toBe("3 小時前更新");
  expect(stateText(row("a", null, "warning"))).toBe("快到上限");
});

test("the list row shows the row used most, never an unknown percent", () => {
  const rows = [
    row("5 小時", 32),
    row("本週（全部）", 18),
    row("本週 · Opus", 40),
  ];
  expect(highestRow(rows)?.label).toBe("本週 · Opus");
  const p = { plan: { rows, text: null, at_ms: 0 } } as unknown as Provider;
  expect(planSummary(p)).toBe("本週 · Opus 40%");
  const state = { plan: { rows: [row("5 小時", null)], text: null, at_ms: 0 } };
  expect(planSummary(state as unknown as Provider)).toBeNull();
  expect(planSummary({ plan: null } as unknown as Provider)).toBeNull();
});
