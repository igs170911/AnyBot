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
import type { Bot, ServerEvent } from "../../lib/api";
import * as eventStream from "../../lib/eventStream";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import * as router from "../../lib/router";
import { PagesPage } from "./PagesPage";

const SAMPLE_LIST = {
  pages: [
    {
      id: "p_abc123",
      title: "Q4 KPI Dashboard",
      summary: "Monthly metrics",
      bot_id: 1,
      thread_id: 10,
      version: 2,
      pinned: true,
      created_ms: 1700000000000,
      updated_ms: 1700000100000,
    },
  ],
};

const SAMPLE_DETAIL = {
  ...SAMPLE_LIST.pages[0],
  code: '<ab-card title="KPI">42</ab-card>',
  versions: [
    { version: 2, title: "Q4 KPI Dashboard", created_ms: 1700000100000 },
    { version: 1, title: "Q4 KPI Dashboard", created_ms: 1700000000000 },
  ],
};

const BOTS: Bot[] = [
  {
    id: 1,
    name: "Analyst",
    description: "",
    instructions: "",
    face: { shape: "squircle", accessory: null, color: "#888888" },
    pinned: false,
    sort: 1,
    group_id: null,
    deleted: false,
    kind: "bot",
    members: [],
  },
];

beforeEach(() => {
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("PagesPage", () => {
  it("lists pages, handles search/delete/events, and opens detail view with pin/restore/delete", async () => {
    let emit: ((e: ServerEvent) => void) | undefined;
    vi.spyOn(eventStream, "onServerEvent").mockImplementation((fn) => {
      emit = fn;
      return () => {
        emit = undefined;
      };
    });
    const goSpy = vi.spyOn(router, "go").mockImplementation(() => undefined);

    const net = fakeApi({
      "GET /pages": SAMPLE_LIST,
      "GET /pages/:id": SAMPLE_DETAIL,
      "PUT /pages/:id": (b: unknown) => ({
        ...SAMPLE_DETAIL,
        pinned: Boolean((b as { pinned?: boolean }).pinned),
      }),
      "POST /pages/:id/versions/:v/restore": () => ({
        ...SAMPLE_DETAIL,
        version: 3,
      }),
      "DELETE /pages/:id": { ok: true },
    });

    const { rerender } = render(<PagesPage bots={BOTS} />);
    expect(await screen.findByText("Q4 KPI Dashboard")).toBeTruthy();

    // Server event refreshes the list
    act(() => {
      emit?.({
        seq: 1,
        at_ms: 1,
        kind: "page.changed",
        actor: "bot",
        client_id: null,
        thread_id: 10,
        turn_id: null,
        bot_id: 1,
        body: { page_id: "p_abc123" },
      });
    });

    // Delete from list row
    fireEvent.click(screen.getByLabelText(t("pages.delete")));
    await waitFor(() => {
      expect(net.called("DELETE /pages/:id")).toHaveLength(1);
    });

    // Open detail view
    rerender(<PagesPage pageId="p_abc123" bots={BOTS} />);
    await waitFor(() => {
      expect(screen.getByTitle("Q4 KPI Dashboard")).toBeTruthy();
    });

    // Toggle source
    fireEvent.click(screen.getByLabelText(t("pages.viewSource")));
    expect(
      await screen.findByText('<ab-card title="KPI">42</ab-card>'),
    ).toBeTruthy();

    expect(
      screen
        .getByRole("link", { name: t("pages.backToList") })
        .getAttribute("href"),
    ).toBe("#/pages");
    expect(screen.queryByText(t("pages.backToChat"))).toBeNull();
    rerender(
      <PagesPage pageId="p_abc123" bots={BOTS} returnChat="#/chat/1/7" />,
    );
    expect(
      screen
        .getByRole("link", { name: t("pages.backToChat") })
        .getAttribute("href"),
    ).toBe("#/chat/1/7");
    expect(screen.queryByText(t("pages.backToList"))).toBeNull();

    // Toggle pin
    fireEvent.click(screen.getByLabelText(t("pages.unpin")));
    await waitFor(() => {
      expect(net.called("PUT /pages/:id")).toHaveLength(1);
    });

    // Restore older version
    fireEvent.click(screen.getByLabelText(t("pages.versionsLabel")));
    fireEvent.click(
      screen.getByRole("option", { name: t("pages.version", { v: 1 }) }),
    );
    fireEvent.click(screen.getByRole("button", { name: t("pages.restore") }));
    await waitFor(() => {
      expect(net.called("POST /pages/:id/versions/:v/restore")).toHaveLength(1);
    });

    // Delete returns to the same conversation
    fireEvent.click(screen.getByLabelText(t("pages.delete")));
    await waitFor(() => {
      expect(goSpy).toHaveBeenCalledWith("#/chat/1/7");
    });
  });

  it("shows empty state for empty library and not-found state for missing page", async () => {
    fakeApi({
      "GET /pages": { pages: [] },
      "GET /pages/:id": () => reply(404, { error: "not found" }),
    });

    const { rerender } = render(<PagesPage bots={[]} />);
    expect(await screen.findByText(t("pages.empty"))).toBeTruthy();

    rerender(<PagesPage pageId="p_missing" bots={[]} />);
    expect(await screen.findByText(t("pages.notFound"))).toBeTruthy();
  });
});
