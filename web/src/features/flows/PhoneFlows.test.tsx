import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import type { Flow } from "../../lib/api/flows";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { PhoneFlows, stepsInOrder } from "./PhoneFlows";

afterEach(cleanup);

const bots = [{ id: 4, name: "研究助理", kind: "bot" }] as never;

const flow = (id: number, name: string, on: string): Flow =>
  ({
    id,
    name,
    created_ms: 0,
    updated_ms: 0,
    graph: {
      nodes: [
        {
          id: 1,
          x: 0,
          y: 0,
          type: "trigger",
          on,
          ...(on === "schedule"
            ? { rule: { freq: "days", every: 1, time: "09:00" } }
            : {}),
        },
        { id: 3, x: 0, y: 0, type: "approve", prompt: "要寄出嗎？" },
        {
          id: 2,
          x: 0,
          y: 0,
          type: "bot",
          bot: 4,
          task: "找新聞",
          files: false,
        },
        { id: 9, x: 0, y: 0, type: "prompt", text: "沒接上" },
      ],
      edges: [
        { from: 1, to: 2 },
        { from: 2, to: 3 },
      ],
      notes: [],
    },
  }) as Flow;

const run = (state: string, steps: { node: number; state: string }[]) => ({
  runs: [
    {
      id: 50,
      flow_id: 1,
      by: "schedule",
      state,
      why: null,
      input: "",
      created_ms: 0,
      started_ms: 0,
      ended_ms: null,
      steps: steps.map((s) => ({
        ...s,
        output: "",
        files: [],
        thread_id: null,
        port: null,
        why: null,
        started_ms: 0,
        ended_ms: null,
        ms: null,
      })),
    },
  ],
});

describe("workflows on a phone", () => {
  it("lists the linked cards from the trigger on", () => {
    expect(
      stepsInOrder(flow(1, "晨報", "manual").graph).map((n) => n.id),
    ).toEqual([2, 3]);
  });

  // FR-wf-20
  it("shows trigger, next time and each step's state, and goes on from the phone", async () => {
    const api = fakeApi({
      "GET /flows/:id/runs": (_b: unknown, p: Record<string, string>) =>
        p.id === "1"
          ? run("waiting", [
              { node: 1, state: "done" },
              { node: 2, state: "done" },
              { node: 3, state: "waiting" },
            ])
          : { runs: [] },
      "POST /schedule/next": { next_ms: Date.now() + 3_600_000 },
      "POST /flow-runs/:run/continue": { ok: true },
      "POST /flows/:id/run": { run_id: 51 },
    });
    render(
      <PhoneFlows
        flows={[flow(1, "晨報", "schedule"), flow(2, "收單", "webhook")]}
        bots={bots}
      />,
    );
    await screen.findByText(/^定時 · 下次 /);
    expect(screen.getByText("Webhook")).toBeTruthy();
    await screen.findByText("等你確認：要寄出嗎？");
    expect(screen.getAllByText("第 1 步")).toHaveLength(2);
    expect(screen.getAllByText("找新聞")).toHaveLength(2);
    fireEvent.click(screen.getByRole("button", { name: "繼續" }));
    await waitFor(() =>
      expect(api.called("POST /flow-runs/:run/continue")).toHaveLength(1),
    );
    const cards = document.querySelectorAll("section");
    fireEvent.click(
      within(cards[1] as HTMLElement).getByRole("button", { name: "執行" }),
    );
    await waitFor(() =>
      expect(api.called("POST /flows/:id/run")[0].path).toContain("/flows/2/"),
    );
  });

  it("paginates when there are more than 10 workflows on a phone", async () => {
    fakeApi({
      "GET /flows/:id/runs": { runs: [] },
    });
    const many = [...Array(12).keys()].map((i) =>
      flow(i + 1, `工作流 ${i + 1}`, "manual"),
    );
    render(<PhoneFlows flows={many} bots={bots} />);
    expect(screen.getByText("第 1 / 2 頁・共 12 個")).toBeTruthy();
    expect(screen.getByText("工作流 1")).toBeTruthy();
    expect(screen.queryByText("工作流 11")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "下一頁" }));
    expect(await screen.findByText("工作流 11")).toBeTruthy();
    expect(screen.getByText("工作流 12")).toBeTruthy();
  });
});
