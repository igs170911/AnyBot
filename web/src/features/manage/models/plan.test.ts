import { expect, test } from "vitest";
import type { Provider } from "../../../lib/api";
import { percentOf, planSummary, resetText } from "./plan";

const limit = { percent: 32.4, resets_at_ms: 0, status: "allowed", at_ms: 0 };

test("reset time names the day only when it is not today", () => {
  const now = new Date(2026, 11, 2, 8, 0);
  expect(resetText(new Date(2026, 11, 2, 9, 5).getTime(), now)).toBe(
    "09:05 重置",
  );
  expect(resetText(new Date(2026, 11, 7, 9, 0).getTime(), now)).toBe(
    "週一 09:00 重置",
  );
});

test("percent is rounded and kept within the bar", () => {
  expect(percentOf(limit)).toBe(32);
  expect(percentOf({ ...limit, percent: 140 })).toBe(100);
  expect(percentOf({ ...limit, percent: null })).toBe(0);
});

test("the list row shows the five hour use of Claude Code only", () => {
  const p = {
    agent_kind: "claude",
    plan: { five_hour: limit },
  } as unknown as Provider;
  expect(planSummary(p)).toBe("5 小時 32%");
  expect(planSummary({ ...p, plan: null })).toBeNull();
  expect(planSummary({ ...p, agent_kind: "codex" })).toBeNull();
});
