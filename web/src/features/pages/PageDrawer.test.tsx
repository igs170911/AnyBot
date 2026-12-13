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
import type { ServerEvent } from "../../lib/api";
import { pagesApi } from "../../lib/api/pages";
import * as eventStream from "../../lib/eventStream";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { closePageDrawer, openPageDrawer } from "../../lib/pageDrawerStore";
import * as router from "../../lib/router";
import { PageDrawer } from "./PageDrawer";

const PAGE_1 = {
  id: "p_1",
  title: "First Page",
  summary: "one",
  bot_id: 1,
  thread_id: 7,
  version: 2,
  pinned: false,
  created_ms: 1700000000000,
  updated_ms: 1700000100000,
  code: "<p>Page 1</p>",
  versions: [
    { version: 2, title: "First Page", created_ms: 1700000100000 },
    { version: 1, title: "First Page", created_ms: 1700000000000 },
  ],
};

const PAGE_2 = {
  ...PAGE_1,
  id: "p_2",
  title: "Second Page",
  version: 1,
  pinned: true,
  code: "<p>Page 2</p>",
  versions: [{ version: 1, title: "Second Page", created_ms: 1700000000000 }],
};

beforeEach(() => {
  closePageDrawer();
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
});

afterEach(() => {
  cleanup();
  closePageDrawer();
  vi.restoreAllMocks();
});

describe("PageDrawer", () => {
  it("stays hidden when closed, opens on page.changed, switches pages, pins, restores, and opens full view", async () => {
    let emit: ((e: ServerEvent) => void) | undefined;
    vi.spyOn(eventStream, "onServerEvent").mockImplementation((fn) => {
      emit = fn;
      return () => {
        emit = undefined;
      };
    });
    const goSpy = vi.spyOn(router, "go").mockImplementation(() => undefined);

    const ev = (
      seq: number,
      kind: string,
      body: unknown,
      thread_id: number | null = 7,
    ): ServerEvent => ({
      seq,
      at_ms: seq,
      kind,
      actor: "bot",
      client_id: null,
      thread_id,
      turn_id: null,
      bot_id: 1,
      body,
    });

    const net = fakeApi({
      "GET /pages": { pages: [PAGE_1, PAGE_2] },
      "GET /pages/:id": (_b: unknown, p: Record<string, string>) =>
        p.id === "p_2" ? PAGE_2 : PAGE_1,
      "PUT /pages/:id": (b: unknown, p: Record<string, string>) => ({
        ...(p.id === "p_2" ? PAGE_2 : PAGE_1),
        pinned: Boolean((b as { pinned?: boolean }).pinned),
      }),
      "POST /pages/:id/versions/:v/restore": () => ({ ...PAGE_1, version: 3 }),
      "POST /pages": PAGE_1,
    });

    const { container } = render(<PageDrawer threadId={7} botId={1} />);
    expect(container.firstChild).toBeNull();

    // Non-page event is ignored
    act(() => {
      emit?.(ev(1, "chat.user", {}));
    });
    expect(container.firstChild).toBeNull();

    // Bot saves a page in this thread -> auto-opens drawer
    act(() => {
      emit?.(ev(2, "page.changed", { page_id: "p_1" }));
    });

    await waitFor(() => {
      expect(screen.getByTitle("First Page")).toBeTruthy();
    });

    // Pin the page
    fireEvent.click(screen.getByLabelText(t("pages.pin")));
    await waitFor(() => {
      expect(screen.getByLabelText(t("pages.unpin"))).toBeTruthy();
    });
    expect(net.called("PUT /pages/:id")).toHaveLength(1);

    // Restore older version
    fireEvent.click(screen.getByLabelText(t("pages.versionsLabel")));
    fireEvent.click(
      screen.getByRole("option", { name: t("pages.version", { v: 1 }) }),
    );
    fireEvent.click(screen.getByRole("button", { name: t("pages.restore") }));
    await waitFor(() => {
      expect(net.called("POST /pages/:id/versions/:v/restore")).toHaveLength(1);
    });

    // Switch to second page via drawer selector
    fireEvent.click(screen.getByLabelText(t("pages.pickPage")));
    fireEvent.click(
      screen.getByRole("option", {
        name: `Second Page (${t("pages.version", { v: 1 })})`,
      }),
    );
    await waitFor(() => {
      expect(screen.getByTitle("Second Page")).toBeTruthy();
    });

    // Deleted event for active page clears detail to empty state
    act(() => {
      emit?.(ev(3, "page.changed", { page_id: "p_2", deleted: true }));
    });
    await waitFor(() => {
      expect(screen.getByText(t("pages.drawerEmpty"))).toBeTruthy();
    });

    // Open page again and jump to full page view
    act(() => openPageDrawer(1, "p_1"));
    await waitFor(() => {
      expect(screen.getByTitle("First Page")).toBeTruthy();
    });
    fireEvent.click(screen.getByLabelText(t("pages.openFull")));
    expect(goSpy).toHaveBeenCalledWith("#/pages/p_1/chat/1/7");

    // Also exercise pagesApi.list(bot) and pagesApi.create
    await pagesApi.list({ bot: 1, q: "KPI", limit: 10 });
    await pagesApi.create({ title: "New", code: "<p>hi</p>" });
    expect(net.called("POST /pages")).toHaveLength(1);
  });

  it("lists the pages of its Bot, not only of this conversation", async () => {
    fakeApi({ "GET /pages": { pages: [PAGE_1] } });
    const list = vi.spyOn(pagesApi, "list");
    openPageDrawer(1);
    render(<PageDrawer threadId={7} botId={1} />);
    await waitFor(() =>
      expect(list).toHaveBeenCalledWith({ bot: 1, limit: 30 }),
    );
    expect(list).not.toHaveBeenCalledWith(
      expect.objectContaining({ thread: 7 }),
    );
  });
});

it("never shows the previous Bot's page when switching conversations", async () => {
  const second = { ...PAGE_2, bot_id: 2, thread_id: 8 };
  fakeApi({
    "GET /pages": { pages: [second] },
    "GET /pages/:id": (_b: unknown, p: Record<string, string>) =>
      p.id === "p_1" ? PAGE_1 : second,
  });
  openPageDrawer(1, "p_1");
  const { rerender } = render(<PageDrawer threadId={7} botId={1} />);
  await screen.findByTitle("First Page");
  rerender(<PageDrawer threadId={8} botId={2} />);
  expect(screen.queryByTitle("First Page")).toBeNull();
  act(() => openPageDrawer(2));
  await screen.findByTitle("Second Page");
});
