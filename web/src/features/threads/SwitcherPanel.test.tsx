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

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

import { SwitcherPanel } from "./SwitcherPanel";

const B = bot(1, { name: "Alpha" });

beforeEach(() => {
  window.location.hash = "#/chat/1/10";
  Element.prototype.scrollIntoView = vi.fn();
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

function routes(
  live = [
    thread(10, 1, { title: "Plan" }),
    thread(11, 1, { title: "Recipes" }),
  ],
  gone = [thread(12, 1, { title: "Old one", archived: true })],
) {
  return fakeApi({
    "GET /bots/:id/threads": (_b: unknown, _p: unknown, url: URL) => ({
      threads: url.searchParams.get("archived") === "true" ? gone : live,
      next_before: null,
    }),
    "PUT /threads/:id": thread(10, 1),
    "DELETE /threads/:id": { ok: true },
    "POST /bots/:id/threads": thread(50, 1),
  });
}
const find = () => screen.getByRole("searchbox") as HTMLInputElement;

describe("SwitcherPanel", () => {
  it("lists the Bot's conversations and marks the current one", async () => {
    routes();
    render(<SwitcherPanel bot={B} current={10} close={() => {}} />);
    await screen.findByText("Recipes");
    expect(
      screen.getByRole("link", { name: /Plan/ }).getAttribute("aria-current"),
    ).toBe("page");
    await waitFor(() =>
      expect(
        screen.getByText(t("threads.panel.archivedCount", { count: "1" })),
      ).toBeTruthy(),
    );
  });

  it("typing filters by title and says when nothing matches", async () => {
    routes();
    render(<SwitcherPanel bot={B} current={10} close={() => {}} />);
    await screen.findByText("Recipes");
    fireEvent.change(find(), { target: { value: "rec" } });
    expect(screen.queryByText("Plan")).toBeNull();
    expect(screen.getByText("Recipes")).toBeTruthy();
    fireEvent.change(find(), { target: { value: "zzz" } });
    expect(screen.getByText(t("threads.panel.noMatch"))).toBeTruthy();
  });

  it("arrow keys pick a row and Enter opens it and closes the panel", async () => {
    routes();
    const close = vi.fn();
    render(<SwitcherPanel bot={B} current={10} close={close} />);
    await screen.findByText("Recipes");
    fireEvent.keyDown(find(), { key: "ArrowDown" });
    fireEvent.keyDown(find(), { key: "ArrowDown" });
    fireEvent.keyDown(find(), { key: "ArrowDown" });
    expect(document.querySelector("li.kb")?.textContent).toContain("Recipes");
    fireEvent.keyDown(find(), { key: "ArrowUp" });
    fireEvent.keyDown(find(), { key: "ArrowDown" });
    fireEvent.keyDown(find(), { key: "Enter" });
    expect(close).toHaveBeenCalled();
    expect(window.location.hash).toBe("#/chat/1/11");
  });

  it("新對話 creates a thread, opens it and closes", async () => {
    const api = routes();
    const close = vi.fn();
    render(<SwitcherPanel bot={B} current={10} close={close} />);
    await screen.findByText("Recipes");
    fireEvent.click(
      screen.getByRole("button", { name: new RegExp(t("threads.panel.new")) }),
    );
    await waitFor(() => expect(close).toHaveBeenCalled());
    expect(api.called("POST /bots/:id/threads")).toHaveLength(1);
    expect(window.location.hash).toBe("#/chat/1/50");
  });

  it("the archived view lists archived threads, restores one, and goes back", async () => {
    const api = routes();
    render(<SwitcherPanel bot={B} current={10} close={() => {}} />);
    await screen.findByText("Recipes");
    fireEvent.click(await screen.findByRole("button", { name: /已封存（1）/ }));
    await screen.findByText("Old one");
    expect(screen.queryByText("Recipes")).toBeNull();
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.item.restore") }),
    );
    await waitFor(() => expect(api.called("PUT /threads/:id")).toHaveLength(1));
    expect(api.called("PUT /threads/:id")[0].body).toEqual({ archived: false });
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.panel.back") }),
    );
    await screen.findByText("Recipes");
  });

  it("an empty archive says so", async () => {
    routes(undefined, []);
    render(<SwitcherPanel bot={B} close={() => {}} />);
    await screen.findByText("Recipes");
    fireEvent.click(screen.getByRole("button", { name: /已封存/ }));
    expect(await screen.findByText(t("threads.panel.noArchived"))).toBeTruthy();
  });

  it("deleting goes through a confirm dialog", async () => {
    const api = routes();
    render(<SwitcherPanel bot={B} current={10} close={() => {}} />);
    await screen.findByText("Recipes");
    const row = screen.getByText("Recipes").closest("li") as HTMLElement;
    fireEvent.click(row.querySelector("button.thread-more") as HTMLElement);
    fireEvent.click(
      screen.getByRole("menuitem", { name: t("threads.deleteBtn") }),
    );
    const dlg = screen.getByRole("dialog", { name: t("threads.delete.label") });
    expect(dlg.textContent).toContain("Recipes");
    fireEvent.click(
      Array.from(dlg.querySelectorAll("button")).find(
        (b) => b.textContent === t("threads.deleteBtn"),
      ) as HTMLElement,
    );
    await waitFor(() =>
      expect(api.called("DELETE /threads/:id")[0]?.path).toBe("/threads/11"),
    );
    await act(async () => {});
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  // FR-thr-7
  it("scrolling near the bottom asks for the next page", async () => {
    const api = fakeApi({
      "GET /bots/:id/threads": (_b: unknown, _p: unknown, url: URL) =>
        url.searchParams.get("before")
          ? { threads: [thread(30, 1, { title: "Page2" })], next_before: null }
          : {
              threads: [thread(10, 1)],
              next_before:
                url.searchParams.get("archived") === "true" ? null : "c",
            },
    });
    render(<SwitcherPanel bot={B} close={() => {}} />);
    await screen.findByText("Thread10");
    fireEvent.scroll(document.querySelector("ul.ts-list") as HTMLElement);
    await screen.findByText("Page2");
    expect(
      api
        .called("GET /bots/:id/threads")
        .some((c) => c.url.searchParams.get("before") === "c"),
    ).toBe(true);
  });
});

describe("SwitcherPanel and scheduled conversations", () => {
  // FR-sch-5
  it("keeps a schedule's conversations apart, one row away", async () => {
    const api = fakeApi({
      "GET /bots/:id/threads": (_b: unknown, _p: unknown, url: URL) => {
        const p = url.searchParams;
        const timed = [thread(20, 1, { title: "〔排程〕晨報 12/15" })];
        const rest = [thread(10, 1, { title: "Plan" })];
        if (p.get("archived") === "true")
          return { threads: [], next_before: null };
        return {
          threads: p.get("scheduled") === "true" ? timed : rest,
          next_before: null,
        };
      },
    });
    render(<SwitcherPanel bot={B} close={() => {}} />);
    expect(await screen.findByText("Plan")).toBeTruthy();
    expect(screen.queryByText("〔排程〕晨報 12/15")).toBeNull();
    fireEvent.click(
      await screen.findByRole("button", { name: /排程的對話（1）/ }),
    );
    expect(await screen.findByText("〔排程〕晨報 12/15")).toBeTruthy();
    expect(screen.queryByText("Plan")).toBeNull();
    const urls = api
      .called("GET /bots/:id/threads")
      .map((c) => c.url.searchParams.get("scheduled"));
    expect(urls).toContain("false");
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.panel.back") }),
    );
    expect(await screen.findByText("Plan")).toBeTruthy();
  });
});
