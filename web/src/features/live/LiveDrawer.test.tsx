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
import { closeLive, openLive } from "../../lib/liveStore";
import {
  BROWSER,
  bots,
  count,
  eventMock,
  FakeRtc,
  HOST,
  lastSock,
  opens,
  pickSource,
  push,
  SCREEN,
  show,
  showVideo,
  socketMock,
  socks,
  sourcesOf,
  tell,
  view,
} from "./liveTest.testutil";

vi.mock("../../lib/liveSocket", async (orig) =>
  socketMock(await orig<object>()),
);
const take = vi.fn(() => Promise.resolve({ taken: true }));
vi.mock("../../lib/browserLive", async (orig) => ({
  ...(await orig<typeof import("../../lib/browserLive")>()),
  browserLiveApi: { take: (...a: unknown[]) => take(...(a as [])) },
}));
const takeScreen = vi.fn(() => Promise.resolve({ taken: true }));
vi.mock("../../lib/screenLive", async (orig) => ({
  ...(await orig<typeof import("../../lib/screenLive")>()),
  screenLiveApi: { take: (...a: unknown[]) => takeScreen(...(a as [])) },
}));
vi.mock("../../lib/eventStream", () => eventMock());

import { LiveDrawer } from "./LiveDrawer";

const opened = async (kind: "browser" | "screen") => {
  bots(kind);
  render(<LiveDrawer threadId={5} />);
  act(() => openLive());
  await waitFor(() =>
    expect(opens(kind === "screen" ? SCREEN : BROWSER)).toBe(true),
  );
};

beforeEach(() => {
  FakeRtc.made.length = 0;
  vi.stubGlobal("RTCPeerConnection", FakeRtc);
  URL.revokeObjectURL = vi.fn();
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
  closeLive();
  socks.length = 0;
  take.mockClear();
  takeScreen.mockClear();
  vi.unstubAllGlobals();
});

