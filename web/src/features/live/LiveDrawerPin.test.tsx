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
import { closeLive, openLive } from "../../lib/liveStore";
import {
  BROWSER,
  bots,
  count,
  eventMock,
  opens,
  pickSource,
  push,
  SCREEN,
  socketMock,
  socks,
  sourcesOf,
  view,
} from "./liveTest.testutil";

vi.mock("../../lib/liveSocket", async (orig) =>
  socketMock(await orig<object>()),
);
vi.mock("../../lib/eventStream", () => eventMock());

import { LiveDrawer } from "./LiveDrawer";

beforeEach(() => {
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
  vi.unstubAllGlobals();
});

describe("LiveDrawer pinned", () => {
  const withTwo = () => {
    const api = bots("browser", true);
    api.on("GET /threads/:id", { id: 5, title: "訂機票" });
    return api;
  };

  // FR-scr-14
  it("a_pin_holds_the_picture_when_the_bot_changes_tools_the_turn_ends_and_the_conversation_changes", async () => {
    const api = withTwo();
    const { rerender } = render(<LiveDrawer threadId={5} />);
    act(() => openLive());
    await waitFor(() => expect(opens(BROWSER)).toBe(true));
    // pin it: the title says which picture of which conversation
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.pin") }),
    );
    await screen.findByText(
      t("threads.live.pinnedTitle", {
        what: t("threads.live.title"),
        thread: "訂機票",
      }),
    );
    // the Bot goes to the screen, the turn ends: the pin does not move
    api.on("GET /threads/:id/live", {
      current: "screen",
      browser: view,
      screen: view,
      sources: sourcesOf(true),
    });
    act(() => push("tool.call", { id: "c", name: "computer", args: {} }));
    act(() => push("turn.ended", { reason: "done" }));
    await new Promise((r) => setTimeout(r, 100));
    expect(count(SCREEN)).toBe(0);
    expect(count(BROWSER)).toBe(1);
    // another conversation is open: the pinned picture is still the one of conversation 5
    rerender(<LiveDrawer threadId={9} />);
    expect(count(BROWSER)).toBe(1);
    expect(socks.at(-1)?.path).toBe(BROWSER);
    expect(
      api.called("GET /threads/:id/live").every((c) => c.path.includes("/5/")),
    ).toBe(true);
    // and it is still there with no conversation open at all
    rerender(<LiveDrawer />);
    expect(document.querySelector(".ui-drawer")).not.toBeNull();
    // let go: the drawer follows the Bot (of the conversation that is open) again
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.unpin") }),
    );
    expect(
      screen.queryByRole("button", { name: t("threads.live.unpin") }),
    ).toBeNull();
  });

  // FR-scr-14
  it("choosing_another_picture_moves_the_pin_and_closing_lets_it_go", async () => {
    withTwo();
    render(<LiveDrawer threadId={5} />);
    act(() => openLive());
    await waitFor(() => expect(opens(BROWSER)).toBe(true));
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.pin") }),
    );
    await pickSource(t("threads.live.screenTitle", { machine: "studio" }));
    await waitFor(() => expect(opens(SCREEN)).toBe(true));
    expect(localStorage.getItem("anybot.live.pin")).toBe(
      '{"thread":5,"source":"screen:1"}',
    );
    act(() => closeLive());
    expect(localStorage.getItem("anybot.live.pin")).toBeNull();
  });

  // FR-scr-14
  it("opens_the_picture_in_a_window_of_its_own", async () => {
    withTwo();
    const open = vi.spyOn(window, "open").mockReturnValue(null);
    render(<LiveDrawer threadId={5} />);
    act(() => openLive());
    await waitFor(() => expect(opens(BROWSER)).toBe(true));
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.newWindow") }),
    );
    expect(open).toHaveBeenCalledWith(
      "#/live/5/browser",
      "_blank",
      expect.stringContaining("popup"),
    );
    open.mockRestore();
  });
});
