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
import {
  closeLive,
  openBrowserLive,
  openLive,
  openScreenLive,
} from "../../lib/liveStore";
import type { Machine } from "../../lib/machinesApi";
import type { ScreenFrame, ScreenState } from "../../lib/screenLive";

let handlers: { state: (s: LiveState) => void; frame: (f: LiveFrame) => void };
const stop = vi.fn();
const watch = vi.fn((_thread: number, h: typeof handlers) => {
  handlers = h;
  return stop;
});
const take = vi.fn(() => Promise.resolve({ taken: true }));
const send = vi.fn(() => Promise.resolve({ ok: true }));
const status = vi.fn(() => Promise.resolve({ live: false, taken: false }));
vi.mock("../../lib/browserLive", () => ({
  watchBrowser: (thread: number, h: typeof handlers) => watch(thread, h),
  browserLiveApi: {
    take: (...a: unknown[]) => take(...(a as [])),
    send: (...a: unknown[]) => send(...(a as [])),
    status: () => status(),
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

const HOST: Machine = {
  id: 1,
  ref: "host",
  name: "studio",
  alias: "",
  is_host: true,
  online: true,
  caps: {
    os: "linux",
    arch: "x86_64",
    screen: true,
    browser: true,
    sandbox: true,
    version: "1",
    protocol: 2,
  },
  version: "",
  needs_update: false,
  last_seen_ms: null,
  fingerprint: "",
};
const machines = (list: Machine[]) =>
  fakeApi({ "GET /threads/:id/machine": { current: 1, machines: list } });

afterEach(() => {
  cleanup();
  closeLive();
  for (const m of [watch, take, send, stop, watchScreen, stopScreen]) {
    m.mockClear();
  }
  takeScreen.mockClear();
  sendScreen.mockClear();
  status.mockClear();
  vi.unstubAllGlobals();
});

describe("LiveDrawer", () => {
  // NFR-br-2
  it("opens_no_stream_until_it_is_opened_and_closes_it_with_the_drawer", () => {
    render(<LiveDrawer threadId={5} />);
    expect(watch).not.toHaveBeenCalled();
    act(() => openBrowserLive());
    expect(watch).toHaveBeenCalledWith(5, expect.anything());
    act(() => closeLive());
    expect(stop).toHaveBeenCalled();
  });

  // FR-br-13
  it("says_the_bot_has_no_page_then_shows_its_title_and_the_picture", () => {
    render(<LiveDrawer threadId={5} />);
    act(() => openBrowserLive());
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
  it("takes_over_and_gives_back_and_sends_the_persons_clicks_and_keys", () => {
    render(<LiveDrawer threadId={5} />);
    act(() => openBrowserLive());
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
    machines([HOST]);
    render(<LiveDrawer threadId={5} />);
    act(() => openScreenLive(1));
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
  it("takes_over_sends_clicks_in_the_pictures_pixels_and_gives_back", () => {
    machines([HOST]);
    render(<LiveDrawer threadId={5} />);
    act(() => openScreenLive(1));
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
  it("says_when_the_machine_has_no_screen_or_its_screen_tool_is_not_ready", () => {
    machines([HOST]);
    render(<LiveDrawer threadId={5} />);
    act(() => openScreenLive(1));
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

  // FR-scr-14
  it("offers_the_choice_between_screen_and_browser_only_when_both_are_there", async () => {
    machines([HOST]);
    status.mockResolvedValue({ live: true, taken: false });
    render(<LiveDrawer threadId={5} />);
    act(() => openScreenLive(1));
    const choice = await screen.findByRole("radio", {
      name: t("threads.live.segBrowser"),
    });
    expect(watchScreen).toHaveBeenCalled();
    fireEvent.click(choice);
    await waitFor(() =>
      expect(watch).toHaveBeenCalledWith(5, expect.anything()),
    );
    // the drawer opens on the one shown last
    act(() => closeLive());
    act(() => openLive());
    expect(watch).toHaveBeenCalledTimes(2);
    status.mockResolvedValue({ live: false, taken: false });
  });

  it("shows_no_choice_when_the_conversation_has_a_screen_but_no_page", async () => {
    machines([HOST]);
    render(<LiveDrawer threadId={5} />);
    act(() => openScreenLive(1));
    await waitFor(() => expect(status).toHaveBeenCalled());
    expect(
      screen.queryByRole("radio", { name: t("threads.live.segBrowser") }),
    ).toBeNull();
  });
});
