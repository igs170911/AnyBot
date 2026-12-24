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
import type { Task } from "../../lib/activityApi";
import { emit } from "../../lib/events.testutil";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { pickOption, stubBrowser } from "../../ui/browser.testutil";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

import { TaskList } from "./TaskList";
import { TasksPage } from "./TasksPage";

const BOTS = [bot(1, { name: "Alpha" }), bot(2, { name: "Beta" })];

function task(id: number, over: Partial<Task> = {}): Task {
  return {
    id,
    bot_id: 1,
    thread_id: 10 + id,
    text: `do thing ${id}`,
    started_ms: Date.now() - 60_000,
    last_ms: Date.now() - 30_000,
    ended_ms: Date.now() - 30_000,
    status: "done",
    stuck: false,
    steps: 2,
    reads: 3,
    writes: 0,
    runs: 1,
    sends: 0,
    failed: 0,
    input: 1500,
    output: 500,
    cost: 0.0123,
    model: "m",
    ...over,
  };
}

let intersect: (() => void) | null = null;
beforeEach(() => {
  stubBrowser();
  window.location.hash = "#/activity";
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      cb: (e: { isIntersecting: boolean }[]) => void;
      constructor(cb: (e: { isIntersecting: boolean }[]) => void) {
        this.cb = cb;
        intersect = () => cb([{ isIntersecting: true }]);
      }
      observe() {}
      disconnect() {}
    },
  );
});
afterEach(() => {
  cleanup();
  intersect = null;
  vi.unstubAllGlobals();
});