describe("LiveDrawer", () => {
  // NFR-br-2
  it("opens_no_stream_until_it_is_opened_and_closes_it_with_the_drawer", async () => {
    bots("browser");
    render(<LiveDrawer threadId={5} />);
    expect(socks).toHaveLength(0);
    act(() => openLive());
    await waitFor(() => expect(opens(BROWSER)).toBe(true));
    act(() => closeLive());
    expect(lastSock().close).toHaveBeenCalled();
  });

  // FR-br-13, FR-scr-24
  it("lists_every_source_with_its_reason_when_none_can_be_looked_at_and_retries_the_screen", async () => {
    const api = fakeApi({
      "GET /threads/:id/live": {
        current: "none",
        browser: null,
        screen: null,
        sources: [
          { id: "browser", kind: "browser", ok: false, reason: "no_browser" },
          {
            id: "screen:1",
            kind: "screen",
            machine: HOST,
            ok: false,
            reason: "permission",
            params: { which: "輔助使用" },
          },
        ],
      },
      "POST /machines/:id/screen/retry": {},
      "PUT /threads/:id/show": { on: true, steps: [], full: false },
    });
    render(<LiveDrawer threadId={5} />);
    act(() => openLive());
    expect(
      await screen.findByText(t("threads.live.why.no_browser")),
    ).toBeTruthy();
    expect(screen.getByText(/輔助使用/)).toBeTruthy();
    // the button says what to pick, not just an arrow
    expect(
      screen.getByRole("button", { name: t("threads.live.segLabel") })
        .textContent,
    ).toContain(t("threads.live.pickOne"));
    // no browser yet: one can be opened to show the Bot a job in
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.show.start") }),
    );
    await waitFor(() =>
      expect(api.called("PUT /threads/:id/show").length).toBe(1),
    );
    // only the screen can be tried again
    const retry = screen.getAllByRole("button", {
      name: t("threads.live.retry"),
    });
    expect(retry.length).toBe(1);
    fireEvent.click(retry[0]);
    await waitFor(() =>
      expect(api.called("POST /machines/:id/screen/retry").length).toBe(1),
    );
    expect(count(BROWSER)).toBe(0);
    expect(count(SCREEN)).toBe(0);
  });

  // FR-br-13
  it("shows_the_pages_title_and_the_picture", async () => {
    await opened("browser");
    act(() => tell({ live: false }));
    expect(screen.getByText(t("threads.live.show.none"))).toBeTruthy();
    act(() => tell({ live: true, url: "http://a.test/", title: "店" }));
    expect(screen.getByText(t("threads.live.waiting"))).toBeTruthy();
    act(() => lastSock().on.frame(show(800, 600)));
    const img = screen.getByAltText(t("threads.live.alt")) as HTMLImageElement;
    expect(img.src).toBe("blob:pic");
    expect(
      (
        screen.getByRole("textbox", {
          name: t("threads.live.bar.address"),
        }) as HTMLInputElement
      ).title,
    ).toBe("店");
    act(() => tell({ live: false }));
    expect(screen.getByText(t("threads.live.show.none"))).toBeTruthy();
  });

  // FR-br-14
  it("the_first_press_takes_the_tab_over_then_gives_it_back_on_the_button", async () => {
    await opened("browser");
    act(() => tell({ live: true, url: "http://a.test/", title: "店" }));
    act(() => lastSock().on.frame(show(800, 600)));
    // nothing to press first: the picture is the way in
    expect(screen.queryByText(t("threads.live.driving"))).toBeNull();
    const area = screen.getByRole("button", {
      name: t("threads.live.driveLabel"),
    });
    // a pointer passing over it takes nothing
    fireEvent.mouseMove(area, { clientX: 5, clientY: 5 });
    expect(take).not.toHaveBeenCalled();
    fireEvent.mouseDown(area, { clientX: 0, clientY: 0 });
    fireEvent.mouseUp(window, { clientX: 0, clientY: 0 });
    expect(take).toHaveBeenCalledTimes(1);
    expect(take).toHaveBeenCalledWith(5, true);
    // the press and the release go after the take-over, in order
    await waitFor(() => expect(lastSock().send).toHaveBeenCalledTimes(2));
    expect(lastSock().send.mock.calls.map((c) => c[0].type)).toEqual([
      "down",
      "up",
    ]);
    act(() => tell({ live: true, title: "店", taken: true }));
    expect(screen.getByText(t("threads.live.driving"))).toBeTruthy();
    fireEvent.keyDown(
      screen.getByRole("textbox", { name: t("threads.live.driveLabel") }),
      { key: "a" },
    );
    expect(lastSock().send).toHaveBeenLastCalledWith({
      type: "text",
      text: "a",
    });
    expect(take).toHaveBeenCalledTimes(1);
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.giveBack") }),
    );
    expect(take).toHaveBeenLastCalledWith(5, false);
    // handed back, the next press takes it again
    act(() => tell({ live: true, title: "店", taken: false }));
    fireEvent.mouseDown(area, { clientX: 0, clientY: 0 });
    fireEvent.mouseUp(window);
    expect(take).toHaveBeenLastCalledWith(5, true);
  });
});

