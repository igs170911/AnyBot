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

function setup() {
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
    "GET /threads/:id/screen": { machine: null },
    "PUT /machines/:id/screen/taken": { taken: true },
  });
  render(
    <>
      <ChatView bot={mkBot()} threadId={1} />
      <Probe />
    </>,
  );
  return api;
}

describe("the status line at a screen", () => {
  // FR-scr-14, FR-scr-15
  it("offers_take_over_while_the_bot_works_and_its_text_opens_the_drawer", async () => {
    const api = setup();
    const text = await screen.findByText(
      t("chat.activity.screen", { machine: "studio" }),
    );
    fireEvent.click(text);
    expect(screen.getByTestId("live").textContent).toContain('"kind":"screen"');
    closeLive();
    fireEvent.click(
      await screen.findByRole("button", { name: t("threads.live.takeOver") }),
    );
    await waitFor(() =>
      expect(api.called("PUT /machines/:id/screen/taken")[0]?.body).toEqual({
        taken: true,
      }),
    );
  });

  // FR-scr-15
  it("says_the_person_drives_and_offers_to_give_the_screen_back", async () => {
    const api = setup();
    await screen.findByRole("button", { name: t("threads.live.takeOver") });
    api.on("GET /threads/:id/screen", {
      machine: { id: 1, name: "studio", is_host: true },
      taken: true,
    });
    act(() => push("screen.taken", { machine: 1 }));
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
});
