import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { ScheduleSteps } from "./ScheduleStep";

afterEach(() => {
  cleanup();
  window.location.hash = "";
});

const flow = {
  id: 3,
  name: "晨報",
  graph: {
    nodes: [
      {
        id: 1,
        x: 0,
        y: 0,
        type: "trigger",
        on: "schedule",
        rule: { freq: "days", every: 1, time: "08:00" },
      },
      { id: 2, x: 320, y: 0, type: "bot", bot: 2, task: "整理新聞" },
    ],
    edges: [{ from: 1, to: 2 }],
    notes: [],
  },
  created_ms: 1,
  updated_ms: 1,
  schedule: { next_ms: null, paused: false },
};

const steps = [
  {
    id: "c1",
    name: "workflow",
    state: "done",
    detail: { kind: "flow", flow_id: 3, scheduled: true },
  },
] as never;

describe("ScheduleStep", () => {
  // FR-sch-19: a schedule made in the chat shows as a card with 改 and 刪除
  it("shows the schedule, 改 opens the canvas beside this chat, 刪除 asks first", async () => {
    window.location.hash = "#/chat/2/9";
    const api = fakeApi({
      "GET /flows/:id": flow,
      "DELETE /flows/:id": () => reply(204, null),
    });
    render(<ScheduleSteps steps={steps} threadId={9} />);
    await waitFor(() => expect(screen.getByText("晨報")).toBeTruthy());
    expect(screen.getByText(/每天/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "改" }));
    expect(window.location.hash).toBe("#/automation/3/chat/2/9");
    fireEvent.click(screen.getByRole("button", { name: "刪除" }));
    expect(screen.getByText("刪除「晨報」？")).toBeTruthy();
    const [, confirm] = screen.getAllByRole("button", { name: "刪除" });
    fireEvent.click(confirm);
    await waitFor(() =>
      expect(api.called("DELETE /flows/:id")).toHaveLength(1),
    );
  });

  it("says when the schedule is gone and shows nothing for other workflow calls", async () => {
    fakeApi({
      "GET /flows/:id": () =>
        reply(404, { error: "x", code: "flow_not_found" }),
    });
    const other = [
      {
        id: "c2",
        name: "workflow",
        state: "done",
        detail: { kind: "flow", flow_id: 4, scheduled: false },
      },
    ] as never;
    const { container } = render(<ScheduleSteps steps={other} threadId={9} />);
    expect(container.textContent).toBe("");
    render(<ScheduleSteps steps={steps} threadId={9} />);
    await waitFor(() =>
      expect(screen.getByText("這個排程已經刪掉了")).toBeTruthy(),
    );
  });
});