describe("LiveDrawer on a screen", () => {
  // FR-scr-14
  it("is_titled_with_the_machine_and_shows_its_picture", async () => {
    await opened("screen");
    act(() => tell({ id: 1, machine: "studio", screen: true, ready: true }));
    expect(
      screen.getAllByText(t("threads.live.screenTitle", { machine: "studio" }))
        .length,
    ).toBeGreaterThan(0);
    expect(screen.getByText(t("threads.live.waiting"))).toBeTruthy();
    // the video is offered to the server, and its answer is taken
    await waitFor(() =>
      expect(FakeRtc.made[0]?.remote?.sdp).toBe("answer-sdp"),
    );
    showVideo(1280, 720);
    expect(
      screen.getByLabelText(t("threads.live.screenAlt", { machine: "studio" })),
    ).toBeTruthy();
    expect(screen.queryByText(t("threads.live.waiting"))).toBeNull();
    act(() => closeLive());
    expect(lastSock().close).toHaveBeenCalled();
    expect(FakeRtc.made[0]?.closed).toBe(true);
  });

  // FR-scr-15
  it("the_first_press_takes_the_screen_and_the_press_is_in_the_pictures_pixels", async () => {
    await opened("screen");
    act(() => tell({ id: 1, machine: "studio", screen: true, ready: true }));
    showVideo(640, 360);
    const area = screen.getByRole("button", {
      name: t("threads.live.screenDrive", { machine: "studio" }),
    });
    fireEvent.mouseDown(area, { clientX: 0, clientY: 0 });
    fireEvent.mouseUp(window, { clientX: 0, clientY: 0 });
    expect(takeScreen).toHaveBeenCalledWith(1, true);
    await waitFor(() =>
      expect(lastSock().send).toHaveBeenCalledWith({
        type: "down",
        button: "left",
        count: 1,
        mods: [],
        x: 0,
        y: 0,
        w: 640,
        h: 360,
      }),
    );
    act(() =>
      tell({
        id: 1,
        machine: "studio",
        screen: true,
        ready: true,
        taken: true,
      }),
    );
    expect(screen.getByText(t("threads.live.driving"))).toBeTruthy();
    fireEvent.keyDown(screen.getByRole("textbox"), { key: "Enter" });
    expect(lastSock().send).toHaveBeenLastCalledWith({
      type: "key",
      key: "Enter",
      mods: [],
    });
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.giveBack") }),
    );
    expect(takeScreen).toHaveBeenCalledWith(1, false);
  });

  // FR-scr-24
  it("says_why_when_the_hand_cannot_send_the_video_instead_of_waiting_for_ever", async () => {
    await opened("screen");
    act(() =>
      tell({
        id: 1,
        machine: "studio",
        screen: true,
        ready: true,
        stream_error: "no_picture",
      }),
    );
    expect(
      screen.getByText(
        t("threads.live.streamFail", {
          why: t("machines.screenWhy.no_picture"),
        }),
      ),
    ).toBeTruthy();
    expect(screen.queryByText(t("threads.live.waiting"))).toBeNull();
  });

  // INV-live-6
  it("keeps_the_last_picture_marked_while_the_desktop_is_away_and_says_why_when_it_stays_away", async () => {
    await opened("screen");
    const here = { id: 1, machine: "studio", screen: true, ready: true };
    act(() => tell(here));
    showVideo(1280, 720);
    expect(screen.queryByText(t("threads.live.reconnecting"))).toBeNull();
    vi.useFakeTimers();
    try {
      act(() => tell({ id: 1, machine: "studio", screen: false }));
      expect(screen.getByText(t("threads.live.reconnecting"))).toBeTruthy();
      expect(document.querySelector("video")).not.toBeNull();
      // it is back soon: nothing was lost
      act(() => tell(here));
      expect(screen.queryByText(t("threads.live.reconnecting"))).toBeNull();
      act(() => tell({ id: 1, machine: "studio", screen: false }));
      act(() => {
        vi.advanceTimersByTime(8100);
      });
      expect(screen.getByText(t("threads.live.screenNone"))).toBeTruthy();
      expect(document.querySelector("video")).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  // FR-scr-14, FR-scr-24
  it("says_when_the_machine_has_no_screen_or_its_screen_tool_is_not_ready", async () => {
    await opened("screen");
    act(() => tell({ id: 1, machine: "studio", screen: false }));
    expect(screen.getByText(t("threads.live.screenNone"))).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: /screenDrive|操作/ }),
    ).toBeNull();
    act(() =>
      tell({
        id: 1,
        machine: "studio",
        screen: true,
        ready: false,
        code: "permission",
        params: { which: "輔助使用" },
      }),
    );
    expect(screen.getByText(/輔助使用/)).toBeTruthy();
  });
});

