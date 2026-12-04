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
import type { LiveFrame, LiveState } from "../../lib/browserLive";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { closeLive, openLive } from "../../lib/liveStore";
import type { ScreenFrame, ScreenState } from "../../lib/screenLive";
import type { ThreadLive } from "../../lib/threadLive";

let handlers: { state: (s: LiveState) => void; frame: (f: LiveFrame) => void };
const stop = vi.fn();
const watch = vi.fn((_thread: number, h: typeof handlers) => {
  handlers = h;
  return stop;
});
const take = vi.fn(() => Promise.resolve({ taken: true }));
const send = vi.fn(() => Promise.resolve({ ok: true }));
vi.mock("../../lib/browserLive", () => ({
  watchBrowser: (thread: number, h: typeof handlers) => watch(thread, h),
  browserLiveApi: {
    take: (...a: unknown[]) => take(...(a as [])),
    send: (...a: unknown[]) => send(...(a as [])),
  },
}));

let seen: {
  state: (s: ScreenState) => void;
  frame: (f: ScreenFrame) => void;
};
const stopScreen = vi.fn();
const watchScreen = vi.fn((_machine: number, h: typeof seen) => {
  seen = h;
  return stopScreen;
});
const takeScreen = vi.fn(() => Promise.resolve({ taken: true }));
const sendScreen = vi.fn(() => Promise.resolve({ ok: true }));
vi.mock("../../lib/screenLive", () => ({
  watchScreen: (machine: number, h: typeof seen) => watchScreen(machine, h),
  screenLiveApi: {
    take: (...a: unknown[]) => takeScreen(...(a as [])),
    send: (...a: unknown[]) => sendScreen(...(a as [])),
  },
}));

const taps = new Set<(e: unknown) => void>();
vi.mock("../../lib/eventStream", () => ({
  onServerEvent: (fn: (e: unknown) => void) => {
    taps.add(fn);
    return () => taps.delete(fn);
  },
}));
/** An event of thread 5 from the server. */
const push = (kind: string, body: object) => {
  for (const t of [...taps]) t({ seq: 1, kind, body, thread_id: 5 });
};

import { LiveDrawer } from "./LiveDrawer";

const HOST = { id: 1, name: "studio", is_host: true };
/** The server says what the Bot's pictures of thread 5 are. */
const view = { machine: HOST, taken: false };
/** The list the server gives: the browser and the host's screen, each looked at or greyed. */
const sourcesOf = (browser: boolean, screen = true): ThreadLive["sources"] => [
  browser
    ? { id: "browser", kind: "browser", ok: true }
    : { id: "browser", kind: "browser", ok: false, reason: "no_browser" },
  screen
    ? { id: "screen:1", kind: "screen", machine: HOST, ok: true }
    : {
        id: "screen:1",
        kind: "screen",
        machine: HOST,
        ok: false,
        reason: "no_screen",
      },
];
const bots = (current: ThreadLive["current"], both = false) => {
  const browser = current === "browser" || both;
  const scr = current === "screen" || both;
  return fakeApi({
    "GET /threads/:id/live": {
      current,
      browser: browser ? view : null,
      screen: scr ? view : null,
      sources:
        current === "none" ? sourcesOf(false, false) : sourcesOf(browser, true),
    },
  });
};
/** Open the list in the title bar and pick the line with these words. */
const pickSource = async (name: string) => {
  fireEvent.click(
    await screen.findByRole("button", { name: t("threads.live.segLabel") }),
  );
  fireEvent.click(
    await screen.findByRole("option", { name: new RegExp(name) }),
  );
};
const opened = async (kind: "browser" | "screen") => {
  bots(kind);
  render(<LiveDrawer threadId={5} />);
  act(() => openLive());
  await waitFor(() =>
    expect(kind === "screen" ? watchScreen : watch).toHaveBeenCalled(),
  );
};

beforeEach(() => {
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
  for (const m of [watch, take, send, stop, watchScreen, stopScreen]) {
    m.mockClear();
  }
  takeScreen.mockClear();
  sendScreen.mockClear();
  vi.unstubAllGlobals();
});

describe("LiveDrawer", () => {
  // NFR-br-2
  it("opens_no_stream_until_it_is_opened_and_closes_it_with_the_drawer", async () => {
    bots("browser");
    render(<LiveDrawer threadId={5} />);
    expect(watch).not.toHaveBeenCalled();
    act(() => openLive());
    await waitFor(() =>
      expect(watch).toHaveBeenCalledWith(5, expect.anything()),
    );
    act(() => closeLive());
    expect(stop).toHaveBeenCalled();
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
    // only the screen can be tried again
    const retry = screen.getAllByRole("button", {
      name: t("threads.live.retry"),
    });
    expect(retry.length).toBe(1);
    fireEvent.click(retry[0]);
    await waitFor(() =>
      expect(api.called("POST /machines/:id/screen/retry").length).toBe(1),
    );
    expect(watch).not.toHaveBeenCalled();
    expect(watchScreen).not.toHaveBeenCalled();
  });

  // FR-br-13
  it("shows_the_pages_title_and_the_picture", async () => {
    await opened("browser");
    act(() => handlers.state({ live: false }));
    expect(screen.getByText(t("threads.live.none"))).toBeTruthy();
    act(() =>
      handlers.state({ live: true, url: "http://a.test/", title: "店" }),
    );
    expect(screen.getByText(t("threads.live.waiting"))).toBeTruthy();
    act(() => handlers.frame({ data: "AAAA", w: 800, h: 600 }));
    const img = screen.getByAltText(t("threads.live.alt")) as HTMLImageElement;
    expect(img.src).toContain("data:image/jpeg;base64,AAAA");
    expect(screen.getByText("店")).toBeTruthy();
    act(() => handlers.state({ live: false }));
    expect(screen.getByText(t("threads.live.none"))).toBeTruthy();
  });

  // FR-br-14
  it("takes_over_and_gives_back_and_sends_the_persons_clicks_and_keys", async () => {
    await opened("browser");
    act(() =>
      handlers.state({ live: true, url: "http://a.test/", title: "店" }),
    );
    act(() => handlers.frame({ data: "AAAA", w: 800, h: 600 }));
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.takeOver") }),
    );
    expect(take).toHaveBeenCalledWith(5, true);
    act(() => handlers.state({ live: true, title: "店", taken: true }));
    expect(screen.getByText(t("threads.live.driving"))).toBeTruthy();
    const area = screen.getByRole("button", {
      name: t("threads.live.driveLabel"),
    });
    fireEvent.click(area, { clientX: 0, clientY: 0 });
    expect(send).toHaveBeenCalledWith(
      5,
      expect.objectContaining({ type: "click" }),
    );
    fireEvent.keyDown(area, { key: "a" });
    expect(send).toHaveBeenCalledWith(5, { type: "key", key: "a" });
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.giveBack") }),
    );
    expect(take).toHaveBeenCalledWith(5, false);
  });
});

