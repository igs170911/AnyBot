import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { PhoneHome } from "./PhoneHome";

beforeEach(() => {
  vi.stubGlobal("matchMedia", () => ({
    matches: true,
    addEventListener() {},
    removeEventListener() {},
  }));
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const NOW = Date.now();
const BOTS = [
  bot(1, {
    name: "Alpha",
    last_active_ms: NOW - 3 * 60_000,
    last_line: "see **you**",
    state: { need: "waiting", thread_id: 11 },
  }),
  bot(2, {
    name: "Beta",
    last_active_ms: NOW - 1000,
    state: { need: "unread", thread_id: 21 },
  }),
  bot(3, { name: "Gamma" }),
];

function setup(bots = BOTS, routes: Record<string, unknown> = {}) {
  const api = fakeApi({
    ...routes,
  });
  const changed = vi.fn();
  render(
    <PhoneHome
      bots={bots}
      answering={{}}
      changed={changed}
      onLoggedOut={() => {}}
    />,
  );
  return { api, changed };
}

describe("PhoneHome", () => {
  it("lists every bot, most recent first, with last line, age and dots", () => {
    setup();
    const rows = screen
      .getAllByRole("link")
      .filter((a) => a.className === "ph-row");
    expect(rows.map((r) => r.querySelector("b")?.textContent)).toEqual([
      "Beta",
      "Alpha",
      "Gamma",
    ]);
    // Alpha waits: that says more than its last words
    expect(screen.getByText(t("shell.dot.waiting"))).toBeTruthy();
    expect(screen.queryByText("see you")).toBeNull();
    expect(screen.getByText(t("shell.ago.min", { n: 3 }))).toBeTruthy();
    expect(screen.getAllByText(t("shell.phone.neverChatted"))).toHaveLength(2);
    expect(
      screen.getByRole("img", { name: t("shell.dot.waiting") }),
    ).toBeTruthy();
    expect(
      screen.getByRole("img", { name: t("shell.dot.unread") }),
    ).toBeTruthy();
  });

  it("one tap on a bot that waits opens the conversation that waits", () => {
    setup();
    const link = (name: string) =>
      screen.getByText(name).closest("a")?.getAttribute("href");
    expect(link("Alpha")).toBe("#/chat/1/11");
    expect(link("Gamma")).toBe("#/chat/3");
  });

  it("says so when there are no bots", () => {
    setup([]);
    expect(screen.getByText(t("shell.phone.noBots"))).toBeTruthy();
  });

  it("typing filters bots locally and lists matching conversations from the server", async () => {
    const { api } = setup(BOTS, {
      "GET /search": {
        results: [
          {
            kind: "message",
            bot_id: 1,
            thread_id: 7,
            thread_title: "Trip",
            seq: 3,
            snippet: "to **Rome**",
          },
        ],
      },
    });
    fireEvent.change(screen.getByLabelText(t("shell.find.label")), {
      target: { value: "alp" },
    });
    expect(screen.queryByText("Gamma")).toBeNull();
    const hit = await screen.findByText("to Rome");
    expect(hit.closest("a")?.getAttribute("href")).toBe("#/chat/1/7/3");
    expect(api.called("GET /search")[0].url.searchParams.get("q")).toBe("alp");
    expect(screen.getByText("Alpha · Trip")).toBeTruthy();
    fireEvent.change(screen.getByLabelText(t("shell.find.label")), {
      target: { value: "" },
    });
    expect(screen.queryByText("to Rome")).toBeNull();
  });

  it("the tab bar links to the other pages", () => {
    setup();
    const tabs = screen.getByRole("navigation", {
      name: t("shell.phone.tabs"),
    });
    const hrefs = Array.from(tabs.querySelectorAll("a")).map((a) =>
      a.getAttribute("href"),
    );
    // 「現在」 in place of the old 任務 tab (user, 12-23)
    expect(hrefs).toEqual(["#/now", "#/", "#/outputs", "#/more"]);
  });

  it("the compose button opens the new-Bot dialog", async () => {
    setup(BOTS, {
      "GET /bot-templates": { templates: [] },
      "GET /providers": { providers: [] },
    });
    fireEvent.click(screen.getByRole("button", { name: t("shell.add") }));
    expect(screen.getByRole("dialog", { name: t("shell.add") })).toBeTruthy();
  });
});
