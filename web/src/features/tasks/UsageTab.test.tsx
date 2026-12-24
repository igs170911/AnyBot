import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { emit } from "../../lib/events.testutil";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

import { dayLabel } from "../../lib/activityState";
import { toolName } from "../../lib/toolName";
import { UsageTab } from "./UsageTab";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const BOTS = [bot(1, { name: "Alpha" })];
const DAY = 20_000;
const USAGE = {
  days: [
    {
      day: DAY,
      bot_id: 1,
      calls: 3,
      input: 1200,
      output: 800,
      cache_read: 3600,
      cache_write: 200,
      cost: 0.5,
      unpriced: false,
    },
    {
      day: DAY,
      bot_id: 9,
      calls: 1,
      input: 100,
      output: 50,
      cache_read: 0,
      cache_write: 0,
      cost: 0,
      unpriced: true,
    },
  ],
  tools: [
    { bot_id: 1, tool: "bash", n: 4 },
    { bot_id: 1, tool: "click", n: 2 },
  ],
};

describe("UsageTab", () => {
  it("shows totals, a table per day with unknown Bots as #id, and tool counts", async () => {
    fakeApi({ "GET /usage": USAGE });
    render(<UsageTab bots={BOTS} />);
    await screen.findByText("#9");
    expect(screen.getByTestId("us-input").textContent).toBe("5.1k");
    expect(screen.getByTestId("us-cache").textContent).toBe("71%");
    expect(screen.getByTestId("us-cache-read").textContent).toBe(
      t("tasks.usage.cacheRead", { n: "3.6k" }),
    );
    expect(screen.getByTestId("us-output").textContent).toBe("850");
    expect(screen.getByTestId("us-cost").textContent).toBe("$0.50");
    expect(screen.getByText("72% (3.6k)")).toBeTruthy();
    expect(screen.getAllByText("Alpha").length).toBeGreaterThan(0);
    expect(screen.getByText(t("tasks.usage.noPrice"))).toBeTruthy();
    expect(
      screen
        .getByRole("link", { name: t("tasks.usage.setPrice") })
        .getAttribute("href"),
    ).toBe("#/manage/models");
    expect(document.querySelector(".us-tools span")?.textContent).toBe(
      `bash ×4　${t("tasks.usage.clicks")} ×2`,
    );
  });

  it("calls the last two days by name, and tools by what they do", async () => {
    const at = Date.now();
    const today = Math.floor(
      (at - new Date(at).getTimezoneOffset() * 60_000) / 86_400_000,
    );
    const day = (n: number) => ({ ...USAGE.days[0], day: today - n });
    fakeApi({
      "GET /usage": {
        days: [day(0), day(1), day(9)],
        tools: [{ bot_id: 1, tool: "web_search", n: 2 }],
      },
    });
    render(<UsageTab bots={BOTS} />);
    const heads = (await screen.findAllByRole("heading")).map(
      (h) => h.textContent,
    );
    expect(heads).toContain(t("tasks.usage.today"));
    expect(heads).toContain(t("shell.ago.yesterday"));
    expect(heads).toContain(dayLabel(today - 9));
    expect(document.querySelector(".us-tools span")?.textContent).toBe(
      `${toolName("web_search")} ×2`,
    );
  });

  // INV-usage-3
  it("names the calls no Bot made", async () => {
    const day = { ...USAGE.days[0], bot_id: 0 };
    fakeApi({ "GET /usage": { days: [day], tools: [] } });
    render(<UsageTab bots={BOTS} />);
    expect(await screen.findByText(t("tasks.usage.noBot"))).toBeTruthy();
  });

  it("asks for a wider range when the span changes", async () => {
    const api = fakeApi({ "GET /usage": { days: [], tools: [] } });
    render(<UsageTab bots={BOTS} />);
    await screen.findByText(t("tasks.usage.empty"));
    const span = (i: number) => {
      const u = api.called("GET /usage")[i].url;
      return (
        Number(u.searchParams.get("to")) - Number(u.searchParams.get("from"))
      );
    };
    fireEvent.click(
      screen.getByRole("radio", { name: t("tasks.usage.month") }),
    );
    await waitFor(() => expect(api.called("GET /usage")).toHaveLength(2));
    expect(span(1)).toBeGreaterThan(span(0) * 10);
    expect(
      api.called("GET /usage")[1].url.searchParams.get("tz"),
    ).not.toBeNull();
  });

  it("shows the server's error", async () => {
    fakeApi({ "GET /usage": () => reply(500, { error: "db down" }) });
    render(<UsageTab bots={BOTS} />);
    await waitFor(() =>
      expect(document.querySelector(".ui-error-note")).toBeTruthy(),
    );
  });

  // FR-act-19
  it("a finished turn refreshes the numbers", async () => {
    const api = fakeApi({ "GET /usage": { days: [], tools: [] } });
    render(<UsageTab bots={BOTS} />);
    await screen.findByText(t("tasks.usage.empty"));
    // the refresh waits a moment; fake time steps past it instead of sleeping
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      act(() => emit("tool.finished"));
      act(() => emit("model.call"));
      expect(api.called("GET /usage")).toHaveLength(1);
      await act(() => vi.advanceTimersByTimeAsync(1000));
    } finally {
      vi.useRealTimers();
    }
    await waitFor(() => expect(api.called("GET /usage")).toHaveLength(2));
  });
});
