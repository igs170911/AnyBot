import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { currentToasts, resetToasts } from "../../ui/toastStore";
import { FlowsPage } from "./FlowsPage";

let phone = false;
beforeEach(() => {
  phone = false;
  window.location.hash = "";
  Element.prototype.setPointerCapture = () => {};
  vi.stubGlobal("matchMedia", () => ({
    matches: phone,
    addEventListener() {},
    removeEventListener() {},
  }));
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
  resetToasts();
});

const graph = {
  nodes: [
    { id: 1, x: 0, y: 0, type: "trigger" },
    { id: 2, x: 300, y: 0, type: "approve", prompt: "要寄出嗎？" },
  ],
  edges: [{ from: 1, to: 2 }],
  notes: [],
};
const flow = { id: 3, name: "晨報", graph, created_ms: 1, updated_ms: 1 };
const waiting = {
  id: 9,
  flow_id: 3,
  by: "manual",
  state: "waiting",
  why: null,
  input: "",
  created_ms: 1,
  started_ms: 1,
  ended_ms: null,
  steps: [
    {
      node: 2,
      state: "waiting",
      output: "",
      files: [],
      thread_id: null,
      port: null,
      why: null,
      started_ms: 1,
      ended_ms: null,
      ms: null,
    },
  ],
};

function routes(extra = {}) {
  return fakeApi({
    "GET /flows": { flows: [flow] },
    "GET /flows/:id": flow,
    "GET /flows/:id/runs": { runs: [waiting] },
    "GET /providers": { providers: [] },
    ...extra,
  });
}

describe("FlowsPage", () => {
  // FR-wf-1, FR-wf-8
  it("opens the workflow overview first, then canvas shows its run waiting and goes on", async () => {
    const api = routes({ "POST /flow-runs/:run/continue": { ok: true } });
    const { rerender } = render(<FlowsPage bots={[]} />);
    const link = await screen.findByRole("link", { name: /晨報/ });
    expect(link.getAttribute("href")).toBe("#/automation/3");
    rerender(<FlowsPage bots={[]} flowId={3} />);
    await waitFor(() =>
      expect(screen.getByText("等你確認：要寄出嗎？")).toBeTruthy(),
    );
    expect(screen.getAllByRole("button", { name: "停止" })).toHaveLength(2);
    fireEvent.click(screen.getByRole("button", { name: "繼續" }));
    await waitFor(() =>
      expect(api.called("POST /flow-runs/:run/continue")).toHaveLength(1),
    );
    fireEvent.click(screen.getByRole("button", { name: "工作流總覽" }));
    expect(window.location.hash).toBe("#/automation");
  });

  it("runs, and says why a run was refused", async () => {
    routes({
      "GET /flows/:id/runs": { runs: [] },
      "POST /flows/:id/run": () =>
        reply(400, { error: "x", code: "flow_no_steps" }),
    });
    render(<FlowsPage bots={[]} flowId={3} />);
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "執行" })).toBeTruthy(),
    );
    fireEvent.click(screen.getByRole("button", { name: "執行" }));
    await waitFor(() =>
      expect(currentToasts()[0]?.text).toContain("這個工作流還沒有步驟"),
    );
  });

  // FR-wf-1
  it("the name menu makes, copies, renames and deletes with 復原", async () => {
    const api = routes({
      "POST /flows": (b: unknown) => ({ ...flow, id: 4, ...(b as object) }),
      "PUT /flows/:id": (b: unknown) => ({
        ...flow,
        updated_ms: 5,
        ...(b as object),
      }),
      "DELETE /flows/:id": () => new Response(null, { status: 204 }),
      "POST /flows/:id/restore": flow,
    });
    render(<FlowsPage bots={[]} flowId={3} />);
    const menu = async () => {
      fireEvent.click(
        await screen.findByRole("button", { name: "工作流選單" }),
      );
    };
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: "工作流選單" }).textContent,
      ).toContain("晨報"),
    );
    await menu();
    expect(
      screen.getByRole("menuitem", { name: /晨報/ }).textContent,
    ).toContain("1 個步驟");
    fireEvent.click(screen.getByRole("menuitem", { name: "建立副本" }));
    await waitFor(() =>
      expect(api.called("POST /flows")[0]?.body).toMatchObject({
        name: "晨報 副本",
      }),
    );
    await menu();
    fireEvent.click(screen.getByRole("menuitem", { name: "重新命名" }));
    fireEvent.change(screen.getByRole("textbox", { name: "名稱" }), {
      target: { value: "早報" },
    });
    fireEvent.click(screen.getByRole("button", { name: "儲存" }));
    await waitFor(
      () =>
        expect(api.called("PUT /flows/:id")[0]?.body).toMatchObject({
          name: "早報",
        }),
      { timeout: 2000 },
    );
    await menu();
    fireEvent.click(screen.getByRole("menuitem", { name: "刪除工作流" }));
    fireEvent.click(screen.getByRole("button", { name: "刪除" }));
    await waitFor(() => expect(currentToasts()[0]?.undo).toBeTruthy());
    currentToasts()[0].undo?.();
    await waitFor(() =>
      expect(api.called("POST /flows/:id/restore")).toHaveLength(1),
    );
    await menu();
    fireEvent.click(screen.getByRole("menuitem", { name: "新建工作流" }));
    await waitFor(() =>
      expect(api.called("POST /flows")[1]?.body).toMatchObject({
        name: "新的工作流",
      }),
    );
  });

  // FR-wf-2
  it("a phone gets the list, not the canvas", async () => {
    phone = true;
    routes();
    const { container } = render(<FlowsPage bots={[]} />);
    await waitFor(() => expect(screen.getByText("晨報")).toBeTruthy());
    expect(screen.getByText(/畫布只在電腦上/)).toBeTruthy();
    expect(container.querySelector(".fl-board")).toBeNull();
  });

  it("with no workflow yet, offers to make one under the page's own header", async () => {
    routes({ "GET /flows": { flows: [] } });
    const { container } = render(<FlowsPage bots={[]} />);
    await waitFor(() => expect(screen.getByText("還沒有工作流")).toBeTruthy());
    expect(container.querySelector(".pg-head h1")?.textContent).toBe("自動化");
    expect(container.querySelector(".fl-empty .ui-empty button")).toBeTruthy();
    expect(container.querySelector(".fl-top")).toBeNull();
  });
});
