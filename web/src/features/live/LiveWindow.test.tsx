import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { LiveFrame } from "../../lib/liveSocket";
import { LiveWindow } from "./LiveWindow";

type On = { state: (s: never) => void; frame: (f: LiveFrame) => void };
const socks: { path: string; on: On }[] = [];
vi.mock("../../lib/liveSocket", async (orig) => ({
  ...(await orig<typeof import("../../lib/liveSocket")>()),
  openLiveSocket: (path: string, on: On) => {
    socks.push({ path, on });
    return { send: vi.fn(), close: vi.fn() };
  },
}));

beforeEach(() => {
  URL.revokeObjectURL = vi.fn();
});
afterEach(() => {
  cleanup();
  socks.length = 0;
});

describe("LiveWindow", () => {
  // FR-br-13
  it("shows_the_browser_of_a_conversation_as_a_page_of_its_own", () => {
    render(<LiveWindow thread={5} source="browser" />);
    expect(socks[0]?.path).toBe("/api/threads/5/browser/live");
    // a page, not the drawer beside the chat
    expect(document.querySelector(".ui-drawer")).toBeNull();
    expect(document.querySelector(".pg-full")).not.toBeNull();
    act(() => socks[0]?.on.state({ live: true, title: "店" } as never));
    act(() =>
      socks[0]?.on.frame({ url: "blob:w", w: 10, h: 10, sw: 10, sh: 10 }),
    );
    expect(
      (screen.getByAltText(t("threads.live.alt")) as HTMLImageElement).src,
    ).toBe("blob:w");
  });

  // FR-scr-14
  it("shows_the_screen_of_a_machine_the_same_way", () => {
    render(<LiveWindow thread={5} source="screen:3" />);
    expect(socks[0]?.path).toBe("/api/machines/3/screen/live?thread=5");
    expect(document.querySelector(".pg-full")).not.toBeNull();
  });

  it("says_so_for_a_picture_it_does_not_know", () => {
    render(<LiveWindow thread={5} source="nonsense" />);
    expect(socks).toHaveLength(0);
    expect(screen.getByText(t("threads.live.standaloneNone"))).toBeTruthy();
  });

  it("shows_empty_state_when_opened_without_a_source", () => {
    render(<LiveWindow thread={0} source="" />);
    expect(socks).toHaveLength(0);
    expect(screen.getByText(t("threads.live.standaloneNone"))).toBeTruthy();
  });
});
