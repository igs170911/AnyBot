import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { currentToasts, resetToasts } from "../../ui/toastStore";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

import { Rail } from "./Rail";

beforeEach(() => {
  window.location.hash = "#/";
  localStorage.clear();
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  }));
});
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

const GROUPS = [
  { id: 1, name: "Work", sort: 1 },
  { id: 2, name: "Fun", sort: 2 },
];

function setup(
  bots = [
    bot(1, { name: "Alpha", pinned: true }),
    bot(2, { name: "Beta", group_id: 1, last_line: "**hello** there" }),
    bot(3, { name: "Gamma" }),
  ],
  over: Partial<Parameters<typeof Rail>[0]> = {},
) {
  const api = fakeApi({
    "PUT /bots/:id": {},
    "POST /groups": { id: 9, name: "New", sort: 3 },
    "PUT /groups/:id": {},
    "DELETE /groups/:id": { ok: true },
    "POST /auth/logout": { ok: true },
    ...((over as { routes?: Record<string, unknown> }).routes ?? {}),
  });
  const props = {
    view: "",
    bots,
    answering: {},
    groups: GROUPS,
    current: undefined,
    changed: vi.fn(),
    open: false,
    close: vi.fn(),
    onLoggedOut: vi.fn(),
    ...over,
  };
  render(<Rail {...props} />);
  return { api, props };
}
const menuOf = (name: string) =>
  fireEvent.click(
    screen.getAllByRole("button", {
      name: t("shell.menu.options", { name }),
    })[0],
  );

