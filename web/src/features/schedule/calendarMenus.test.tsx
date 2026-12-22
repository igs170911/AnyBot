//! Right-clicks of 日程 in the month view and beside it, 暫停／繼續, and what is said when an action fails.
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { stubBrowser } from "../../ui/browser.testutil";
import { currentToasts, resetToasts } from "../../ui/toastStore";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

import { NOW, sched } from "./fixtures.testutil";
import { SchedulePage } from "./SchedulePage";

const day = (n: number, h: number) => new Date(2026, 11, n, h).getTime();

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(NOW);
  stubBrowser();
  window.location.hash = "#/schedule";
});
afterEach(() => {
  cleanup();
  resetToasts();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

/** The page with one schedule, paused or not as the server has it. */
function open(over: { failing?: string } = {}) {
  let paused = false;
  const flip = (to: boolean) => () => {
    if (over.failing) return reply(500, { error: over.failing });
    paused = to;
    return {
      schedule: { next_ms: null, paused, paused_why: "", last_ms: null },
    };
  };
  const api = fakeApi({
    "GET /schedule": (_b: unknown, _p: unknown, url: URL) => {
      const [from, to] = ["from", "to"].map((k) =>
        Number(url.searchParams.get(k)),
      );
      const planned = [day(16, 7), day(17, 7)].filter(
        (at) => at >= from && at < to,
      );
      return {
        now_ms: NOW,
        schedules: [sched({ paused, planned })],
        runs: [],
      };
    },
    "POST /flows/:id/pause": flip(true),
    "POST /flows/:id/resume": flip(false),
    "POST /flows/:id/run": flip(false),
    "POST /schedule/next": { next_ms: NOW + 3_600_000 },
  });
  render(<SchedulePage bots={[bot(2, { name: "研究助理" })]} />);
  return api;
}

const chips = (state: string) =>
  screen.queryAllByRole("button", { name: `07:00 brief ${state}` });
const rightClick = (el: Element) =>
  fireEvent.contextMenu(el, { clientX: 200, clientY: 160 });
const press = (name: string) =>
  fireEvent.click(screen.getByRole("menuitem", { name }));

describe("the calendar's right-click", () => {
  // FR-sch-13
  it("in a month: an entry has its actions, a day starts a schedule at 09:00 of that day", async () => {
    open();
    fireEvent.click(await screen.findByText("月"));
    await waitFor(() => expect(chips("還沒到")).toHaveLength(2));
    rightClick(chips("還沒到")[0]);
    expect(screen.getByRole("menu", { name: "排程操作" })).toBeTruthy();
    expect(screen.queryByRole("menu", { name: "時段操作" })).toBeNull();
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();

    rightClick(screen.getByRole("button", { name: "24" }));
    press("在此時間新增排程");
    const form = await screen.findByRole("dialog", { name: "新排程" });
    expect(within(form).getByLabelText<HTMLInputElement>("時間").value).toBe(
      "09:00",
    );
    // Thursday 24 December
    expect(
      within(form)
        .getByRole("button", { name: "四" })
        .getAttribute("aria-pressed"),
    ).toBe("true");
  });

  it("a click on a day of the month opens that day, a click on an entry its card", async () => {
    open();
    fireEvent.click(await screen.findByText("月"));
    await waitFor(() => expect(chips("還沒到")).toHaveLength(2));
    fireEvent.click(chips("還沒到")[0]);
    expect(await screen.findByRole("dialog", { name: "brief" })).toBeTruthy();
    fireEvent.keyDown(document, { key: "Escape" });
    fireEvent.click(screen.getByRole("button", { name: "24" }));
    expect(await screen.findByText("12 月 24 日 星期四")).toBeTruthy();
    expect(await screen.findByText("這一天沒有排定的事")).toBeTruthy();
  });

  // FR-sch-14, FR-sch-16
  it("即將執行 has the same menu; a paused schedule leaves it, and its entry can go on again", async () => {
    const api = open();
    const next = await screen.findByText(/明天 07:00/);
    rightClick(next);
    press("暫停排程");
    await waitFor(() => expect(chips("已暫停")).toHaveLength(2));
    expect(screen.queryByText(/明天 07:00/)).toBeNull();
    rightClick(chips("已暫停")[0]);
    expect(screen.queryByRole("menuitem", { name: "暫停排程" })).toBeNull();
    press("繼續排程");
    await waitFor(() => expect(chips("還沒到")).toHaveLength(2));
    expect(api.called("POST /flows/:id/pause")).toHaveLength(1);
    expect(api.called("POST /flows/:id/resume")).toHaveLength(1);
  });

  it("an action the server refuses says why, and the entry stays as it was", async () => {
    open({ failing: "資料庫鎖住了" });
    await waitFor(() => expect(chips("還沒到")).toHaveLength(2));
    for (const action of ["暫停排程", "立即跑一次"]) {
      resetToasts();
      rightClick(chips("還沒到")[0]);
      press(action);
      await waitFor(() =>
        expect(currentToasts()[0]?.text).toContain("資料庫鎖住了"),
      );
      expect(chips("還沒到")).toHaveLength(2);
    }
  });

  it("打開畫布 goes to the workflow", async () => {
    open();
    await waitFor(() => expect(chips("還沒到")).toHaveLength(2));
    rightClick(chips("還沒到")[0]);
    press("打開畫布");
    expect(window.location.hash).toBe("#/automation/1");
  });
});
