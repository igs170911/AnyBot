import fc from "fast-check";
import { describe, expect, it } from "vitest";
import { t } from "../../i18n";
import type { Calendar } from "../../lib/api/schedule";
import { bot } from "../../lib/fixtures.testutil";
import { repeatText, whenText } from "../../lib/scheduleRule";
import { addDays, dayStart, span, step, weekStart } from "./dates";
import { NOW, sched } from "./fixtures.testutil";
import { bandOf, bands, entries, shownFor, upcoming } from "./model";
import { rangeText } from "./rangeText";

const H = 3_600_000;

describe("dates", () => {
  // FR-sch-13
  it("weeks start on Monday, months show six weeks, ‹ › move a view", () => {
    expect(new Date(weekStart(NOW)).getDate()).toBe(14);
    const m = span("month", NOW);
    expect(m.days).toBe(42);
    expect(new Date(m.from).getDay()).toBe(1);
    expect(new Date(m.from).getDate()).toBe(30);
    expect(new Date(step("month", NOW, 1)).getMonth()).toBe(0);
    expect(step("week", NOW, -1)).toBe(addDays(NOW, -7));
    expect(span("day", NOW).from).toBe(dayStart(NOW));
    expect(rangeText("week", NOW, t)).toBe("12 月 14 日 – 20 日");
    expect(rangeText("week", new Date(2026, 11, 31).getTime(), t)).toBe(
      "12 月 28 日 – 1 月 3 日",
    );
    expect(rangeText("month", NOW, t)).toBe("2026 年 12 月");
    expect(rangeText("day", NOW, t)).toBe("12 月 15 日 星期二");
  });
});

describe("entries", () => {
  // FR-sch-13, FR-sch-20
  it("lists a schedule that comes round too often as one entry a day with a count", () => {
    const cal: Calendar = {
      now_ms: NOW,
      schedules: [
        sched({
          rule: { freq: "minutes", every: 5 },
          planned_days: [
            { at_ms: NOW + H, count: 100 },
            { at_ms: NOW + 25 * H, count: 288 },
          ],
        }),
      ],
      runs: [],
    };
    const list = entries(cal, t);
    expect(list.map((e) => e.tags)).toEqual([["共 100 次"], ["共 288 次"]]);
    expect(list.every((e) => e.kind === "planned")).toBe(true);
  });

  // FR-sch-14, FR-sch-12, FR-sch-17
  it("turn runs and times to come into calendar entries", () => {
    const cal: Calendar = {
      now_ms: NOW,
      schedules: [
        sched({ planned: [NOW + 21 * H] }),
        sched({ id: 3, name: "週報", paused: true, planned: [NOW + 3 * H] }),
      ],
      runs: [
        {
          id: 9,
          flow_id: 1,
          by: "manual",
          state: "done",
          why: null,
          unchanged: true,
          at_ms: NOW - 2 * H,
          ended_ms: NOW,
          thread_id: 5,
        },
        {
          id: 10,
          flow_id: 1,
          by: "schedule",
          state: "failed",
          why: null,
          unchanged: false,
          unverified: true,
          at_ms: NOW - H,
          ended_ms: NOW,
          thread_id: null,
        },
        {
          id: 11,
          flow_id: 1,
          by: "schedule",
          state: "waiting",
          why: null,
          unchanged: false,
          at_ms: NOW - 30_000,
          ended_ms: null,
          thread_id: 6,
        },
      ],
    };
    const got = entries(cal, t);
    expect(got.map((e) => e.kind)).toEqual([
      "done",
      "failed",
      "running",
      "paused",
      "planned",
    ]);
    expect(got[0].tags).toEqual(["手動", "沒有變化"]);
    // FR-sch-16; a scheduled run has no tag of its own, however late it ran (FR-sch-8)
    expect(got[1].tags).toEqual(["沒驗證"]);
    expect(got[3].name).toBe("週報");
    expect(got[0].bot).toBe(2);
  });
});

describe("bands", () => {
  it("cover 07:00 to 19:00, wider when an entry is earlier or later", () => {
    expect(bands([])).toEqual([7, 9, 11, 13, 15, 17, 19]);
    const early = [
      { at: new Date(2026, 11, 15, 5, 30).getTime() },
      { at: new Date(2026, 11, 15, 22).getTime() },
    ];
    const b = bands(early as never);
    expect(b[0]).toBe(5);
    expect(b[b.length - 1]).toBe(21);
    expect(bandOf(new Date(2026, 11, 15, 8, 30).getTime(), [7, 9])).toBe(7);
  });
});

