import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { LiveFrame, LiveState } from "../../lib/browserLive";
import { closeBrowserLive, openBrowserLive } from "../../lib/browserLiveStore";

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

import { LiveDrawer } from "./LiveDrawer";

afterEach(() => {
  cleanup();
  closeBrowserLive();
  watch.mockClear();
  take.mockClear();
  send.mockClear();
  stop.mockClear();
});

describe("LiveDrawer", () => {
  // NFR-br-2
  it("opens_no_stream_until_it_is_opened_and_closes_it_with_the_drawer", () => {
    render(<LiveDrawer threadId={5} />);
    expect(watch).not.toHaveBeenCalled();
    act(() => openBrowserLive());
    expect(watch).toHaveBeenCalledWith(5, expect.anything());
    act(() => closeBrowserLive());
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