describe("LiveDrawer with both", () => {
  // FR-scr-14
  it("shows_the_one_used_last_and_switches_to_the_other_in_the_title_bar", async () => {
    bots("screen", true);
    render(<LiveDrawer threadId={5} />);
    act(() => openLive());
    await waitFor(() => expect(opens(SCREEN)).toBe(true));
    expect(count(BROWSER)).toBe(0);
    await pickSource(t("threads.live.title"));
    await waitFor(() => expect(opens(BROWSER)).toBe(true));
    expect(socks.find((x) => x.path === SCREEN)?.close).toHaveBeenCalled();
  });

  // the drawer follows the Bot until the person picks one, for the rest of the turn
  it("follows_the_bot_to_the_other_tool_unless_the_person_picked_one", async () => {
    const api = bots("browser", true);
    render(<LiveDrawer threadId={5} />);
    act(() => openLive());
    await waitFor(() => expect(opens(BROWSER)).toBe(true));
    const live = (current: "browser" | "screen") =>
      api.on("GET /threads/:id/live", {
        current,
        browser: view,
        screen: view,
        sources: sourcesOf(true),
      });
    // the Bot calls the computer tool: the drawer moves to the screen
    live("screen");
    act(() => push("tool.call", { id: "c", name: "computer", args: {} }));
    await waitFor(() => expect(opens(SCREEN)).toBe(true));
    // the person picks the browser: it stays there when the Bot uses the screen again
    await pickSource(t("threads.live.title"));
    await waitFor(() => expect(count(BROWSER)).toBe(2));
    act(() => push("tool.call", { id: "d", name: "computer", args: {} }));
    await new Promise((r) => setTimeout(r, 100));
    expect(count(SCREEN)).toBe(1);
    // the turn ends: it follows the Bot again
    act(() => push("turn.ended", { reason: "done" }));
    await waitFor(() => expect(count(SCREEN)).toBe(2));
  });

  // the list shows every picture; the ones that cannot be looked at are greyed with the reason
  it("lists_every_source_and_greys_the_ones_that_cannot_be_looked_at_with_the_reason", async () => {
    fakeApi({
      "GET /threads/:id/live": {
        current: "screen",
        browser: null,
        screen: view,
        sources: [
          { id: "browser", kind: "browser", ok: false, reason: "no_browser" },
          { id: "screen:1", kind: "screen", machine: HOST, ok: true },
          {
            id: "screen:2",
            kind: "screen",
            machine: { id: 2, name: "nas", is_host: false },
            ok: false,
            reason: "no_screen",
          },
          {
            id: "screen:3",
            kind: "screen",
            machine: { id: 3, name: "mini", is_host: false },
            ok: false,
            reason: "offline",
          },
          {
            id: "screen:4",
            kind: "screen",
            machine: { id: 4, name: "mac", is_host: false },
            ok: false,
            reason: "permission",
            params: { which: "輔助使用" },
          },
        ],
      },
    });
    render(<LiveDrawer threadId={5} />);
    act(() => openLive());
    await waitFor(() => expect(opens(SCREEN)).toBe(true));
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.segLabel") }),
    );
    const items = screen.getAllByRole("option") as HTMLButtonElement[];
    expect(items.length).toBe(5);
    expect(items.map((i) => i.disabled)).toEqual([
      true,
      false,
      true,
      true,
      true,
    ]);
    expect(screen.getByText(t("threads.live.why.no_browser"))).toBeTruthy();
    expect(screen.getByText(t("threads.live.why.no_screen"))).toBeTruthy();
    expect(screen.getByText(t("threads.live.why.offline"))).toBeTruthy();
    expect(screen.getByText(/輔助使用/)).toBeTruthy();
    // a greyed one cannot be picked
    fireEvent.click(items[2]);
    expect(count(SCREEN)).toBe(1);
  });

  // the drawer is wide and can cover the chat
  it("is_wide_and_has_one_button_to_make_it_bigger", async () => {
    await opened("browser");
    const drawer = document.querySelector(".ui-drawer") as HTMLElement;
    expect(drawer.dataset.size).toBe("wide");
    fireEvent.click(
      screen.getByRole("button", { name: t("ui.drawer.bigger") }),
    );
    expect(drawer.dataset.full).toBe("true");
    fireEvent.click(
      screen.getByRole("button", { name: t("ui.drawer.smaller") }),
    );
    expect(drawer.dataset.full).toBeUndefined();
  });

  it("keeps_video_laid_out_without_hidden_attribute_while_waiting_for_first_frame", async () => {
    await opened("screen");
    act(() => tell({ id: 1, machine: "studio", screen: true, ready: true }));
    const video = document.querySelector("video");
    expect(video).not.toBeNull();
    // Never use HTML hidden (display: none), which stalls decoding in Safari and Chromium.
    expect(video?.closest("[hidden]")).toBeNull();
    expect(video?.closest(".live-video-pending")).not.toBeNull();
    showVideo(1280, 720);
    expect(video?.closest(".live-video-pending")).toBeNull();
  });
});
