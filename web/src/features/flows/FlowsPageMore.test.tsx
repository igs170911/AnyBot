import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { currentToasts, resetToasts } from "../../ui/toastStore";
import { FlowsPage } from "./FlowsPage";

beforeEach(() => {
  window.location.hash = "";
  Element.prototype.setPointerCapture = () => {};
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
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
  vi.unstubAllGlobals();
});

const graph = {
  nodes: [
    { id: 1, x: 0, y: 0, type: "trigger", on: "manual" },
    { id: 2, x: 300, y: 0, type: "approve", prompt: "要寄出嗎？" },
  ],
  edges: [{ from: 1, to: 2 }],
  notes: [],
};
const flow = { id: 3, name: "晨報", graph, created_ms: 1, updated_ms: 1 };
const other = { ...flow, id: 4, name: "週報" };

const routes = (extra = {}) =>
  fakeApi({
    "GET /flows": { flows: [flow, other] },
    "GET /flows/:id": (_b: unknown, p: Record<string, string>) =>
      p.id === "4" ? other : flow,
    "GET /flows/:id/runs": { runs: [] },
    "GET /flows/:id/versions": { versions: [] },
    "GET /providers": { providers: [] },
    ...extra,
  });

const menu = async () =>
  fireEvent.click(await screen.findByRole("button", { name: "工作流選單" }));

describe("FlowsPage more", () => {
  it("the empty page makes a workflow, and says why it could not", async () => {
    routes({
      "GET /flows": { flows: [] },
      "POST /flows": () => reply(500, { error: "壞了", code: "x" }),
    });
    render(<FlowsPage bots={[]} />);
    fireEvent.click(await screen.findByRole("button", { name: "新建工作流" }));
    await waitFor(() => expect(currentToasts().length).toBe(1));
  });

  it("another workflow is opened from the menu", async () => {
    routes();
    render(<FlowsPage bots={[]} flowId={3} />);
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: "工作流選單" }).textContent,
      ).toContain("晨報"),
    );
    await menu();
    fireEvent.click(screen.getByRole("menuitem", { name: /週報/ }));
    expect(window.location.hash).toBe("#/automation/4");
  });

  it("a refused delete, and a restore that fails, each say so", async () => {
    routes({
      "DELETE /flows/:id": () => reply(500, {}),
    });
    render(<FlowsPage bots={[]} flowId={3} />);
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: "工作流選單" }).textContent,
      ).toContain("晨報"),
    );
    await menu();
    fireEvent.click(screen.getByRole("menuitem", { name: "刪除工作流" }));
    fireEvent.click(screen.getByRole("button", { name: "刪除" }));
    await waitFor(() => expect(currentToasts().length).toBe(1));
    expect(currentToasts()[0].undo).toBeUndefined();
    resetToasts();
    fakeApi({
      "GET /flows": { flows: [flow] },
      "GET /flows/:id": flow,
      "GET /flows/:id/runs": { runs: [] },
      "GET /providers": { providers: [] },
      "DELETE /flows/:id": () => new Response(null, { status: 204 }),
      "POST /flows/:id/restore": () => reply(500, {}),
    });
    await menu();
    fireEvent.click(screen.getByRole("menuitem", { name: "刪除工作流" }));
    fireEvent.click(screen.getByRole("button", { name: "刪除" }));
    await waitFor(() => expect(currentToasts()[0]?.undo).toBeTruthy());
    currentToasts()[0].undo?.();
    await waitFor(() =>
      expect(currentToasts().some((x) => x.text.length > 0)).toBe(true),
    );
  });

  it("opens the versions and the run log, and 聊天 goes to a Bot's latest conversation", async () => {
    const api = routes({
      "GET /settings/:key": { key: "device.last_bot", value: 2 },
      "GET /bots/:id/thread": { id: 9 },
    });
    render(<FlowsPage bots={[bot(2, { name: "寫作夥伴" })]} flowId={3} />);
    await menu();
    fireEvent.click(await screen.findByRole("menuitem", { name: "版本歷史" }));
    await waitFor(() =>
      expect(api.called("GET /flows/:id/versions")).toHaveLength(1),
    );
    fireEvent.click(screen.getByRole("button", { name: "關閉" }));
    fireEvent.click(await screen.findByRole("button", { name: "執行紀錄" }));
    expect(await screen.findByText("還沒有執行過")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "關閉" }));
    fireEvent.click(screen.getByRole("button", { name: "聊天" }));
    await waitFor(() => expect(window.location.hash).toContain("/9"));
  });

  it("with a chat open beside, 聊天 closes it again", async () => {
    routes();
    render(
      <FlowsPage
        bots={[bot(2, { name: "寫作夥伴" })]}
        flowId={3}
        beside={{ bot: 2, thread: 9 }}
        chat={(b, th) => <p>{`chat ${b.id}/${th}`}</p>}
      />,
    );
    expect(await screen.findByText("chat 2/9")).toBeTruthy();
    fireEvent.click(await screen.findByRole("button", { name: "聊天" }));
    expect(window.location.hash).toBe("#/automation/3");
  });
});
