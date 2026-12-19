import fc from "fast-check";
import { describe, expect, it } from "vitest";
import type { DayUse, TaskStep } from "./activityApi";
import {
  badgeCount,
  cacheHitRate,
  cacheHitText,
  dayLabel,
  groupDays,
  groupSteps,
  humanBytes,
  rangeOf,
  statusPill,
  tokensText,
  totalInput,
  usd,
  whenText,
} from "./activityState";

const use = (
  day: number,
  bot: number,
  input: number,
  cost: number,
): DayUse => ({
  day,
  bot_id: bot,
  calls: 1,
  input,
  output: 10,
  cost,
  unpriced: false,
});

describe("activity numbers", () => {
  it("says_sizes_and_token_counts_short", () => {
    expect(humanBytes(320)).toBe("320 B");
    expect(humanBytes(1536)).toBe("1.5 KB");
    expect(humanBytes(5 * 1024 * 1024)).toBe("5.0 MB");
    expect(tokensText(950)).toBe("950");
    expect(tokensText(12_345)).toBe("12k");
    expect(tokensText(4_500_000)).toBe("4.5M");
  });

  it("shows_small_costs_with_enough_digits", () => {
    expect(usd(0)).toBe("$0");
    expect(usd(0.0105)).toBe("$0.0105");
    expect(usd(3.456)).toBe("$3.46");
  });

  // FR-act-12
  it("badge_is_waiting_plus_running", () => {
    expect(badgeCount({ waiting: 2, running: 3 })).toBe(5);
  });

  // FR-act-8
  it("maps_every_status_to_a_pill", () => {
    expect(statusPill("waiting")).toBe("wait");
    expect(statusPill("done")).toBe("ok");
    expect(statusPill("interrupted")).toBe("error");
    expect(statusPill("stopped")).toBe("untested");
  });

  it("computes_prompt_cache_hit_rate_and_labels", () => {
    expect(
      cacheHitRate({ input: 0, cache_read: 0, cache_write: 0 }),
    ).toBeNull();
    expect(cacheHitText({ input: 0 })).toBe("—");
    expect(
      cacheHitRate({ input: 200, cache_read: 600, cache_write: 200 }),
    ).toBe(60);
    expect(
      cacheHitText({ input: 2000, cache_read: 6000, cache_write: 0 }),
    ).toBe("75% (6.0k)");
    expect(cacheHitText({ input: 500, cache_read: 0 })).toBe("0%");
    expect(totalInput({ input: 200, cache_read: 600, cache_write: 100 })).toBe(
      900,
    );
    fc.assert(
      fc.property(
        fc.nat({ max: 1_000_000 }),
        fc.nat({ max: 1_000_000 }),
        fc.nat({ max: 1_000_000 }),
        (input, cache_read, cache_write) => {
          const r = cacheHitRate({ input, cache_read, cache_write });
          if (input + cache_read + cache_write === 0) {
            expect(r).toBeNull();
          } else {
            expect(r).toBeGreaterThanOrEqual(0);
            expect(r).toBeLessThanOrEqual(100);
          }
        },
      ),
    );
  });
});

describe("ranges and days", () => {
  it("today_starts_at_local_midnight_and_a_week_is_seven_days", () => {
    const now = new Date(2026, 11, 2, 15, 30).getTime();
    const today = rangeOf("today", now);
    expect(new Date(today.from).getHours()).toBe(0);
    expect(new Date(today.from).getDate()).toBe(2);
    expect(today.to).toBeGreaterThan(now);
    expect(new Date(rangeOf("week", now).from).getDate()).toBe(26);
  });

  it("labels_a_day_number_as_a_date", () => {
    expect(dayLabel(Date.UTC(2026, 11, 2) / 86_400_000)).toBe("2026-12-02");
  });

  it("shows_the_time_today_and_the_date_before", () => {
    const now = new Date(2026, 11, 2, 15, 30).getTime();
    expect(whenText(new Date(2026, 11, 2, 9, 5).getTime(), now)).toBe("09:05");
    expect(whenText(new Date(2026, 10, 30, 9, 5).getTime(), now)).toBe(
      "11/30 09:05",
    );
  });
});

describe("grouping", () => {
  it("groups_usage_by_day_newest_first_with_sums", () => {
    const g = groupDays([
      use(5, 1, 100, 1),
      use(6, 1, 50, 2),
      use(6, 2, 70, 3),
    ]);
    expect(g.map((d) => d.day)).toEqual([6, 5]);
    expect(g[0]?.input).toBe(120);
    expect(g[0]?.cost).toBe(5);
    expect(g[0]?.rows.length).toBe(2);
  });

  it("lists_what_a_task_did_by_kind_without_repeats", () => {
    const step = (kind: TaskStep["kind"], name: string, target: string) => ({
      seq: 1,
      name,
      kind,
      target,
      outcome: "done",
      duration_ms: 1,
      excerpt: "",
    });
    const g = groupSteps([
      step("read", "read_file", "a.txt"),
      step("read", "read_file", "a.txt"),
      step("write", "edit_file", "a.txt"),
      step("run", "shell", "make"),
      step(null, "now", ""),
    ]);
    expect(g.read.length).toBe(1);
    expect(g.write.length).toBe(1);
    expect(g.run[0]?.target).toBe("make");
    expect(g.send.length).toBe(0);
  });
});