describe("LiveDrawer on a screen", () => {
  // FR-scr-14
  it("is_titled_with_the_machine_and_shows_its_picture", async () => {
    await opened("screen");
    expect(watchScreen).toHaveBeenCalledWith(1, expect.anything());
    act(() =>
      seen.state({ id: 1, machine: "studio", screen: true, ready: true }),
    );
    expect(
      screen.getAllByText(t("threads.live.screenTitle", { machine: "studio" }))
        .length,
    ).toBeGreaterThan(0);
    expect(screen.getByText(t("threads.live.waiting"))).toBeTruthy();
    act(() =>
      seen.frame({
        data: "BBBB",
        mime: "image/png",
        w: 1280,
        h: 720,
        sw: 2560,
        sh: 1440,
      }),
    );
    const img = screen.getByAltText(
      t("threads.live.screenAlt", { machine: "studio" }),
    ) as HTMLImageElement;
    expect(img.src).toContain("data:image/png;base64,BBBB");
    act(() => closeLive());
    expect(stopScreen).toHaveBeenCalled();
  });

  // FR-scr-15
  it("takes_over_sends_clicks_in_the_pictures_pixels_and_gives_back", async () => {
    await opened("screen");
    act(() =>
      seen.state({ id: 1, machine: "studio", screen: true, ready: true }),
    );
    act(() =>
      seen.frame({
        data: "B",
        mime: "image/png",
        w: 640,
        h: 360,
        sw: 1,
        sh: 1,
      }),
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.takeOver") }),
    );
    expect(takeScreen).toHaveBeenCalledWith(1, true);
    act(() =>
      seen.state({
        id: 1,
        machine: "studio",
        screen: true,
        ready: true,
        taken: true,
      }),
    );
    expect(screen.getByText(t("threads.live.driving"))).toBeTruthy();
    const area = screen.getByRole("button", {
      name: t("threads.live.screenDrive", { machine: "studio" }),
    });
    fireEvent.click(area, { clientX: 0, clientY: 0 });
    expect(sendScreen).toHaveBeenCalledWith(1, {
      type: "click",
      x: 0,
      y: 0,
      w: 640,
      h: 360,
    });
    fireEvent.keyDown(area, { key: "Enter" });
    expect(sendScreen).toHaveBeenCalledWith(1, { type: "key", key: "Enter" });
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.giveBack") }),
    );
    expect(takeScreen).toHaveBeenCalledWith(1, false);
  });

  // FR-scr-14, FR-scr-24
  it("says_when_the_machine_has_no_screen_or_its_screen_tool_is_not_ready", async () => {
    await opened("screen");
    act(() => seen.state({ id: 1, machine: "studio", screen: false }));
    expect(screen.getByText(t("threads.live.screenNone"))).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: t("threads.live.takeOver") }),
    ).toBeNull();
    act(() =>
      seen.state({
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
    await waitFor(() => expect(watchScreen).toHaveBeenCalled());
    expect(watch).not.toHaveBeenCalled();
    await pickSource(t("threads.live.title"));
    await waitFor(() =>
      expect(watch).toHaveBeenCalledWith(5, expect.anything()),
    );
    expect(stopScreen).toHaveBeenCalled();
  });

  // the drawer follows the Bot until the person picks one, for the rest of the turn
  it("follows_the_bot_to_the_other_tool_unless_the_person_picked_one", async () => {
    const api = bots("browser", true);
    render(<LiveDrawer threadId={5} />);
    act(() => openLive());
    await waitFor(() => expect(watch).toHaveBeenCalled());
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
    await waitFor(() => expect(watchScreen).toHaveBeenCalled());
    // the person picks the browser: it stays there when the Bot uses the screen again
    await pickSource(t("threads.live.title"));
    await waitFor(() => expect(watch).toHaveBeenCalledTimes(2));
    act(() => push("tool.call", { id: "d", name: "computer", args: {} }));
    await new Promise((r) => setTimeout(r, 100));
    expect(watchScreen).toHaveBeenCalledTimes(1);
    // the turn ends: it follows the Bot again
    act(() => push("turn.ended", { reason: "done" }));
    await waitFor(() => expect(watchScreen).toHaveBeenCalledTimes(2));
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
    await waitFor(() => expect(watchScreen).toHaveBeenCalled());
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
    expect(watchScreen).toHaveBeenCalledTimes(1);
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
});
