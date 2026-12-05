import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Graph } from "../../lib/api/flows";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { FlowActions } from "./FlowActions";
import { RunBar } from "./RunBar";
import { RunLog, stepHref } from "./RunLog";
import { runView } from "./runView";
import { Versions } from "./Versions";

afterEach(cleanup);

const g: Graph = {
  nodes: [
    { id: 1, x: 0, y: 0, type: "trigger", on: "manual" },
    { id: 2, x: 0, y: 0, type: "bot", bot: 4, task: "找新聞", files: false },
    { id: 3, x: 0, y: 0, type: "approve", prompt: "要寄出嗎？" },
  ],
  edges: [],
  notes: [],
};
const bots = [{ id: 4, name: "研究助理", kind: "bot" }] as never;
const step = (node: number, state: string, extra = {}) => ({
  node,
  state,
  output: "",
  files: [],
  thread_id: null,
  port: null,
  why: null,
  started_ms: 0,
  ended_ms: 1500,
  ms: 1500,
  ...extra,
});
const run = (state: string, steps: object[]) =>
  ({
    id: 9,
    flow_id: 1,
    by: "manual",
    state,
    why: null,
    input: "",
    created_ms: Date.now(),
    started_ms: Date.now(),
    ended_ms: null,
    steps,
  }) as never;

describe("running a workflow", () => {
  // FR-wf-8, FR-wf-17
  it("the strip asks 等你確認 with 繼續／停止, and offers 接著跑 after an interruption", () => {
    const fns = { goOn: vi.fn(), resume: vi.fn(), stop: vi.fn() };
    const { rerender } = render(
      <RunBar
        view={runView(run("waiting", [step(3, "waiting")]), g, bots)}
        {...fns}
      />,
    );
    expect(screen.getByText("等你確認：要寄出嗎？")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "繼續" }));
    expect(fns.goOn).toHaveBeenCalled();
    rerender(
      <RunBar
        view={runView(run("interrupted", [step(2, "interrupted")]), g, bots)}
        {...fns}
      />,
    );
    expect(screen.getByText("中斷了：停在「找新聞」")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "接著跑" }));
    fireEvent.click(screen.getByRole("button", { name: "停止" }));
    expect(fns.resume).toHaveBeenCalled();
    expect(fns.stop).toHaveBeenCalled();
    rerender(<RunBar view={runView(run("done", []), g, bots)} {...fns} />);
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("執行 becomes 停止 while a run is going", () => {
    const fns = { log: vi.fn(), run: vi.fn(), stop: vi.fn(), chat: vi.fn() };
    const { rerender } = render(
      <FlowActions going={false} chatting={false} {...fns} />,
    );
    fireEvent.click(screen.getByRole("button", { name: "執行" }));
    expect(fns.run).toHaveBeenCalled();
    rerender(<FlowActions going chatting {...fns} />);
    fireEvent.click(screen.getByRole("button", { name: "停止" }));
    fireEvent.click(screen.getByRole("button", { name: "執行紀錄" }));
    expect(fns.stop).toHaveBeenCalled();
    expect(fns.log).toHaveBeenCalled();
    // FR-wf-1: 聊天 shows whether the chat is beside the canvas
    const chat = screen.getByRole("button", { name: "聊天" });
    expect(chat.getAttribute("aria-pressed")).toBe("true");
    fireEvent.click(chat);
    expect(fns.chat).toHaveBeenCalled();
  });

  // FR-wf-19
  it("the run log shows when, who, each step's result and time, and links to the conversation", async () => {
    fakeApi({
      "GET /flows/:id/runs": {
        runs: [
          run("done", [
            step(1, "done"),
            step(2, "done", { output: "找到 5 則\n…", thread_id: 12 }),
          ]),
        ],
      },
    });
    render(<RunLog flowId={1} graph={g} bots={bots} close={() => {}} />);
    await waitFor(() => expect(screen.getByText("找到 5 則")).toBeTruthy());
    expect(screen.getByText("你按的")).toBeTruthy();
    expect(screen.getAllByText(/1.5 秒/)).toHaveLength(2);
    expect(
      screen.getByRole("link", { name: "打開對話" }).getAttribute("href"),
    ).toBe("#/automation/1/chat/4/12");
    expect(
      stepHref(step(3, "done", { thread_id: 5 }) as never, g, 1),
    ).toBeNull();
  });

  // FR-wf-24
  it("a version is restored after asking", async () => {
    const api = fakeApi({
      "GET /flows/:id/versions": {
        versions: [{ id: 7, at_ms: Date.now(), name: "晨報", reason: "idle" }],
      },
      "POST /flows/:id/versions/:v/restore": {
        id: 1,
        name: "晨報",
        graph: g,
        created_ms: 0,
        updated_ms: 2,
      },
    });
    const restored = vi.fn();
    const close = vi.fn();
    render(<Versions flowId={1} close={close} restored={restored} />);
    await waitFor(() => expect(screen.getByText(/停手時留的/)).toBeTruthy());
    fireEvent.click(screen.getByText(/停手時留的/));
    fireEvent.click(screen.getByRole("button", { name: "還原" }));
    await waitFor(() => expect(restored).toHaveBeenCalled());
    expect(
      api.called("POST /flows/:id/versions/:v/restore")[0].url.pathname,
    ).toBe("/api/flows/1/versions/7/restore");
    expect(close).toHaveBeenCalled();
  });
});
