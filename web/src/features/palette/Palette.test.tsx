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
import { fakeApi } from "../../lib/fakeApi.testutil";
import { bot, thread } from "../../lib/fixtures.testutil";
import { openPalette } from "../../lib/paletteStore";
import { MANAGE_PLACES, PAGES } from "../../lib/places";
import { Palette } from "./Palette";

const NOW = 1_700_000_100_000;
const BOTS = [
  bot(1, { name: "Alpha", last_active_ms: NOW }),
  bot(2, { name: "Beta", last_active_ms: NOW - 5000 }),
  bot(3, { name: "Gone", deleted: true }),
  bot(4, { name: "Team", kind: "group", last_active_ms: NOW - 9000 }),
];

function routes(extra: Record<string, unknown> = {}) {
  return fakeApi({
    "GET /bots": { bots: BOTS },
    "GET /bots/:id/threads": (_b: unknown, p: Record<string, string>) => ({
      threads: [
        thread(Number(p.id) * 10, Number(p.id), { title: `Chat of ${p.id}` }),
      ],
      next_before: null,
    }),
    "PUT /settings/:key": {},
    ...extra,
  });
}

beforeEach(() => {
  window.location.hash = "#/";
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  }));
  Element.prototype.scrollIntoView = vi.fn();
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  delete document.documentElement.dataset.theme;
});

const press = (init: KeyboardEventInit) =>
  act(() => {
    document.dispatchEvent(
      new KeyboardEvent("keydown", { bubbles: true, ...init }),
    );
  });
const openIt = () => press({ key: "k", ctrlKey: true });
const box = () => screen.getByRole("combobox");

