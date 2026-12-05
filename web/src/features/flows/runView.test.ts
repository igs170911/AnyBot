import { describe, expect, it } from "vitest";
import type { FlowRun } from "../../lib/api/flowRuns";
import type { Graph } from "../../lib/api/flows";
import { byText, runView, tookText } from "./runView";

const g: Graph = {
  nodes: [
    { id: 1, x: 0, y: 0, type: "trigger", on: "manual" },
    { id: 2, x: 0, y: 0, type: "bot", bot: 4, task: "找新聞", files: false },
    { id: 3, x: 0, y: 0, type: "approve", prompt: "要寄出嗎？" },
  ],
  edges: [],
  notes: [],
};
const step = (node: number, state: string) => ({
  node,
  state,
  output: "",
  files: [],
  thread_id: null,
  port: null,
  why: null,
  started_ms: null,
  ended_ms: null,
  ms: null,
});
const run = (state: string, steps: object[]) =>
  ({
    id: 9,
    flow_id: 1,
    by: "manual",
    state,
    why: null,
    input: "",
    created_ms: 0,
    started_ms: 0,
    ended_ms: null,
    steps,
  }) as FlowRun;
const bots = [{ id: 4, name: "研究助理" }];

describe("the run on the canvas", () => {
  // FR-wf-8, FR-wf-16
  it("marks each card and asks 等你確認 with the card's question", () => {
    const v = runView(
      run("waiting", [step(1, "done"), step(2, "done"), step(3, "waiting")]),
      g,
      bots,
    );
    expect(v.states.get(2)).toBe("done");
    expect(v.states.get(3)).toBe("waiting");
    expect(v.waiting).toBe("要寄出嗎？");
    expect(v.going).toBe(true);
    expect(v.stoppedAt).toBeNull();
  });

  // FR-wf-17
  it("an interrupted run says where it stopped; a finished one is not going", () => {
    const v = runView(
      run("interrupted", [step(1, "done"), step(2, "interrupted")]),
      g,
      bots,
    );
    expect(v.stoppedAt).toBe("找新聞");
    expect(v.going).toBe(false);
    expect(runView(run("done", []), g, bots).going).toBe(false);
    expect(runView(null, g, bots).states.size).toBe(0);
  });

  // FR-wf-19
  it("says who started a run and how long a step took", () => {
    expect(byText("manual", bots)).toBe("你按的");
    expect(byText("bot:4", bots)).toBe("研究助理");
    expect(byText("bot:8", bots)).toBe("Bot 叫的");
    expect(byText("schedule", bots)).toBe("定時");
    expect(byText("x", bots)).toBe("x");
    expect(tookText(1234)).toBe("1.2 秒");
    expect(tookText(65000)).toBe("65 秒");
    expect(tookText(null)).toBe("");
  });
});
