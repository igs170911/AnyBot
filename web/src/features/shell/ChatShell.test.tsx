import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { Bot } from "../../lib/api";
import { emit } from "../../lib/events.testutil";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { markRead } from "../../lib/readMarks";
import { ChatShell } from "./ChatShell";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

let phone = false;
const listeners = new Set<() => void>();
const BOTS = [
  bot(1, { name: "Alpha", last_active_ms: 5 }),
  bot(2, { name: "Beta", last_active_ms: 9 }),
];

beforeEach(() => {
  phone = false;
  listeners.clear();
  window.location.hash = "#/";
  vi.stubGlobal("matchMedia", () => ({
    matches: phone,
    addEventListener: (_: string, f: () => void) => listeners.add(f),
    removeEventListener: (_: string, f: () => void) => listeners.delete(f),
  }));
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
  vi.unstubAllGlobals();
});

function routes(bots: Bot[] = BOTS, extra: Record<string, unknown> = {}) {
  return fakeApi({
    "GET /bots": { bots },
    "GET /groups": { groups: [] },
    "GET /settings/:key": { value: 0, source: "default" },
    "PUT /settings/:key": {},
    ...extra,
  });
}

function shell(
  p: {
    view?: string;
    detail?: boolean;
    tool?: boolean;
    botId?: number;
    threadId?: number;
    page?: (v: string) => ReactNode;
  } = {},
) {
  const props = {
    detail: p.detail,
    tool: p.tool,
    view: p.view ?? "",
    botId: p.botId,
    threadId: p.threadId,
    landing: false,
    onLanded: vi.fn(),
    onLoggedOut: vi.fn(),
    chat: (b: Bot, th?: number, seq?: number) => (
      <p data-testid="chat">{`chat ${b.name} ${th ?? "-"} ${seq ?? "-"}`}</p>
    ),
    title: (b: Bot) => <h1>{`title ${b.name}`}</h1>,
    page: (v: string) => (p.page ? p.page(v) : null),
  };
  return render(<ChatShell {...props} seq={p.threadId ? 4 : undefined} />);
}