describe("upcoming", () => {
  // FR-sch-16
  it("lists each schedule's next time within 14 days, not paused, at most six", () => {
    const list = [
      ...[...Array(8).keys()].map((i) =>
        sched({ id: i + 1, next_ms: NOW + (i + 1) * H }),
      ),
      sched({ id: 20, next_ms: NOW + 2 * H, paused: true }),
      sched({ id: 21, next_ms: NOW + 15 * 24 * H }),
    ];
    const got = upcoming({ now_ms: NOW, schedules: list, runs: [] }, NOW);
    expect(got.map((s) => s.id)).toEqual([1, 2, 3, 4, 5, 6]);
  });

  it("says when in words", () => {
    expect(whenText(NOW + 3 * H, NOW, t)).toBe("今天 13:00");
    expect(whenText(NOW + 21.5 * H, NOW, t)).toBe("明天 07:30");
    expect(whenText(NOW + 2 * 24 * H, NOW, t)).toBe("週四 10:00");
    expect(whenText(NOW + 20 * 24 * H, NOW, t)).toBe("1/4 10:00");
  });
});

describe("repeatText", () => {
  it("says how each kind of rule repeats", () => {
    expect(repeatText({ freq: "days", time: "07:30" }, t)).toBe("每天");
    expect(repeatText({ freq: "weeks", days: ["tu", "sa"] }, t)).toBe(
      "每週二、六",
    );
    expect(
      repeatText({ freq: "weeks", days: ["mo", "tu", "we", "th", "fr"] }, t),
    ).toBe("每個工作日");
    expect(repeatText({ freq: "weeks", every: 2, days: ["mo"] }, t)).toBe(
      "每 2 週的週一",
    );
    expect(repeatText({ freq: "months", day: 31 }, t)).toBe("每月 31 號");
    expect(
      repeatText({ freq: "months", nth: { week: -1, day: "fr" } }, t),
    ).toBe("每月最後一個星期五");
    expect(repeatText({ freq: "months", nth: { week: 2, day: "mo" } }, t)).toBe(
      "每月第 2 個星期一",
    );
    expect(repeatText({ freq: "once", date: "2026-12-18" }, t)).toBe(
      "一次 12/18",
    );
    expect(repeatText({ freq: "minutes", every: 15 }, t)).toBe("每 15 分鐘");
    expect(repeatText({ freq: "hours" }, t)).toBe("每小時");
    expect(repeatText({ freq: "years", month: 2, day: 29 }, t)).toBe(
      "每年 2 月 29 日",
    );
  });
});

describe("shownFor", () => {
  const bots = [1, 2, 3, 4].map((id) => bot(id));
  // Bot 9 is gone; a workflow may have several Bots, or none
  const taking = fc.uniqueArray(fc.constantFrom(1, 2, 3, 4, 9), {
    maxLength: 3,
  });

  it("keeps exactly the schedules the Bot takes part in and their runs", () => {
    fc.assert(
      fc.property(
        fc.array(taking, { maxLength: 6 }),
        fc.constantFrom(null, 1, 2, 3, 4, 9),
        (all, picked) => {
          const schedules = all.map((b, id) =>
            sched({ id, bot: b[0] ?? null, bots: b }),
          );
          const runs = schedules.map((s) => ({
            id: s.id,
            flow_id: s.id,
            by: "schedule",
            state: "done" as const,
            why: null,
            unchanged: false,
            at_ms: NOW,
            ended_ms: null,
            thread_id: null,
          }));
          const cal: Calendar = { now_ms: NOW, schedules, runs };
          const got = shownFor(cal, bots, picked);
          const { only } = got;
          const offered = got.choices.some((b) => b.id === picked);
          expect(only).toBe(offered ? picked : null);
          const want = schedules.filter(
            (s) => only === null || s.bots.includes(only),
          );
          expect(got.cal.schedules).toEqual(want);
          expect(got.cal.runs.map((r) => r.flow_id)).toEqual(
            want.map((s) => s.id),
          );
          // whatever is offered has something to show
          for (const c of got.choices)
            expect(
              shownFor(cal, bots, c.id).cal.schedules.length,
            ).toBeGreaterThan(0);
        },
      ),
    );
  });
});
