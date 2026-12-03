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
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { emit, link, started } from "./events.testutil";
import { bot } from "./fixtures.testutil";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("./events.testutil")).eventStreamMock,
);

import { OpenBar } from "./OpenBar";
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
  document.documentElement.removeAttribute("data-open-bar");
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
  "GET /tasks/counts": { waiting: 0, running: 0 },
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
      rail={{ search: () => null }}
      title={(b) => <b>{b.name}</b>}
      page={() => null}
    />,
  );
}

describe("Shell", () => {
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

describe("OpenBar", () => {
  it("is silent when no bot is in allow-all mode", async () => {
    const api = fakeApi({ "GET /gate/open": { bots: [] } });
    const { container } = render(<OpenBar />);
    await waitFor(() => expect(api.called("GET /gate/open")).toHaveLength(1));
    expect(container.textContent).toBe("");
    expect(document.documentElement.hasAttribute("data-open-bar")).toBe(false);
  });

  it("names the open bots and one click puts them back on rules", async () => {
    let open = [
      { id: 1, name: "Alpha" },
      { id: 2, name: "Beta" },
    ];
    const api = fakeApi({
      "GET /gate/open": () => ({ bots: open }),
      "PUT /settings/:key": () => {
        open = [];
        return {};
      },
    });
    render(<OpenBar />);
    await screen.findByText(t("shell.openBar", { names: "Alpha、Beta" }));
    expect(document.documentElement.hasAttribute("data-open-bar")).toBe(true);
    fireEvent.click(
      screen.getByRole("button", { name: t("shell.openBarBack") }),
    );
    await waitFor(() =>
      expect(api.called("PUT /settings/:key")).toHaveLength(2),
    );
    expect(api.called("PUT /settings/:key")[0].path).toBe(
      "/settings/bot.permission_mode",
    );
    expect(
      api.called("PUT /settings/:key")[0].url.searchParams.get("bot"),
    ).toBe("1");
    expect(
      api.called("PUT /settings/:key")[1].url.searchParams.get("bot"),
    ).toBe("2");
    expect(api.called("PUT /settings/:key")[0].body).toEqual({
      value: "rules",
    });
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
  });

  it("looks again when a setting or a bot changes", async () => {
    const api = fakeApi({ "GET /gate/open": { bots: [] } });
    render(<OpenBar />);
    await waitFor(() => expect(api.called("GET /gate/open")).toHaveLength(1));
    act(() => emit("setting.changed"));
    act(() => emit("bot.updated"));
    act(() => emit("turn.ended"));
    await waitFor(() => expect(api.called("GET /gate/open")).toHaveLength(3));
  });

  it("ignores a failing read", async () => {
    fakeApi({ "GET /gate/open": () => reply(500, {}) });
    const { container } = render(<OpenBar />);
    await act(async () => {});
    expect(container.textContent).toBe("");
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