describe("ChatShell", () => {
  it("shows the chat and title slots for the open Bot", async () => {
    routes();
    shell({ botId: 2, threadId: 8, view: "chat" });
    expect((await screen.findByTestId("chat")).textContent).toBe(
      "chat Beta 8 4",
    );
    expect(screen.getByText("title Beta")).toBeTruthy();
  });

  it("with no Bot open it asks you to pick one, or to add one", async () => {
    routes([], { "GET /settings/:key": { value: 0, source: "default" } });
    shell({ view: "x" });
    expect(await screen.findByText(t("shell.noBotsManage"))).toBeTruthy();
    cleanup();
    routes();
    shell({ view: "x" });
    expect(await screen.findByText(t("shell.pickBot"))).toBeTruthy();
  });

  it("a rail page (such as 任務) takes the centre and the header repeats no title", async () => {
    routes();
    shell({
      view: "activity",
      page: (v) => <section data-testid="page">{v}</section>,
    });
    expect((await screen.findByTestId("page")).textContent).toBe("activity");
    expect(document.querySelector("header .title")).toBeNull();
  });

  it("the usage page has no header title either", async () => {
    routes();
    shell({ view: "usage", page: () => <b data-testid="page">u</b> });
    await screen.findByTestId("page");
    expect(document.querySelector("header .title")).toBeNull();
  });

  it("falls back to the app name as title for an unknown view", async () => {
    routes();
    shell({ view: "weird" });
    await screen.findByText(t("shell.pickBot"));
    expect(document.querySelector("header .title")?.textContent).toBe("AnyBot");
  });

  it("a failed bot list says it could not be read and offers a retry, not 'no Bots'", async () => {
    routes(BOTS, { "GET /bots": () => reply(500, { error: "x" }) });
    shell({ view: "x" });
    expect(await screen.findByText(t("bots.loadFailed"))).toBeTruthy();
    expect(screen.queryByText(t("shell.noBotsManage"))).toBeNull();
    expect(
      screen.getByRole("button", { name: t("common.retry") }),
    ).toBeTruthy();
  });

  it("Ctrl+digit jumps to that Bot in rail order; other combos do nothing", async () => {
    routes();
    shell({ botId: 1, view: "chat" });
    await screen.findByTestId("chat");
    // the chat shows on commit, but the key listener is an effect that runs
    // after it: flush effects so the keys do not race it on a busy machine
    await act(async () => {});
    fireEvent.keyDown(document, { key: "1", ctrlKey: true, shiftKey: true });
    fireEvent.keyDown(document, { key: "9", ctrlKey: true });
    fireEvent.keyDown(document, { key: "1" });
    expect(window.location.hash).toBe("#/");
    fireEvent.keyDown(document, { key: "1", ctrlKey: true });
    expect(window.location.hash).toBe("#/chat/2");
  });

  it("looks again when a message lands or a bot changes, not for other events", async () => {
    const api = routes();
    shell({ botId: 1, view: "chat" });
    await screen.findByTestId("chat");
    const n = () => api.called("GET /bots").length;
    const base = n();
    act(() => emit("text.done"));
    await waitFor(() => expect(n()).toBe(base + 1));
    act(() => emit("bot.updated"));
    await waitFor(() => expect(n()).toBe(base + 2));
    act(() => emit("turn.started"));
    expect(n()).toBe(base + 2);
  });

  it("opening a thread reloads the list so the unread dot clears", async () => {
    const api = routes();
    shell({ botId: 1, threadId: 3, view: "chat" });
    await screen.findByTestId("chat");
    await waitFor(() =>
      expect(api.called("GET /bots").length).toBeGreaterThanOrEqual(2),
    );
  });

  it("what this device has just read is asked for again: a Bot no longer says it failed", async () => {
    const failed = { ...BOTS[0], state: { need: "failed", thread_id: 7 } };
    let list = [failed, BOTS[1]];
    const net = fakeApi({
      "GET /bots": () => reply(200, { bots: list }),
      "GET /groups": { groups: [] },
      "GET /settings/:key": { value: 0, source: "default" },
      "PUT /settings/:key": {},
      "POST /threads/:id/read": { ok: true },
    });
    shell({ view: "outputs", page: () => null });
    expect(await screen.findByText(t("shell.dot.failed"))).toBeTruthy();
    list = BOTS;
    markRead(7, 9);
    await waitFor(() =>
      expect(screen.queryByText(t("shell.dot.failed"))).toBeNull(),
    );
    // nothing says so any more: reading on asks for no list
    const asked = net.called("GET /bots").length;
    markRead(7, 10);
    await waitFor(() =>
      expect(net.called("POST /threads/:id/read")).toHaveLength(2),
    );
    await act(async () => {});
    expect(net.called("GET /bots")).toHaveLength(asked);
  });

  it("at the start the device goes back to the Bot it used last", async () => {
    routes(BOTS, { "GET /settings/:key": { value: 2, source: "device" } });
    shell({ view: "" });
    await waitFor(() => expect(window.location.hash).toBe("#/chat/2"));
  });

  it("a device that has opened no Bot yet starts on 現在, not on an empty page", async () => {
    routes(BOTS, { "GET /settings/:key": { value: 0, source: "default" } });
    shell({ view: "" });
    await waitFor(() => expect(window.location.hash).toBe("#/now"));
  });

  it("opening a Bot remembers it as this device's last one", async () => {
    const api = routes();
    shell({ botId: 1, view: "chat" });
    await waitFor(() =>
      expect(api.called("PUT /settings/:key")).toHaveLength(1),
    );
    expect(api.called("PUT /settings/:key")[0].path).toBe(
      "/settings/device.last_bot",
    );
    expect(api.called("PUT /settings/:key")[0].body).toEqual({ value: 1 });
  });

  it("the back button opens the rail on desktop", async () => {
    routes();
    shell({ botId: 1, view: "chat" });
    await screen.findByTestId("chat");
    fireEvent.click(
      screen.getByRole("button", { name: t("shell.backToBots") }),
    );
    expect(document.querySelector("nav.rail.open")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("shell.closeMenu") }));
    expect(document.querySelector("nav.rail.open")).toBeNull();
  });

  it("on a phone nothing of the computer's layout shows while the Bot list is read", async () => {
    phone = true;
    routes(BOTS, { "GET /bots": () => new Promise<Response>(() => {}) });
    shell({ view: "" });
    await act(async () => {});
    // its search box took the first letters typed and then went away with them
    expect(screen.queryByLabelText(t("shell.find.label"))).toBeNull();
  });

  it("on a phone the back button goes home from a chat, and home is the Bot list", async () => {
    phone = true;
    routes();
    window.location.hash = "#/chat/1";
    shell({ botId: 1, view: "chat" });
    await screen.findByTestId("chat");
    fireEvent.click(
      screen.getByRole("button", { name: t("shell.backToBots") }),
    );
    expect(window.location.hash).toBe("#/");
    cleanup();
    shell({ view: "" });
    expect(await screen.findByLabelText(t("shell.find.label"))).toBeTruthy();
    expect(screen.getByText("Alpha")).toBeTruthy();
  });

  it("follows the breakpoint when the window is resized: a drawer left open is closed, with no slide", async () => {
    routes();
    window.location.hash = "#/chat/1";
    shell({ botId: 1, view: "chat" });
    await screen.findByTestId("chat");
    fireEvent.click(
      screen.getByRole("button", { name: t("shell.backToBots") }),
    );
    expect(document.querySelector("nav.rail.open")).not.toBeNull();
    phone = true;
    act(() => {
      for (const f of listeners) f();
    });
    const rail = document.querySelector("nav.rail");
    expect(rail?.classList.contains("open")).toBe(false);
    expect(rail?.classList.contains("snap")).toBe(true);
    await waitFor(() => expect(rail?.classList.contains("snap")).toBe(false));
    phone = false;
    act(() => {
      for (const f of listeners) f();
    });
    expect(document.querySelector("nav.rail.open")).toBeNull();
  });
});

