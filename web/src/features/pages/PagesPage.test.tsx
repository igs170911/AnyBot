import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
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
    {
      id: "p_def456",
      title: "Weekly Notes",
      summary: "Team summary",
      bot_id: 2,
      thread_id: 11,
      version: 1,
      pinned: false,
      created_ms: 1700000000000,
      updated_ms: 1700000050000,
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
  {
    id: 2,
    name: "Writer",
    description: "",
    instructions: "",
    face: { shape: "circle", accessory: null, color: "#4488aa" },
    pinned: false,
    sort: 2,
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
  it("lists pages, confirms before deleting, filters by bot and pinned, and opens detail view", async () => {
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
    expect(screen.getByText("Weekly Notes")).toBeTruthy();

    // Filter to pinned only
    fireEvent.click(screen.getByLabelText(t("pages.filterScope")));
    fireEvent.click(
      screen.getByRole("option", { name: t("pages.scopePinned") }),
    );
    expect(screen.getByText("Q4 KPI Dashboard")).toBeTruthy();
    expect(screen.queryByText("Weekly Notes")).toBeNull();

    // Filter by bot passes bot query parameter
    fireEvent.click(screen.getByLabelText(t("pages.filterBot")));
    fireEvent.click(screen.getByRole("option", { name: "Analyst" }));
    await waitFor(() => {
      expect(
        net
          .called("GET /pages")
          .some((c) => c.url.searchParams.get("bot") === "1"),
      ).toBe(true);
    });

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

    // Delete from list row opens confirmation dialog; cancel does not delete
    fireEvent.click(screen.getByLabelText(t("common.more")));
    fireEvent.click(screen.getByRole("menuitem", { name: t("pages.delete") }));
    expect(screen.getByRole("dialog")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("common.cancel") }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(net.called("DELETE /pages/:id")).toHaveLength(0);

    // Confirming delete removes the page
    fireEvent.click(screen.getByLabelText(t("common.more")));
    fireEvent.click(screen.getByRole("menuitem", { name: t("pages.delete") }));
    fireEvent.click(
      screen.getByRole("button", { name: t("pages.deleteConfirm") }),
    );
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

    // Delete in detail view also asks for confirmation before navigating back
    fireEvent.click(screen.getByLabelText(t("pages.delete")));
    const dialog = screen.getByRole("dialog");
    fireEvent.click(
      within(dialog).getByRole("button", { name: t("pages.deleteConfirm") }),
    );
    await waitFor(() => {
      expect(goSpy).toHaveBeenCalledWith("#/chat/1/7");
    });
  });

  it("shows empty state, filtered empty state, not-found state, and retryable load errors", async () => {
    let failList = true;
    let failDetail = true;
    fakeApi({
      "GET /pages": () =>
        failList ? reply(500, { error: "boom" }) : { pages: [] },
      "GET /pages/:id": (_body: unknown, p: Record<string, string>) => {
        if (p.id === "p_missing") return reply(404, { error: "not found" });
        return failDetail ? reply(500, { error: "boom" }) : SAMPLE_DETAIL;
      },
    });

    const { rerender } = render(<PagesPage bots={BOTS} />);
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.queryByText(t("pages.empty"))).toBeNull();

    // Retry loads empty library
    failList = false;
    fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
    expect(await screen.findByText(t("pages.empty"))).toBeTruthy();

    // Filtered empty shows filtered empty copy
    fireEvent.click(screen.getByLabelText(t("pages.filterScope")));
    fireEvent.click(
      screen.getByRole("option", { name: t("pages.scopePinned") }),
    );
    expect(await screen.findByText(t("pages.emptyFiltered"))).toBeTruthy();

    // 404 shows not-found
    rerender(<PagesPage pageId="p_missing" bots={[]} />);
    expect(await screen.findByText(t("pages.notFound"))).toBeTruthy();

    // 500 on detail shows retryable ErrorNote instead of not-found
    rerender(<PagesPage pageId="p_abc123" bots={[]} />);
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.queryByText(t("pages.notFound"))).toBeNull();
    failDetail = false;
    fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
    await waitFor(() => {
      expect(screen.getByTitle("Q4 KPI Dashboard")).toBeTruthy();
    });
  });
});
