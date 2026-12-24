import {
  act,
  cleanup,
  fireEvent,
  render,
  renderHook,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { emit, link, started } from "../../lib/events.testutil";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

import { ReconnectBar } from "./ReconnectBar";
import { Shell } from "./Shell";
import { useAnswering } from "./useAnswering";

beforeEach(() => {
  window.location.hash = "#/";
  link.value = "online";
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  }));
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
  vi.stubGlobal(
    "Audio",
    class {
      play() {
        return Promise.resolve();
      }
    },
  );
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  delete document.documentElement.dataset.theme;
});

const base = () => ({
  "GET /bots": { bots: [bot(1, { name: "Alpha" })] },
  "GET /groups": { groups: [] },
  "GET /settings/:key": (_b: unknown, p: Record<string, string>) =>
    p.key === "appearance.theme"
      ? { value: "dark", source: "x" }
      : { value: 0, source: "x" },
  "PUT /settings/:key": {},
  "GET /gate/open": { bots: [] },
  "PUT /push/presence": {},
});

function shell() {
  return render(
    <Shell
      onLoggedOut={() => {}}
      manage={(item, sub) => (
        <p data-testid="manage">{`manage ${item} ${sub ?? "-"}`}</p>
      )}
      chat={(b) => <p data-testid="chat">{b.name}</p>}
      title={(b) => <b>{b.name}</b>}
      page={() => null}
    />,
  );
}

describe("Shell", () => {
  it("follows_events_before_it_reads_any_list", async () => {
    // what happens between the two would be on no list and in no event
    const before = started.start;
    const at: number[] = [];
    fakeApi({
      ...base(),
      "GET /bots": () => {
        at.push(started.start - before);
        return { bots: [bot(1, { name: "Alpha" })] };
      },
    });
    shell();
    await screen.findAllByText("Alpha");
    expect(at[0]).toBe(1);
  });

  it("starts the event stream, applies the saved theme, and stops the stream on unmount", async () => {
    fakeApi(base());
    const s0 = started.start;
    const p0 = started.stop;
    const view = shell();
    expect(started.start).toBe(s0 + 1);
    await waitFor(() =>
      expect(document.documentElement.dataset.theme).toBe("dark"),
    );
    view.unmount();
    expect(started.stop).toBe(p0 + 1);
  });

  // FR-gate-3: allow-all is shown in the Bot's permission setting, not by a bar across the site
  it("shows no bar when a Bot is in allow-all mode", async () => {
    fakeApi({
      ...base(),
      "GET /gate/open": { bots: [{ id: 1, name: "Alpha" }] },
    });
    const view = shell();
    await waitFor(() =>
      expect(document.documentElement.dataset.theme).toBe("dark"),
    );
    expect(view.container.querySelector(".open-bar")).toBeNull();
    expect(document.documentElement.hasAttribute("data-open-bar")).toBe(false);
  });

  it("the manage route shows the manage slot instead of the chat shell", async () => {
    fakeApi(base());
    window.location.hash = "#/manage/models/x";
    shell();
    expect((await screen.findByTestId("manage")).textContent).toBe(
      "manage models x",
    );
    expect(
      screen.queryByRole("navigation", { name: t("shell.sidebar") }),
    ).toBeNull();
  });

  // FR-set-1
  it("ctrl_or_cmd_comma_opens_manage", async () => {
    fakeApi(base());
    shell();
    fireEvent.keyDown(document, { key: ",", ctrlKey: true });
    expect((await screen.findByTestId("manage")).textContent).toBe(
      "manage bot -",
    );
    window.location.hash = "#/";
    fireEvent.keyDown(document, { key: ",", metaKey: true });
    expect(await screen.findByTestId("manage")).toBeTruthy();
    window.location.hash = "#/";
    fireEvent.keyDown(document, { key: "," });
    await waitFor(() => expect(screen.queryByTestId("manage")).toBeNull());
  });

  it("ctrl_comma_does_nothing_while_typing_in_a_box", async () => {
    fakeApi(base());
    shell();
    const box = document.createElement("textarea");
    document.body.append(box);
    box.focus();
    fireEvent.keyDown(box, { key: ",", ctrlKey: true });
    fireEvent.keyDown(document, { key: ",", ctrlKey: true, isComposing: true });
    await waitFor(() => expect(screen.queryByTestId("manage")).toBeNull());
    box.remove();
  });

  it("a chat route shows the chat; an appearance change from another tab re-reads the look", async () => {
    const api = fakeApi(base());
    window.location.hash = "#/chat/1";
    shell();
    await screen.findByTestId("chat");
    const before = api
      .called("GET /settings/:key")
      .filter((c) => c.path.endsWith("appearance.theme")).length;
    act(() =>
      emit("setting.changed", {
        body: { key: "appearance.theme", scope: "device", owner: "" },
      }),
    );
    await waitFor(() =>
      expect(
        api
          .called("GET /settings/:key")
          .filter((c) => c.path.endsWith("appearance.theme")).length,
      ).toBe(before + 1),
    );
  });

  it("reports the open thread as present", async () => {
    const api = fakeApi(base());
    window.location.hash = "#/chat/1/9";
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    shell();
    await waitFor(() =>
      expect(
        api
          .called("PUT /push/presence")
          .some((c) => (c.body as { thread_id: number }).thread_id === 9),
      ).toBe(true),
    );
  });
});

describe("ReconnectBar", () => {
  it("shows only while reconnecting", () => {
    const { container, rerender } = render(<ReconnectBar />);
    expect(container.textContent).toBe("");
    link.value = "reconnecting";
    rerender(<ReconnectBar />);
    expect(screen.getByRole("status").textContent).toBe(
      t("shell.reconnecting"),
    );
  });
});

describe("useAnswering", () => {
  it("follows a turn: thinking, typing, done, then back to rest after a while", () => {
    vi.useFakeTimers();
    const { result } = renderHook(() => useAnswering());
    act(() => emit("turn.started", { bot_id: 1, body: { speaker: 7 } }));
    expect(result.current[1]).toEqual({ speaker: 7, mood: "think" });
    act(() => emit("text.delta", { bot_id: 1 }));
    expect(result.current[1].mood).toBe("type");
    act(() => emit("turn.ended", { bot_id: 1 }));
    expect(result.current[1].mood).toBe("done");
    act(() => {
      vi.advanceTimersByTime(3100);
    });
    expect(result.current[1]).toBeUndefined();
  });

  it("a Bot answers as itself, events for no Bot are ignored, and a notice clears it", () => {
    const { result } = renderHook(() => useAnswering());
    act(() => emit("turn.started", { bot_id: null }));
    expect(result.current).toEqual({});
    act(() => emit("text.delta", { bot_id: 3 }));
    expect(result.current).toEqual({});
    act(() => emit("turn.ended", { bot_id: 3 }));
    expect(result.current).toEqual({});
    act(() => emit("turn.started", { bot_id: 3 }));
    expect(result.current[3]).toEqual({ speaker: 3, mood: "think" });
    act(() => emit("chat.notice", { bot_id: 3 }));
    expect(result.current).toEqual({});
  });
});