describe("Palette", () => {
  it("is closed until Ctrl+K and toggles closed with it again", async () => {
    routes();
    render(<Palette />);
    expect(screen.queryByRole("dialog")).toBeNull();
    openIt();
    expect(
      screen.getByRole("dialog", { name: t("palette.dialog") }),
    ).toBeTruthy();
    openIt();
    expect(screen.queryByRole("dialog")).toBeNull();
    press({ key: "k", ctrlKey: true, shiftKey: true });
    press({ key: "k" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("lists the recent Bots (not the deleted) and recent threads, then opens a Bot on click", async () => {
    routes();
    render(<Palette />);
    openIt();
    await screen.findByText("Alpha");
    expect(screen.queryByText("Gone")).toBeNull();
    await screen.findByText("Chat of 1");
    fireEvent.click(screen.getByText("Beta"));
    expect(window.location.hash).toBe("#/chat/2");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("clicking a thread row jumps to bot and thread", async () => {
    routes();
    render(<Palette />);
    openIt();
    fireEvent.click(await screen.findByText("Chat of 2"));
    expect(window.location.hash).toBe("#/chat/2/20");
  });

  it("typing searches thread titles through the server and Bots by name", async () => {
    const api = routes({
      "GET /search": {
        results: [
          { kind: "title", thread_id: 77, bot_id: 2 },
          {
            kind: "message",
            thread_id: 5,
            bot_id: 1,
            thread_title: "Trip",
            seq: 9,
            snippet: "the **beta** one",
          },
        ],
      },
      "GET /threads/:id": (_b: unknown, p: Record<string, string>) =>
        thread(Number(p.id), 2, { title: "Beta plan" }),
    });
    render(<Palette />);
    openIt();
    await screen.findByText("Alpha");
    fireEvent.change(box(), { target: { value: "beta" } });
    await screen.findByText("Beta plan");
    expect(api.called("GET /search")[0].url.searchParams.get("q")).toBe("beta");
    expect(api.called("GET /threads/:id").map((c) => c.path)).toEqual([
      "/threads/77",
    ]);
    expect(screen.getByText("Beta")).toBeTruthy();
    // what was said opens the conversation at that message
    expect(screen.getByText("Alpha · Trip")).toBeTruthy();
    fireEvent.click(screen.getByText("the beta one"));
    expect(window.location.hash).toBe("#/chat/1/5/9");
  });

  it("typing finds every page and every section of 管理; a button elsewhere opens it", async () => {
    routes({ "GET /search": { results: [] } });
    render(<Palette />);
    act(() => openPalette());
    await screen.findByText("Alpha");
    for (const [name, href] of [
      ...PAGES.map((p) => [t(p.label), p.href]),
      ...MANAGE_PLACES.map((p) => [
        t("palette.item.manage", { name: t(p.label) }),
        p.href,
      ]),
    ]) {
      act(() => openPalette());
      expect(screen.queryByText(t("shell.views.activity"))).toBeNull();
      fireEvent.change(box(), { target: { value: name } });
      fireEvent.click(screen.getByText(name));
      expect(window.location.hash).toBe(href);
    }
  });

  it("shows the empty message when nothing matches", async () => {
    routes({ "GET /search": { results: [] } });
    render(<Palette />);
    openIt();
    await screen.findByText("Alpha");
    fireEvent.change(box(), { target: { value: "zzzzqq" } });
    await screen.findByText(t("palette.none"));
  });

  it("arrow keys move the highlight (wrapping) and Enter runs it; Escape closes", async () => {
    routes();
    render(<Palette />);
    openIt();
    await screen.findByText("Beta");
    const selected = () =>
      screen
        .getAllByRole("option")
        .findIndex((o) => o.getAttribute("aria-selected") === "true");
    expect(selected()).toBe(0);
    fireEvent.keyDown(box(), { key: "ArrowUp" });
    expect(selected()).toBe(screen.getAllByRole("option").length - 1);
    fireEvent.keyDown(box(), { key: "ArrowDown" });
    fireEvent.keyDown(box(), { key: "ArrowDown" });
    expect(selected()).toBe(1);
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(window.location.hash).toBe("#/chat/2");
    openIt();
    fireEvent.keyDown(box(), { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("mouse movement highlights a row; the backdrop closes", async () => {
    routes();
    render(<Palette />);
    openIt();
    const row = (await screen.findByText("Beta")).closest(
      "[role=option]",
    ) as HTMLElement;
    fireEvent.mouseMove(row);
    expect(row.getAttribute("aria-selected")).toBe("true");
    fireEvent.click(screen.getByLabelText(t("palette.close")));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("actions: new Bot, settings and models navigate", async () => {
    routes();
    render(<Palette />);
    openIt();
    fireEvent.click(await screen.findByText(t("palette.item.newBot")));
    expect(window.location.hash).toBe("#/manage/bot/new");
    openIt();
    fireEvent.click(
      await screen.findByText(
        t("palette.item.manage", { name: t("manage.models") }),
      ),
    );
    expect(window.location.hash).toBe("#/manage/models");
  });

  it("inside a Bot's chat, 'new conversation' creates a thread and opens it", async () => {
    window.location.hash = "#/chat/1";
    const api = routes({ "POST /bots/:id/threads": thread(99, 1) });
    render(<Palette />);
    openIt();
    await screen.findByText("Chat of 1");
    fireEvent.change(box(), { target: { value: t("palette.item.newThread") } });
    const rows = await screen.findAllByText(t("palette.item.newThread"));
    fireEvent.click(rows[rows.length - 1]);
    await waitFor(() => expect(window.location.hash).toBe("#/chat/1/99"));
    expect(api.called("POST /bots/:id/threads")[0].path).toBe(
      "/bots/1/threads",
    );
  });

  it("the theme action switches the theme and saves the setting", async () => {
    const api = routes();
    render(<Palette />);
    openIt();
    fireEvent.click(await screen.findByText(t("palette.item.dark")));
    expect(document.documentElement.dataset.theme).toBe("dark");
    await waitFor(() =>
      expect(api.called("PUT /settings/:key")).toHaveLength(1),
    );
    expect(api.called("PUT /settings/:key")[0].body).toEqual({ value: "dark" });
    openIt();
    await screen.findByText(t("palette.item.light"));
  });
});
