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

import { LiveDrawer } from "./LiveDrawer";

const HOST = { id: 1, name: "studio", is_host: true };
/** The server says what the Bot's picture of thread 5 is. */
const bots = (kind: ThreadLive["kind"]) =>
  fakeApi({
    "GET /threads/:id/live": {
      kind,
      machine: kind === "none" ? null : HOST,
      taken: false,
    },
  });
const opened = async (kind: ThreadLive["kind"]) => {
  bots(kind);
  render(<LiveDrawer threadId={5} />);
  act(() => openLive());
  await waitFor(() =>
    expect(kind === "screen" ? watchScreen : watch).toHaveBeenCalled(),
  );
};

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

  // FR-br-13
  it("says_the_bot_has_nothing_to_show_when_it_has_no_picture", async () => {
    bots("none");
    render(<LiveDrawer threadId={5} />);
    act(() => openLive());
    expect(await screen.findByText(t("threads.live.none"))).toBeTruthy();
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
      screen.getByText(t("threads.live.screenTitle", { machine: "studio" })),
    ).toBeTruthy();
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