describe("TaskList", () => {
  it("lists tasks with Bot, text, counts, status and when", async () => {
    fakeApi({
      "GET /tasks": {
        tasks: [
          task(1),
          task(2, {
            bot_id: 2,
            status: "running",
            stuck: true,
            reads: 0,
            runs: 0,
          }),
        ],
        next: null,
      },
    });
    render(<TaskList bots={BOTS} />);
    expect(await screen.findByText("do thing 1")).toBeTruthy();
    expect(screen.getAllByText("Beta").length).toBeGreaterThan(0);
    expect(
      screen.getAllByText(t("tasks.status.running")).length,
    ).toBeGreaterThan(0);
    expect(screen.getByText(t("tasks.stuck"))).toBeTruthy();
    expect(screen.getAllByTitle(t("tasks.did.read"))).toHaveLength(1);
  });

  it("shows the empty text, and a different one when filtered", async () => {
    let any: unknown[] = [];
    const api = fakeApi({
      "GET /tasks": (_b: unknown, _p: unknown, url: URL) => ({
        tasks: url.searchParams.get("status") === "failed" ? [] : any,
        next: null,
      }),
    });
    const { unmount } = render(<TaskList bots={BOTS} />);
    expect(await screen.findByText(t("tasks.empty"))).toBeTruthy();
    // nothing was asked yet: nothing to narrow down
    expect(screen.queryByLabelText(t("tasks.filter.search"))).toBeNull();
    unmount();
    any = [task(1)];
    render(<TaskList bots={BOTS} />);
    await screen.findByText("do thing 1");
    pickOption(t("tasks.filter.status"), t("tasks.status.failed"));
    expect(await screen.findByText(t("tasks.emptyFiltered"))).toBeTruthy();
    const last = api.called("GET /tasks").at(-1);
    expect(last?.url.searchParams.get("status")).toBe("failed");
  });

  it("filters by Bot and search words go to the server", async () => {
    const api = fakeApi({ "GET /tasks": { tasks: [task(1)], next: null } });
    render(<TaskList bots={BOTS} />);
    await screen.findByText("do thing 1");
    pickOption(t("tasks.filter.bot"), "Beta");
    fireEvent.change(screen.getByLabelText(t("tasks.filter.search")), {
      target: { value: "zebra" },
    });
    pickOption(t("tasks.filter.date"), t("tasks.filter.week"));
    await waitFor(() => {
      const u = api.called("GET /tasks").at(-1)?.url;
      expect(u?.searchParams.get("bot")).toBe("2");
      expect(u?.searchParams.get("q")).toBe("zebra");
      expect(u?.searchParams.get("from")).not.toBeNull();
    });
    const link = screen
      .getByLabelText(t("tasks.filter.export"))
      .getAttribute("href");
    expect(link).toContain("/api/tasks/export?");
    expect(link).toContain("bot=2");
  });

  // FR-act-11
  it("scrolling to the end loads the next page with its cursor", async () => {
    const api = fakeApi({
      "GET /tasks": (_b: unknown, _p: unknown, url: URL) =>
        url.searchParams.get("after")
          ? { tasks: [task(2)], next: null }
          : { tasks: [task(1)], next: "cur" },
    });
    render(<TaskList bots={BOTS} />);
    await screen.findByText("do thing 1");
    await waitFor(() => expect(intersect).not.toBeNull());
    act(() => intersect?.());
    await screen.findByText("do thing 2");
    expect(api.called("GET /tasks").at(-1)?.url.searchParams.get("after")).toBe(
      "cur",
    );
  });

  it("a failed load offers a retry that asks again", async () => {
    let fail = true;
    fakeApi({
      "GET /tasks": () =>
        fail ? reply(500, { error: "x" }) : { tasks: [task(1)], next: null },
    });
    render(<TaskList bots={BOTS} />);
    expect(
      await screen.findByText(new RegExp(t("tasks.loadFailed"))),
    ).toBeTruthy();
    fail = false;
    fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));
    expect(await screen.findByText("do thing 1")).toBeTruthy();
  });

  // FR-act-19
  it("a task event reloads the list after a moment", async () => {
    let n = 1;
    const api = fakeApi({
      "GET /tasks": () => ({
        tasks: Array.from({ length: n }, (_, i) => task(i + 1)),
        next: null,
      }),
    });
    render(<TaskList bots={BOTS} />);
    await screen.findByText("do thing 1");
    n = 2;
    // the reload waits a moment; fake time steps past it instead of sleeping
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      act(() => emit("unrelated"));
      act(() => emit("turn.ended"));
      expect(api.called("GET /tasks")).toHaveLength(1);
      await act(() => vi.advanceTimersByTimeAsync(1000));
    } finally {
      vi.useRealTimers();
    }
    await screen.findByText("do thing 2");
    expect(api.called("GET /tasks")).toHaveLength(2);
  });

  // FR-act-13
  it("a row opens to show what the task did, and can open the chat at that task", async () => {
    const api = fakeApi({
      "GET /tasks": { tasks: [task(5, { failed: 1, cost: null })], next: null },
      "GET /tasks/:id": {
        task: task(5),
        steps: [
          {
            seq: 1,
            name: "read_file",
            kind: "read",
            target: "/a.txt",
            outcome: "ok",
            duration_ms: 5,
          },
          {
            seq: 2,
            name: "bash",
            kind: "run",
            target: "ls",
            outcome: "failed",
            duration_ms: 5,
          },
          {
            seq: 3,
            name: "send",
            kind: "send",
            target: "",
            outcome: "denied",
            duration_ms: null,
          },
        ],
        truncated: false,
      },
    });
    render(<TaskList bots={BOTS} />);
    fireEvent.click(await screen.findByRole("button", { name: /do thing 5/ }));
    expect(await screen.findByText("/a.txt")).toBeTruthy();
    expect(api.called("GET /tasks/:id")[0].path).toBe("/tasks/5");
    expect(screen.getByText("ls")).toBeTruthy();
    expect(screen.getByText(t("tasks.outcome.denied"))).toBeTruthy();
    expect(screen.getByText(t("tasks.did.failed", { n: 1 }))).toBeTruthy();
    expect(screen.getByText(t("tasks.noPrice"))).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: new RegExp(t("tasks.openChat")) }),
    );
    expect(window.location.hash).toBe("#/chat/1/15/5");
    fireEvent.click(screen.getByRole("button", { name: /do thing 5/ }));
    expect(screen.queryByText("/a.txt")).toBeNull();
  });

  it("a task that did nothing says so; a failing detail shows the error", async () => {
    fakeApi({
      "GET /tasks": { tasks: [task(1, { steps: 0 }), task(2)], next: null },
      "GET /tasks/:id": (_b: unknown, p: Record<string, string>) =>
        p.id === "1"
          ? { task: task(1), steps: [], truncated: false }
          : reply(500, { error: "boom" }),
    });
    render(<TaskList bots={BOTS} />);
    fireEvent.click(await screen.findByRole("button", { name: /do thing 1/ }));
    expect(await screen.findByText(t("tasks.did.none"))).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /do thing 2/ }));
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(
      screen.getByRole("button", { name: t("common.retry") }),
    ).toBeTruthy();
  });
});

describe("TasksPage", () => {
  it("the tabs switch between 任務 and 用量 through the route", async () => {
    fakeApi({
      "GET /tasks": { tasks: [], next: null },
      "GET /usage": { days: [], tools: [] },
    });
    const view = render(<TasksPage bots={BOTS} tab="tasks" />);
    expect(
      screen.getByRole("heading", { name: t("tasks.title") }),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: t("tasks.tabs.usage") }));
    expect(window.location.hash).toBe("#/usage");
    view.rerender(<TasksPage bots={BOTS} tab="usage" />);
    fireEvent.click(screen.getByRole("radio", { name: t("tasks.tabs.list") }));
    expect(window.location.hash).toBe("#/activity");
  });

  it("the usage tab renders the usage page", async () => {
    fakeApi({ "GET /usage": { days: [], tools: [] } });
    render(<TasksPage bots={BOTS} tab="usage" />);
    expect(await screen.findByText(t("tasks.usage.empty"))).toBeTruthy();
  });
});
