import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { closeLive, useLive } from "../../lib/liveStore";
import type { Machine } from "../../lib/machinesApi";
import { ChatView } from "./ChatView";
import { botItem, mkBot, mkPage, push, stubBrowser } from "./chatKit.testutil";

vi.mock("../../lib/eventStream", async (orig) =>
  (await import("./chatKit.testutil")).streamMock(await orig()),
);

let restore = () => {};
beforeEach(() => {
  restore = stubBrowser();
  window.location.hash = "";
});
afterEach(() => {
  cleanup();
  closeLive();
  restore();
  vi.unstubAllGlobals();
});

const HOST: Machine = {
  id: 1,
  ref: "host",
  name: "studio",
  alias: "",
  is_host: true,
  online: true,
  caps: null,
  version: "",
  needs_update: false,
  last_seen_ms: null,
  fingerprint: "",
};

const atScreen = () =>
  mkPage({
    running: true,
    items: [
      botItem(2, "", {
        status: "running",
        steps: [
          {
            id: "s1",
            name: "computer",
            args: { action: "click" },
            state: "running",
            result: null,
            duration_ms: null,
            seq: 3,
          },
        ],
      }),
    ],
    last_seq: 3,
  });

const Probe = () => <i data-testid="live">{JSON.stringify(useLive())}</i>;

/** What the server says: the Bot has one picture, on the host. */
const liveOf = (kind: "screen" | "browser", taken: boolean) => ({
  current: kind,
  [kind]: { machine: { id: 1, name: "studio", is_host: true }, taken },
  sources: [],
});

function setup(kind: "screen" | "browser" = "screen") {
  const api = fakeApi({
    "GET /threads/:id/messages": atScreen(),
    "POST /threads/:id/viewed": { ok: true },
    "POST /threads/:id/read": { ok: true },
    "GET /threads/:id/draft": { text: "" },
    "PUT /threads/:id/draft": { ok: true },
    "GET /providers": { providers: [] },
    "GET /bots/:id": {
      ...mkBot(),
      threads: 1,
      models: { main: null, fallbacks: [] },
    },
    "GET /bot-templates": { templates: [] },
    "GET /threads/:id/context": {
      tokens: 10,
      window: 100,
      percent: 10,
      start_pct: 70,
      stop_pct: 90,
      summarized: false,
    },
    "GET /machines": { machines: [HOST], host_version: "1" },
    "GET /threads/:id/machine": { current: 1, machines: [HOST] },
    "GET /threads/:id/live": liveOf(kind, false),
    "PUT /machines/:id/screen/taken": { taken: true },
    "PUT /threads/:id/browser/taken": { taken: false },
  });
  render(
    <>
      <ChatView bot={mkBot()} threadId={1} />
      <Probe />
    </>,
  );
  return api;
}

describe("the status line at the Bot's picture", () => {
  // FR-scr-14
  it("has_no_open_button_in_the_line", async () => {
    setup();
    await screen.findByText(t("chat.activity.screen", { machine: "studio" }));
    expect(
      screen.queryByRole("button", { name: t("threads.live.open") }),
    ).toBeNull();
  });

  // FR-scr-15
  it("says_the_person_drives_a_screen_and_offers_to_give_it_back", async () => {
    const api = setup();
    await screen.findByText(t("chat.activity.screen", { machine: "studio" }));
    api.on("GET /threads/:id/live", liveOf("screen", true));
    act(() => push("live.taken", { thread: 1, kind: "screen", machine: 1 }));
    await screen.findByText(t("chat.status.driving", { machine: "studio" }));
    api.on("PUT /machines/:id/screen/taken", { taken: false });
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.giveBack") }),
    );
    await waitFor(() =>
      expect(api.called("PUT /machines/:id/screen/taken").at(-1)?.body).toEqual(
        { taken: false },
      ),
    );
  });

  // FR-br-14
  it("says_the_same_when_the_person_drives_the_browser", async () => {
    const api = setup("browser");
    await screen.findByText(t("chat.activity.screen", { machine: "studio" }));
    api.on("GET /threads/:id/live", liveOf("browser", true));
    act(() => push("live.taken", { thread: 1, kind: "browser", machine: 1 }));
    await screen.findByText(t("chat.status.drivingBrowser"));
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.giveBack") }),
    );
    await waitFor(() =>
      expect(api.called("PUT /threads/:id/browser/taken").at(-1)?.body).toEqual(
        { taken: false },
      ),
    );
  });

  // #550: the person logs in in their own window: closing it gives back, so no button
  it("says_the_person_logs_in_in_their_own_window_without_a_give_back_button", async () => {
    const api = setup("browser");
    await screen.findByText(t("chat.activity.screen", { machine: "studio" }));
    api.on("GET /threads/:id/live", {
      current: "browser",
      browser: {
        machine: { id: 1, name: "studio", is_host: true },
        taken: true,
        own_window: true,
      },
      sources: [],
    });
    act(() => push("live.taken", { thread: 1, kind: "browser", machine: 1 }));
    await screen.findByText(t("threads.live.ownWindowOpen"));
    expect(
      screen.queryByRole("button", { name: t("threads.live.giveBack") }),
    ).toBeNull();
  });
});
