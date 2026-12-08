import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { inSight } from "./Canvas";
import { FlowsPage } from "./FlowsPage";
import { PhoneFlows } from "./PhoneFlows";
import { runView, stepChat } from "./runView";

/** A Bot card's conversation in a run, watched beside the canvas while it works (user 12-05). */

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
afterEach(cleanup);

const bots = [bot(4, { name: "研究助理" })];
const graph = {
  nodes: [
    { id: 1, x: 0, y: 0, type: "trigger", on: "manual" },
    { id: 2, x: 300, y: 0, type: "bot", bot: 4, task: "找新聞", files: false },
    { id: 3, x: 600, y: 0, type: "bot", bot: 4, task: "寫晨報", files: false },
    { id: 5, x: 900, y: 0, type: "approve", prompt: "要寄出嗎？" },
  ],
  edges: [
    { from: 1, to: 2 },
    { from: 2, to: 3 },
    { from: 3, to: 5 },
  ],
  notes: [],
};
const flow = { id: 3, name: "晨報", graph, created_ms: 1, updated_ms: 1 };
const step = (node: number, state: string, thread_id: number | null) => ({
  node,
  state,
  output: "",
  files: [],
  thread_id,
  port: null,
  why: null,
  started_ms: 1,
  ended_ms: null,
  ms: null,
});
const run = {
  id: 9,
  flow_id: 3,
  by: "manual",
  state: "running",
  why: null,
  input: "",
  created_ms: 1,
  started_ms: 1,
  ended_ms: null,
  // the first Bot is done, the second is working in thread 31
  steps: [step(2, "done", 30), step(3, "running", 31)],
};

function routes() {
  return fakeApi({
    "GET /flows": { flows: [flow] },
    "GET /flows/:id": flow,
    "GET /flows/:id/runs": { runs: [run] },
    "GET /providers": { providers: [] },
  });
}

const card = (id: number) =>
  document.querySelector(`[data-card="${id}"]`) as HTMLElement;
const press = (el: Element, kind: "pointerDown" | "pointerUp") =>
  fireEvent[kind](el, { button: 0, pointerId: 1, clientX: 5, clientY: 5 });

describe("a step's conversation", () => {
  it("is known while the step runs, for a Bot card or a Bot-judged check", () => {
    const v = runView(run as never, graph as never, bots);
    expect(v.chats.get(3)).toEqual({ bot: 4, thread: 31 });
    expect(v.chats.get(2)).toEqual({ bot: 4, thread: 30 });
    expect(stepChat(step(5, "waiting", 7) as never, graph as never)).toBeNull();
    expect(stepChat(step(3, "running", null) as never, graph as never)).toBe(
      null,
    );
  });

  it("a watched card keeps the view when it is already in sight, with no settings panel to leave room for", () => {
    const v = { x: 0, y: 0, z: 1 };
    const size = { w: 760, h: 800 };
    const card = { x: 400, y: 100 };
    expect(inSight(v, card, size, 0)).toBe(v);
    expect(inSight(v, card, size)).not.toBe(v);
  });

  it("a click on the working Bot card opens its conversation beside the canvas", async () => {
    routes();
    render(<FlowsPage bots={bots} flowId={3} />);
    await waitFor(() => expect(card(3).textContent).toContain("進行中"));
    press(card(3), "pointerDown");
    press(card(3), "pointerUp");
    expect(window.location.hash).toBe("#/automation/3/chat/4/31");
    // watched, not edited: no settings panel over the canvas
    expect(screen.queryByRole("button", { name: "試跑這一步" })).toBeNull();
  });

  it("a finished card opens from its state pill; a click on its body only selects it", async () => {
    routes();
    render(<FlowsPage bots={bots} flowId={3} />);
    await waitFor(() => expect(card(2).textContent).toContain("完成"));
    press(card(2), "pointerDown");
    press(card(2), "pointerUp");
    expect(window.location.hash).toBe("");
    expect(
      await screen.findByRole("button", { name: "試跑這一步" }),
    ).toBeTruthy();
    const pill = card(2).querySelector("[data-step]") as HTMLElement;
    expect(pill.title).toBe("打開對話");
    press(pill, "pointerDown");
    expect(window.location.hash).toBe("#/automation/3/chat/4/30");
    // a card with no conversation has a plain pill
    expect(card(5).querySelector("[data-step]")).toBeNull();
  });

  it("a phone links each step that has a conversation to the normal chat", async () => {
    phone = true;
    routes();
    render(<PhoneFlows flows={[flow as never]} bots={bots} />);
    const working = await screen.findByRole("link", { name: "寫晨報" });
    expect(working.getAttribute("href")).toBe("#/chat/4/31");
    expect(
      screen.getByRole("link", { name: "找新聞" }).getAttribute("href"),
    ).toBe("#/chat/4/30");
    expect(screen.queryByRole("link", { name: "要寄出嗎？" })).toBeNull();
  });
});
