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
import { emit } from "../../lib/events.testutil";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { stubBrowser } from "../../ui/browser.testutil";
import { currentToasts, resetToasts } from "../../ui/toastStore";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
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
  resetToasts();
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
  it("a phone gets today and the days that have something, from three days ago", async () => {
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
    expect(screen.getByText("12 月 16 日（三）")).toBeTruthy();
    // days with nothing on them are left out
    expect(screen.queryByText("12 月 12 日（六）")).toBeNull();
    expect(screen.queryByText("12 月 22 日（二）")).toBeNull();
    const url = api.called("GET /schedule")[0].url;
    expect(Number(url.searchParams.get("from"))).toBe(
      new Date(2026, 11, 12).getTime(),
    );
  });

  // a list with nothing to show never fills the window, so its end is always in view
  it("a phone stops loading by itself after weeks of nothing", async () => {
    stubBrowser(true);
    vi.stubGlobal(
      "IntersectionObserver",
      class {
        constructor(private seen: (e: object[]) => void) {}
        private timer?: ReturnType<typeof setTimeout>;
        observe() {
          this.timer = setTimeout(() => this.seen([{ isIntersecting: true }]));
        }
        disconnect() {
          clearTimeout(this.timer);
        }
      },
    );
    const api = fakeApi();
    api.on("GET /schedule", {
      now_ms: NOW,
      schedules: [sched({ next_ms: null })],
      runs: [],
    });
    render(<SchedulePage bots={BOTS} />);
    fireEvent.click(
      await screen.findByRole("button", { name: "再看後面的日子" }),
    );
    await waitFor(() => expect(api.called("GET /schedule")).toHaveLength(6));
    await act(async () => {
      await new Promise((r) => setTimeout(r, 30));
    });
    expect(api.called("GET /schedule")).toHaveLength(6);
  });

  for (const phone of [false, true])
    it(`with no schedule at all one button makes the first (${phone ? "phone" : "desktop"})`, async () => {
      stubBrowser(phone);
      vi.stubGlobal(
        "IntersectionObserver",
        class {
          observe() {}
          disconnect() {}
        },
      );
      const api = fakeApi();
      api.on("GET /schedule", { now_ms: NOW, schedules: [], runs: [] });
      render(<SchedulePage bots={BOTS} />);
      fireEvent.click(
        await screen.findByRole("button", { name: "加一個排程" }),
      );
      expect(screen.getByRole("dialog", { name: "新排程" })).toBeTruthy();
      expect(screen.queryByText("即將執行")).toBeNull();
    });

  it("right-clicking a schedule opens context actions: run, pause, edit, and undoable delete", async () => {
    const api = fakeApi();
    api.on("GET /schedule", (_b: unknown, _p: unknown, url: URL) =>
      calendar(url),
    );
    api.on("POST /flows/:id/run", () => ({ run_id: 10 }));
    api.on("POST /flows/:id/pause", () => ({
      schedule: { next_ms: null, paused: true, paused_why: "", last_ms: null },
    }));
    api.on("POST /schedule/next", () => ({ next_ms: NOW + 3_600_000 }));
    api.on("GET /flows/:id", () => ({
      id: 1,
      name: "brief",
      graph: {
        nodes: [
          {
            id: 1,
            x: 0,
            y: 0,
            type: "trigger",
            on: "schedule",
            rule: { freq: "days", time: "07:00" },
          },
          {
            id: 2,
            x: 320,
            y: 0,
            type: "bot",
            bot: 2,
            task: "news",
            files: false,
          },
        ],
        edges: [{ from: 1, to: 2 }],
        notes: [],
      },
      created_ms: 1,
      updated_ms: 1,
    }));
    api.on("PUT /flows/:id", (b: unknown) => ({
      id: 1,
      ...(b as object),
      created_ms: 1,
      updated_ms: 2,
    }));
    api.on("DELETE /flows/:id", () => null);
    api.on("POST /flows/:id/restore", () => ({
      id: 1,
      name: "brief",
      graph: { nodes: [], edges: [], notes: [] },
      created_ms: 1,
      updated_ms: 3,
    }));

    render(<SchedulePage bots={BOTS} />);
    const chip = (
      await screen.findAllByRole("button", { name: "07:00 brief 還沒到" })
    )[0];

    fireEvent.contextMenu(chip, { clientX: 200, clientY: 160 });
    expect(screen.getByRole("menu", { name: "排程操作" })).toBeTruthy();
    await act(async () => {
      fireEvent.click(screen.getByRole("menuitem", { name: "立即跑一次" }));
    });
    expect(api.called("POST /flows/:id/run")).toHaveLength(1);

    fireEvent.contextMenu(chip, { clientX: 200, clientY: 160 });
    await act(async () => {
      fireEvent.click(screen.getByRole("menuitem", { name: "編輯排程" }));
    });
    expect(
      await screen.findByRole("dialog", { name: "編輯排程" }),
    ).toBeTruthy();
    fireEvent.change(screen.getByRole("textbox", { name: "做什麼" }), {
      target: { value: "每日晨報更新" },
    });
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "儲存" }));
    });
    await waitFor(() => expect(api.called("PUT /flows/:id")).toHaveLength(1));

    fireEvent.contextMenu(chip, { clientX: 200, clientY: 160 });
    await act(async () => {
      fireEvent.click(screen.getByRole("menuitem", { name: "刪除排程" }));
    });
    await waitFor(() =>
      expect(api.called("DELETE /flows/:id")).toHaveLength(1),
    );
    const toastItem = currentToasts()[0];
    expect(toastItem?.text).toBe("已刪除「brief」");
    expect(toastItem?.undo).toBeTypeOf("function");
    await act(async () => {
      toastItem?.undo?.();
    });
    await waitFor(() =>
      expect(api.called("POST /flows/:id/restore")).toHaveLength(1),
    );
  });

  it("deletes a multi-step scheduled workflow at once and supports slot right-click add", async () => {
    const api = fakeApi();
    api.on("GET /schedule", (_b: unknown, _p: unknown, url: URL) =>
      calendar(url),
    );
    api.on("POST /schedule/next", () => ({ next_ms: NOW + 3_600_000 }));
    api.on("GET /flows/:id", () => ({
      id: 1,
      name: "brief",
      graph: {
        nodes: [
          {
            id: 1,
            x: 0,
            y: 0,
            type: "trigger",
            on: "schedule",
            rule: { freq: "days", time: "07:00" },
          },
          {
            id: 2,
            x: 320,
            y: 0,
            type: "bot",
            bot: 2,
            task: "news",
            files: false,
          },
          {
            id: 3,
            x: 640,
            y: 0,
            type: "output",
            bot: 2,
            notify: true,
            save: false,
            text: "",
          },
        ],
        edges: [
          { from: 1, to: 2 },
          { from: 2, to: 3 },
        ],
        notes: [],
      },
      created_ms: 1,
      updated_ms: 1,
    }));
    api.on("DELETE /flows/:id", () => null);

    const { container } = render(<SchedulePage bots={BOTS} />);
    const chip = (
      await screen.findAllByRole("button", { name: "07:00 brief 還沒到" })
    )[0];

    fireEvent.contextMenu(chip, { clientX: 200, clientY: 160 });
    await act(async () => {
      fireEvent.click(screen.getByRole("menuitem", { name: "刪除排程" }));
    });
    await waitFor(() =>
      expect(api.called("DELETE /flows/:id")).toHaveLength(1),
    );

    const cell = container.querySelector(".sch-cell");
    expect(cell).toBeTruthy();
    fireEvent.contextMenu(cell as Element, { clientX: 180, clientY: 220 });
    fireEvent.click(screen.getByRole("menuitem", { name: "在此時間新增排程" }));
    expect(await screen.findByRole("dialog", { name: "新排程" })).toBeTruthy();
  });
});
