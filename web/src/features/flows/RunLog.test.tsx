import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { FlowRun, FlowStep } from "../../lib/api/flowRuns";
import type { Graph } from "../../lib/api/flows";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { RunLog, stepHref } from "./RunLog";

beforeEach(() => {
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

const graph: Graph = {
  nodes: [
    { id: 1, x: 0, y: 0, type: "trigger", on: "manual" },
    { id: 2, x: 0, y: 0, type: "bot", bot: 4, task: "寫", files: false },
    {
      id: 3,
      x: 0,
      y: 0,
      type: "check",
      condition: "好",
      judge: { by: "bot", bot: 5 },
    },
    { id: 4, x: 0, y: 0, type: "approve", prompt: "?" },
  ],
  edges: [],
  notes: [],
};

const step = (node: number, over: Partial<FlowStep> = {}): FlowStep => ({
  node,
  state: "done",
  output: "",
  files: [],
  thread_id: null,
  port: null,
  why: null,
  started_ms: 1,
  ended_ms: 2,
  ms: null,
  ...over,
});

const run = (id: number, over: Partial<FlowRun> = {}): FlowRun => ({
  id,
  flow_id: 1,
  by: "manual",
  state: "done",
  why: null,
  input: "",
  created_ms: 1,
  started_ms: 1,
  ended_ms: 2,
  steps: [],
  ...over,
});

describe("stepHref", () => {
  it("links, beside the canvas, a conversation of a Bot card or a Bot-judged check, and nothing else", () => {
    expect(stepHref(step(2, { thread_id: 8 }), graph, 7)).toBe(
      "#/automation/7/chat/4/8",
    );
    expect(stepHref(step(3, { thread_id: 8 }), graph, 7)).toBe(
      "#/automation/7/chat/5/8",
    );
    expect(stepHref(step(4, { thread_id: 8 }), graph, 7)).toBeNull();
    expect(stepHref(step(2), graph, 7)).toBeNull();
    expect(stepHref(step(99, { thread_id: 8 }), graph, 7)).toBeNull();
  });
});

describe("RunLog", () => {
  // FR-wf-19
  it("says when nothing ran yet", async () => {
    fakeApi({ "GET /flows/:id/runs": { runs: [] } });
    render(<RunLog flowId={1} graph={graph} bots={[]} close={vi.fn()} />);
    expect(await screen.findByText("還沒有執行過")).toBeTruthy();
  });

  it("lists runs with their steps, a refused reason, and loads the next page", async () => {
    const first = Array.from({ length: 20 }, (_, i) =>
      run(100 - i, {
        steps:
          i === 0
            ? [
                step(2, { thread_id: 8, output: "\n第一行\n第二行", ms: 1500 }),
                step(4, { state: "failed", why: null }),
                step(77),
              ]
            : [],
        state: i === 0 ? "failed" : "done",
        why: i === 0 ? "出錯了" : null,
      }),
    );
    const api = fakeApi({
      "GET /flows/:id/runs": (_b: unknown, _p: unknown, url: URL) =>
        url.searchParams.get("before") ? { runs: [run(7)] } : { runs: first },
    });
    render(
      <RunLog
        flowId={1}
        graph={graph}
        bots={[bot(4, { name: "寫作夥伴" })]}
        close={vi.fn()}
      />,
    );
    expect(await screen.findByText("第一行")).toBeTruthy();
    expect(screen.getByText("出錯了")).toBeTruthy();
    expect(screen.getByText("#77")).toBeTruthy();
    expect(
      screen.getByRole("link", { name: "打開對話" }).getAttribute("href"),
    ).toBe("#/automation/1/chat/4/8");
    fireEvent.click(screen.getByRole("button", { name: "更多" }));
    await vi.waitFor(() =>
      expect(api.called("GET /flows/:id/runs")).toHaveLength(2),
    );
    await vi.waitFor(() =>
      expect(screen.queryByRole("button", { name: "更多" })).toBeNull(),
    );
  });
});
