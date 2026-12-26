import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Calendar } from "../../lib/api/schedule";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { stubBrowser } from "../../ui/browser.testutil";
import { pick } from "../../ui/select.testutil";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

import { emit } from "../../lib/events.testutil";
import { NOW, sched } from "./fixtures.testutil";
import { SchedulePage } from "./SchedulePage";

const BOTS = [
  bot(2, { name: "研究助理" }),
  bot(3, { name: "寫手" }),
  bot(5, { name: "閒著的" }),
];
const at = (d: number, h: number) => new Date(2026, 11, d, h).getTime();
const RESEARCH = sched({ planned: [at(16, 7)] });
const WRITING = sched({
  id: 4,
  name: "週報",
  bot: 3,
  bots: [3],
  planned: [at(17, 9)],
});
const calendar = (schedules = [RESEARCH, WRITING]): Calendar => ({
  now_ms: NOW,
  schedules,
  runs: [],
});

/** The end of the list is always in view. */
class AlwaysInView {
  private timer?: ReturnType<typeof setTimeout>;
  constructor(private seen: (e: object[]) => void) {}
  observe() {
    this.timer = setTimeout(() => this.seen([{ isIntersecting: true }]));
  }
  disconnect() {
    clearTimeout(this.timer);
  }
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(NOW);
  stubBrowser();
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const entry = (name: string) =>
  screen.queryByRole("button", { name: new RegExp(`^\\d\\d:\\d\\d ${name}`) });

describe("the Bot filter of the calendar", () => {
  it("shows one Bot's schedules, on the grid and in 即將執行, and starts a new one with it", async () => {
    fakeApi().on("GET /schedule", calendar());
    render(<SchedulePage bots={BOTS} />);
    await waitFor(() => expect(entry("週報")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: "看哪個 Bot" }));
    // a Bot with no schedule is not offered
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual([
      "所有 Bot",
      "研究助理",
      "寫手",
    ]);
    fireEvent.click(screen.getByRole("option", { name: "寫手" }));
    expect(entry("週報")).toBeTruthy();
    expect(screen.queryByText("brief")).toBeNull();

    // it stays while moving through the weeks and the views
    fireEvent.click(screen.getByText("月"));
    await screen.findByText("2026 年 12 月");
    expect(screen.queryByText("brief")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "排程" }));
    expect(screen.getByRole("button", { name: "誰" }).textContent).toBe("寫手");
    fireEvent.click(screen.getByRole("button", { name: "取消" }));

    pick("看哪個 Bot", "所有 Bot");
    expect(entry("brief")).toBeTruthy();
  });

  it("goes back to every Bot when the picked one has no schedule left", async () => {
    const api = fakeApi();
    const third = sched({ id: 6, name: "巡檢", bot: 5, bots: [5] });
    let now = [RESEARCH, WRITING, third];
    api.on("GET /schedule", () => calendar(now));
    render(<SchedulePage bots={BOTS} />);
    await waitFor(() => expect(entry("週報")).toBeTruthy());
    pick("看哪個 Bot", "寫手");
    expect(entry("brief")).toBeNull();
    now = [RESEARCH, third];
    emit("flow.changed");
    await waitFor(() => expect(entry("brief")).toBeTruthy());
    expect(screen.getByRole("button", { name: "看哪個 Bot" }).textContent).toBe(
      "所有 Bot",
    );
  });

  it("is not there when only one Bot has schedules", async () => {
    fakeApi().on("GET /schedule", calendar([RESEARCH]));
    render(<SchedulePage bots={BOTS} />);
    await waitFor(() => expect(entry("brief")).toBeTruthy());
    expect(screen.queryByRole("button", { name: "看哪個 Bot" })).toBeNull();
  });

  // the other Bot's days are hidden, so the end of the list is always in view
  it("a phone filters too, and stops loading after weeks with nothing of that Bot", async () => {
    stubBrowser(true);
    vi.stubGlobal("IntersectionObserver", AlwaysInView);
    const api = fakeApi();
    api.on("GET /schedule", (_b: unknown, _p: unknown, url: URL) => {
      const from = Number(url.searchParams.get("from"));
      return calendar([
        { ...RESEARCH, planned: [from + 4 * 86_400_000] },
        { ...WRITING, planned: [] },
      ]);
    });
    render(<SchedulePage bots={BOTS} />);
    await screen.findByRole("button", { name: "看哪個 Bot" });
    pick("看哪個 Bot", "寫手");
    await screen.findByRole("button", { name: "再看後面的日子" });
    expect(entry("brief")).toBeNull();
    const asked = api.called("GET /schedule").length;
    await new Promise((r) => setTimeout(r, 50));
    expect(api.called("GET /schedule")).toHaveLength(asked);
  });
});
