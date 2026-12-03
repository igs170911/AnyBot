import { act, cleanup, render, screen } from "@testing-library/react";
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
vi.mock("../../lib/browserLive", () => ({
  watchBrowser: (thread: number, h: typeof handlers) => watch(thread, h),
}));

import { LiveDrawer } from "./LiveDrawer";

afterEach(() => {
  cleanup();
  closeBrowserLive();
  watch.mockClear();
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
});