it("on a phone a detail page owns the only return link", async () => {
  phone = true;
  routes();
  shell({
    view: "memory",
    detail: true,
    page: () => <a href="#/memory">List</a>,
  });
  expect(await screen.findByRole("link", { name: "List" })).toBeTruthy();
  expect(screen.queryByLabelText(t("shell.backToBots"))).toBeNull();
});

it("on a phone every page but a detail or a full-window tool has the tab bar, with its tab lit", async () => {
  phone = true;
  routes();
  const lit = () =>
    screen
      .getByRole("navigation", { name: t("shell.phone.tabs") })
      .querySelector("[aria-current=page]")
      ?.getAttribute("href");
  const page = () => <p data-testid="page">p</p>;
  for (const [view, href] of [
    ["now", "#/now"],
    ["outputs", "#/outputs"],
    ["memory", "#/more"],
    ["usage", "#/more"],
  ]) {
    shell({ view, page });
    await screen.findByTestId("page");
    expect(lit()).toBe(href);
    expect(screen.queryByLabelText(t("shell.backToBots"))).toBeNull();
    cleanup();
  }
  shell({ view: "automation", tool: true, page });
  await screen.findByTestId("page");
  expect(screen.queryByLabelText(t("shell.phone.tabs"))).toBeNull();
  cleanup();
  shell({ view: "more" });
  expect(
    await screen.findByRole("heading", { name: t("shell.phone.more") }),
  ).toBeTruthy();
  expect(lit()).toBe("#/more");
});
