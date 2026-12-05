import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Calendar } from "../../lib/api/schedule";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { stubBrowser } from "../../ui/browser.testutil";
import { emit } from "../shell/events.testutil";
import { bot } from "../shell/fixtures.testutil";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../shell/events.testutil")).eventStreamMock,
);

import { NOW, sched } from "./fixtures.testutil";
import { SchedulePage } from "./SchedulePage";

const BOTS = [bot(2, { name: "研究助理" })];

function calendar(url: URL): Calendar {
  const from = Number(url.searchParams.get("from"));
  const day = (n: number, h: number) => new Date(2026, 11, n, h).getTime();
  const many = [0, 15, 30, 59].map((m) => day(16, 11) + m * 60_000);
  return {
    now_ms: NOW,
    schedules: [
      sched({ planned: [day(16, 7), day(17, 7)].filter((t) => t >= from) }),
      sched({ id: 4, name: "巡檢", rule: { freq: "hours" }, planned: many }),
    ],
    runs: [
      {
        id: 9,
        flow_id: 1,
        by: "schedule",
        state: "done",
        why: null,
        unchanged: false,
        at_ms: day(15, 7),
        ended_ms: null,
        thread_id: 30,
      },
    ],
    missed: [],
  };
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(NOW);
  stubBrowser();
  window.location.hash = "#/schedule";
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("SchedulePage", () => {
  // FR-sch-13, FR-sch-14, FR-sch-16
  it("shows this week from Monday, entries, 即將執行, and moves with ‹ ›", async () => {
    const api = fakeApi();
    api.on("GET /schedule", (_b: unknown, _p: unknown, url: URL) =>
      calendar(url),
    );
    render(<SchedulePage bots={BOTS} />);
    expect(await screen.findByText("12 月 14 日 – 20 日")).toBeTruthy();
    expect(screen.getByText("一 12/14")).toBeTruthy();
    await screen.findByRole("button", { name: "07:00 brief 完成" });
    expect(
      screen.getAllByRole("button", { name: "07:00 brief 還沒到" }),
    ).toHaveLength(2);
    expect(screen.getByText("還有 1 個")).toBeTruthy();
    expect(screen.getByText("明天 07:00 · 每天")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "07:00 brief 完成" }));
    expect(window.location.hash).toBe("#/chat/2/30");

    fireEvent.click(screen.getByRole("button", { name: "往後" }));
    expect(await screen.findByText("12 月 21 日 – 27 日")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "今天" }));
    expect(await screen.findByText("12 月 14 日 – 20 日")).toBeTruthy();
    const before = api.called("GET /schedule").length;
    act(() => emit("flow.run"));
    await waitFor(() =>
      expect(api.called("GET /schedule").length).toBeGreaterThan(before),
    );
  });

  // FR-sch-13
  it("a month shows three a day and 還有 N 個 opens that day", async () => {
    const api = fakeApi();
    api.on("GET /schedule", (_b: unknown, _p: unknown, url: URL) =>
      calendar(url),
    );
    render(<SchedulePage bots={BOTS} />);
    fireEvent.click(await screen.findByText("月"));
    expect(await screen.findByText("2026 年 12 月")).toBeTruthy();
    fireEvent.click(await screen.findByText("還有 2 個"));
    expect(await screen.findByText("12 月 16 日 星期三")).toBeTruthy();
    expect(
      screen.getAllByRole("button", { name: /^11:\d\d 巡檢/ }),
    ).toHaveLength(4);
  });

  // FR-sch-20
  it("a phone gets a list from three days ago, loading on", async () => {
    stubBrowser(true);
    vi.stubGlobal(
      "IntersectionObserver",
      class {
        observe() {}
        disconnect() {}
      },
    );
    const api = fakeApi();
    api.on("GET /schedule", (_b: unknown, _p: unknown, url: URL) =>
      calendar(url),
    );
    render(<SchedulePage bots={BOTS} />);
    expect(await screen.findByText("今天・12 月 15 日（二）")).toBeTruthy();
    expect(screen.getByText("12 月 12 日（六）")).toBeTruthy();
    expect(screen.getByText("12 月 22 日（二）")).toBeTruthy();
    expect(screen.queryByText("12 月 23 日（三）")).toBeNull();
    const url = api.called("GET /schedule")[0].url;
    expect(Number(url.searchParams.get("from"))).toBe(
      new Date(2026, 11, 12).getTime(),
    );
  });
});
