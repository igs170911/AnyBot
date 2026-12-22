import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import fc from "fast-check";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ServerEvent } from "../../lib/api";
import type { Flow } from "../../lib/api/flows";
import * as eventStream from "../../lib/eventStream";
import { type FakeApi, fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { stubBrowser } from "../../ui/browser.testutil";
import { currentToasts, resetToasts } from "../../ui/toastStore";
import { FlowsPage } from "./FlowsPage";
import { PhoneFlows } from "./PhoneFlows";

const bots = [bot(4, { name: "研究助理" }), bot(5, { name: "寫作夥伴" })];

function flow(id: number, name: string, by: number | null = 4): Flow {
  const card =
    by === null
      ? { id: 2, x: 300, y: 0, type: "prompt", text: "寫摘要" }
      : { id: 2, x: 300, y: 0, type: "bot", bot: by, task: "找新聞" };
  return {
    id,
    name,
    created_ms: 1,
    updated_ms: 1,
    graph: {
      nodes: [{ id: 1, x: 0, y: 0, type: "trigger", on: "manual" }, card],
      edges: [{ from: 1, to: 2 }],
      notes: [],
    },
  } as Flow;
}

let taps: ((e: ServerEvent) => void)[] = [];
const happens = (kind: string, body: object) =>
  act(() => {
    for (const tap of taps) tap({ kind, body } as ServerEvent);
  });

/** A server that keeps one run of flow 3 and changes it as the page asks. */
function server(state: string | null, extra: Record<string, unknown> = {}) {
  const now = { state };
  const to = (next: string) => () => {
    now.state = next;
    return { ok: true };
  };
  const step = { output: "", files: [], thread_id: null, port: null };
  const time = { started_ms: 1, ended_ms: null, ms: null };
  const api = fakeApi({
    "GET /flows": { flows: [flow(3, "晨報")] },
    "GET /flows/:id": flow(3, "晨報"),
    "PUT /flows/:id": (b: unknown) => ({
      ...flow(3, "晨報"),
      updated_ms: 2,
      ...(b as object),
    }),
    "GET /flows/:id/runs": () => ({
      runs: now.state
        ? [
            {
              id: 9,
              flow_id: 3,
              by: "manual",
              state: now.state,
              why: null,
              input: "",
              created_ms: 1,
              ...time,
              steps: [
                { node: 2, state: now.state, why: null, ...step, ...time },
              ],
            },
          ]
        : [],
    }),
    "GET /providers": { providers: [] },
    "POST /flows/:id/run": () => {
      now.state = "running";
      return { run_id: 9 };
    },
    "POST /flow-runs/:run/stop": to("stopped"),
    "POST /flow-runs/:run/resume": to("running"),
    ...extra,
  });
  return { api, now };
}
const paths = (api: FakeApi) =>
  api.calls.filter((c) => c.method !== "GET").map((c) => c.path);
const button = (name: string) => screen.findByRole("button", { name });
const gone = (name: string) =>
  waitFor(() => expect(screen.queryByRole("button", { name })).toBeNull());

beforeEach(() => {
  window.location.hash = "";
  Element.prototype.setPointerCapture = () => {};
  stubBrowser();
  taps = [];
  vi.spyOn(eventStream, "onServerEvent").mockImplementation((fn) => {
    taps.push(fn);
    return () => {
      taps = taps.filter((x) => x !== fn);
    };
  });
});
afterEach(() => {
  cleanup();
  resetToasts();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("running a workflow from its page", () => {
  // FR-wf-15
  it("runs, then stops that run, and 執行 is back", async () => {
    const { api } = server(null);
    render(<FlowsPage bots={bots} flowId={3} />);
    fireEvent.click(await button("執行"));
    fireEvent.click(await button("停止"));
    await button("執行");
    expect(paths(api)).toEqual(["/flows/3/run", "/flow-runs/9/stop"]);
    expect(screen.queryByRole("button", { name: "停止" })).toBeNull();
  });

  // FR-wf-17
  it("goes on with a run a restart cut off", async () => {
    const { api } = server("interrupted");
    render(<FlowsPage bots={bots} flowId={3} />);
    expect(await screen.findByText("中斷了：停在「找新聞」")).toBeTruthy();
    fireEvent.click(await button("接著跑"));
    await gone("接著跑");
    expect(paths(api)).toEqual(["/flow-runs/9/resume"]);
    await button("停止");
  });

  it("says why it could not stop, and shows how the run really is", async () => {
    const { now } = server("running", {
      "POST /flow-runs/:run/stop": () => {
        now.state = "done"; // it finished just before
        return reply(409, { error: "x", code: "flow_run_over" });
      },
    });
    render(<FlowsPage bots={bots} flowId={3} />);
    fireEvent.click(await button("停止"));
    await waitFor(() => expect(currentToasts()).toHaveLength(1));
    await button("執行");
  });

  // FR-wf-16
  it("follows a run started elsewhere, and leaves other workflows' runs alone", async () => {
    const { api, now } = server(null);
    render(<FlowsPage bots={bots} flowId={3} />);
    await button("執行");
    const reads = () => api.called("GET /flows/:id/runs").length;
    const before = reads();
    now.state = "running";
    happens("flow.run", { flow_id: 3 });
    happens("flow.step", {});
    happens("flow.step", {});
    await button("停止");
    expect(reads()).toBe(before + 1); // a burst is read once
    now.state = "done";
    happens("flow.run", { flow_id: 8 });
    happens("chat.user", {});
    await new Promise((r) => setTimeout(r, 200));
    expect(reads()).toBe(before + 1);
  });

  it("saves a change that is still waiting before it runs", async () => {
    const { api } = server(null);
    render(<FlowsPage bots={bots} flowId={3} />);
    await button("執行");
    fireEvent.click(await button("工作流選單"));
    fireEvent.click(screen.getByRole("menuitem", { name: "重新命名" }));
    fireEvent.change(screen.getByRole("textbox", { name: "名稱" }), {
      target: { value: "早報" },
    });
    fireEvent.click(screen.getByRole("button", { name: "儲存" }));
    fireEvent.click(await button("執行"));
    await button("停止");
    expect(paths(api)).toEqual(["/flows/3", "/flows/3/run"]);
  });
});

describe("workflows on a phone", () => {
  // FR-wf-20
  it("stops a run, and goes on with one that was cut off", async () => {
    const { api, now } = server("running");
    render(<PhoneFlows flows={[flow(3, "晨報")]} bots={bots} />);
    fireEvent.click(await button("停止"));
    await button("執行");
    now.state = "interrupted";
    happens("flow.run", { flow_id: 3 });
    fireEvent.click(await button("接著跑"));
    await gone("接著跑");
    expect(paths(api)).toEqual(["/flow-runs/9/stop", "/flow-runs/9/resume"]);
  });

  it("keeps the search field whatever is typed into it", () => {
    server(null);
    const flows = [flow(1, "晨報"), flow(2, "週報", 5), flow(3, "摘要", null)];
    render(<PhoneFlows flows={flows} bots={bots} />);
    fc.assert(
      fc.property(
        fc.oneof(fc.constantFrom("晨", "報", "摘要", ""), fc.string()),
        (value) => {
          fireEvent.change(screen.getByRole("searchbox"), {
            target: { value },
          });
          expect(screen.queryByRole("searchbox")).not.toBeNull();
        },
      ),
    );
  });

  it("finds workflows by Bot and by name, and shows all again", () => {
    server(null);
    const flows = [flow(1, "晨報"), flow(2, "週報", 5), flow(3, "摘要", null)];
    render(<PhoneFlows flows={flows} bots={bots} />);
    const chips = within(screen.getByRole("navigation"));
    const names = () =>
      screen.queryAllByRole("heading", { level: 2 }).map((h) => h.textContent);
    expect(names()).toEqual(["晨報", "週報", "摘要"]);
    fireEvent.click(chips.getByRole("button", { name: /寫作夥伴/ }));
    expect(names()).toEqual(["週報"]);
    fireEvent.click(chips.getByRole("button", { name: /未指定 Bot/ }));
    expect(names()).toEqual(["摘要"]);
    fireEvent.click(chips.getByRole("button", { name: /全部/ }));
    fireEvent.change(screen.getByRole("searchbox"), {
      target: { value: "晨" },
    });
    expect(names()).toEqual(["晨報"]);
    fireEvent.change(screen.getByRole("searchbox"), {
      target: { value: "沒有這個" },
    });
    expect(screen.getByText("沒有符合條件的工作流")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "清除篩選" }));
    expect(names()).toEqual(["晨報", "週報", "摘要"]);
  });
});