describe("Rail", () => {
  it("shows pinned bots, loose bots and sections with their bots", () => {
    setup();
    expect(
      screen.getAllByRole("link", { name: "Alpha" })[0].getAttribute("href"),
    ).toBe("#/chat/1");
    expect(screen.getByRole("region", { name: "Bot" })).toBeTruthy();
    const work = screen.getByRole("region", { name: "Work" });
    expect(within(work).getByText("Beta")).toBeTruthy();
    // one line a row: the last words are the tooltip
    expect(
      within(work).getByRole("link", { name: "Beta" }).getAttribute("title"),
    ).toBe("hello there");
    expect(screen.getByRole("region", { name: "Fun" })).toBeTruthy();
  });

  it("marks the current bot, and waiting / unread dots", () => {
    setup(
      [
        bot(1, { name: "Alpha", state: { need: "waiting", thread_id: 11 } }),
        bot(2, { name: "Beta", state: { need: "unread", thread_id: 21 } }),
        bot(3, { name: "Gamma", state: { need: "unread", thread_id: 31 } }),
        bot(4, { name: "Delta", state: { need: "failed", thread_id: 41 } }),
        bot(5, { name: "Echo", state: { need: "running", thread_id: 51 } }),
      ],
      { current: 3, thread: 31 },
    );
    expect(
      screen.getByRole("link", { name: "Gamma" }).getAttribute("aria-current"),
    ).toBe("page");
    // a row says it in words; only the new reply, which has none, is a dot
    expect(screen.getByText(t("shell.dot.waiting")).className).toContain(
      "at-wait",
    );
    expect(
      screen.getAllByRole("img", { name: t("shell.dot.unread") }),
    ).toHaveLength(1);
    expect(screen.getByText(t("shell.dot.failed")).className).toContain(
      "at-failed",
    );
    expect(screen.getByText(t("shell.dot.running")).className).toContain(
      "at-running",
    );
    expect(screen.getAllByRole("img", { name: /./ })).toHaveLength(1);
  });

  it("another conversation of the bot in view that waits still says so, and its row leads there", () => {
    setup(
      [bot(1, { name: "Alpha", state: { need: "waiting", thread_id: 12 } })],
      {
        current: 1,
        thread: 11,
      },
    );
    expect(screen.getByText(t("shell.dot.waiting"))).toBeTruthy();
    expect(
      screen.getByRole("link", { name: "Alpha" }).getAttribute("href"),
    ).toBe("#/chat/1/12");
  });

  // a pinned Bot has only its name: the dot says the rest
  it("a pinned bot that waits has a dot", () => {
    setup([
      bot(1, {
        name: "Alpha",
        pinned: true,
        state: { need: "waiting", thread_id: 11 },
      }),
    ]);
    expect(
      screen.getByRole("img", { name: t("shell.dot.waiting") }),
    ).toBeTruthy();
    // no Bot below it to fold: the title is only a title, and 「＋」 stays
    expect(screen.queryByRole("button", { name: "Bot" })).toBeNull();
    expect(screen.getByRole("button", { name: t("shell.add") })).toBeTruthy();
  });

  it("an empty rail says so", () => {
    setup([]);
    expect(screen.getByText(t("shell.railEmpty"))).toBeTruthy();
  });

  it("folding a section hides its bots and is remembered", () => {
    setup();
    fireEvent.click(screen.getByRole("button", { name: "Work" }), {
      detail: 1,
    });
    expect(screen.queryByText("Beta")).toBeNull();
    expect(localStorage.getItem("anybot.rail.collapsed")).toContain("g1");
    fireEvent.click(screen.getByRole("button", { name: "Bot" }));
    expect(screen.queryByText("Gamma")).toBeNull();
  });

  it("the bot menu pins a bot through the API and asks the list to reload", async () => {
    const { api, props } = setup();
    menuOf("Gamma");
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("shell.menu.pin") }),
    );
    await waitFor(() => expect(props.changed).toHaveBeenCalled());
    expect(api.called("PUT /bots/:id")[0].path).toBe("/bots/3");
    expect(api.called("PUT /bots/:id")[0].body).toEqual({ pinned: true });
  });

  it("a pin that was refused says why and can be tried again", async () => {
    let ok = false;
    const { props } = setup(undefined, {
      routes: { "PUT /bots/:id": () => (ok ? {} : reply(500, {})) },
    } as never);
    menuOf("Gamma");
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("shell.menu.pin") }),
    );
    await waitFor(() => expect(currentToasts()[0]?.kind).toBe("error"));
    expect(props.changed).not.toHaveBeenCalled();
    ok = true;
    currentToasts()[0]?.retry?.();
    await waitFor(() => expect(props.changed).toHaveBeenCalled());
  });

  // FR-bot-13
  it("the bot menu's 刪除 deletes at once, and 復原 brings it back", async () => {
    window.location.hash = "#/chat/3/7";
    const { api, props } = setup(undefined, {
      routes: {
        "GET /bots/:id": { ...bot(3, { name: "Gamma" }), threads: 4 },
        "DELETE /bots/:id": { ok: true },
        "POST /bots/:id/restore": { ...bot(3, { name: "Gamma" }), threads: 4 },
      },
    } as never);
    menuOf("Gamma");
    const items = screen.getAllByRole("menuitem");
    const del = screen.getByRole("menuitem", { name: t("shell.menu.delete") });
    expect(items.at(-1)).toBe(del);
    // its own group under a thin line, red, and every line has an icon
    expect(del.previousElementSibling?.tagName).toBe("HR");
    expect(del.classList).toContain("danger");
    for (const it of items) expect(it.querySelector("svg")).not.toBeNull();
    fireEvent.click(del);
    await waitFor(() => expect(api.called("DELETE /bots/:id")).toHaveLength(1));
    expect(api.called("DELETE /bots/:id")[0].path).toBe("/bots/3");
    // the open chat was that Bot's: it leaves for home
    await waitFor(() => expect(window.location.hash).toBe("#/"));
    const [done] = currentToasts();
    expect(done.text).toBe(t("ui.toast.deleted", { name: "Gamma" }));
    done.undo?.();
    await waitFor(() =>
      expect(api.called("POST /bots/:id/restore")).toHaveLength(1),
    );
    await waitFor(() => expect(props.changed).toHaveBeenCalledTimes(2));
    expect(window.location.hash).toBe("#/chat/3/7");
  });

  it("move to a section, and out of it", async () => {
    const { api } = setup();
    menuOf("Gamma");
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("shell.menu.move") }),
    );
    fireEvent.click(screen.getByRole("menuitem", { name: "Fun" }));
    await waitFor(() => expect(api.called("PUT /bots/:id")).toHaveLength(1));
    expect(api.called("PUT /bots/:id")[0].body).toEqual({ group_id: 2 });
    menuOf("Beta");
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("shell.menu.move") }),
    );
    expect(
      (screen.getByRole("menuitem", { name: "Work" }) as HTMLButtonElement)
        .disabled,
    ).toBe(true);
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("shell.menu.noSection") }),
    );
    await waitFor(() => expect(api.called("PUT /bots/:id")).toHaveLength(2));
    expect(api.called("PUT /bots/:id")[1].body).toEqual({ group_id: null });
  });

  it("move to a new section asks for a name, makes it, then moves the bot", async () => {
    const { api } = setup(undefined, { groups: [] });
    menuOf("Gamma");
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("shell.menu.moveNew") }),
    );
    fireEvent.change(screen.getByLabelText(t("shell.group.name")), {
      target: { value: "Ideas" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: t("shell.groupNew.create") }),
    );
    await waitFor(() => expect(api.called("PUT /bots/:id")).toHaveLength(1));
    expect(api.called("POST /groups")[0].body).toEqual({ name: "Ideas" });
    expect(api.called("PUT /bots/:id")[0].body).toEqual({ group_id: 9 });
  });

  it("the menu offers stop and edit; edit goes to the bot's settings", async () => {
    const { api } = setup(undefined, {
      routes: { "POST /bots/:id/stop": { ok: true } },
    } as never);
    menuOf("Gamma");
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("shell.menu.stop") }),
    );
    await waitFor(() =>
      expect(api.called("POST /bots/:id/stop")).toHaveLength(1),
    );
    menuOf("Gamma");
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("shell.menu.editBot") }),
    );
    expect(window.location.hash).toBe("#/manage/bot/3");
  });

  it("a right click opens the same menu", () => {
    setup();
    fireEvent.contextMenu(
      screen
        .getAllByRole("link", { name: "Gamma" })[0]
        .closest("li") as HTMLElement,
    );
    expect(
      screen.getByRole("menu", {
        name: t("shell.menu.options", { name: "Gamma" }),
      }),
    ).toBeTruthy();
  });

  it("the rail links go to 檔案 (no 任務 for now), and 管理 closes the rail and opens settings", () => {
    const { props } = setup();
    const files = screen.getByRole("link", {
      name: new RegExp(t("shell.views.outputs")),
    });
    expect(files.getAttribute("href")).toBe("#/outputs");
    expect(
      screen.queryByRole("link", {
        name: new RegExp(t("shell.views.activity")),
      }),
    ).toBeNull();
    fireEvent.click(files);
    fireEvent.click(screen.getByRole("button", { name: t("shell.manage") }));
    expect(window.location.hash).toBe("#/manage/bot");
    expect(props.close).toHaveBeenCalledTimes(2);
  });

  it("when open, the scrim closes the rail", () => {
    const { props } = setup(undefined, { open: true });
    fireEvent.click(screen.getByRole("button", { name: t("shell.closeMenu") }));
    expect(props.close).toHaveBeenCalled();
  });

  // FR-bot-27
  it("the + menu: new section creates one; bot and group open the new dialog", async () => {
    const { api, props } = setup();
    fireEvent.click(screen.getByRole("button", { name: t("shell.add") }));
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("shell.addSection") }),
    );
    fireEvent.change(screen.getByLabelText(t("shell.group.name")), {
      target: { value: "Zed" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: t("shell.groupNew.create") }),
    );
    await waitFor(() => expect(props.changed).toHaveBeenCalled());
    expect(api.called("POST /groups")[0].body).toEqual({ name: "Zed" });
    fireEvent.click(screen.getByRole("button", { name: t("shell.add") }));
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("shell.addGroupChat") }),
    );
    expect(screen.getByRole("dialog", { name: t("shell.add") })).toBeTruthy();
  });

  it("the 你 menu logs out and tells the app", async () => {
    const { api, props } = setup();
    fireEvent.click(
      screen.getByRole("button", { name: new RegExp(t("shell.you.name")) }),
    );
    fireEvent.click(
      screen.getByRole("menuitem", { name: new RegExp(t("shell.you.logout")) }),
    );
    await waitFor(() => expect(props.onLoggedOut).toHaveBeenCalled());
    expect(api.called("POST /auth/logout")).toHaveLength(1);
  });
});
